use crate::storage::SqliteStore;
use mederium_domain::{
    budget::{Balance, PeriodWindow},
    Error,
};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetPeriodView {
    pub sequence: i64,
    pub revision: i64,
    pub window: Option<PeriodWindow>,
    pub balance: Balance,
}

impl SqliteStore {
    pub(crate) async fn period_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
        sequence: i64,
    ) -> Result<BudgetPeriodView, Error> {
        let row = sqlx::query("SELECT starts_ms,ends_ms,base_capacity,grant_total,consumed,held,revision FROM budget_periods WHERE account_id=? AND sequence=?")
            .bind(account).bind(sequence).fetch_one(&mut **tx).await.map_err(storage)?;
        let earlier: Vec<i64> =
            sqlx::query_scalar("SELECT held FROM budget_periods WHERE account_id=? AND sequence<?")
                .bind(account)
                .bind(sequence)
                .fetch_all(&mut **tx)
                .await
                .map_err(storage)?;
        let carried = earlier.into_iter().try_fold(0i64, |sum, amount| {
            sum.checked_add(amount).ok_or(Error::Overflow)
        })?;
        let effects: Vec<(i64,i64)> = sqlx::query_as("SELECT f.absorption,f.refund FROM budget_debt_effects f JOIN budget_debt_entries e ON e.sequence=f.entry_sequence WHERE e.account_id=? AND e.at_sequence=?")
            .bind(account).bind(sequence).fetch_all(&mut **tx).await.map_err(storage)?;
        let (absorbed, refunded) =
            effects
                .into_iter()
                .try_fold((0i64, 0i64), |(a, r), (da, dr)| {
                    Ok::<_, Error>((
                        a.checked_add(da).ok_or(Error::Overflow)?,
                        r.checked_add(dr).ok_or(Error::Overflow)?,
                    ))
                })?;
        let start: Option<i64> = row.get(0);
        let end: Option<i64> = row.get(1);
        let window = match (start, end) {
            (Some(start), Some(end)) => Some(PeriodWindow::new(start, end)?),
            (None, None) => None,
            _ => return Err(Error::Storage),
        };
        Ok(BudgetPeriodView {
            sequence,
            revision: row.get(6),
            window,
            balance: Balance::new(
                row.get(2),
                row.get(3),
                row.get(4),
                row.get(5),
                carried,
                absorbed,
                refunded,
            )?,
        })
    }

    pub(crate) async fn current_period_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
    ) -> Result<BudgetPeriodView, Error> {
        let sequence: i64 = sqlx::query_scalar(
            "SELECT current_sequence FROM budget_account_periods WHERE account_id=?",
        )
        .bind(account)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        Self::period_in(tx, account, sequence).await
    }

    pub async fn budget_period(
        &self,
        account: &str,
        sequence: i64,
    ) -> Result<BudgetPeriodView, Error> {
        if account.is_empty() || sequence <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let view = Self::period_in(&mut tx, account, sequence).await?;
        tx.commit().await.map_err(storage)?;
        Ok(view)
    }

    pub async fn current_budget_period(&self, account: &str) -> Result<BudgetPeriodView, Error> {
        if account.is_empty() {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let view = Self::current_period_in(&mut tx, account).await?;
        tx.commit().await.map_err(storage)?;
        Ok(view)
    }

    /// Persistence for a previously authorized calendar boundary, not an IPC
    /// operation or timer. Calendar/clock/config policy must approve it first.
    /// Origin coverage and unpaid debt are persisted before replacing C.
    pub async fn advance_budget_period(
        &self,
        command: &str,
        account: &str,
        expected_revision: i64,
        window: PeriodWindow,
    ) -> Result<BudgetPeriodView, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let view =
            Self::advance_budget_period_in(&mut tx, command, account, expected_revision, window)
                .await?;
        tx.commit().await.map_err(storage)?;
        Ok(view)
    }

    pub(crate) async fn advance_budget_period_in(
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        account: &str,
        expected_revision: i64,
        window: PeriodWindow,
    ) -> Result<BudgetPeriodView, Error> {
        Self::advance_budget_period_authorized_in(
            tx,
            command,
            account,
            expected_revision,
            window,
            false,
        )
        .await
    }
    pub(crate) async fn advance_confirmed_budget_period_in(
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        account: &str,
        expected_revision: i64,
        window: PeriodWindow,
    ) -> Result<BudgetPeriodView, Error> {
        Self::advance_budget_period_authorized_in(
            tx,
            command,
            account,
            expected_revision,
            window,
            true,
        )
        .await
    }
    async fn advance_budget_period_authorized_in(
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        account: &str,
        expected_revision: i64,
        window: PeriodWindow,
        confirmed: bool,
    ) -> Result<BudgetPeriodView, Error> {
        if command.is_empty() || account.is_empty() || expected_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let receipt = sqlx::query("SELECT account_id,expected_revision,period_sequence,starts_ms,ends_ms FROM budget_period_commands WHERE command_id=?")
            .bind(command).fetch_optional(&mut **tx).await.map_err(storage)?;
        if let Some(receipt) = receipt {
            if receipt.get::<String, _>(0) != account
                || receipt.get::<i64, _>(1) != expected_revision
                || receipt.get::<i64, _>(3) != window.start_ms()
                || receipt.get::<i64, _>(4) != window.end_ms()
            {
                return Err(Error::Conflict);
            }
            return Self::period_in(tx, account, receipt.get(2)).await;
        }
        let current = Self::current_period_in(tx, account).await?;
        if current.revision != expected_revision {
            return Err(Error::Conflict);
        }
        let next = Self::prepare_period_debt_in(tx, account, &current, window, confirmed).await?;
        let sequence = current.sequence.checked_add(1).ok_or(Error::Overflow)?;
        let revision = current.revision.checked_add(1).ok_or(Error::Overflow)?;
        sqlx::query("INSERT INTO budget_periods VALUES(?,?,?,?,?,?,0,0,?)")
            .bind(account)
            .bind(sequence)
            .bind(window.start_ms())
            .bind(window.end_ms())
            .bind(next.capacity())
            .bind(next.granted())
            .bind(revision)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE budget_account_periods SET current_sequence=? WHERE account_id=?")
            .bind(sequence)
            .bind(account)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "UPDATE budget_accounts SET grant_total=?,consumed=0,held=0,revision=? WHERE id=?",
        )
        .bind(next.granted())
        .bind(revision)
        .bind(account)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query("INSERT INTO budget_period_commands VALUES(?,?,?,?,?,?)")
            .bind(command)
            .bind(account)
            .bind(expected_revision)
            .bind(sequence)
            .bind(window.start_ms())
            .bind(window.end_ms())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Self::activate_budget_timezone_in(tx, account, &current, window).await?;
        Self::absorb_budget_debt_in(tx, account).await?;
        Self::period_in(tx, account, sequence).await
    }

    pub(crate) async fn release_unsent_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: Option<&str>,
    ) -> Result<(), Error> {
        let rows = sqlx::query("SELECT r.execution_id,r.account_id,r.held_remaining,p.origin_sequence,c.current_sequence,b.held FROM reservations r JOIN executions e ON e.id=r.execution_id JOIN reservation_periods p USING(execution_id,account_id) JOIN budget_account_periods c USING(account_id) JOIN budget_periods b ON b.account_id=r.account_id AND b.sequence=p.origin_sequence WHERE e.transport_status IN ('NotSent','CancelledBeforeSend') AND r.state='Held' AND (? IS NULL OR r.execution_id=?)")
            .bind(execution).bind(execution).fetch_all(&mut **tx).await.map_err(storage)?;
        for row in rows {
            let id: String = row.get(0);
            let account: String = row.get(1);
            let release: i64 = row.get(2);
            let origin: i64 = row.get(3);
            let current: i64 = row.get(4);
            // Re-read within the transaction: several reservations may share a period.
            let held: i64 = sqlx::query_scalar(
                "SELECT held FROM budget_periods WHERE account_id=? AND sequence=?",
            )
            .bind(&account)
            .bind(origin)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            let remaining = held
                .checked_sub(release)
                .filter(|v| *v >= 0)
                .ok_or(Error::Storage)?;
            if origin == current {
                sqlx::query("UPDATE budget_accounts SET held=?,revision=revision+1 WHERE id=?")
                    .bind(remaining)
                    .bind(&account)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
            } else {
                sqlx::query("UPDATE budget_periods SET held=?,revision=revision+1 WHERE account_id=? AND sequence=?")
                    .bind(remaining).bind(&account).bind(origin).execute(&mut **tx).await.map_err(storage)?;
                sqlx::query("UPDATE budget_accounts SET revision=revision+1 WHERE id=?")
                    .bind(&account)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
            }
            sqlx::query("UPDATE reservations SET state='Released',held_remaining=0 WHERE execution_id=? AND account_id=?")
                .bind(id).bind(account).execute(&mut **tx).await.map_err(storage)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn version_six_data_and_migration_sources_survive_period_backfill_and_reopen() {
        use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-databases")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("upgrade.db");
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true);
        let mut old = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::raw_sql("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, source TEXT NOT NULL) STRICT")
            .execute(&mut old).await.unwrap();
        let sources = [
            include_str!("../migrations/0001_foundation.sql"),
            include_str!("../migrations/0002_configuration.sql"),
            include_str!("../migrations/0003_open_marker.sql"),
            include_str!("../migrations/0004_turns.sql"),
            include_str!("../migrations/0005_management.sql"),
            include_str!("../migrations/0006_controls.sql"),
        ];
        for (index, source) in sources.iter().copied().enumerate() {
            sqlx::raw_sql(source).execute(&mut old).await.unwrap();
            sqlx::query("INSERT INTO schema_migrations VALUES(?,?)")
                .bind((index + 1) as i64)
                .bind(source)
                .execute(&mut old)
                .await
                .unwrap();
        }
        sqlx::raw_sql("INSERT INTO budget_accounts VALUES('legacy',10,20,0,3,2); INSERT INTO executions(id,transport_status) VALUES('old','SendIntentRecorded'); INSERT INTO reservations(execution_id,account_id,reserved_amount,held_remaining,state) VALUES('old','legacy',3,3,'Held');")
            .execute(&mut old).await.unwrap();
        old.close().await.unwrap();
        for _ in 0..2 {
            let s = SqliteStore::open(&path).await.unwrap();
            assert_eq!(s.balance("legacy").await.unwrap(), (20, 0, 3));
            let view = s.current_budget_period("legacy").await.unwrap();
            assert_eq!(view.sequence, 1);
            assert_eq!(view.balance.available(), Ok(17));
            let stored: Vec<String> =
                sqlx::query_scalar("SELECT source FROM schema_migrations ORDER BY version")
                    .fetch_all(&s.pool)
                    .await
                    .unwrap();
            assert_eq!(stored.len(), crate::storage::MIGRATIONS.len());
            assert_eq!(&stored[..6], sources);
            s.recover().await.unwrap();
            assert_eq!(
                s.reservation_state("old", "legacy").await.unwrap(),
                "Unknown"
            );
            s.close().await;
        }
        for filename in ["upgrade.db", "upgrade.db-wal", "upgrade.db-shm"] {
            let file = directory.join(filename);
            if file.exists() {
                std::fs::remove_file(file).unwrap();
            }
        }
        std::fs::remove_dir(directory).unwrap();
    }

    #[tokio::test]
    async fn failure_after_period_switch_rolls_back_pointer_grant_journal_and_receipt() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 10).await.unwrap();
        s.reserve("e", &[("a", 3)]).await.unwrap();
        s.record_send_intent("e").await.unwrap();
        let prior = s.current_budget_period("a").await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_period_entries")
            .fetch_one(&s.pool)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER injected_period_failure BEFORE INSERT ON budget_period_commands BEGIN SELECT RAISE(ABORT,'injected'); END;")
            .execute(&s.pool).await.unwrap();
        let window = PeriodWindow::new(100, 200).unwrap();
        assert_eq!(
            s.advance_budget_period("p2", "a", prior.revision, window)
                .await,
            Err(Error::Storage)
        );
        assert_eq!(s.current_budget_period("a").await.unwrap(), prior);
        assert_eq!(s.balance("a").await.unwrap(), (10, 0, 3));
        let after: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_period_entries")
            .fetch_one(&s.pool)
            .await
            .unwrap();
        assert_eq!(after, count);
        sqlx::raw_sql("DROP TRIGGER injected_period_failure")
            .execute(&s.pool)
            .await
            .unwrap();
        assert_eq!(
            s.advance_budget_period("p2", "a", prior.revision, window)
                .await
                .unwrap()
                .sequence,
            2
        );
    }

    #[tokio::test]
    async fn period_projections_reconstruct_from_initial_and_delta_entries() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 10).await.unwrap();
        s.reserve("old", &[("a", 3)]).await.unwrap();
        s.record_send_intent("old").await.unwrap();
        let prior = s.current_budget_period("a").await.unwrap();
        s.advance_budget_period(
            "p2",
            "a",
            prior.revision,
            PeriodWindow::new(100, 200).unwrap(),
        )
        .await
        .unwrap();
        s.settle("old", "a", 1, 2).await.unwrap();
        s.reserve("unsent", &[("a", 4)]).await.unwrap();
        s.recover().await.unwrap();
        let periods: Vec<(i64,i64,i64,i64,i64)> = sqlx::query_as("SELECT sequence,base_capacity,grant_total,consumed,held FROM budget_periods WHERE account_id='a' ORDER BY sequence")
            .fetch_all(&s.pool).await.unwrap();
        for (period, capacity, granted, consumed, held) in periods {
            let rebuilt: (i64,i64,i64,i64) = sqlx::query_as("SELECT sum(capacity_delta),sum(grant_delta),sum(consumed_delta),sum(held_delta) FROM budget_period_entries WHERE account_id='a' AND period_sequence=?")
                .bind(period).fetch_one(&s.pool).await.unwrap();
            assert_eq!(rebuilt, (capacity, granted, consumed, held));
        }
        assert_eq!(s.ledger_total("a").await.unwrap(), 2);
    }
}
