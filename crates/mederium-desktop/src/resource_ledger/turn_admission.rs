//! Internal same-pool turn admission, never a renderer or transport permit.
use super::*;
use sqlx::{Sqlite, Transaction};
impl ResourceLedger {
    /// Check the accounting period and confirmed cap before metadata work.
    pub(crate) async fn preflight_resource_count(
        &self,
        world: &str,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc).await?;
        super::executions::world_guard_in(&mut tx, world, true).await?;
        let r=sqlx::query("SELECT s.capacity,s.mode,p.capacity AS period_capacity,p.consumed,p.starts_ms,p.ends_ms FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?").bind(world).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        let capacity: Option<i64> = r.get("capacity");
        if capacity != r.get::<Option<i64>, _>("period_capacity") {
            return Err(Error::InvariantViolation);
        }
        if utc < r.get::<i64, _>("starts_ms")
            || r.get::<Option<i64>, _>("ends_ms")
                .is_some_and(|end| utc >= end)
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        if let Some(capacity) = capacity {
            let consumed: i64 = r.get("consumed");
            if consumed >= capacity {
                return Err(Error::BudgetInsufficient);
            }
        }
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn check_turn_count_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        request: &PreparedResourceRequest,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        super::clock::check_clock_in(tx, session, utc).await?;
        super::metadata_count::validate_frozen_generation_in(tx, request).await
    }
    pub(crate) async fn normal_commit_guard_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
    ) -> Result<(), Error> {
        super::executions::world_guard_in(tx, world, true).await
    }
    /// Usage alone can be unknown. Completed, known usage still requires its
    /// durable account updates before the next product operation.
    pub(crate) async fn postpaid_guard_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
    ) -> Result<(), Error> {
        if Self::postpaid_settlement_execution_in(tx, world)
            .await?
            .is_some()
        {
            Err(Error::AccountingReviewRequired)
        } else {
            Ok(())
        }
    }

    pub(crate) async fn postpaid_settlement_execution_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
    ) -> Result<Option<String>, Error> {
        sqlx::query_scalar(
            "SELECT e.id FROM resource_executions e
                JOIN resource_effective_usage u ON u.execution_id=e.id
                JOIN resource_required_accounts a ON a.execution_id=e.id
                WHERE e.world_id=? AND e.scope='World' AND u.total IS NOT NULL
                  AND NOT EXISTS(SELECT 1 FROM resource_account_versions v
                    WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)
                ORDER BY e.rowid LIMIT 1",
        )
        .bind(world)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn reserve_turn_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        revision: i64,
        requests: Vec<PreparedResourceRequest>,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<Vec<ReservedResourceRequest>, Error> {
        let ids = requests
            .first()
            .and_then(|r| r.turn_id())
            .map(crate::profile::Ids::turn)
            .unwrap_or_default();
        crate::profile::measure(crate::profile::Operation::BudgetReserve, ids, async {
            session.check_owner(self)?;
            super::clock::check_clock_in(tx, session, utc).await?;
            if requests.iter().all(PreparedResourceRequest::is_postpaid) {
                Self::postpaid_guard_in(tx, world).await?;
            } else {
                super::executions::world_guard_in(tx, world, true).await?;
            }
            self.reserve_world_in(tx, world, revision, requests, utc)
                .await
        })
        .await
    }
    /// The caller has established that every configured next decision is below
    /// its resident capacity but above current available energy. No execution,
    /// zero usage or hold is created merely to establish this witness.
    pub(crate) async fn recovery_turn_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        minimum_energy: Option<i64>,
        counted_only: bool,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<bool, Error> {
        session.check_owner(self)?;
        super::clock::check_clock_in(tx, session, utc).await?;
        if counted_only {
            super::executions::world_guard_in(tx, world, true).await?;
        } else {
            Self::postpaid_guard_in(tx, world).await?;
        }
        let r=sqlx::query("SELECT s.capacity,p.capacity AS period_capacity,p.consumed,p.starts_ms,p.ends_ms FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?").bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        if utc < r.get::<i64, _>("starts_ms")
            || r.get::<Option<i64>, _>("ends_ms")
                .is_some_and(|end| utc >= end)
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let capacity: Option<i64> = r.get("capacity");
        if capacity != r.get::<Option<i64>, _>("period_capacity") {
            return Err(Error::InvariantViolation);
        }
        minimum_energy.ok_or(Error::GateClosed)?;
        let consumed: i64 = r.get("consumed");
        Ok(capacity.is_none_or(|cap| consumed < cap))
    }
}
