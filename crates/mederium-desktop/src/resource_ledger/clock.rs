//! Single-actor clock anchor and atomic calendar rollover. No missed-period loop.
use super::*;
use mederium_domain::budget::{BudgetClock, ClockReading, ClockReview, ClockStatus, PeriodWindow};
use sqlx::{Sqlite, Transaction};

mod review;
pub use review::{ClockApprovalReceipt, ClockGrantPreview, ResourceClockReview};

fn review_name(status: ClockStatus) -> Option<&'static str> {
    match status {
        ClockStatus::Trusted => None,
        ClockStatus::Review(reason) => Some(match reason {
            ClockReview::Backward => "backward",
            ClockReview::Forward => "forward",
            ClockReview::Monotonic => "monotonic",
            ClockReview::Unobserved => "unobserved",
            ClockReview::PeriodGap => "period_gap",
        }),
    }
}
fn review_value(value: Option<&str>) -> Result<Option<ClockReview>, Error> {
    Ok(match value {
        None => None,
        Some("backward") => Some(ClockReview::Backward),
        Some("forward") => Some(ClockReview::Forward),
        Some("monotonic") => Some(ClockReview::Monotonic),
        Some("unobserved") => Some(ClockReview::Unobserved),
        Some("period_gap") => Some(ClockReview::PeriodGap),
        _ => return Err(Error::Storage),
    })
}
pub struct ResourceClockSession {
    ledger_id: uuid::Uuid,
    clock: BudgetClock,
    revision: i64,
    session_id: String,
    last_observation: Option<ClockReading>,
}
impl ResourceClockSession {
    pub(crate) fn observed_reading(&self) -> Option<ClockReading> {
        self.last_observation
    }
    pub(crate) fn review_session(&self) -> &str {
        &self.session_id
    }
    pub(super) fn check_owner(&self, ledger: &ResourceLedger) -> Result<(), Error> {
        if self.ledger_id == ledger.store_id {
            Ok(())
        } else {
            Err(Error::GateClosed)
        }
    }
    pub fn status(&self) -> ClockStatus {
        self.clock.status()
    }
    pub fn high_water_ms(&self) -> Option<i64> {
        self.clock.high_water_utc_ms()
    }
    pub fn revision(&self) -> i64 {
        self.revision
    }
}
struct PeriodState {
    id: String,
    world: String,
    starts: i64,
    ends: Option<i64>,
    cycle: Cycle,
    timezone: String,
    next_cycle: Cycle,
    next_timezone: String,
    next_capacity: Option<i64>,
}
struct PeriodPlan {
    current: String,
    world: String,
    starts: i64,
    ends: Option<i64>,
    cycle: Cycle,
    timezone: String,
    capacity: Option<i64>,
}
impl PeriodState {
    fn plan(&self, utc_ms: i64, confirmed: bool) -> Result<Option<PeriodPlan>, Error> {
        let Some(end) = self.ends else {
            return Ok(None);
        };
        if utc_ms < end {
            return Ok(None);
        }
        let (starts, ends) = if self.next_cycle == Cycle::Manual {
            (if confirmed { end.max(utc_ms) } else { end }, None)
        } else {
            let kind = if self.next_cycle == Cycle::Daily {
                RefillKind::Daily
            } else {
                RefillKind::Monthly
            };
            let first = if self.cycle == self.next_cycle && self.timezone != self.next_timezone {
                let minimum = crate::budget_calendar::minimum_timezone_period(
                    kind,
                    &self.timezone,
                    &self.next_timezone,
                    end,
                )?;
                let observed =
                    crate::budget_calendar::calendar_window(kind, &self.next_timezone, utc_ms)?;
                let current = PeriodWindow::new(self.starts, end)?;
                mederium_domain::budget::timezone_transition_window(
                    current, minimum, observed, utc_ms, confirmed,
                )?
            } else {
                let first = crate::budget_calendar::calendar_window(
                    kind,
                    &self.next_timezone,
                    if confirmed { utc_ms } else { end },
                )?;
                PeriodWindow::new(
                    if confirmed {
                        end.max(first.start_ms())
                    } else {
                        end
                    },
                    first.end_ms(),
                )?
            };
            if utc_ms >= first.end_ms() {
                return Err(Error::Conflict);
            }
            (first.start_ms(), Some(first.end_ms()))
        };
        Ok(Some(PeriodPlan {
            current: self.id.clone(),
            world: self.world.clone(),
            starts,
            ends,
            cycle: self.next_cycle,
            timezone: self.next_timezone.clone(),
            capacity: self.next_capacity,
        }))
    }
}
async fn periods_in(tx: &mut Transaction<'_, Sqlite>) -> Result<Vec<PeriodState>, Error> {
    let rows=sqlx::query("SELECT p.id,p.world_id,p.starts_ms,p.ends_ms,p.cycle,p.timezone,s.cycle AS next_cycle,s.timezone AS next_timezone,s.capacity AS next_capacity FROM world_token_periods p JOIN world_token_settings s ON p.id=s.current_period AND p.world_id=s.world_id WHERE NOT EXISTS(SELECT 1 FROM worlds w WHERE w.id=s.world_id AND w.singleton IS NULL) ORDER BY p.world_id").fetch_all(&mut **tx).await.map_err(storage)?;
    rows.into_iter()
        .map(|r| {
            Ok(PeriodState {
                id: r.get("id"),
                world: r.get("world_id"),
                starts: r.get("starts_ms"),
                ends: r.get("ends_ms"),
                cycle: cycle_value(&r.get::<String, _>("cycle"))?,
                timezone: r.get("timezone"),
                next_cycle: cycle_value(&r.get::<String, _>("next_cycle"))?,
                next_timezone: r.get("next_timezone"),
                next_capacity: r.get("next_capacity"),
            })
        })
        .collect()
}
async fn advance_in(tx: &mut Transaction<'_, Sqlite>, plan: PeriodPlan) -> Result<(), Error> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,?,?,?,?,?,0,0,1)")
        .bind(&id).bind(&plan.world).bind(plan.starts).bind(plan.ends).bind(cycle_name(plan.cycle)).bind(plan.timezone).bind(plan.capacity).execute(&mut **tx).await.map_err(storage)?;
    let result = sqlx::query(
        "UPDATE world_token_settings SET current_period=? WHERE world_id=? AND current_period=?",
    )
    .bind(&id)
    .bind(plan.world)
    .bind(plan.current)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    if result.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    Ok(())
}
impl ResourceLedger {
    pub async fn clock_session(&self) -> Result<ResourceClockSession, Error> {
        let (water, review, revision): (Option<i64>, Option<String>, i64) = sqlx::query_as(
            "SELECT high_water_ms,review,revision FROM resource_clock WHERE singleton=1",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage)?;
        Ok(ResourceClockSession {
            ledger_id: self.store_id,
            clock: BudgetClock::restore(water, review_value(review.as_deref())?),
            revision,
            session_id: uuid::Uuid::new_v4().to_string(),
            last_observation: None,
        })
    }
    pub async fn observe_clock(
        &self,
        session: &mut ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ClockStatus, Error> {
        session.check_owner(self)?;
        if reading.utc_ms < 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let revision: i64 =
            sqlx::query_scalar("SELECT revision FROM resource_clock WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if revision != session.revision {
            return Err(Error::StaleBudgetSnapshot);
        }
        let periods = periods_in(&mut tx).await?;
        let mut next = session.clock.clone();
        if periods.iter().any(|p| reading.utc_ms < p.starts) {
            next.require_review(ClockReview::Backward);
        } else if periods
            .iter()
            .all(|p| p.ends.is_none_or(|end| reading.utc_ms < end))
        {
            // A missing restart anchor can be recovered inside the same period
            // only; no quantity or calendar grant is changed by this shortcut.
            next.observe_same_period(reading);
        } else {
            next.observe(reading);
        }
        let mut plans = vec![];
        if next.status() == ClockStatus::Trusted {
            for period in periods {
                match period.plan(reading.utc_ms, false) {
                    Ok(Some(plan)) => plans.push(plan),
                    Ok(None) => {}
                    Err(Error::Conflict) => {
                        next.require_review(ClockReview::PeriodGap);
                        plans.clear();
                        break;
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        // An unchanged sticky review has no new clock fact. Keep its epoch
        // stable while a human reviews a finite approval; trusted observations
        // still advance the epoch to protect the actor's monotonic anchor.
        if matches!(next.status(), ClockStatus::Review(_))
            && next.status() == session.clock.status()
            && next.high_water_utc_ms() == session.clock.high_water_utc_ms()
        {
            tx.commit().await.map_err(storage)?;
            return Ok(next.status());
        }
        for plan in plans {
            advance_in(&mut tx, plan).await?;
        }
        let next_revision = revision.checked_add(1).ok_or(Error::Overflow)?;
        sqlx::query("UPDATE resource_clock SET high_water_ms=?,review=?,revision=? WHERE singleton=1 AND revision=?")
            .bind(next.high_water_utc_ms()).bind(review_name(next.status())).bind(next_revision).bind(revision).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        session.last_observation = if next.status() == ClockStatus::Trusted {
            Some(reading)
        } else {
            None
        };
        session.clock = next;
        session.revision = next_revision;
        Ok(session.clock.status())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodRenewalReceipt {
    pub world_id: String,
    pub configuration_revision: i64,
    pub previous_period_id: String,
    pub period_id: String,
}
impl ResourceLedger {
    pub async fn renew_manual(
        &self,
        command: &str,
        world: &str,
        expected_revision: i64,
        session: &mut ResourceClockSession,
        reading: ClockReading,
    ) -> Result<PeriodRenewalReceipt, Error> {
        session.check_owner(self)?;
        uuid(command)?;
        WorldId::parse(world)?;
        if expected_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let request = serde_json::to_string(
            &serde_json::json!({"world":world,"expectedRevision":expected_revision}),
        )
        .map_err(|_| Error::Storage)?;
        let replay: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(command)
                .fetch_optional(&self.pool)
                .await
                .map_err(storage)?;
        if let Some((operation, previous, receipt)) = replay {
            if operation != "ManualRenew" || previous != request {
                return Err(Error::Conflict);
            }
            return serde_json::from_str(&receipt).map_err(|_| Error::Storage);
        }
        // Recording a clock observation is independent of approving a refill.
        // A detected anomaly remains durable even when renewal is denied.
        if self.observe_clock(session, reading).await? != ClockStatus::Trusted {
            return Err(Error::GateClosed);
        }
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
            if operation != "ManualRenew" || previous != request {
                return Err(Error::Conflict);
            }
            return serde_json::from_str(&receipt).map_err(|_| Error::Storage);
        }
        let (review, clock_revision): (Option<String>, i64) =
            sqlx::query_as("SELECT review,revision FROM resource_clock WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if review.is_some() {
            return Err(Error::GateClosed);
        }
        if clock_revision != session.revision {
            return Err(Error::StaleBudgetSnapshot);
        }
        let revision: i64 =
            sqlx::query_scalar("SELECT revision FROM world_token_settings WHERE world_id=?")
                .bind(world)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .ok_or(Error::InvalidInput)?;
        if revision != expected_revision {
            return Err(Error::Conflict);
        }
        let current = periods_in(&mut tx)
            .await?
            .into_iter()
            .find(|p| p.world == world)
            .ok_or(Error::Storage)?;
        if current.cycle != Cycle::Manual || reading.utc_ms <= current.starts {
            return Err(Error::InvalidInput);
        }
        let ends = match current.next_cycle {
            Cycle::Manual => None,
            cycle => Some(
                crate::budget_calendar::calendar_window(
                    if cycle == Cycle::Daily {
                        RefillKind::Daily
                    } else {
                        RefillKind::Monthly
                    },
                    &current.next_timezone,
                    reading.utc_ms,
                )?
                .end_ms(),
            ),
        };
        sqlx::query("INSERT INTO resource_period_closures(period_id,world_id,closed_ms,command_id) VALUES(?,?,?,?)").bind(&current.id).bind(world).bind(reading.utc_ms).bind(command).execute(&mut *tx).await.map_err(storage)?;
        let previous_period_id = current.id.clone();
        advance_in(
            &mut tx,
            PeriodPlan {
                current: current.id,
                world: world.into(),
                starts: reading.utc_ms,
                ends,
                cycle: current.next_cycle,
                timezone: current.next_timezone,
                capacity: current.next_capacity,
            },
        )
        .await?;
        let period_id: String =
            sqlx::query_scalar("SELECT current_period FROM world_token_settings WHERE world_id=?")
                .bind(world)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let receipt = PeriodRenewalReceipt {
            world_id: world.into(),
            configuration_revision: revision,
            previous_period_id,
            period_id,
        };
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'ManualRenew',?,?)").bind(command).bind(request).bind(serde_json::to_string(&receipt).map_err(|_|Error::Storage)?).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
}

pub(super) async fn check_clock_in(
    tx: &mut Transaction<'_, Sqlite>,
    session: &ResourceClockSession,
    utc_ms: i64,
) -> Result<(), Error> {
    if session.clock.status() != ClockStatus::Trusted || session.last_observation.is_none() {
        return Err(Error::GateClosed);
    }
    if session
        .last_observation
        .is_none_or(|last| last.utc_ms != utc_ms)
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    let (water, review, revision): (Option<i64>, Option<String>, i64) = sqlx::query_as(
        "SELECT high_water_ms,review,revision FROM resource_clock WHERE singleton=1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if review.is_some() || water.is_none() {
        return Err(Error::GateClosed);
    }
    if revision != session.revision || water != Some(utc_ms) {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(())
}

pub(super) async fn approval_epoch_in(tx: &mut Transaction<'_, Sqlite>) -> Result<i64, Error> {
    sqlx::query_scalar("SELECT COALESCE(max(clock_revision),0) FROM resource_clock_reviews WHERE approved_command_id IS NOT NULL").fetch_one(&mut **tx).await.map_err(storage)
}
