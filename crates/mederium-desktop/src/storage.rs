use mederium_domain::{settlement, Error};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Row, Sqlite, SqlitePool, Transaction,
};
use std::{collections::BTreeSet, path::Path, time::Duration};

/// The application holds an OS datastore lock. Tests can open independent pools.
pub struct SqliteStore {
    pub(crate) pool: SqlitePool,
}

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

impl mederium_engine::gateway::ExecutionStore for SqliteStore {
    async fn reserve(&self, id: &str, amounts: &[(String, i64)]) -> Result<(), Error> {
        let amounts: Vec<_> = amounts.iter().map(|(id, v)| (id.as_str(), *v)).collect();
        SqliteStore::reserve(self, id, &amounts).await
    }
    async fn record_send_intent(&self, id: &str) -> Result<(), Error> {
        SqliteStore::record_send_intent(self, id).await
    }
    async fn authorize_dispatch(&self, id: &str) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::check_guard(&mut tx).await?;
        let status: String =
            sqlx::query_scalar("SELECT transport_status FROM executions WHERE id=?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if status != "SendIntentRecorded" {
            return Err(Error::AlreadySent);
        }
        tx.commit().await.map_err(storage)
    }
    async fn record_response(
        &self,
        id: &str,
        response: &mederium_engine::gateway::Response,
    ) -> Result<(), Error> {
        // Each account is independently durable. Missing targets retain their holds.
        for (account, target) in &response.account_targets {
            self.settle(id, account, 1, *target).await?;
        }
        sqlx::query(
            "UPDATE executions SET transport_status='Responded',usage_status='Partial' WHERE id=?",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }
}

pub(crate) const MIGRATIONS: [&str; 39] = [
    include_str!("../migrations/0001_foundation.sql"),
    include_str!("../migrations/0002_configuration.sql"),
    include_str!("../migrations/0003_open_marker.sql"),
    include_str!("../migrations/0004_turns.sql"),
    include_str!("../migrations/0005_management.sql"),
    include_str!("../migrations/0006_controls.sql"),
    include_str!("../migrations/0007_budget_periods.sql"),
    include_str!("../migrations/0008_budget_debt.sql"),
    include_str!("../migrations/0009_budget_definitions.sql"),
    include_str!("../migrations/0010_global_budget_settings.sql"),
    include_str!("../migrations/0011_activity_budget_settings.sql"),
    include_str!("../migrations/0012_budget_calendar_state.sql"),
    include_str!("../migrations/0013_budget_calendar_approvals.sql"),
    include_str!("../migrations/0014_budget_calendar_proposal.sql"),
    include_str!("../migrations/0015_budget_timezones.sql"),
    include_str!("../migrations/0016_inference_evidence.sql"),
    include_str!("../migrations/0017_credential_operations.sql"),
    include_str!("../migrations/0018_route_consents.sql"),
    include_str!("../migrations/0019_model_contracts.sql"),
    include_str!("../migrations/0020_inference_bindings.sql"),
    include_str!("../migrations/0021_dispatch_attempts.sql"),
    include_str!("../migrations/0022_native_header_receipts.sql"),
    include_str!("../migrations/0023_native_final_receipts.sql"),
    include_str!("../migrations/0024_connection_holds.sql"),
    include_str!("../migrations/0025_connection_recoveries.sql"),
    include_str!("../migrations/0026_connection_test_budget_settings.sql"),
    include_str!("../migrations/0027_connection_test_approvals.sql"),
    include_str!("../migrations/0028_inference_mode.sql"),
    include_str!("../migrations/0029_input_count_receipts.sql"),
    include_str!("../migrations/0030_memory_sources.sql"),
    include_str!("../migrations/0031_memory_attempts.sql"),
    include_str!("../migrations/0032_memory_candidates.sql"),
    include_str!("../migrations/0033_memory_frontier.sql"),
    include_str!("../migrations/0034_memory_measurements.sql"),
    include_str!("../migrations/0035_memory_generations.sql"),
    include_str!("../migrations/0036_budget_separation.sql"),
    include_str!("../migrations/0037_current_activities.sql"),
    include_str!("../migrations/0038_model_confirmation_facts.sql"),
    include_str!("../migrations/0039_immutable_definitions.sql"),
];

