use crate::{
    budget_amounts::format_budget_amount, budget_definitions::refill_value,
    budget_timezone::CalendarPeriodDecision, storage::SqliteStore,
};
use mederium_domain::{
    budget::{
        BudgetClock, ClockReading, ClockReview, ClockStatus, RefillKind, CLOCK_SKEW_TOLERANCE_MS,
    },
    Error,
};
use serde::Serialize;
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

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
        Some(value) => Some(match value {
            "backward" => ClockReview::Backward,
            "forward" => ClockReview::Forward,
            "monotonic" => ClockReview::Monotonic,
            "unobserved" => ClockReview::Unobserved,
            "period_gap" => ClockReview::PeriodGap,
            _ => return Err(Error::Storage),
        }),
    })
}

/// Owned by one native actor. The persistent revision prevents a second session
/// from replacing the actor's cumulative monotonic anchor with an older state.
pub struct BudgetCalendarSession {
    clock: BudgetClock,
    revision: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarApprovalOutcome {
    Applied,
    Replayed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetCalendarStatus {
    pub high_water_ms: Option<i64>,
    pub review: Option<String>,
    pub revision: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarRefillPreview {
    pub account_id: String,
    pub revision: i64,
    pub configuration_revision: i64,
    pub scope: String,
    pub agent_id: Option<String>,
    pub unit: String,
    pub granted: String,
    pub previous_available: String,
    pub retained_holds: String,
    pub starts_ms: i64,
    pub ends_ms: i64,
}

impl SqliteStore {
    /// Describes finite grants only; retained debt may further reduce available
    /// funds. No receipt, guard, clock state or budget quantity is changed.
    pub async fn budget_calendar_preview(
        &self,
        utc_ms: i64,
    ) -> Result<Vec<CalendarRefillPreview>, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let result = Self::calendar_preview_in(&mut tx, utc_ms).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn calendar_preview_in(
        tx: &mut Transaction<'_, Sqlite>,
        utc_ms: i64,
    ) -> Result<Vec<CalendarRefillPreview>, Error> {
        let rows=sqlx::query("SELECT account_id,scope,agent_id,unit,refill,timezone,revision FROM budget_account_definitions WHERE active=1 ORDER BY account_id").fetch_all(&mut **tx).await.map_err(storage)?;
        let mut result = vec![];
        for row in rows {
            let refill = refill_value(&row.get::<String, _>(4))?;
            if refill == RefillKind::Manual {
                continue;
            }
            let id: String = row.get(0);
            let unit_name: String = row.get(3);
            let unit = crate::budget_definitions::unit_value(&unit_name)?;
            let current = Self::current_period_in(tx, &id).await?;
            let window =
                match Self::calendar_period_decision_in(tx, &id, &current, utc_ms, true).await? {
                    CalendarPeriodDecision::Keep => continue,
                    CalendarPeriodDecision::Advance(window) => window,
                    CalendarPeriodDecision::Review => return Err(Error::Conflict),
                };
            result.push(CalendarRefillPreview {
                account_id: id,
                revision: current.revision,
                configuration_revision: row.get(6),
                scope: row.get(1),
                agent_id: row.get(2),
                unit: unit_name,
                granted: format_budget_amount(unit, current.balance.capacity()),
                previous_available: format_budget_amount(unit, current.balance.available()?),
                retained_holds: format_budget_amount(
                    unit,
                    current.balance.next_period()?.carried_holds(),
                ),
                starts_ms: window.start_ms(),
                ends_ms: window.end_ms(),
            });
        }
        Ok(result)
    }
    async fn calendar_proposal_in(
        tx: &mut Transaction<'_, Sqlite>,
        utc_ms: i64,
    ) -> Result<String, Error> {
        match Self::calendar_preview_in(tx, utc_ms).await {
            Ok(preview) => serde_json::to_string(&preview).map_err(|_| Error::Storage),
            Err(Error::Conflict) => Ok("{\"blocked\":\"ClockBeforePeriod\"}".into()),
            Err(Error::InvalidInput) => Ok("{\"blocked\":\"InvalidClock\"}".into()),
            Err(Error::Overflow) => Ok("{\"blocked\":\"QuantityOverflow\"}".into()),
            Err(error) => Err(error),
        }
    }
    pub async fn budget_calendar_status(&self) -> Result<BudgetCalendarStatus, Error> {
        let (high_water_ms, review, revision): (Option<i64>, Option<String>, i64) = sqlx::query_as(
            "SELECT high_water_ms,review,revision FROM budget_calendar_state WHERE singleton=1",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage)?;
        Ok(BudgetCalendarStatus {
            high_water_ms,
            review,
            revision,
        })
    }

    /// The actor supplies its live clock; the UI approves only a snapshot and
    /// revision. This is not a generic grant, period setter or guard reset.
    pub async fn confirm_budget_calendar(
        &self,
        session: &mut BudgetCalendarSession,
        command: &str,
        expected_revision: i64,
        approved_utc_ms: i64,
        reading: ClockReading,
    ) -> Result<CalendarApprovalOutcome, Error> {
        if command.is_empty() || command.len() > 100 || expected_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let (water, review, revision,proposal): (Option<i64>, Option<String>, i64,Option<String>) = sqlx::query_as(
            "SELECT high_water_ms,review,revision,proposal FROM budget_calendar_state WHERE singleton=1",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let receipt:Option<(i64,i64)>=sqlx::query_as("SELECT expected_revision,approved_utc_ms FROM budget_calendar_approvals WHERE command_id=?").bind(command).fetch_optional(&mut *tx).await.map_err(storage)?;
        if let Some(old) = receipt {
            if old != (expected_revision, approved_utc_ms) {
                return Err(Error::Conflict);
            }
            tx.commit().await.map_err(storage)?;
            if session.revision != revision {
                session.clock = BudgetClock::restore(water, review_value(review.as_deref())?);
                session.revision = revision;
            }
            return Ok(CalendarApprovalOutcome::Replayed);
        }
        if revision != expected_revision
            || session.revision != revision
            || review.is_none()
            || (i128::from(reading.utc_ms) - i128::from(approved_utc_ms)).abs()
                > i128::from(CLOCK_SKEW_TOLERANCE_MS)
        {
            return Err(Error::Conflict);
        }
        let current_proposal = Self::calendar_proposal_in(&mut tx, reading.utc_ms).await?;
        if proposal.as_deref() != Some(current_proposal.as_str()) {
            return Err(Error::Conflict);
        }
        let active: i64 =
            sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if active > 0 {
            return Err(Error::Conflict);
        }
        let mut next = session.clock.clone();
        next.confirm(reading)?;
        let rows=sqlx::query("SELECT account_id,refill,timezone FROM budget_account_definitions WHERE active=1 ORDER BY account_id").fetch_all(&mut *tx).await.map_err(storage)?;
        for row in rows {
            let account: String = row.get(0);
            let refill = refill_value(&row.get::<String, _>(1))?;
            if refill == RefillKind::Manual {
                continue;
            }
            let current = Self::current_period_in(&mut tx, &account).await?;
            let window = match Self::calendar_period_decision_in(
                &mut tx,
                &account,
                &current,
                reading.utc_ms,
                true,
            )
            .await?
            {
                CalendarPeriodDecision::Keep => continue,
                CalendarPeriodDecision::Advance(window) => window,
                CalendarPeriodDecision::Review => return Err(Error::Conflict),
            };
            Self::advance_confirmed_budget_period_in(
                &mut tx,
                &format!("calendar-approval:{command}:{account}"),
                &account,
                current.revision,
                window,
            )
            .await?;
        }
        let removed = sqlx::query(
            "DELETE FROM accounting_guards WHERE scope='budget-calendar' AND revision=?",
        )
        .bind(expected_revision)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if removed.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        let after = revision.checked_add(1).ok_or(Error::Overflow)?;
        sqlx::query("UPDATE budget_calendar_state SET high_water_ms=?,review=NULL,revision=?,proposal=NULL WHERE singleton=1 AND revision=?").bind(next.high_water_utc_ms()).bind(after).bind(revision).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("INSERT INTO budget_calendar_approvals VALUES(?,?,?,?,?)")
            .bind(command)
            .bind(expected_revision)
            .bind(approved_utc_ms)
            .bind(reading.utc_ms)
            .bind(after)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        // Confirmation never restores run intent. Other guards and lifecycle
        // errors retain their own reconciliation and resume requirements.
        tx.commit().await.map_err(storage)?;
        session.clock = next;
        session.revision = after;
        Ok(CalendarApprovalOutcome::Applied)
    }
    pub async fn budget_calendar_session(&self) -> Result<BudgetCalendarSession, Error> {
        let (water, review, revision): (Option<i64>, Option<String>, i64) = sqlx::query_as(
            "SELECT high_water_ms,review,revision FROM budget_calendar_state WHERE singleton=1",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage)?;
        Ok(BudgetCalendarSession {
            clock: BudgetClock::restore(water, review_value(review.as_deref())?),
            revision,
        })
    }

    /// Pure calendar decisions, quantity changes, guards and high water are
    /// committed together. This method never confirms anomalies or sends HTTP.
    pub async fn observe_budget_calendar(
        &self,
        session: &mut BudgetCalendarSession,
        reading: ClockReading,
    ) -> Result<ClockStatus, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let (water, review, revision,proposal): (Option<i64>, Option<String>, i64,Option<String>) = sqlx::query_as(
            "SELECT high_water_ms,review,revision,proposal FROM budget_calendar_state WHERE singleton=1",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if revision != session.revision {
            return Err(Error::Conflict);
        }
        let rows=sqlx::query("SELECT account_id,refill,timezone FROM budget_account_definitions WHERE active=1 ORDER BY account_id").fetch_all(&mut *tx).await.map_err(storage)?;
        if rows.is_empty() {
            tx.commit().await.map_err(storage)?;
            return Ok(session.clock.status());
        }
        let mut next = session.clock.clone();
        let mut same_period = true;
        for row in &rows {
            if refill_value(&row.get::<String, _>(1))? != RefillKind::Manual {
                let current = Self::current_period_in(&mut tx, &row.get::<String, _>(0)).await?;
                if !current
                    .window
                    .ok_or(Error::Storage)?
                    .contains(reading.utc_ms)
                {
                    same_period = false;
                    break;
                }
            }
        }
        if same_period
            && (review.as_deref() != Some("unobserved") || proposal.as_deref() == Some("[]"))
        {
            next.observe_same_period(reading);
        } else {
            next.observe(reading);
        }
        let mut plans = vec![];
        if next.status() == ClockStatus::Trusted {
            for row in rows {
                let account: String = row.get(0);
                let refill = refill_value(&row.get::<String, _>(1))?;
                if refill == RefillKind::Manual {
                    continue;
                }
                let current = Self::current_period_in(&mut tx, &account).await?;
                match Self::calendar_period_decision_in(
                    &mut tx,
                    &account,
                    &current,
                    reading.utc_ms,
                    false,
                )
                .await?
                {
                    CalendarPeriodDecision::Keep => {}
                    CalendarPeriodDecision::Advance(window) => {
                        plans.push((account, current.revision, window))
                    }
                    CalendarPeriodDecision::Review => {
                        next.require_review(ClockReview::PeriodGap);
                        plans.clear();
                        break;
                    }
                }
            }
        }
        let advanced = !plans.is_empty();
        for (account, expected, window) in plans {
            Self::advance_budget_period_in(
                &mut tx,
                &format!("calendar:{account}:{}", window.start_ms()),
                &account,
                expected,
                window,
            )
            .await?;
        }
        let status = next.status();
        let reason = review_name(status);
        if review.as_deref() == Some("unobserved") && reason.is_none() {
            let removed = sqlx::query(
                "DELETE FROM accounting_guards WHERE scope='budget-calendar' AND revision=?",
            )
            .bind(revision)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            if removed.rows_affected() != 1 {
                return Err(Error::Conflict);
            }
        }
        let next_proposal = if reason.is_some() {
            Some(Self::calendar_proposal_in(&mut tx, reading.utc_ms).await?)
        } else {
            None
        };
        let changed = advanced
            || water != next.high_water_utc_ms()
            || review.as_deref() != reason
            || proposal != next_proposal;
        let next_revision = if changed {
            revision.checked_add(1).ok_or(Error::Overflow)?
        } else {
            revision
        };
        if changed {
            sqlx::query("UPDATE budget_calendar_state SET high_water_ms=?,review=?,revision=?,proposal=? WHERE singleton=1 AND revision=?")
                .bind(next.high_water_utc_ms()).bind(reason).bind(next_revision).bind(next_proposal).bind(revision).execute(&mut *tx).await.map_err(storage)?;
        }
        if reason.is_some() {
            let guard: Option<i64> = sqlx::query_scalar(
                "SELECT revision FROM accounting_guards WHERE scope='budget-calendar'",
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            match guard {
                Some(old) if old != revision => return Err(Error::AccountingReviewRequired),
                Some(old) if old != next_revision => {
                    sqlx::query("UPDATE accounting_guards SET revision=? WHERE scope='budget-calendar' AND revision=?").bind(next_revision).bind(old).execute(&mut *tx).await.map_err(storage)?;
                }
                Some(_) => {}
                None => {
                    sqlx::query("INSERT INTO accounting_guards VALUES('budget-calendar',?,1)")
                        .bind(next_revision.max(1))
                        .execute(&mut *tx)
                        .await
                        .map_err(storage)?;
                }
            }
            sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0 WHERE singleton=1 AND lifecycle!='Error'").execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        session.clock = next;
        session.revision = next_revision;
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{budget_management::ActivityBudgetDto, management::Change};

    #[tokio::test]
    async fn old_no_refill_review_recovers_atomically_and_keeps_other_guards() {
        for fail_write in [false, true] {
            let s = SqliteStore::memory().await.unwrap();
            s.load_samples().await.unwrap();
            let account = uuid::Uuid::new_v4().to_string();
            let agent = s.catalog().await.unwrap().agents[0].id.clone();
            s.accept_management(
                "initial",
                Change::ActivityBudget(ActivityBudgetDto {
                    id: agent,
                    account_id: account.clone(),
                    unit: "requests".into(),
                    refill: "daily".into(),
                    capacity: "10".into(),
                    timezone: "UTC".into(),
                    new_account: true,
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
            s.apply_management_boundary_at(Some(0)).await.unwrap();
            let mut session = s.budget_calendar_session().await.unwrap();
            s.observe_budget_calendar(
                &mut session,
                ClockReading {
                    utc_ms: 0,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
            // A no-refill Unobserved review written by the previous version.
            sqlx::query("UPDATE budget_calendar_state SET review='unobserved',proposal='[]' WHERE singleton=1").execute(&s.pool).await.unwrap();
            sqlx::query("INSERT INTO accounting_guards SELECT 'budget-calendar',revision,1 FROM budget_calendar_state WHERE singleton=1").execute(&s.pool).await.unwrap();
            s.set_guard("independent-review", true).await.unwrap();
            if fail_write {
                sqlx::raw_sql("CREATE TRIGGER fail_clock BEFORE UPDATE ON budget_calendar_state BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
            }
            let mut restored = s.budget_calendar_session().await.unwrap();
            let result = s
                .observe_budget_calendar(
                    &mut restored,
                    ClockReading {
                        utc_ms: 120001,
                        monotonic_ms: 0,
                    },
                )
                .await;
            if fail_write {
                assert_eq!(result, Err(Error::Storage));
                assert_eq!(
                    s.budget_calendar_status().await.unwrap().review.as_deref(),
                    Some("unobserved")
                );
                assert_eq!(
                    restored.clock.status(),
                    ClockStatus::Review(ClockReview::Unobserved)
                );
            } else {
                assert_eq!(result, Ok(ClockStatus::Trusted));
                assert!(s.budget_calendar_status().await.unwrap().review.is_none());
            }
            let count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM accounting_guards WHERE scope='budget-calendar'",
            )
            .fetch_one(&s.pool)
            .await
            .unwrap();
            assert_eq!(count, i64::from(fail_write));
            assert_eq!(s.balance(&account).await.unwrap(), (10, 0, 0));
            assert_eq!(
                s.reserve("independent-stays", &[(&account, 1)]).await,
                Err(Error::AccountingReviewRequired)
            );
        }
    }

    #[tokio::test]
    async fn approval_receipt_failure_keeps_clock_review_old_period_guard_and_session() {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let agent = s.catalog().await.unwrap().agents[0].id.clone();
        s.accept_management(
            "initial",
            Change::ActivityBudget(ActivityBudgetDto {
                id: agent,
                account_id: id.clone(),
                unit: "requests".into(),
                refill: "daily".into(),
                capacity: "10".into(),
                timezone: "UTC".into(),
                new_account: true,
                revision: 0,
            }),
            0,
            0,
        )
        .await
        .unwrap();
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        let mut session = s.budget_calendar_session().await.unwrap();
        s.observe_budget_calendar(
            &mut session,
            ClockReading {
                utc_ms: 0,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
        s.observe_budget_calendar(
            &mut session,
            ClockReading {
                utc_ms: 172800000,
                monotonic_ms: 1,
            },
        )
        .await
        .unwrap();
        let review = s.budget_calendar_status().await.unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_approval BEFORE INSERT ON budget_calendar_approvals BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
        let reading = ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 2,
        };
        assert_eq!(
            s.confirm_budget_calendar(&mut session, "approve", review.revision, 172800000, reading)
                .await,
            Err(Error::Storage)
        );
        assert_eq!(session.revision, review.revision);
        assert_eq!(
            session.clock.status(),
            ClockStatus::Review(ClockReview::Forward)
        );
        assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
        assert_eq!(
            s.budget_calendar_status().await.unwrap().review,
            Some("forward".into())
        );
        assert_eq!(
            s.reserve("blocked", &[(&id, 1)]).await,
            Err(Error::AccountingReviewRequired)
        );
        sqlx::raw_sql("DROP TRIGGER fail_approval")
            .execute(&s.pool)
            .await
            .unwrap();
        s.confirm_budget_calendar(&mut session, "approve", review.revision, 172800000, reading)
            .await
            .unwrap();
        assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 2);
        assert_eq!(s.balance(&id).await.unwrap(), (10, 0, 0));
    }

    #[tokio::test]
    async fn failed_last_period_rolls_back_all_grants_high_water_and_session_state() {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let agents = s.catalog().await.unwrap().agents;
        let ids = [
            "11111111-1111-4111-8111-111111111111",
            "22222222-2222-4222-8222-222222222222",
        ];
        for (agent, id) in agents.iter().zip(ids) {
            s.accept_management(
                id,
                Change::ActivityBudget(ActivityBudgetDto {
                    id: agent.id.clone(),
                    account_id: id.into(),
                    unit: "requests".into(),
                    refill: "daily".into(),
                    capacity: "10".into(),
                    timezone: "UTC".into(),
                    new_account: true,
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
        }
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        let mut session = s.budget_calendar_session().await.unwrap();
        s.observe_budget_calendar(
            &mut session,
            ClockReading {
                utc_ms: 0,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_last_period BEFORE INSERT ON budget_periods WHEN NEW.account_id='22222222-2222-4222-8222-222222222222' AND NEW.sequence=2 BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
        let reading = ClockReading {
            utc_ms: 86400000,
            monotonic_ms: 86400000,
        };
        assert_eq!(
            s.observe_budget_calendar(&mut session, reading).await,
            Err(Error::Storage)
        );
        assert_eq!(session.clock.high_water_utc_ms(), Some(0));
        assert_eq!(
            s.budget_calendar_session()
                .await
                .unwrap()
                .clock
                .high_water_utc_ms(),
            Some(0)
        );
        for id in ids {
            assert_eq!(s.current_budget_period(id).await.unwrap().sequence, 1);
            assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
        }
        sqlx::raw_sql("DROP TRIGGER fail_last_period")
            .execute(&s.pool)
            .await
            .unwrap();
        s.observe_budget_calendar(&mut session, reading)
            .await
            .unwrap();
        for id in ids {
            assert_eq!(s.current_budget_period(id).await.unwrap().sequence, 2);
            assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
        }
    }

    #[tokio::test]
    async fn unconfigured_mock_does_not_acquire_a_real_budget_clock_or_guard() {
        let s = SqliteStore::memory().await.unwrap();
        let mut session = s.budget_calendar_session().await.unwrap();
        for utc in [0, 86400000] {
            assert_eq!(
                s.observe_budget_calendar(
                    &mut session,
                    ClockReading {
                        utc_ms: utc,
                        monotonic_ms: 0
                    }
                )
                .await
                .unwrap(),
                ClockStatus::Trusted
            );
        }
        assert_eq!(session.clock.high_water_utc_ms(), None);
        let guards: i64 = sqlx::query_scalar("SELECT count(*) FROM accounting_guards")
            .fetch_one(&s.pool)
            .await
            .unwrap();
        assert_eq!(guards, 0);
    }
}
