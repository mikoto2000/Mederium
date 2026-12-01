//! Server-owned, session-bound finite approval. No inference or run-intent change.
use super::*;
const REVIEW_TTL_MS: u64 = 300_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FrozenWorld {
    world_id: String,
    configuration_revision: i64,
    period_id: String,
    period_revision: i64,
    consumed: i64,
    held: i64,
    retained_holds: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FrozenPlan {
    world_id: String,
    current_period: String,
    starts_ms: i64,
    ends_ms: Option<i64>,
    cycle: String,
    timezone: String,
    capacity: Option<i64>,
}
impl FrozenPlan {
    fn from_plan(plan: PeriodPlan) -> Self {
        Self {
            world_id: plan.world,
            current_period: plan.current,
            starts_ms: plan.starts,
            ends_ms: plan.ends,
            cycle: cycle_name(plan.cycle).into(),
            timezone: plan.timezone,
            capacity: plan.capacity,
        }
    }
    fn into_plan(self) -> Result<PeriodPlan, Error> {
        Ok(PeriodPlan {
            world: self.world_id,
            current: self.current_period,
            starts: self.starts_ms,
            ends: self.ends_ms,
            cycle: cycle_value(&self.cycle)?,
            timezone: self.timezone,
            capacity: self.capacity,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewSnapshot {
    worlds: Vec<FrozenWorld>,
    plans: Vec<FrozenPlan>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockGrantPreview {
    pub world_id: String,
    pub starts_ms: i64,
    pub ends_ms: Option<i64>,
    pub capacity: Option<String>,
    pub retained_holds: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceClockReview {
    pub review_id: String,
    pub reason: String,
    pub candidate_utc_ms: i64,
    pub grants: Vec<ClockGrantPreview>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClockApprovalReceipt {
    pub review_id: String,
    pub clock_revision: i64,
    pub advanced_periods: Vec<PeriodRenewalReceipt>,
}
async fn frozen_worlds_in(tx: &mut Transaction<'_, Sqlite>) -> Result<Vec<FrozenWorld>, Error> {
    let rows=sqlx::query("SELECT s.world_id,s.revision AS configuration_revision,p.id,p.revision AS period_revision,p.consumed,p.held,(SELECT COALESCE(sum(old.held),0) FROM world_token_periods old WHERE old.world_id=s.world_id) AS retained_holds FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id ORDER BY s.world_id").fetch_all(&mut **tx).await.map_err(storage)?;
    Ok(rows
        .into_iter()
        .map(|r| FrozenWorld {
            world_id: r.get("world_id"),
            configuration_revision: r.get("configuration_revision"),
            period_id: r.get("id"),
            period_revision: r.get("period_revision"),
            consumed: r.get("consumed"),
            held: r.get("held"),
            retained_holds: r.get("retained_holds"),
        })
        .collect())
}
async fn confirmed_plans_in(
    tx: &mut Transaction<'_, Sqlite>,
    utc_ms: i64,
) -> Result<Vec<FrozenPlan>, Error> {
    periods_in(tx)
        .await?
        .into_iter()
        .filter_map(|period| match period.plan(utc_ms, true) {
            Ok(Some(plan)) => Some(Ok(FrozenPlan::from_plan(plan))),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        })
        .collect()
}
impl ResourceLedger {
    pub async fn prepare_clock_review(
        &self,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ResourceClockReview, Error> {
        session.check_owner(self)?;
        if reading.utc_ms < 0 {
            return Err(Error::InvalidInput);
        }
        let mut trial = session.clock.clone();
        trial.confirm(reading)?;
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = i64::try_from(
            reading
                .monotonic_ms
                .checked_add(REVIEW_TTL_MS)
                .ok_or(Error::Overflow)?,
        )
        .map_err(|_| Error::Overflow)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let (review, revision): (Option<String>, i64) =
            sqlx::query_as("SELECT review,revision FROM resource_clock WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if revision != session.revision {
            return Err(Error::StaleBudgetSnapshot);
        }
        let reason = review.ok_or(Error::GateClosed)?;
        let worlds = frozen_worlds_in(&mut tx).await?;
        let plans = confirmed_plans_in(&mut tx, reading.utc_ms).await?;
        let grants = plans
            .iter()
            .map(|p| {
                Ok(ClockGrantPreview {
                    world_id: p.world_id.clone(),
                    starts_ms: p.starts_ms,
                    ends_ms: p.ends_ms,
                    capacity: p.capacity.map(|n| n.to_string()),
                    retained_holds: worlds
                        .iter()
                        .find(|w| w.world_id == p.world_id)
                        .ok_or(Error::Storage)?
                        .retained_holds
                        .to_string(),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let snapshot =
            serde_json::to_string(&ReviewSnapshot { worlds, plans }).map_err(|_| Error::Storage)?;
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_clock_reviews(id,session_id,clock_revision,created_mono,expires_mono,candidate_utc_ms,snapshot) VALUES(?,?,?,?,?,?,?)")
            .bind(&id).bind(&session.session_id).bind(revision).bind(created).bind(expires).bind(reading.utc_ms).bind(snapshot).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ResourceClockReview {
            review_id: id,
            reason,
            candidate_utc_ms: reading.utc_ms,
            grants,
        })
    }
    pub async fn approve_clock_review(
        &self,
        command: &str,
        review_id: &str,
        session: &mut ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ClockApprovalReceipt, Error> {
        session.check_owner(self)?;
        uuid(command)?;
        uuid(review_id)?;
        let request = serde_json::to_string(&serde_json::json!({"reviewId":review_id}))
            .map_err(|_| Error::Storage)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let replay: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(command)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some((operation, previous, receipt)) = replay {
            if operation != "ApproveClock" || previous != request {
                return Err(Error::Conflict);
            }
            return serde_json::from_str(&receipt).map_err(|_| Error::Storage);
        }
        let quote=sqlx::query("SELECT session_id,clock_revision,created_mono,expires_mono,candidate_utc_ms,snapshot,approved_command_id FROM resource_clock_reviews WHERE id=?").bind(review_id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        let created = quote.get::<i64, _>("created_mono");
        let expires = quote.get::<i64, _>("expires_mono");
        let candidate = quote.get::<i64, _>("candidate_utc_ms");
        let now = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        if quote.get::<String, _>("session_id") != session.session_id
            || now < created
            || now >= expires
            || reading.utc_ms < candidate
            || quote
                .get::<Option<String>, _>("approved_command_id")
                .is_some()
        {
            return Err(Error::GateClosed);
        }
        let revision = quote.get::<i64, _>("clock_revision");
        let (current_revision, review): (i64, Option<String>) =
            sqlx::query_as("SELECT revision,review FROM resource_clock WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if revision != session.revision || revision != current_revision || review.is_none() {
            return Err(Error::StaleBudgetSnapshot);
        }
        let snapshot: ReviewSnapshot = serde_json::from_str(&quote.get::<String, _>("snapshot"))
            .map_err(|_| Error::Storage)?;
        if snapshot.worlds != frozen_worlds_in(&mut tx).await?
            || snapshot.plans != confirmed_plans_in(&mut tx, candidate).await?
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let periods = periods_in(&mut tx).await?;
        for current in periods {
            if let Some(plan) = snapshot.plans.iter().find(|p| p.world_id == current.world) {
                if plan.ends_ms.is_some_and(|end| reading.utc_ms >= end) {
                    return Err(Error::StaleBudgetSnapshot);
                }
            } else if current.ends.is_some_and(|end| reading.utc_ms >= end) {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        let mut next = session.clock.clone();
        next.confirm(reading)?;
        let next_revision = revision.checked_add(1).ok_or(Error::Overflow)?;
        let mut advanced_periods = vec![];
        for plan in snapshot.plans {
            let world = plan.world_id.clone();
            let previous = plan.current_period.clone();
            let configuration_revision = snapshot
                .worlds
                .iter()
                .find(|w| w.world_id == world)
                .ok_or(Error::Storage)?
                .configuration_revision;
            advance_in(&mut tx, plan.into_plan()?).await?;
            let id: String = sqlx::query_scalar(
                "SELECT current_period FROM world_token_settings WHERE world_id=?",
            )
            .bind(&world)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            advanced_periods.push(PeriodRenewalReceipt {
                world_id: world,
                configuration_revision,
                previous_period_id: previous,
                period_id: id,
            });
        }
        sqlx::query("UPDATE resource_clock SET high_water_ms=?,review=NULL,revision=? WHERE singleton=1 AND revision=?")
            .bind(next.high_water_utc_ms()).bind(next_revision).bind(revision).execute(&mut *tx).await.map_err(storage)?;
        let claimed=sqlx::query("UPDATE resource_clock_reviews SET approved_command_id=? WHERE id=? AND approved_command_id IS NULL").bind(command).bind(review_id).execute(&mut *tx).await.map_err(storage)?;
        if claimed.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        let receipt = ClockApprovalReceipt {
            review_id: review_id.into(),
            clock_revision: next_revision,
            advanced_periods,
        };
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'ApproveClock',?,?)").bind(command).bind(request).bind(serde_json::to_string(&receipt).map_err(|_|Error::Storage)?).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        session.last_observation = Some(reading);
        session.clock = next;
        session.revision = next_revision;
        Ok(receipt)
    }
}
