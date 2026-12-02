use crate::{
    budget_calendar::{calendar_window, minimum_timezone_period},
    budget_definitions::refill_value,
    budget_periods::BudgetPeriodView,
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{
        plan_calendar_refill, timezone_transition_window, PeriodWindow, RefillDecision, RefillKind,
    },
    configuration::WorldId,
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{budget_management::ActivityBudgetDto, management::Change};
    use mederium_domain::budget::ClockReading;
    fn ms(value: &str) -> i64 {
        value.parse::<jiff::Timestamp>().unwrap().as_millisecond()
    }
    #[tokio::test]
    async fn calendar_snapshot_failure_preserves_pending_timezone_old_period_and_funds() {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let c = s.catalog().await.unwrap();
        let id = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let start = ms("2026-11-30T12:00:00Z");
        let boundary = ms("2026-12-01T00:00:00Z");
        s.accept_management(
            "activity",
            Change::ActivityBudget(ActivityBudgetDto {
                id: c.agents[0].id.clone(),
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
        s.apply_management_boundary_at(Some(start)).await.unwrap();
        s.accept_management(
            "timezone",
            Change::BudgetTimezone(BudgetTimezoneDto {
                id: c.world.unwrap().id,
                timezone: "America/New_York".into(),
                revision: 0,
            }),
            0,
            0,
        )
        .await
        .unwrap();
        s.apply_management_boundary_at(Some(start)).await.unwrap();
        let mut clock = s.budget_calendar_session().await.unwrap();
        s.observe_budget_calendar(
            &mut clock,
            ClockReading {
                utc_ms: start,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_calendar_snapshot BEFORE INSERT ON budget_period_calendars WHEN NEW.period_sequence=2 BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
        let reading = ClockReading {
            utc_ms: boundary,
            monotonic_ms: (boundary - start) as u64,
        };
        assert_eq!(
            s.observe_budget_calendar(&mut clock, reading).await,
            Err(Error::Storage)
        );
        assert_eq!(s.current_budget_period(id).await.unwrap().sequence, 1);
        assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
        assert_eq!(
            s.budget_calendar_status().await.unwrap().high_water_ms,
            Some(start)
        );
        let zone: String = sqlx::query_scalar(
            "SELECT timezone FROM budget_account_definitions WHERE account_id=?",
        )
        .bind(id)
        .fetch_one(&s.pool)
        .await
        .unwrap();
        assert_eq!(zone, "UTC");
        assert_eq!(s.budget_timezone_transitions().await.unwrap().len(), 1);
        sqlx::raw_sql("DROP TRIGGER fail_calendar_snapshot")
            .execute(&s.pool)
            .await
            .unwrap();
        s.observe_budget_calendar(&mut clock, reading)
            .await
            .unwrap();
        let zones:Vec<String>=sqlx::query_scalar("SELECT timezone FROM budget_period_calendars WHERE account_id=? ORDER BY period_sequence").bind(id).fetch_all(&s.pool).await.unwrap();
        assert_eq!(zones, ["UTC", "America/New_York"]);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetTimezoneDto {
    pub id: String,
    pub timezone: String,
    pub revision: i64,
}
impl BudgetTimezoneDto {
    pub(crate) fn normalize(self) -> Result<Self, Error> {
        WorldId::parse(&self.id)?;
        if self.revision < 0 || self.timezone.len() > 128 {
            return Err(Error::InvalidInput);
        }
        jiff::tz::TimeZone::get(&self.timezone).map_err(|_| Error::InvalidInput)?;
        Ok(self)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimezoneTransition {
    pub account_id: String,
    pub timezone: String,
    pub after_ms: i64,
}
pub(crate) enum CalendarPeriodDecision {
    Keep,
    Advance(PeriodWindow),
    Review,
}

impl SqliteStore {
    pub(crate) async fn budget_timezone_in(
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<Option<BudgetTimezoneDto>, Error> {
        let row: Option<(String, String, i64)> = sqlx::query_as(
            "SELECT world_id,timezone,revision FROM budget_timezone_settings WHERE singleton=1",
        )
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        Ok(row.map(|(id, timezone, revision)| BudgetTimezoneDto {
            id,
            timezone,
            revision,
        }))
    }
    pub async fn budget_timezone_settings(&self) -> Result<Option<BudgetTimezoneDto>, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let result = Self::budget_timezone_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    pub async fn budget_timezone_transitions(&self) -> Result<Vec<TimezoneTransition>, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let result = Self::budget_timezone_transitions_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    pub(crate) async fn budget_timezone_transitions_in(
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<Vec<TimezoneTransition>, Error> {
        let rows=sqlx::query("SELECT t.account_id,t.timezone,t.after_ms FROM budget_timezone_transitions t JOIN budget_account_definitions d ON d.account_id=t.account_id WHERE d.active=1 ORDER BY t.account_id").fetch_all(&mut **tx).await.map_err(storage)?;
        Ok(rows
            .iter()
            .map(|r| TimezoneTransition {
                account_id: r.get(0),
                timezone: r.get(1),
                after_ms: r.get(2),
            })
            .collect())
    }
    pub(crate) async fn bootstrap_budget_timezone_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        zone: &str,
    ) -> Result<(), Error> {
        if let Some(old) = Self::budget_timezone_in(tx).await? {
            return if old.id == world && old.timezone == zone {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let zones: Vec<String> =
            sqlx::query_scalar("SELECT timezone FROM budget_account_definitions WHERE active=1")
                .fetch_all(&mut **tx)
                .await
                .map_err(storage)?;
        if zones.iter().any(|z| z != zone) {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO budget_timezone_settings VALUES(1,?,?,0)")
            .bind(world)
            .bind(zone)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(())
    }
    pub(crate) async fn apply_budget_timezone_in(
        tx: &mut Transaction<'_, Sqlite>,
        value: &BudgetTimezoneDto,
        next: i64,
    ) -> Result<(), Error> {
        crate::storage::ensure_stopped_in(tx).await?;
        let old = Self::budget_timezone_in(tx).await?;
        if old.as_ref().map(|v| v.revision).unwrap_or(0) != value.revision
            || old.as_ref().is_some_and(|v| v.id != value.id)
        {
            return Err(Error::Conflict);
        }
        let exists: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds WHERE id=?")
            .bind(&value.id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if exists != 1 {
            return Err(Error::InvalidInput);
        }
        if old.as_ref().is_none_or(|v| v.timezone != value.timezone) {
            let rows=sqlx::query("SELECT account_id,refill,timezone FROM budget_account_definitions WHERE active=1 ORDER BY account_id").fetch_all(&mut **tx).await.map_err(storage)?;
            for row in rows {
                let id: String = row.get(0);
                let refill = refill_value(&row.get::<String, _>(1))?;
                if refill == RefillKind::Manual || row.get::<String, _>(2) == value.timezone {
                    sqlx::query("DELETE FROM budget_timezone_transitions WHERE account_id=?")
                        .bind(&id)
                        .execute(&mut **tx)
                        .await
                        .map_err(storage)?;
                    sqlx::query(
                        "UPDATE budget_account_definitions SET timezone=? WHERE account_id=?",
                    )
                    .bind(&value.timezone)
                    .bind(&id)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
                } else {
                    let current = Self::current_period_in(tx, &id).await?;
                    sqlx::query("INSERT INTO budget_timezone_transitions VALUES(?,?,?,?,?) ON CONFLICT(account_id) DO UPDATE SET timezone=excluded.timezone,from_sequence=excluded.from_sequence,after_ms=excluded.after_ms,setting_revision=excluded.setting_revision")
                        .bind(&id).bind(&value.timezone).bind(current.sequence).bind(current.window.ok_or(Error::Storage)?.end_ms()).bind(next).execute(&mut **tx).await.map_err(storage)?;
                }
                sqlx::query(
                    "UPDATE budget_account_definitions SET revision=revision+1 WHERE account_id=?",
                )
                .bind(&id)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
                sqlx::query("UPDATE budget_accounts SET revision=revision+1 WHERE id=?")
                    .bind(&id)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
            }
        }
        sqlx::query("INSERT INTO budget_timezone_settings VALUES(1,?,?,?) ON CONFLICT(singleton) DO UPDATE SET timezone=excluded.timezone,revision=excluded.revision")
            .bind(&value.id).bind(&value.timezone).bind(next).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }
    pub(crate) async fn calendar_period_decision_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
        current: &BudgetPeriodView,
        utc_ms: i64,
        confirmed: bool,
    ) -> Result<CalendarPeriodDecision, Error> {
        let old = current.window.ok_or(Error::Storage)?;
        if old.contains(utc_ms) {
            return Ok(CalendarPeriodDecision::Keep);
        }
        if utc_ms < old.start_ms() {
            return Ok(CalendarPeriodDecision::Review);
        }
        let row=sqlx::query("SELECT d.refill,d.timezone,t.timezone,t.from_sequence,t.after_ms FROM budget_account_definitions d LEFT JOIN budget_timezone_transitions t ON t.account_id=d.account_id WHERE d.account_id=?").bind(account).fetch_one(&mut **tx).await.map_err(storage)?;
        let refill = refill_value(&row.get::<String, _>(0))?;
        let zone: String = row.get(1);
        let observed = calendar_window(refill, &zone, utc_ms)?;
        if !confirmed && plan_calendar_refill(old, observed) != RefillDecision::Advance {
            return Ok(CalendarPeriodDecision::Review);
        }
        let pending: Option<String> = row.get(2);
        if let Some(target) = pending {
            if row.get::<i64, _>(3) != current.sequence || row.get::<i64, _>(4) != old.end_ms() {
                return Err(Error::Storage);
            }
            let minimum = minimum_timezone_period(refill, &zone, &target, old.end_ms())?;
            return match timezone_transition_window(
                old,
                minimum,
                calendar_window(refill, &target, utc_ms)?,
                utc_ms,
                confirmed,
            ) {
                Ok(window) => Ok(CalendarPeriodDecision::Advance(window)),
                Err(Error::Conflict) => Ok(CalendarPeriodDecision::Review),
                Err(error) => Err(error),
            };
        }
        if observed.start_ms() < old.end_ms() {
            return Ok(CalendarPeriodDecision::Review);
        }
        Ok(CalendarPeriodDecision::Advance(observed))
    }
    pub(crate) async fn activate_budget_timezone_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
        current: &BudgetPeriodView,
        window: PeriodWindow,
    ) -> Result<(), Error> {
        let row=sqlx::query("SELECT d.timezone,d.refill,t.timezone,t.from_sequence,t.after_ms FROM budget_account_definitions d LEFT JOIN budget_timezone_transitions t ON t.account_id=d.account_id WHERE d.account_id=?").bind(account).fetch_optional(&mut **tx).await.map_err(storage)?;
        let Some(row) = row else {
            return Ok(());
        };
        let old_zone: String = row.get(0);
        let pending: Option<String> = row.get(2);
        let zone = if let Some(zone) = pending {
            let old = current.window.ok_or(Error::Storage)?;
            let refill = refill_value(&row.get::<String, _>(1))?;
            if row.get::<i64, _>(3) != current.sequence || row.get::<i64, _>(4) != old.end_ms() {
                return Err(Error::Storage);
            }
            let minimum = minimum_timezone_period(refill, &old_zone, &zone, old.end_ms())?;
            let end = calendar_window(
                refill,
                &zone,
                window.end_ms().checked_sub(1).ok_or(Error::Overflow)?,
            )?
            .end_ms();
            if window.start_ms() < old.end_ms() || window.end_ms() != end || end < minimum.end_ms()
            {
                return Err(Error::Conflict);
            }
            sqlx::query("UPDATE budget_account_definitions SET timezone=?,revision=revision+1 WHERE account_id=?").bind(&zone).bind(account).execute(&mut **tx).await.map_err(storage)?;
            sqlx::query("DELETE FROM budget_timezone_transitions WHERE account_id=?")
                .bind(account)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
            zone
        } else {
            old_zone
        };
        sqlx::query("INSERT INTO budget_period_calendars VALUES(?,?,?)")
            .bind(account)
            .bind(current.sequence.checked_add(1).ok_or(Error::Overflow)?)
            .bind(zone)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(())
    }
}
