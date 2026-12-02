use crate::{
    budget_amounts::{format_budget_amount, parse_budget_amount},
    budget_definitions::unit_value,
    budget_management::{ActivityBudgetDto, GlobalBudgetDto},
    budget_timezone::{BudgetTimezoneDto, TimezoneTransition},
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{BudgetUnit, GlobalLimits},
    Error,
};
use serde::Serialize;
use sqlx::Row;

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetAccountView {
    pub id: String,
    pub scope: String,
    pub owner_kind: String,
    pub agent_id: Option<String>,
    pub world_id: Option<String>,
    pub unit: String,
    pub refill: String,
    pub timezone: String,
    pub active: bool,
    pub period: i64,
    pub starts_ms: Option<i64>,
    pub ends_ms: Option<i64>,
    pub capacity: String,
    pub granted: String,
    pub consumed: String,
    pub held: String,
    pub carried_holds: String,
    pub unknown: String,
    pub absorbed_debt: String,
    pub refunded_debt: String,
    pub unpaid_debt: String,
    pub available: String,
    pub energy: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetOverview {
    pub can_configure: bool,
    pub money_policy: Option<crate::money_policy::MoneyPolicyView>,
    pub fees: crate::fee_facts::FeeSummary,
    pub methods: Vec<crate::connection_methods::ConnectionMethodView>,
    pub timezone: Option<BudgetTimezoneDto>,
    pub timezone_transitions: Vec<TimezoneTransition>,
    pub global: Option<GlobalBudgetDto>,
    pub effective_daily: Option<String>,
    pub effective_monthly: Option<String>,
    pub activities: Vec<ActivityBudgetDto>,
    pub connection_tests: Vec<ActivityBudgetDto>,
    pub accounts: Vec<BudgetAccountView>,
}

impl SqliteStore {
    /// All settings and quantities come from one read transaction. Mock accounts
    /// are intentionally absent. The four money constraints are never summed as
    /// an invoice or exposed as four separate provider charges.
    pub async fn budget_overview(&self) -> Result<BudgetOverview, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let can_configure = match crate::storage::ensure_stopped_in(&mut tx).await {
            Ok(()) => true,
            Err(Error::Conflict) => false,
            Err(error) => return Err(error),
        };
        let global: Option<String> =
            sqlx::query_scalar("SELECT data FROM budget_global_settings WHERE singleton=1")
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        let mut global: Option<GlobalBudgetDto> = global
            .map(|v| serde_json::from_str(&v).map_err(|_| Error::Storage))
            .transpose()?;
        let timezone = Self::budget_timezone_in(&mut tx).await?;
        let timezone_transitions = Self::budget_timezone_transitions_in(&mut tx).await?;
        if let (Some(value), Some(zone)) = (&mut global, &timezone) {
            value.timezone = zone.timezone.clone();
        }
        let effective = global
            .as_ref()
            .map(|v| {
                let unit = BudgetUnit::MoneyNanoUsd;
                let limits = GlobalLimits::new(
                    parse_budget_amount(unit, &v.app_daily)?,
                    parse_budget_amount(unit, &v.app_monthly)?,
                    parse_budget_amount(unit, &v.world_daily)?,
                    parse_budget_amount(unit, &v.world_monthly)?,
                    v.linked,
                )?;
                let (daily, monthly) = limits.effective_caps();
                Ok::<_, Error>((
                    format_budget_amount(unit, daily),
                    format_budget_amount(unit, monthly),
                ))
            })
            .transpose()?;
        let activity_data: Vec<String> =
            sqlx::query_scalar("SELECT data FROM budget_activity_settings ORDER BY agent_id")
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?;
        let activities = activity_data
            .into_iter()
            .map(|data| {
                let mut value: ActivityBudgetDto =
                    serde_json::from_str(&data).map_err(|_| Error::Storage)?;
                value.new_account = false;
                if let Some(zone) = &timezone {
                    value.timezone = zone.timezone.clone();
                }
                Ok(value)
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let connection_data: Vec<String> = sqlx::query_scalar(
            "SELECT data FROM budget_connection_test_settings ORDER BY world_id",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let connection_tests = connection_data
            .into_iter()
            .map(|data| {
                let mut value: ActivityBudgetDto =
                    serde_json::from_str(&data).map_err(|_| Error::Storage)?;
                value.new_account = false;
                if let Some(zone) = &timezone {
                    value.timezone = zone.timezone.clone();
                }
                Ok(value)
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let rows=sqlx::query("SELECT account_id,scope,owner_kind,agent_id,world_id,unit,refill,timezone,active FROM budget_account_definitions ORDER BY scope,account_id").fetch_all(&mut *tx).await.map_err(storage)?;
        let mut accounts = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.get(0);
            let unit_name: String = row.get(5);
            let unit = unit_value(&unit_name)?;
            let current = Self::current_period_in(&mut tx, &id).await?;
            let b = current.balance;
            let unknown: Vec<i64> = sqlx::query_scalar(
                "SELECT held_remaining FROM reservations WHERE account_id=? AND state='Unknown'",
            )
            .bind(&id)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
            let unknown = unknown
                .into_iter()
                .try_fold(0i64, |sum, v| sum.checked_add(v).ok_or(Error::Overflow))?;
            accounts.push(BudgetAccountView {
                id: id.clone(),
                scope: row.get(1),
                owner_kind: row.get(2),
                agent_id: row.get(3),
                world_id: row.get(4),
                unit: unit_name,
                refill: row.get(6),
                timezone: row.get(7),
                active: row.get::<i64, _>(8) == 1,
                period: current.sequence,
                starts_ms: current.window.map(|w| w.start_ms()),
                ends_ms: current.window.map(|w| w.end_ms()),
                capacity: format_budget_amount(unit, b.capacity()),
                granted: format_budget_amount(unit, b.granted()),
                consumed: format_budget_amount(unit, b.consumed()),
                held: format_budget_amount(unit, b.held()),
                carried_holds: format_budget_amount(unit, b.carried_holds()),
                unknown: format_budget_amount(unit, unknown),
                absorbed_debt: format_budget_amount(unit, b.absorbed_debt()),
                refunded_debt: format_budget_amount(unit, b.refunded_debt()),
                unpaid_debt: format_budget_amount(unit, Self::unpaid_debt_in(&mut tx, &id).await?),
                available: format_budget_amount(unit, b.available()?),
                energy: b.energy(),
            });
        }
        let world: Option<String> = sqlx::query_scalar("SELECT id FROM worlds LIMIT 1")
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        let money_policy = match world {
            Some(world) => Some(self.money_policy(&world).await?),
            None => None,
        };
        let fees = self.fee_summary().await?;
        let methods = self.connection_methods().await?;
        Ok(BudgetOverview {
            money_policy,
            fees,
            methods,
            can_configure,
            timezone,
            timezone_transitions,
            global,
            effective_daily: effective.as_ref().map(|v| v.0.clone()),
            effective_monthly: effective.map(|v| v.1),
            activities,
            connection_tests,
            accounts,
        })
    }
}
