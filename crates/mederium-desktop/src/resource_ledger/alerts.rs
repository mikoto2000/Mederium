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
pub(crate) async fn read_in(
    tx: &mut Transaction<'_, Sqlite>,
) -> Result<Vec<BudgetAlertNotice>, Error> {
    let rows = sqlx::query("SELECT a.world_id,a.period_id,a.alert_revision,a.threshold,a.capacity,a.available FROM budget_alert_receipts a JOIN world_token_settings s ON s.world_id=a.world_id AND s.current_period=a.period_id AND s.alert_revision=a.alert_revision WHERE a.dismissed=0 AND s.mode='Capped' AND s.alert_enabled=1 ORDER BY a.world_id").fetch_all(&mut **tx).await.map_err(storage)?;
    rows.into_iter()
        .map(|row| {
            let available: String = row.get("available");
            if !available
                .parse::<i128>()
                .is_ok_and(|n| n.to_string() == available)
            {
                return Err(Error::Storage);
            }
            Ok(BudgetAlertNotice {
                world_id: row.get("world_id"),
                period_id: row.get("period_id"),
                alert_revision: row.get("alert_revision"),
                threshold: row
                    .get::<i64, _>("threshold")
                    .try_into()
                    .map_err(|_| Error::Storage)?,
                capacity: row.get::<i64, _>("capacity").to_string(),
                available,
            })
        })
        .collect()
}
impl ResourceLedger {
    /// Called by native housekeeping after a cycle. Its failure is never a run gate.
    pub async fn refresh_budget_alerts(&self) -> Result<u64, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let rows = sqlx::query("SELECT s.world_id,s.current_period,s.alert_revision,s.alert_threshold,s.capacity,p.consumed FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.mode='Capped' AND s.alert_enabled=1 AND NOT EXISTS(SELECT 1 FROM budget_alert_receipts a WHERE a.world_id=s.world_id AND a.period_id=s.current_period AND a.alert_revision=s.alert_revision)").fetch_all(&mut *tx).await.map_err(storage)?;
        let mut count = 0;
        for row in rows {
            let capacity: i64 = row.get("capacity");
            let threshold: i64 = row.get("alert_threshold");
            let consumed: i64 = row.get("consumed");
            let available = i128::from(capacity) - i128::from(consumed);
            let budget = mederium_domain::resources::world::TokenBudget::new(
                Policy::capped(capacity, Cycle::Manual)?,
                consumed,
                0,
            )?;
            if !budget.alert_due(true, threshold.try_into().map_err(|_| Error::Storage)?)? {
                continue;
            }
            count += sqlx::query("INSERT INTO budget_alert_receipts(world_id,period_id,alert_revision,threshold,capacity,available) VALUES(?,?,?,?,?,?)").bind(row.get::<String,_>("world_id")).bind(row.get::<String,_>("current_period")).bind(row.get::<i64,_>("alert_revision")).bind(threshold).bind(capacity).bind(available.to_string()).execute(&mut *tx).await.map_err(storage)?.rows_affected();
        }
        tx.commit().await.map_err(storage)?;
        Ok(count)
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
    use mederium_domain::{
        resources::world::{Cycle, Policy},
        Error,
    };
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
    async fn a_retained_legacy_hold_does_not_trigger_the_committed_usage_alert() {
        let ledger = ResourceLedger::memory().await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        sqlx::query("UPDATE world_token_periods SET held = 10 WHERE world_id=?")
            .bind(WORLD)
            .execute(&ledger.pool)
            .await
            .unwrap();
        spent(&ledger, 795).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        spent(&ledger, 800).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        assert_eq!(ledger.budget_alerts().await.unwrap()[0].available, "200");
    }