impl SqliteStore {
    pub async fn memory() -> Result<Self, Error> {
        Self::connect(
            SqliteConnectOptions::new().in_memory(true),
            1,
            Duration::from_secs(30),
        )
        .await
    }
    #[cfg(all(test, windows))]
    pub(crate) async fn hardware_fixture(path: &Path) -> Result<Self, Error> {
        Self::connect(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true),
            1,
            Duration::from_secs(660),
        )
        .await
    }
    pub async fn open(path: &Path) -> Result<Self, Error> {
        Self::connect(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true),
            4,
            Duration::from_secs(30),
        )
        .await
    }
    async fn connect(
        options: SqliteConnectOptions,
        connections: u32,
        acquire_wait: Duration,
    ) -> Result<Self, Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(connections)
            .acquire_timeout(acquire_wait)
            .connect_with(
                options
                    .foreign_keys(true)
                    .journal_mode(SqliteJournalMode::Wal)
                    .synchronous(SqliteSynchronous::Full)
                    .busy_timeout(Duration::from_secs(5)),
            )
            .await
            .map_err(storage)?;
        let s = Self { pool };
        s.migrate().await?;
        Ok(s)
    }
    async fn migrate(&self) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        sqlx::query("CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, source TEXT NOT NULL) STRICT")
            .execute(&mut *tx).await.map_err(storage)?;
        let versions: Vec<(i64, String)> =
            sqlx::query_as("SELECT version,source FROM schema_migrations ORDER BY version")
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?;
        let sources = MIGRATIONS;
        if versions.len() > sources.len() {
            return Err(Error::Conflict);
        }
        for (index, source) in sources.into_iter().enumerate() {
            let version = (index + 1) as i64;
            if let Some(existing) = versions.get(index) {
                if existing != &(version, source.into()) {
                    return Err(Error::Conflict);
                }
            } else {
                sqlx::raw_sql(source)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
                sqlx::query("INSERT INTO schema_migrations VALUES(?,?)")
                    .bind(version)
                    .bind(source)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        let result: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if result != "ok" {
            return Err(Error::Storage);
        }
        let foreign_keys = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
        if !foreign_keys.is_empty() {
            return Err(Error::Storage);
        }
        tx.commit().await.map_err(storage)
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
    pub async fn create_account(&self, id: &str, grant: i64) -> Result<(), Error> {
        if id.is_empty() || grant < 0 {
            return Err(Error::InvalidInput);
        }
        sqlx::query("INSERT INTO budget_accounts VALUES(?,?,?,0,0,1)")
            .bind(id)
            .bind(grant)
            .bind(grant)
            .execute(&self.pool)
            .await
            .map_err(storage)?;
        Ok(())
    }
    pub(crate) async fn check_guard(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
        let blocked: i64 = sqlx::query_scalar("SELECT count(*) FROM accounting_guards")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if blocked > 0 {
            Err(Error::AccountingReviewRequired)
        } else {
            Ok(())
        }
    }
    pub async fn reserve(&self, id: &str, amounts: &[(&str, i64)]) -> Result<(), Error> {
        self.reserve_scoped(id, amounts, None, None).await
    }
    /// Internal financial plan; configuration/profile binding is supplied by
    /// the application planner, never by an IPC caller or model output.
    pub async fn reserve_budget_plan(
        &self,
        id: &str,
        plan: &[mederium_domain::budget::PlannedReservation],
    ) -> Result<(), Error> {
        mederium_domain::budget::validate_reservation_plan(plan)?;
        let amounts: Vec<_> = plan
            .iter()
            .map(|r| (r.account_id.as_str(), r.amount))
            .collect();
        self.reserve_scoped(id, &amounts, None, Some(plan)).await
    }
    pub(crate) async fn reserve_for_turn(
        &self,
        id: &str,
        amounts: &[(&str, i64)],
        turn: &str,
    ) -> Result<(), Error> {
        self.reserve_scoped(id, amounts, Some(turn), None).await
    }
    async fn reserve_scoped(
        &self,
        id: &str,
        amounts: &[(&str, i64)],
        turn: Option<&str>,
        frozen: Option<&[mederium_domain::budget::PlannedReservation]>,
    ) -> Result<(), Error> {
        crate::profile::measure(
            crate::profile::Operation::BudgetReserve,
            crate::profile::Ids::execution(id),
            async {
                Self::validate_reservation_amounts(id, amounts)?;
                let mut tx = self
                    .pool
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(storage)?;
                Self::reserve_scoped_in(&mut tx, id, amounts, turn, frozen).await?;
                tx.commit().await.map_err(storage)
            },
        )
        .await
    }
    fn validate_reservation_amounts(id: &str, amounts: &[(&str, i64)]) -> Result<(), Error> {
        let ids: BTreeSet<_> = amounts.iter().map(|(a, _)| a).collect();
        if id.is_empty()
            || amounts.is_empty()
            || ids.len() != amounts.len()
            || amounts.iter().any(|(_, v)| *v < 0)
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
    pub(crate) async fn reserve_scoped_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        amounts: &[(&str, i64)],
        turn: Option<&str>,
        frozen: Option<&[mederium_domain::budget::PlannedReservation]>,
    ) -> Result<(), Error> {
        Self::validate_reservation_amounts(id, amounts)?;
        Self::check_guard(tx).await?;
        let exists: i64 = sqlx::query_scalar("SELECT count(*) FROM executions WHERE id=?")
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if exists != 0 {
            return Err(Error::Conflict);
        }
        if let Some(plan) = frozen {
            Self::check_budget_bindings_in(tx, plan).await?;
        }
        sqlx::query("INSERT INTO executions(id,transport_status) VALUES(?,'NotSent')")
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        if let Some(turn) = turn {
            sqlx::query("INSERT INTO simulation_executions VALUES(?,?)")
                .bind(id)
                .bind(turn)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        for (account, amount) in amounts {
            if frozen.is_none() {
                let defined: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM budget_account_definitions WHERE account_id=?",
                )
                .bind(account)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
                if defined > 0 {
                    return Err(Error::GateClosed);
                }
            }
            let current = Self::current_period_in(tx, account).await?;
            if let Some(plan) = frozen {
                let expected = plan
                    .iter()
                    .find(|r| r.account_id == *account)
                    .ok_or(Error::InvalidInput)?;
                if u64::try_from(current.sequence).map_err(|_| Error::Storage)? != expected.period
                    || current.revision != expected.revision
                {
                    return Err(Error::StaleBudgetSnapshot);
                }
            }
            if Self::unpaid_debt_in(tx, account).await? > 0 {
                return Err(Error::AccountingReviewRequired);
            }
            if current.balance.available()? < *amount {
                return Err(if frozen.is_some() {
                    Error::InvariantViolation
                } else {
                    Error::BudgetInsufficient
                });
            }
            let held: i64 = sqlx::query_scalar("SELECT held FROM budget_accounts WHERE id=?")
                .bind(account)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
            let new_held = held.checked_add(*amount).ok_or(Error::Overflow)?;
            sqlx::query("UPDATE budget_accounts SET held=?,revision=revision+1 WHERE id=?")
                .bind(new_held)
                .bind(account)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
            sqlx::query("INSERT INTO reservations(execution_id,account_id,reserved_amount,held_remaining,state) VALUES(?,?,?,?,'Held')")
                .bind(id).bind(account).bind(amount).bind(amount).execute(&mut **tx).await.map_err(storage)?;
        }
        Ok(())
    }
    pub async fn balance(&self, id: &str) -> Result<(i64, i64, i64), Error> {
        sqlx::query_as("SELECT grant_total,consumed,held FROM budget_accounts WHERE id=?")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
    pub async fn record_send_intent(&self, id: &str) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::check_guard(&mut tx).await?;
        let updated = sqlx::query("UPDATE executions SET transport_status='SendIntentRecorded' WHERE id=? AND transport_status='NotSent'")
            .bind(id).execute(&mut *tx).await.map_err(storage)?;
        if updated.rows_affected() != 1 {
            return Err(Error::AlreadySent);
        }
        tx.commit().await.map_err(storage)
    }
    pub async fn settle(
        &self,
        id: &str,
        account: &str,
        revision: i64,
        target: i64,
    ) -> Result<(), Error> {
        crate::profile::measure(
            crate::profile::Operation::BudgetSettle,
            crate::profile::Ids::execution(id),
            async {
                if revision <= 0 || target < 0 {
                    return Err(Error::InvalidInput);
                }
                let mut tx = self
                    .pool
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(storage)?;
                Self::settle_in(&mut tx, id, account, revision, target).await?;
                tx.commit().await.map_err(storage)
            },
        )
        .await
    }
    pub(crate) async fn settle_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        account: &str,
        revision: i64,
        target: i64,
    ) -> Result<(), Error> {
        if revision <= 0 || target < 0 {
            return Err(Error::InvalidInput);
        }
        let r = sqlx::query("SELECT r.state,r.settlement_revision,r.accounted_total,r.held_remaining,p.consumed,p.held,e.transport_status,rp.origin_sequence,c.current_sequence,r.reserved_amount,rp.origin_coverage FROM reservations r JOIN reservation_periods rp USING(execution_id,account_id) JOIN budget_periods p ON p.account_id=r.account_id AND p.sequence=rp.origin_sequence JOIN budget_account_periods c ON c.account_id=r.account_id JOIN executions e ON e.id=r.execution_id WHERE r.execution_id=? AND r.account_id=?")
            .bind(id).bind(account).fetch_one(&mut **tx).await.map_err(storage)?;
        let old_revision: i64 = r.get(1);
        let accounted: i64 = r.get(2);
        let transport: String = r.get(6);
        let state: String = r.get(0);
        if transport == "NotSent" || state == "Released" {
            return Err(Error::Conflict);
        }
        if revision == old_revision && accounted == target {
            return Ok(());
        }
        if revision <= old_revision {
            return Err(Error::Conflict);
        }
        let origin: i64 = r.get(7);
        let current: i64 = r.get(8);
        let seed = crate::budget_debt::DebtSeed {
            execution: id.into(),
            account: account.into(),
            origin,
            reserved: r.get(9),
            actual: accounted,
            coverage: r.get(10),
            revision: old_revision,
        };
        let reservation_hold: i64 = r.get(3);
        let plan = settlement(r.get(4), r.get(5), reservation_hold, accounted, target)?;
        if origin == current {
            sqlx::query(
                "UPDATE budget_accounts SET consumed=?,held=?,revision=revision+1 WHERE id=?",
            )
            .bind(plan.consumed)
            .bind(plan.held)
            .bind(account)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        } else {
            sqlx::query("UPDATE budget_periods SET consumed=?,held=?,revision=revision+1 WHERE account_id=? AND sequence=?")
                .bind(plan.consumed).bind(plan.held).bind(account).bind(origin)
                .execute(&mut **tx).await.map_err(storage)?;
            sqlx::query("UPDATE budget_accounts SET revision=revision+1 WHERE id=?")
                .bind(account)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("INSERT INTO usage_entries VALUES(?,?,?,?,?,?)")
            .bind(id)
            .bind(account)
            .bind(revision)
            .bind(plan.delta)
            .bind(reservation_hold)
            .bind(target)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        let n=sqlx::query("UPDATE reservations SET state='Settled',held_remaining=0,accounted_total=?,settlement_revision=? WHERE execution_id=? AND account_id=? AND settlement_revision=?")
            .bind(target).bind(revision).bind(id).bind(account).bind(old_revision).execute(&mut **tx).await.map_err(storage)?;
        if n.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        if origin != current {
            Self::settle_late_debt_in(tx, &seed, target, revision, current).await?;
        } else {
            let revised = mederium_domain::budget::OriginOverage::new(
                seed.reserved,
                seed.actual,
                seed.coverage,
            )?
            .revise(target)?;
            Self::write_origin_coverage_in(tx, &seed, revised.covered(), revision).await?;
        }
        Self::absorb_budget_debt_in(tx, account).await?;
        Self::fund_current_origin_in(tx, account).await?;
        Ok(())
    }
    pub async fn recover(&self) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE simulation_turns SET outcome='interrupted',terminal_result='recovery' WHERE outcome IS NULL")
            .execute(&mut *tx).await.map_err(storage)?;
        Self::release_unsent_in(&mut tx, None).await?;
        sqlx::query("UPDATE reservations SET state='Unknown' WHERE state='Held' AND execution_id IN (SELECT id FROM executions WHERE transport_status IN ('SendIntentRecorded','Interrupted','Responded'))")
            .execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE executions SET transport_status=CASE WHEN transport_status='NotSent' THEN 'CancelledBeforeSend' ELSE 'Interrupted' END, result_status=CASE WHEN result_status='Pending' THEN 'Missing' ELSE result_status END WHERE transport_status IN ('NotSent','SendIntentRecorded')")
            .execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE executions SET result_status='Missing' WHERE result_status='Pending' AND transport_status='Responded' AND id IN (SELECT execution_id FROM native_dispatch_attempts)").execute(&mut *tx).await.map_err(storage)?;
        let missing: Vec<String> = sqlx::query_scalar("SELECT b.execution_id FROM native_execution_bindings b JOIN executions e ON e.id=b.execution_id WHERE e.transport_status IN ('Interrupted','Responded') AND NOT EXISTS(SELECT 1 FROM native_final_receipts f WHERE f.execution_id=b.execution_id) ORDER BY b.execution_id")
            .fetch_all(&mut *tx).await.map_err(storage)?;
        for execution in missing {
            Self::hold_connection_in(
                &mut tx,
                &execution,
                crate::connection_holds::HoldReason::RecoveredUnknown,
            )
            .await?;
        }
        sqlx::query("UPDATE memory_attempts SET state='ResultMissing',failure='MemoryResultMissing' WHERE state='Prepared' AND NOT EXISTS(SELECT 1 FROM memory_candidates c WHERE c.execution_id=memory_attempts.execution_id) AND NOT (COALESCE(failure IN ('MemoryBudgetWaiting','MemoryInputCountUnavailable'),0) AND NOT EXISTS(SELECT 1 FROM executions e WHERE e.id=memory_attempts.execution_id) AND NOT EXISTS(SELECT 1 FROM native_input_count_intents i WHERE i.generation_execution_id=memory_attempts.execution_id))").execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE memory_steps SET status='ResultMissing' WHERE status='Prepared' AND EXISTS(SELECT 1 FROM memory_attempts a WHERE a.execution_id=memory_steps.selected_execution_id AND a.state='ResultMissing')")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE memory_jobs SET status='ResultMissing',failure='MemoryResultMissing' WHERE status NOT IN ('Committed','Superseded') AND EXISTS(SELECT 1 FROM memory_steps s WHERE s.job_id=memory_jobs.id AND s.status='ResultMissing')").execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE checkpoint SET lifecycle=CASE WHEN opened_once=0 AND NOT EXISTS(SELECT 1 FROM executions) AND NOT EXISTS(SELECT 1 FROM simulation_turns) AND NOT EXISTS(SELECT 1 FROM pending_commands) THEN 'Stopped' ELSE 'Paused' END,run_intent=0,opened_once=1 WHERE singleton=1")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    /// Clearing requires evidence reconciliation in Phase 3; no generic reset.
    pub async fn set_guard(&self, scope: &str, blocked: bool) -> Result<(), Error> {
        if !blocked || scope.is_empty() {
            return Err(Error::InvalidInput);
        }
        sqlx::query("INSERT INTO accounting_guards VALUES(?,1,1) ON CONFLICT(scope) DO UPDATE SET revision=revision+1")
            .bind(scope).execute(&self.pool).await.map_err(storage)?;
        Ok(())
    }
    pub async fn reservation_state(&self, id: &str, account: &str) -> Result<String, Error> {
        sqlx::query_scalar("SELECT state FROM reservations WHERE execution_id=? AND account_id=?")
            .bind(id)
            .bind(account)
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
    pub async fn ledger_total(&self, account: &str) -> Result<i64, Error> {
        sqlx::query_scalar("SELECT COALESCE(sum(delta),0) FROM usage_entries WHERE account_id=?")
            .bind(account)
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
    pub async fn lifecycle(&self) -> Result<(String, bool), Error> {
        sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
}

#[cfg(test)]
mod transaction_tests {
    use super::*;
    #[tokio::test]
    async fn settlement_failure_after_projection_rolls_everything_back() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 10).await.unwrap();
        s.reserve("e", &[("a", 8)]).await.unwrap();
        s.record_send_intent("e").await.unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_entry BEFORE INSERT ON usage_entries BEGIN SELECT RAISE(ABORT,'injected failure'); END;")
            .execute(&s.pool).await.unwrap();
        assert_eq!(s.settle("e", "a", 1, 6).await, Err(Error::Storage));
        assert_eq!(s.balance("a").await.unwrap(), (10, 0, 8));
        assert_eq!(s.reservation_state("e", "a").await.unwrap(), "Held");
        assert_eq!(s.ledger_total("a").await.unwrap(), 0);
    }
    #[tokio::test]
    async fn guard_added_after_reservation_prevents_durable_send_intent() {
        let s = SqliteStore::memory().await.unwrap();
        s.create_account("a", 10).await.unwrap();
        s.reserve("e", &[("a", 1)]).await.unwrap();
        s.set_guard("world", true).await.unwrap();
        assert_eq!(
            s.record_send_intent("e").await,
            Err(Error::AccountingReviewRequired)
        );
        assert_eq!(s.set_guard("world", false).await, Err(Error::InvalidInput));
    }
}
