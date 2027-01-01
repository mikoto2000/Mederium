//! Native bookkeeping only: persistent receipts, no clock/LLM/control side effect.
use super::*;
use sqlx::{Sqlite, Transaction};
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetAlertNotice {
    pub world_id: String,
    pub period_id: String,
    pub alert_revision: i64,
    pub threshold: u8,
    pub capacity: String,
    pub available: String,
}
// Issue #340: the budget threshold alert is retired. Stored receipts stay as
// history (dismiss stays possible) but are no longer surfaced as live notices.
pub(crate) async fn read_in(
    _tx: &mut Transaction<'_, Sqlite>,
) -> Result<Vec<BudgetAlertNotice>, Error> {
    Ok(Vec::new())
}
impl ResourceLedger {
    /// Issue #340: budget threshold notices are no longer produced. Existing
    /// receipts remain immutable history.
    pub async fn refresh_budget_alerts(&self) -> Result<u64, Error> {
        Ok(0)
    }
    pub async fn budget_alerts(&self) -> Result<Vec<BudgetAlertNotice>, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let alerts = read_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(alerts)
    }
    pub async fn dismiss_budget_alert(
        &self,
        world: &str,
        period: &str,
        revision: i64,
    ) -> Result<(), Error> {
        WorldId::parse(world)?;
        uuid(period)?;
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let result = sqlx::query("UPDATE budget_alert_receipts SET dismissed=1 WHERE world_id=? AND period_id=? AND alert_revision=?").bind(world).bind(period).bind(revision).execute(&self.pool).await.map_err(storage)?;
        if result.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use crate::resource_ledger::{ResourceLedger, WorldConfiguration};
    use mederium_domain::resources::world::{Cycle, Policy};
    const WORLD: &str = "11111111-1111-4111-8111-111111111111";
    fn capped(limit: i64, enabled: bool, threshold: u8) -> WorldConfiguration {
        WorldConfiguration {
            policy: Policy::capped(limit, Cycle::Manual).unwrap(),
            cycle: Cycle::Manual,
            timezone: "UTC".into(),
            alert_enabled: enabled,
            alert_threshold: threshold,
        }
    }
    async fn spent(ledger: &ResourceLedger, n: i64) {
        sqlx::query("UPDATE world_token_periods SET consumed=? WHERE id=(SELECT current_period FROM world_token_settings WHERE world_id=?)").bind(n).bind(WORLD).execute(&ledger.pool).await.unwrap();
    }
    async fn save(ledger: &ResourceLedger, revision: i64, config: WorldConfiguration) -> i64 {
        ledger
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                WORLD,
                revision,
                config,
                1000,
            )
            .await
            .unwrap()
            .revision
    }
    #[tokio::test]
    async fn retired_budget_alert_is_never_produced_even_past_threshold() {
        let ledger = ResourceLedger::memory().await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        spent(&ledger, 800).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        spent(&ledger, 1000).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_alert_receipts")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        ledger.close().await;
    }
    #[tokio::test]
    async fn stored_alert_receipts_remain_history_and_are_not_surfaced() {
        let ledger = ResourceLedger::memory().await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        let period_id = ledger.world(WORLD).await.unwrap().unwrap().period_id;
        sqlx::query("INSERT INTO budget_alert_receipts(world_id,period_id,alert_revision,threshold,capacity,available) VALUES(?,?,1,20,1000,'200')")
            .bind(WORLD)
            .bind(&period_id)
            .execute(&ledger.pool)
            .await
            .unwrap();
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        ledger
            .dismiss_budget_alert(WORLD, &period_id, 1)
            .await
            .unwrap();
        let dismissed: i64 = sqlx::query_scalar(
            "SELECT dismissed FROM budget_alert_receipts WHERE world_id=? AND period_id=?",
        )
        .bind(WORLD)
        .bind(&period_id)
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
        assert_eq!(dismissed, 1);
        ledger.close().await;
    }
    #[tokio::test]
    async fn public_budget_report_keeps_usage_without_alert_notices() {
        let store = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let ledger = store.resources();
        save(ledger, 0, capped(1000, true, 20)).await;
        spent(ledger, 1250).await;
        ledger.refresh_budget_alerts().await.unwrap();
        let settings = store.player_settings().await.unwrap();
        assert!(settings.budget_alerts.is_empty());
        let tokens = settings.world_tokens.unwrap();
        assert_eq!(tokens.consumed, "1250");
        store.close().await;
    }
}
