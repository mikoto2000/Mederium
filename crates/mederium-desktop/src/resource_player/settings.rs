use super::*;
use crate::{resource_ledger::WorldConfiguration, resource_model::TokenModelSetting};
use mederium_domain::resources::world::{Cycle, Policy};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlayerWorldConfiguration {
    pub mode: String,
    pub limit: Option<String>,
    pub cycle: String,
    pub timezone: String,
    pub alert_enabled: bool,
    pub alert_threshold: u8,
}
impl TryFrom<PlayerWorldConfiguration> for WorldConfiguration {
    type Error = Error;
    fn try_from(value: PlayerWorldConfiguration) -> Result<Self, Error> {
        let cycle = match value.cycle.as_str() {
            "Daily" => Cycle::Daily,
            "Monthly" => Cycle::Monthly,
            "Manual" => Cycle::Manual,
            _ => return Err(Error::InvalidInput),
        };
        let policy = match (value.mode.as_str(), value.limit) {
            ("Capped", Some(limit)) => {
                let n = limit.parse::<i64>().map_err(|_| Error::InvalidInput)?;
                if limit != n.to_string() {
                    return Err(Error::InvalidInput);
                }
                Policy::capped(n, cycle)?
            }
            ("Uncapped", None) => Policy::Uncapped,
            _ => return Err(Error::InvalidInput),
        };
        Ok(Self {
            policy,
            cycle,
            timezone: value.timezone,
            alert_enabled: value.alert_enabled,
            alert_threshold: value.alert_threshold,
        })
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerWorldTokens {
    pub alert_revision: i64,
    pub world_id: String,
    pub mode: String,
    pub limit: Option<String>,
    pub consumed: String,
    pub held: String,
    pub available: Option<String>,
    pub signed_remaining: Option<String>,
    pub consumption_basis_points: Option<String>,
    pub overspent: Option<String>,
    pub reservation_shortfall: Option<String>,
    pub admission_blocked: bool,
    pub retained_holds: String,
    pub revision: i64,
    pub period_id: String,
    pub starts_ms: i64,
    pub ends_ms: Option<i64>,
    pub cycle: String,
    pub timezone: String,
    pub effective_cycle: String,
    pub effective_timezone: String,
    pub alert_enabled: bool,
    pub alert_threshold: u8,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsSnapshot {
    pub budget_alerts: Vec<crate::resource_ledger::BudgetAlertNotice>,
    pub world_vigor: Option<crate::resource_ledger::WorldVigorView>,
    pub world_tokens: Option<PlayerWorldTokens>,
    pub token_models: Vec<TokenModelSetting>,
    pub native_mode: bool,
    pub mode_revision: i64,
    pub clock_review: Option<String>,
    pub clock_revision: i64,
}
impl Generation2Store {
    /// Read-only metadata. No OS secret is read, and no native clock is advanced.
    pub async fn player_settings(&self) -> Result<PlayerSettingsSnapshot, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let row=sqlx::query("SELECT s.world_id,s.mode,s.capacity,s.revision,s.current_period,s.cycle,s.timezone,s.alert_enabled,s.alert_threshold,s.alert_revision,p.consumed,p.held,p.starts_ms,p.ends_ms,p.cycle AS effective_cycle,p.timezone AS effective_timezone FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period JOIN worlds w ON w.id=s.world_id WHERE w.singleton=1").fetch_optional(&mut *tx).await.map_err(storage)?;
        let admission_blocked = if let Some(row) = &row {
            match crate::resource_ledger::ResourceLedger::normal_commit_guard_in(
                &mut tx,
                &row.get::<String, _>("world_id"),
            )
            .await
            {
                Ok(()) => false,
                Err(Error::AccountingReviewRequired) => true,
                Err(error) => return Err(error),
            }
        } else {
            false
        };
        let retained_holds = if let Some(row) = &row {
            sqlx::query_scalar::<_, i64>(
                "SELECT held FROM world_token_periods WHERE world_id=? AND held>0",
            )
            .bind(row.get::<String, _>("world_id"))
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?
            .into_iter()
            .try_fold(0_i128, |sum, n| {
                sum.checked_add(i128::from(n)).ok_or(Error::Overflow)
            })?
            .to_string()
        } else {
            "0".into()
        };
        let world_tokens = row
            .map(|r| {
                let capacity: Option<i64> = r.get("capacity");
                let consumed = i128::from(r.get::<i64, _>("consumed"));
                let held = i128::from(r.get::<i64, _>("held"));
                let (
                    available,
                    signed_remaining,
                    consumption_basis_points,
                    overspent,
                    reservation_shortfall,
                ) = match capacity {
                    Some(n) if n > 0 => {
                        let cap = i128::from(n);
                        let remaining = cap - consumed - held;
                        let over = (consumed - cap).max(0);
                        // All operands originate in nonnegative SQLite i64 columns;
                        // i128 keeps the sum and percentage exact before formatting.
                        (
                            Some(remaining.max(0).to_string()),
                            Some(remaining.to_string()),
                            Some((consumed * 10_000 / cap).to_string()),
                            Some(over.to_string()),
                            Some(((-remaining).max(0) - over).to_string()),
                        )
                    }
                    Some(_) => return Err(Error::Storage),
                    None => (None, None, None, None, None),
                };
                Ok(PlayerWorldTokens {
                    alert_revision: r.get("alert_revision"),
                    world_id: r.get("world_id"),
                    mode: r.get("mode"),
                    limit: r.get::<Option<i64>, _>("capacity").map(|n| n.to_string()),
                    consumed: r.get::<i64, _>("consumed").to_string(),
                    held: r.get::<i64, _>("held").to_string(),
                    available,
                    signed_remaining,
                    consumption_basis_points,
                    overspent,
                    reservation_shortfall,
                    admission_blocked,
                    retained_holds,
                    revision: r.get("revision"),
                    period_id: r.get("current_period"),
                    starts_ms: r.get("starts_ms"),
                    ends_ms: r.get("ends_ms"),
                    cycle: r.get("cycle"),
                    timezone: r.get("timezone"),
                    effective_cycle: r.get("effective_cycle"),
                    effective_timezone: r.get("effective_timezone"),
                    alert_enabled: r.get("alert_enabled"),
                    alert_threshold: r
                        .get::<i64, _>("alert_threshold")
                        .try_into()
                        .map_err(|_| Error::Storage)?,
                })
            })
            .transpose()?;
        let token_models=sqlx::query_scalar::<_,String>("SELECT data FROM resource_token_model_versions v WHERE revision=(SELECT max(revision) FROM resource_token_model_versions latest WHERE latest.profile_id=v.profile_id) ORDER BY profile_id").fetch_all(&mut *tx).await.map_err(storage)?.into_iter().map(decode).collect::<Result<Vec<_>,_>>()?;
        let (mode, mode_revision): (String, i64) =
            sqlx::query_as("SELECT mode,revision FROM inference_mode WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let (clock_review, clock_revision): (Option<String>, i64) =
            sqlx::query_as("SELECT review,revision FROM resource_clock WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let world_vigor = sqlx::query_as::<_,(String,String,i64)>("SELECT w.id,COALESCE(v.value,'Moderate'),COALESCE(v.revision,0) FROM worlds w LEFT JOIN world_vigor v ON v.world_id=w.id WHERE w.singleton=1").fetch_optional(&mut *tx).await.map_err(storage)?.map(|(world_id,value,revision)| crate::resource_ledger::WorldVigorView {world_id,value,revision});
        let budget_alerts = crate::resource_ledger::alerts::read_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(PlayerSettingsSnapshot {
            budget_alerts,
            world_vigor,
            world_tokens,
            token_models,
            native_mode: mode == "Native",
            mode_revision,
            clock_review,
            clock_revision,
        })
    }
}