    #[tokio::test]
    async fn budget_alert_is_durable_once_at_threshold_and_acknowledgement_never_rearms_it() {
        let ledger = ResourceLedger::memory().await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        spent(&ledger, 799).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        spent(&ledger, 800).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        let alerts = ledger.budget_alerts().await.unwrap();
        assert_eq!(alerts.len(), 1);
        let alert = &alerts[0];
        assert_eq!(
            (&alert.available, &alert.capacity),
            (&"200".to_string(), &"1000".to_string())
        );
        assert_eq!(alert.threshold, 20);
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        ledger
            .dismiss_budget_alert(WORLD, &alert.period_id, alert.alert_revision)
            .await
            .unwrap();
        ledger
            .dismiss_budget_alert(WORLD, &alert.period_id, alert.alert_revision)
            .await
            .unwrap();
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        save(&ledger, 1, capped(1000, true, 20)).await;
        assert_eq!(
            ledger.refresh_budget_alerts().await.unwrap(),
            0,
            "same values never rearm"
        );
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_alert_receipts")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let mut later = capped(1000, true, 20);
        later.cycle = Cycle::Daily;
        later.policy = Policy::capped(1000, Cycle::Daily).unwrap();
        later.timezone = "Asia/Tokyo".into();
        save(&ledger, 2, later).await;
        assert_eq!(
            ledger.refresh_budget_alerts().await.unwrap(),
            0,
            "calendar edits do not rearm the current period notice"
        );
        for statement in [
            "DELETE FROM budget_alert_receipts",
            "UPDATE budget_alert_receipts SET capacity=2000",
            "UPDATE budget_alert_receipts SET dismissed=0",
        ] {
            assert!(sqlx::query(statement).execute(&ledger.pool).await.is_err());
        }

        ledger.close().await;
    }
    #[tokio::test]
    async fn only_actual_cap_threshold_or_enabled_changes_rearm_and_uncapped_never_notifies() {
        let ledger = ResourceLedger::memory().await.unwrap();
        let mut revision = save(&ledger, 0, capped(1000, true, 20)).await;
        spent(&ledger, 800).await;
        ledger.refresh_budget_alerts().await.unwrap();
        revision = save(&ledger, revision, capped(2000, true, 20)).await;
        spent(&ledger, 1800).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        revision = save(&ledger, revision, capped(2000, true, 25)).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        revision = save(&ledger, revision, capped(2000, false, 25)).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        revision = save(&ledger, revision, capped(2000, true, 25)).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        let mut unlimited = capped(2000, true, 25);
        unlimited.policy = Policy::Uncapped;
        save(&ledger, revision, unlimited).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_alert_receipts")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
        assert_eq!(count, 4, "previous receipts are retained");
        ledger.close().await;
    }
    #[tokio::test]
    async fn alert_failure_preserves_world_accounting_and_does_not_make_a_partial_receipt() {
        let ledger = ResourceLedger::memory().await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        spent(&ledger, 950).await;
        let before = ledger.world(WORLD).await.unwrap().unwrap();
        sqlx::raw_sql("CREATE TRIGGER reject_alert BEFORE INSERT ON budget_alert_receipts BEGIN SELECT RAISE(ABORT,'InjectedNotificationFailure'); END;").execute(&ledger.pool).await.unwrap();
        assert_eq!(ledger.refresh_budget_alerts().await, Err(Error::Storage));
        let after = ledger.world(WORLD).await.unwrap().unwrap();
        assert_eq!((before.consumed, before.held), (after.consumed, after.held));
        sqlx::raw_sql("DROP TRIGGER reject_alert")
            .execute(&ledger.pool)
            .await
            .unwrap();
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        ledger.close().await;
    }
    #[tokio::test]
    async fn a_new_period_gets_a_new_key_without_replaying_or_deleting_the_previous_notice() {
        use mederium_domain::budget::ClockReading;
        let ledger = ResourceLedger::memory().await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        spent(&ledger, 800).await;
        ledger.refresh_budget_alerts().await.unwrap();
        let old = ledger.budget_alerts().await.unwrap().remove(0);
        let mut clock = ledger.clock_session().await.unwrap();
        ledger
            .renew_manual(
                &uuid::Uuid::new_v4().to_string(),
                WORLD,
                1,
                &mut clock,
                ClockReading {
                    utc_ms: 2000,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        spent(&ledger, 800).await;
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        let new = ledger.budget_alerts().await.unwrap().remove(0);
        assert_ne!(old.period_id, new.period_id);
        assert_eq!(old.alert_revision, new.alert_revision);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM budget_alert_receipts")
                .fetch_one(&ledger.pool)
                .await
                .unwrap(),
            2
        );
        ledger.close().await;
    }
    #[tokio::test]
    async fn restarting_never_replays_an_acknowledged_notice_or_forges_a_zero_balance() {
        let path = std::env::temp_dir().join(format!("mederium-alert-{}.db", uuid::Uuid::new_v4()));
        let ledger = ResourceLedger::open(&path).await.unwrap();
        save(&ledger, 0, capped(1000, true, 20)).await;
        spent(&ledger, 950).await;
        ledger.refresh_budget_alerts().await.unwrap();
        let alert = ledger.budget_alerts().await.unwrap().remove(0);
        ledger
            .dismiss_budget_alert(WORLD, &alert.period_id, alert.alert_revision)
            .await
            .unwrap();
        ledger.close().await;
        let ledger = ResourceLedger::open(&path).await.unwrap();
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
        assert!(ledger.budget_alerts().await.unwrap().is_empty());
        assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 950);
        ledger.close().await;
        for path in [
            path.clone(),
            path.with_extension("db-wal"),
            path.with_extension("db-shm"),
        ] {
            if path.exists() {
                std::fs::remove_file(path).unwrap();
            }
        }
    }
    #[tokio::test]
    async fn public_budget_separates_holds_from_overspend_and_has_no_uncapped_percentage() {
        let store = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let ledger = store.resources();
        let revision = save(ledger, 0, capped(1000, true, 20)).await;
        for (consumed, held, available, signed, over, shortfall, rate) in [
            (250, 100, "650", "650", "0", "0", "2500"),
            (500, 700, "0", "-200", "0", "200", "5000"),
            (1250, 200, "0", "-450", "250", "200", "12500"),
        ] {
            sqlx::query("UPDATE world_token_periods SET consumed=?,held=? WHERE world_id=?")
                .bind(consumed)
                .bind(held)
                .bind(WORLD)
                .execute(&ledger.pool)
                .await
                .unwrap();
            let tokens = store.player_settings().await.unwrap().world_tokens.unwrap();
            assert_eq!(tokens.available.as_deref(), Some(available));
            assert_eq!(tokens.signed_remaining.as_deref(), Some(signed));
            assert_eq!(tokens.overspent.as_deref(), Some(over));
            assert_eq!(tokens.reservation_shortfall.as_deref(), Some(shortfall));
            assert_eq!(tokens.consumption_basis_points.as_deref(), Some(rate));
        }
        let mut config = capped(1000, true, 20);
        config.policy = Policy::Uncapped;
        save(ledger, revision, config).await;
        let tokens = store.player_settings().await.unwrap().world_tokens.unwrap();
        assert_eq!(tokens.consumed, "1250");
        assert_eq!(tokens.held, "200");
        assert!(tokens.available.is_none());
        assert!(tokens.signed_remaining.is_none());
        assert!(tokens.overspent.is_none());
        assert!(tokens.reservation_shortfall.is_none());
        assert!(tokens.consumption_basis_points.is_none());
        store.close().await;
    }
    #[tokio::test]
    async fn current_and_retained_large_holds_remain_exact_in_public_settings_and_alerts() {
        let store = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let ledger = store.resources();
        save(ledger, 0, capped(1, true, 0)).await;
        spent(ledger, i64::MAX).await;
        sqlx::query("UPDATE world_token_periods SET held=? WHERE world_id=?")
            .bind(i64::MAX)
            .bind(WORLD)
            .execute(&ledger.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,0,NULL,'Manual','UTC',1,0,?,1)").bind(uuid::Uuid::new_v4().to_string()).bind(WORLD).bind(i64::MAX).execute(&ledger.pool).await.unwrap();
        let expected = (1_i128 - i128::from(i64::MAX) * 2).to_string();
        assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
        let settings = store.player_settings().await.unwrap();
        assert_eq!(
            settings.budget_alerts[0].available,
            (1_i128 - i128::from(i64::MAX)).to_string()
        );
        let tokens = settings.world_tokens.unwrap();
        assert_eq!(tokens.available, Some("0".into()));
        assert_eq!(tokens.signed_remaining, Some(expected));
        assert_eq!(
            tokens.overspent,
            Some((i128::from(i64::MAX) - 1).to_string())
        );
        assert_eq!(tokens.reservation_shortfall, Some(i64::MAX.to_string()));
        assert_eq!(
            tokens.consumption_basis_points,
            Some((i128::from(i64::MAX) * 10_000).to_string())
        );
        assert_eq!(
            tokens.retained_holds,
            (i128::from(i64::MAX) * 2).to_string()
        );
        store.close().await;
    }
}
