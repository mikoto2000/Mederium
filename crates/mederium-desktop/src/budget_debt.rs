use crate::{budget_periods::BudgetPeriodView, storage::SqliteStore};
use mederium_domain::{
    budget::{
        fund_origin_overages, roll_confirmed_period_with_origin, roll_period_with_origin, Balance,
        CarriedDebt, OriginOverage, PeriodWindow,
    },
    Error,
};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

pub(crate) struct DebtSeed {
    pub execution: String,
    pub account: String,
    pub origin: i64,
    pub reserved: i64,
    pub actual: i64,
    pub coverage: i64,
    pub revision: i64,
}

impl SqliteStore {
    pub(crate) async fn grant_budget_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
        additional: i64,
    ) -> Result<(), Error> {
        let current = Self::current_period_in(tx, account).await?;
        let funded = current.balance.grant(additional)?;
        sqlx::query("UPDATE budget_accounts SET grant_total=?,revision=revision+1 WHERE id=?")
            .bind(funded.granted())
            .bind(account)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Self::absorb_budget_debt_in(tx, account).await?;
        Self::fund_current_origin_in(tx, account).await
    }
    async fn replay_debt_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
        account: &str,
    ) -> Result<CarriedDebt, Error> {
        let reserved: i64 = sqlx::query_scalar(
            "SELECT reserved_amount FROM reservations WHERE execution_id=? AND account_id=?",
        )
        .bind(execution)
        .bind(account)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        let rows = sqlx::query("SELECT e.kind,e.origin_sequence,e.at_sequence,e.actual,e.origin_coverage,e.evidence_revision,e.amount,COALESCE(f.absorption,0),COALESCE(f.refund,0) FROM budget_debt_entries e LEFT JOIN budget_debt_effects f ON f.entry_sequence=e.sequence WHERE e.execution_id=? AND e.account_id=? ORDER BY e.sequence")
            .bind(execution).bind(account).fetch_all(&mut **tx).await.map_err(storage)?;
        let mut debt: Option<CarriedDebt> = None;
        for row in rows {
            let kind: String = row.get(0);
            let origin = u64::try_from(row.get::<i64, _>(1)).map_err(|_| Error::Storage)?;
            let at = u64::try_from(row.get::<i64, _>(2)).map_err(|_| Error::Storage)?;
            let actual: i64 = row.get(3);
            let coverage: i64 = row.get(4);
            let revision: i64 = row.get(5);
            let amount: i64 = row.get(6);
            let absorbed: i64 = row.get(7);
            let refund: i64 = row.get(8);
            let next = match (kind.as_str(), debt.as_ref()) {
                ("Opened", None) if absorbed == 0 && refund == 0 => if revision == 0
                    && actual == 0
                    && coverage == 0
                {
                    CarriedDebt::new(origin, reserved)
                } else {
                    CarriedDebt::from_closed_period(origin, reserved, actual, coverage, revision)
                }
                .map_err(|_| Error::Storage)?,
                ("Evidence", Some(prior)) => {
                    let corrected = prior
                        .revise(actual, revision, at)
                        .map_err(|_| Error::Storage)?;
                    if corrected.refund != refund
                        || absorbed != 0
                        || corrected.debt.origin_coverage() != coverage
                    {
                        return Err(Error::Storage);
                    }
                    corrected.debt
                }
                ("Absorbed", Some(prior)) => {
                    let result = prior.absorb(amount, at).map_err(|_| Error::Storage)?;
                    if result.absorbed != amount || absorbed != amount || refund != 0 {
                        return Err(Error::Storage);
                    }
                    result.debt
                }
                _ => return Err(Error::Storage),
            };
            debt = Some(next);
        }
        debt.ok_or(Error::Storage)
    }

    async fn open_debt_in(
        tx: &mut Transaction<'_, Sqlite>,
        seed: &DebtSeed,
    ) -> Result<CarriedDebt, Error> {
        let opened: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_debt_entries WHERE execution_id=? AND account_id=? AND kind='Opened'")
            .bind(&seed.execution).bind(&seed.account).fetch_one(&mut **tx).await.map_err(storage)?;
        if opened == 0 {
            sqlx::query("INSERT INTO budget_debt_entries(execution_id,account_id,origin_sequence,at_sequence,kind,actual,origin_coverage,evidence_revision) VALUES(?,?,?,?,'Opened',?,?,?)")
                .bind(&seed.execution).bind(&seed.account).bind(seed.origin).bind(seed.origin)
                .bind(seed.actual).bind(seed.coverage).bind(seed.revision).execute(&mut **tx).await.map_err(storage)?;
        }
        Self::replay_debt_in(tx, &seed.execution, &seed.account).await
    }

    pub(crate) async fn write_origin_coverage_in(
        tx: &mut Transaction<'_, Sqlite>,
        seed: &DebtSeed,
        coverage: i64,
        revision: i64,
    ) -> Result<(), Error> {
        if coverage == seed.coverage {
            return Ok(());
        }
        sqlx::query("INSERT INTO budget_origin_coverage_entries(execution_id,account_id,previous_coverage,next_coverage,evidence_revision) VALUES(?,?,?,?,?)")
            .bind(&seed.execution).bind(&seed.account).bind(seed.coverage).bind(coverage).bind(revision)
            .execute(&mut **tx).await.map_err(storage)?;
        sqlx::query("UPDATE reservation_periods SET origin_coverage=? WHERE execution_id=? AND account_id=?")
            .bind(coverage).bind(&seed.execution).bind(&seed.account).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }

    pub(crate) async fn settle_late_debt_in(
        tx: &mut Transaction<'_, Sqlite>,
        seed: &DebtSeed,
        target: i64,
        revision: i64,
        current: i64,
    ) -> Result<(), Error> {
        let prior = Self::open_debt_in(tx, seed).await?;
        let result = prior.revise(
            target,
            revision,
            u64::try_from(current).map_err(|_| Error::Storage)?,
        )?;
        let entry: i64 = sqlx::query_scalar("INSERT INTO budget_debt_entries(execution_id,account_id,origin_sequence,at_sequence,kind,actual,origin_coverage,evidence_revision) VALUES(?,?,?,?,'Evidence',?,?,?) RETURNING sequence")
            .bind(&seed.execution).bind(&seed.account).bind(seed.origin).bind(current).bind(target)
            .bind(result.debt.origin_coverage()).bind(revision).fetch_one(&mut **tx).await.map_err(storage)?;
        sqlx::query("INSERT INTO budget_debt_effects VALUES(?,0,?)")
            .bind(entry)
            .bind(result.refund)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Self::write_origin_coverage_in(tx, seed, result.debt.origin_coverage(), revision).await?;
        Ok(())
    }

    async fn origin_seeds_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
        current: i64,
    ) -> Result<Vec<DebtSeed>, Error> {
        let rows = sqlx::query("SELECT r.execution_id,r.reserved_amount,r.accounted_total,p.origin_coverage,r.settlement_revision FROM reservations r JOIN reservation_periods p USING(execution_id,account_id) JOIN executions e ON e.id=r.execution_id WHERE r.account_id=? AND p.origin_sequence=? AND r.state='Settled' ORDER BY e.rowid")
            .bind(account).bind(current).fetch_all(&mut **tx).await.map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|r| DebtSeed {
                execution: r.get(0),
                account: account.into(),
                origin: current,
                reserved: r.get(1),
                actual: r.get(2),
                coverage: r.get(3),
                revision: r.get(4),
            })
            .collect())
    }

    pub(crate) async fn fund_current_origin_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
    ) -> Result<(), Error> {
        let current = Self::current_period_in(tx, account).await?;
        let seeds = Self::origin_seeds_in(tx, account, current.sequence).await?;
        let origins: Vec<_> = seeds
            .iter()
            .map(|s| OriginOverage::new(s.reserved, s.actual, s.coverage))
            .collect::<Result<_, _>>()?;
        let funding = fund_origin_overages(current.balance, &origins)?;
        for (seed, funded) in seeds.iter().zip(funding.overages) {
            Self::write_origin_coverage_in(tx, seed, funded.covered(), seed.revision).await?;
        }
        Ok(())
    }

    pub(crate) async fn prepare_period_debt_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
        current: &BudgetPeriodView,
        window: PeriodWindow,
        confirmed: bool,
    ) -> Result<Balance, Error> {
        let seeds = Self::origin_seeds_in(tx, account, current.sequence).await?;
        let origins: Vec<_> = seeds
            .iter()
            .map(|s| OriginOverage::new(s.reserved, s.actual, s.coverage))
            .collect::<Result<_, _>>()?;
        let plan = if confirmed {
            roll_confirmed_period_with_origin(current.balance, &origins, current.window, window)?
        } else {
            roll_period_with_origin(current.balance, &origins, current.window, window)?
        };
        for (mut seed, funded) in seeds.into_iter().zip(plan.funding.overages) {
            Self::write_origin_coverage_in(tx, &seed, funded.covered(), seed.revision).await?;
            seed.coverage = funded.covered();
            if funded.unfunded() > 0 {
                Self::open_debt_in(tx, &seed).await?;
            }
        }
        Ok(plan.balance)
    }

    async fn debt_ids_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
    ) -> Result<Vec<(String, i64)>, Error> {
        sqlx::query_as("SELECT d.execution_id,d.origin_sequence FROM budget_debt_entries d JOIN executions e ON e.id=d.execution_id WHERE d.account_id=? AND d.kind='Opened' ORDER BY d.origin_sequence,e.rowid")
            .bind(account).fetch_all(&mut **tx).await.map_err(storage)
    }

    pub(crate) async fn unpaid_debt_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
    ) -> Result<i64, Error> {
        let mut total = 0i64;
        for (execution, _) in Self::debt_ids_in(tx, account).await? {
            total = total
                .checked_add(
                    Self::replay_debt_in(tx, &execution, account)
                        .await?
                        .unabsorbed(),
                )
                .ok_or(Error::Overflow)?;
        }
        Ok(total)
    }

    pub(crate) async fn absorb_budget_debt_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
    ) -> Result<(), Error> {
        for (execution, origin) in Self::debt_ids_in(tx, account).await? {
            let current = Self::current_period_in(tx, account).await?;
            if origin >= current.sequence {
                continue;
            }
            let available = current.balance.available()?.max(0);
            let prior = Self::replay_debt_in(tx, &execution, account).await?;
            let plan = prior.absorb(
                available,
                u64::try_from(current.sequence).map_err(|_| Error::Storage)?,
            )?;
            if plan.absorbed == 0 {
                continue;
            }
            let entry: i64 = sqlx::query_scalar("INSERT INTO budget_debt_entries(execution_id,account_id,origin_sequence,at_sequence,kind,amount) VALUES(?,?,?,?,'Absorbed',?) RETURNING sequence")
                .bind(&execution).bind(account).bind(origin).bind(current.sequence).bind(plan.absorbed)
                .fetch_one(&mut **tx).await.map_err(storage)?;
            sqlx::query("INSERT INTO budget_debt_effects VALUES(?,?,0)")
                .bind(entry)
                .bind(plan.absorbed)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
            sqlx::query("UPDATE budget_accounts SET revision=revision+1 WHERE id=?")
                .bind(account)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn advance(s: &SqliteStore, id: &str) {
        let p = s.current_budget_period("a").await.unwrap();
        s.advance_budget_period(id, "a", p.revision, PeriodWindow::new(100, 200).unwrap())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn origin_grants_fund_existing_consumption_and_old_debt_grants_absorb_only_once() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 3).await.unwrap();
        s.reserve("e", &[("a", 3)]).await.unwrap();
        s.record_send_intent("e").await.unwrap();
        s.settle("e", "a", 1, 5).await.unwrap();
        let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        SqliteStore::grant_budget_in(&mut tx, "a", 1).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(-1)
        );
        advance(&s, "p2").await;
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(2)
        );
        assert_eq!(s.ledger_total("a").await.unwrap(), 5);

        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 10).await.unwrap();
        s.reserve("e", &[("a", 3)]).await.unwrap();
        s.record_send_intent("e").await.unwrap();
        advance(&s, "p2").await;
        s.settle("e", "a", 1, 28).await.unwrap();
        for (amount, remaining) in [(5, 10), (10, 0)] {
            let mut tx = s.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
            SqliteStore::grant_budget_in(&mut tx, "a", amount)
                .await
                .unwrap();
            assert_eq!(
                SqliteStore::unpaid_debt_in(&mut tx, "a").await.unwrap(),
                remaining
            );
            tx.commit().await.unwrap();
        }
        let p = s.current_budget_period("a").await.unwrap();
        assert_eq!(p.balance.capacity(), 10);
        assert_eq!(p.balance.granted(), 25);
        assert_eq!(p.balance.available(), Ok(0));
        assert_eq!(s.ledger_total("a").await.unwrap(), 28);
    }

    #[tokio::test]
    async fn debt_effect_failure_rolls_back_origin_current_usage_and_evidence_together() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 10).await.unwrap();
        s.reserve("e", &[("a", 3)]).await.unwrap();
        s.record_send_intent("e").await.unwrap();
        s.recover().await.unwrap();
        advance(&s, "p2").await;
        sqlx::raw_sql("CREATE TRIGGER fail_debt_effect BEFORE INSERT ON budget_debt_effects BEGIN SELECT RAISE(ABORT,'injected'); END;")
            .execute(&s.pool).await.unwrap();
        assert_eq!(s.settle("e", "a", 1, 5).await, Err(Error::Storage));
        assert_eq!(s.budget_period("a", 1).await.unwrap().balance.consumed(), 0);
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(7)
        );
        assert_eq!(s.reservation_state("e", "a").await.unwrap(), "Unknown");
        assert_eq!(s.ledger_total("a").await.unwrap(), 0);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_debt_entries")
            .fetch_one(&s.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        sqlx::raw_sql("DROP TRIGGER fail_debt_effect")
            .execute(&s.pool)
            .await
            .unwrap();
        s.settle("e", "a", 1, 5).await.unwrap();
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(8)
        );
    }

    #[tokio::test]
    async fn absorption_and_refunds_visit_oldest_debts_in_durable_creation_order() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 3).await.unwrap();
        for id in ["z-oldest", "a-newer"] {
            s.reserve(id, &[("a", 1)]).await.unwrap();
            s.record_send_intent(id).await.unwrap();
        }
        advance(&s, "p2").await;
        s.settle("z-oldest", "a", 1, 3).await.unwrap();
        s.settle("a-newer", "a", 1, 3).await.unwrap();
        let mut tx = s.pool.begin().await.unwrap();
        assert_eq!(
            SqliteStore::replay_debt_in(&mut tx, "z-oldest", "a")
                .await
                .unwrap()
                .unabsorbed(),
            0
        );
        assert_eq!(
            SqliteStore::replay_debt_in(&mut tx, "a-newer", "a")
                .await
                .unwrap()
                .unabsorbed(),
            1
        );
        tx.commit().await.unwrap();
        s.settle("z-oldest", "a", 2, 1).await.unwrap();
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(1)
        );
        assert_eq!(s.ledger_total("a").await.unwrap(), 4);
        let mut tx = s.pool.begin().await.unwrap();
        assert_eq!(SqliteStore::unpaid_debt_in(&mut tx, "a").await.unwrap(), 0);
        tx.commit().await.unwrap();
    }
}
