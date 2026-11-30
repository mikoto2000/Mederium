pub use crate::budget_activity::{ActivityBudgetDto, BudgetGrantDto};
use crate::{
    budget_amounts::{format_budget_amount, parse_budget_amount},
    budget_definitions::{scope_name, BudgetDefinition},
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{
        BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit, GlobalLimits, RefillKind,
    },
    configuration::{BudgetAccountId, WorldId},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::BTreeSet;

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlobalBudgetDto {
    pub id: String,
    pub app_daily_id: String,
    pub app_monthly_id: String,
    pub world_daily_id: String,
    pub world_monthly_id: String,
    pub app_daily: String,
    pub app_monthly: String,
    pub world_daily: String,
    pub world_monthly: String,
    pub linked: bool,
    pub apply_current: bool,
    pub timezone: String,
    pub revision: i64,
}

impl GlobalBudgetDto {
    pub(crate) fn normalize(mut self) -> Result<Self, Error> {
        WorldId::parse(&self.id)?;
        if self.revision < 0 || self.timezone.len() > 128 {
            return Err(Error::InvalidInput);
        }
        jiff::tz::TimeZone::get(&self.timezone).map_err(|_| Error::InvalidInput)?;
        let ids = [
            &self.app_daily_id,
            &self.app_monthly_id,
            &self.world_daily_id,
            &self.world_monthly_id,
        ];
        if ids.iter().collect::<BTreeSet<_>>().len() != 4 {
            return Err(Error::InvalidInput);
        }
        for id in ids {
            BudgetAccountId::parse(id)?;
        }
        let app_daily = parse_budget_amount(BudgetUnit::MoneyNanoUsd, &self.app_daily)?;
        let app_monthly = parse_budget_amount(BudgetUnit::MoneyNanoUsd, &self.app_monthly)?;
        let world_daily = parse_budget_amount(BudgetUnit::MoneyNanoUsd, &self.world_daily)?;
        let world_monthly = parse_budget_amount(BudgetUnit::MoneyNanoUsd, &self.world_monthly)?;
        let limits = GlobalLimits::new(
            app_daily,
            app_monthly,
            if self.linked { app_daily } else { world_daily },
            if self.linked {
                app_monthly
            } else {
                world_monthly
            },
            self.linked,
        )?;
        self.app_daily = format_budget_amount(BudgetUnit::MoneyNanoUsd, limits.app_caps().0);
        self.app_monthly = format_budget_amount(BudgetUnit::MoneyNanoUsd, limits.app_caps().1);
        self.world_daily = format_budget_amount(BudgetUnit::MoneyNanoUsd, limits.world_caps().0);
        self.world_monthly = format_budget_amount(BudgetUnit::MoneyNanoUsd, limits.world_caps().1);
        Ok(self)
    }

    fn accounts(&self) -> [(&str, BudgetScope, &str); 4] {
        [
            (&self.app_daily_id, BudgetScope::AppDaily, &self.app_daily),
            (
                &self.app_monthly_id,
                BudgetScope::AppMonthly,
                &self.app_monthly,
            ),
            (
                &self.world_daily_id,
                BudgetScope::WorldDaily,
                &self.world_daily,
            ),
            (
                &self.world_monthly_id,
                BudgetScope::WorldMonthly,
                &self.world_monthly,
            ),
        ]
    }
}

impl SqliteStore {
    pub(crate) async fn global_budget_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
    ) -> Result<Option<GlobalBudgetDto>, Error> {
        let data: Option<String> =
            sqlx::query_scalar("SELECT data FROM budget_global_settings WHERE world_id=?")
                .bind(world)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        let mut result: Option<GlobalBudgetDto> = data
            .map(|v| serde_json::from_str(&v).map_err(|_| Error::Storage))
            .transpose()?;
        if let (Some(value), Some(zone)) = (&mut result, Self::budget_timezone_in(tx).await?) {
            value.timezone = zone.timezone;
        }
        Ok(result)
    }

    pub async fn global_budget_settings(
        &self,
        world: &str,
    ) -> Result<Option<GlobalBudgetDto>, Error> {
        WorldId::parse(world)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let settings = Self::global_budget_in(&mut tx, world).await?;
        tx.commit().await.map_err(storage)?;
        Ok(settings)
    }

    pub(crate) async fn apply_global_budget_in(
        tx: &mut Transaction<'_, Sqlite>,
        value: &GlobalBudgetDto,
        next: i64,
        utc_ms: Option<i64>,
    ) -> Result<(), Error> {
        let utc_ms = utc_ms.ok_or(Error::GateClosed)?;
        Self::bootstrap_budget_timezone_in(tx, &value.id, &value.timezone).await?;
        let previous = Self::global_budget_in(tx, &value.id).await?;
        if previous.as_ref().map(|p| p.revision).unwrap_or(0) != value.revision {
            return Err(Error::Conflict);
        }
        if let Some(previous) = &previous {
            if previous.timezone != value.timezone {
                return Err(Error::InvalidInput);
            } // Dedicated next-boundary timezone operation follows separately.
            let prior_ids: Vec<_> = previous
                .accounts()
                .into_iter()
                .map(|(id, _, _)| id)
                .collect();
            let current_ids: Vec<_> = value.accounts().into_iter().map(|(id, _, _)| id).collect();
            if prior_ids != current_ids {
                return Err(Error::Conflict);
            }
        }
        for (id, scope, text) in value.accounts() {
            let capacity = parse_budget_amount(BudgetUnit::MoneyNanoUsd, text)?;
            let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
            let refill = if matches!(scope, BudgetScope::AppDaily | BudgetScope::WorldDaily) {
                RefillKind::Daily
            } else {
                RefillKind::Monthly
            };
            let spec = BudgetAccountSpec {
                scope,
                unit: BudgetUnit::MoneyNanoUsd,
                refill,
                capacity,
            };
            if previous.is_none() {
                Self::create_budget_account_in(
                    tx,
                    &BudgetDefinition {
                        id: id.into(),
                        owner_kind: if app {
                            BudgetOwnerKind::App
                        } else {
                            BudgetOwnerKind::World
                        },
                        world_id: if app { None } else { Some(value.id.clone()) },
                        agent_id: None,
                        spec,
                        timezone: value.timezone.clone(),
                    },
                    utc_ms,
                )
                .await?;
            } else {
                let row=sqlx::query("SELECT d.scope,d.world_id,d.active,COALESCE(t.timezone,d.timezone) FROM budget_account_definitions d LEFT JOIN budget_timezone_transitions t ON t.account_id=d.account_id WHERE d.account_id=?")
                    .bind(id).fetch_one(&mut **tx).await.map_err(storage)?;
                let owner_world: Option<String> = row.get(1);
                if row.get::<String, _>(0) != scope_name(scope)
                    || row.get::<i64, _>(2) != 1
                    || row.get::<String, _>(3) != value.timezone
                    || owner_world != if app { None } else { Some(value.id.clone()) }
                {
                    return Err(Error::Conflict);
                }
                let current = Self::current_period_in(tx, id).await?;
                let changed = spec.apply_to_existing(current.balance, value.apply_current)?;
                sqlx::query("UPDATE budget_accounts SET base_capacity=?,grant_total=?,revision=revision+1 WHERE id=?")
                    .bind(changed.capacity()).bind(changed.granted()).bind(id).execute(&mut **tx).await.map_err(storage)?;
                sqlx::query(
                    "UPDATE budget_account_definitions SET revision=revision+1 WHERE account_id=?",
                )
                .bind(id)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
                Self::absorb_budget_debt_in(tx, id).await?;
                Self::fund_current_origin_in(tx, id).await?;
            }
        }
        let mut saved = value.clone();
        saved.revision = next;
        let data = serde_json::to_string(&saved).map_err(|_| Error::InvalidInput)?;
        if previous.is_none() {
            sqlx::query("INSERT INTO budget_global_settings VALUES(1,?,?,?,?,?,?,?,?)")
                .bind(&value.id)
                .bind(next)
                .bind(value.linked)
                .bind(&value.app_daily_id)
                .bind(&value.app_monthly_id)
                .bind(&value.world_daily_id)
                .bind(&value.world_monthly_id)
                .bind(data)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        } else {
            sqlx::query("UPDATE budget_global_settings SET revision=?,linked=?,data=? WHERE singleton=1 AND revision=?")
                .bind(next).bind(value.linked).bind(data).bind(value.revision).execute(&mut **tx).await.map_err(storage)?;
        }
        let policy = Self::money_policy_in(tx, &value.id).await?;
        if policy.mode == "Uncapped" {
            Self::catch_up_uncapped_in(tx, &value.id, utc_ms).await?;
        }
        if policy.mode != "Protected" || policy.revision == 0 {
            sqlx::query("INSERT INTO money_policies VALUES(?,'Protected',?) ON CONFLICT(world_id) DO UPDATE SET mode='Protected',revision=excluded.revision").bind(&value.id).bind(policy.revision.checked_add(1).ok_or(Error::Overflow)?).execute(&mut **tx).await.map_err(storage)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::management::Change;

    async fn fixture() -> (SqliteStore, GlobalBudgetDto) {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let d = GlobalBudgetDto {
            id: s.catalog().await.unwrap().world.unwrap().id,
            app_daily_id: uuid::Uuid::new_v4().to_string(),
            app_monthly_id: uuid::Uuid::new_v4().to_string(),
            world_daily_id: uuid::Uuid::new_v4().to_string(),
            world_monthly_id: uuid::Uuid::new_v4().to_string(),
            app_daily: "10".into(),
            app_monthly: "100".into(),
            world_daily: "0".into(),
            world_monthly: "0".into(),
            linked: true,
            apply_current: false,
            timezone: "UTC".into(),
            revision: 0,
        };
        (s, d)
    }

    #[tokio::test]
    async fn failure_in_the_last_scope_rolls_back_all_limits_link_state_and_management_revision() {
        let (s, d) = fixture().await;
        s.accept_management("g1", Change::GlobalBudget(d.clone()), 0, 0)
            .await
            .unwrap();
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        let mut changed = s.global_budget_settings(&d.id).await.unwrap().unwrap();
        changed.linked = false;
        changed.apply_current = true;
        changed.app_daily = "20".into();
        changed.app_monthly = "200".into();
        changed.world_daily = "8".into();
        changed.world_monthly = "212".into();
        s.accept_management("g2", Change::GlobalBudget(changed), 1, 1)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_last_global BEFORE UPDATE ON budget_accounts WHEN NEW.base_capacity=212000000000 BEGIN SELECT RAISE(ABORT,'injected'); END;")
            .execute(&s.pool).await.unwrap();
        assert_eq!(
            s.apply_management_boundary_at(Some(0)).await,
            Err(Error::Storage)
        );
        let saved = s.global_budget_settings(&d.id).await.unwrap().unwrap();
        assert_eq!(saved.revision, 1);
        assert!(saved.linked);
        assert_eq!(s.management_status("g2").await.unwrap(), "Accepted");
        for (id, cap) in [
            (&d.app_daily_id, 10_000_000_000),
            (&d.app_monthly_id, 100_000_000_000),
            (&d.world_daily_id, 10_000_000_000),
            (&d.world_monthly_id, 100_000_000_000),
        ] {
            let p = s.current_budget_period(id).await.unwrap();
            assert_eq!(p.balance.capacity(), cap);
            assert_eq!(p.balance.granted(), cap);
        }
        sqlx::raw_sql("DROP TRIGGER fail_last_global")
            .execute(&s.pool)
            .await
            .unwrap();
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        assert_eq!(
            s.global_budget_settings(&d.id)
                .await
                .unwrap()
                .unwrap()
                .revision,
            2
        );
    }

    #[tokio::test]
    async fn persisted_global_amounts_are_exact_decimal_json_strings_at_the_i64_boundary() {
        let (s, mut d) = fixture().await;
        d.app_daily = "9223372036.854775807".into();
        d.app_monthly = d.app_daily.clone();
        s.accept_management("max", Change::GlobalBudget(d.clone()), 0, 0)
            .await
            .unwrap();
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        let data: String = sqlx::query_scalar("SELECT data FROM budget_global_settings")
            .fetch_one(&s.pool)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert_eq!(value["appDaily"].as_str(), Some("9223372036.854775807"));
        assert_eq!(
            s.current_budget_period(&d.app_daily_id)
                .await
                .unwrap()
                .balance
                .granted(),
            i64::MAX
        );
    }
}
