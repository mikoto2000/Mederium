use crate::{budget_calendar::calendar_window, storage::SqliteStore};
use mederium_domain::{
    budget::{
        AccountSnapshot, BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit,
        PlannedReservation, RefillKind,
    },
    configuration::{AgentId, BudgetAccountId, WorldId},
    Error,
};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Debug)]
pub struct BudgetDefinition {
    pub id: String,
    pub owner_kind: BudgetOwnerKind,
    pub world_id: Option<String>,
    pub agent_id: Option<String>,
    pub spec: BudgetAccountSpec,
    pub timezone: String,
}

pub(crate) fn scope_name(scope: BudgetScope) -> &'static str {
    match scope {
        BudgetScope::Activity => "activity",
        BudgetScope::AppDaily => "app_daily",
        BudgetScope::AppMonthly => "app_monthly",
        BudgetScope::WorldDaily => "world_daily",
        BudgetScope::WorldMonthly => "world_monthly",
    }
}
fn scope_value(value: &str) -> Result<BudgetScope, Error> {
    Ok(match value {
        "activity" => BudgetScope::Activity,
        "app_daily" => BudgetScope::AppDaily,
        "app_monthly" => BudgetScope::AppMonthly,
        "world_daily" => BudgetScope::WorldDaily,
        "world_monthly" => BudgetScope::WorldMonthly,
        _ => return Err(Error::Storage),
    })
}
fn unit_name(unit: BudgetUnit) -> &'static str {
    match unit {
        BudgetUnit::MoneyNanoUsd => "money",
        BudgetUnit::Tokens => "tokens",
        BudgetUnit::Requests => "requests",
    }
}
pub(crate) fn unit_value(value: &str) -> Result<BudgetUnit, Error> {
    Ok(match value {
        "money" => BudgetUnit::MoneyNanoUsd,
        "tokens" => BudgetUnit::Tokens,
        "requests" => BudgetUnit::Requests,
        _ => return Err(Error::Storage),
    })
}
fn refill_name(kind: RefillKind) -> &'static str {
    match kind {
        RefillKind::Manual => "manual",
        RefillKind::Daily => "daily",
        RefillKind::Monthly => "monthly",
    }
}
pub(crate) fn refill_value(value: &str) -> Result<RefillKind, Error> {
    Ok(match value {
        "manual" => RefillKind::Manual,
        "daily" => RefillKind::Daily,
        "monthly" => RefillKind::Monthly,
        _ => return Err(Error::Storage),
    })
}
fn owner_name(kind: BudgetOwnerKind) -> &'static str {
    match kind {
        BudgetOwnerKind::Agent => "agent",
        BudgetOwnerKind::ConnectionTest => "connection_test",
        BudgetOwnerKind::App => "app",
        BudgetOwnerKind::World => "world",
    }
}

impl BudgetDefinition {
    fn validate(&self) -> Result<(), Error> {
        BudgetAccountId::parse(&self.id)?;
        self.spec.validate_owner(self.owner_kind)?;
        if self.timezone.len() > 128 {
            return Err(Error::InvalidInput);
        }
        jiff::tz::TimeZone::get(&self.timezone).map_err(|_| Error::InvalidInput)?;
        match self.owner_kind {
            BudgetOwnerKind::Agent => {
                AgentId::parse(self.agent_id.as_deref().ok_or(Error::InvalidInput)?)?;
                WorldId::parse(self.world_id.as_deref().ok_or(Error::InvalidInput)?)?;
            }
            BudgetOwnerKind::ConnectionTest | BudgetOwnerKind::World => {
                if self.agent_id.is_some() {
                    return Err(Error::InvalidInput);
                }
                WorldId::parse(self.world_id.as_deref().ok_or(Error::InvalidInput)?)?;
            }
            BudgetOwnerKind::App => {
                if self.agent_id.is_some() || self.world_id.is_some() {
                    return Err(Error::InvalidInput);
                }
            }
        }
        Ok(())
    }
}

impl SqliteStore {
    /// Native setup only. A management transaction will own the command receipt;
    /// there is no generic budget-account creation IPC or implicit mock fallback.
    pub async fn create_budget_account(
        &self,
        definition: &BudgetDefinition,
        utc_ms: i64,
    ) -> Result<AccountSnapshot, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let snapshot = Self::create_budget_account_in(&mut tx, definition, utc_ms).await?;
        tx.commit().await.map_err(storage)?;
        Ok(snapshot)
    }

    pub(crate) async fn ensure_budget_stopped_in(
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<(), Error> {
        let (lifecycle, intent): (String, bool) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        let unfinished: i64 =
            sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        if !matches!(lifecycle.as_str(), "Stopped" | "Paused") || intent || unfinished > 0 {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    pub(crate) async fn create_budget_account_in(
        tx: &mut Transaction<'_, Sqlite>,
        definition: &BudgetDefinition,
        utc_ms: i64,
    ) -> Result<AccountSnapshot, Error> {
        definition.validate()?;
        Self::ensure_budget_stopped_in(tx).await?;
        let owner_exists: i64 = match definition.owner_kind {
            BudgetOwnerKind::Agent => {
                sqlx::query_scalar("SELECT count(*) FROM agents WHERE id=? AND world_id=?")
                    .bind(&definition.agent_id)
                    .bind(&definition.world_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?
            }
            BudgetOwnerKind::World | BudgetOwnerKind::ConnectionTest => {
                sqlx::query_scalar("SELECT count(*) FROM worlds WHERE id=?")
                    .bind(&definition.world_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?
            }
            BudgetOwnerKind::App => 1,
        };
        if owner_exists != 1 {
            return Err(Error::InvalidInput);
        }
        let owner_key = definition
            .agent_id
            .as_deref()
            .or(definition.world_id.as_deref())
            .unwrap_or("app");
        let duplicate:i64=sqlx::query_scalar("SELECT (SELECT count(*) FROM budget_accounts WHERE id=?)+(SELECT count(*) FROM budget_account_definitions WHERE scope=? AND owner_kind=? AND COALESCE(agent_id,world_id,'app')=? AND active=1)")
            .bind(&definition.id).bind(scope_name(definition.spec.scope)).bind(owner_name(definition.owner_kind)).bind(owner_key)
            .fetch_one(&mut **tx).await.map_err(storage)?;
        if duplicate > 0 {
            return Err(Error::Conflict);
        }
        let balance = definition.spec.new_account_balance()?;
        let window = if definition.spec.refill == RefillKind::Manual {
            None
        } else {
            Some(calendar_window(
                definition.spec.refill,
                &definition.timezone,
                utc_ms,
            )?)
        };
        sqlx::query("INSERT INTO budget_accounts VALUES(?,?,?,0,0,1)")
            .bind(&definition.id)
            .bind(balance.capacity())
            .bind(balance.granted())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO budget_account_definitions(account_id,scope,unit,refill,owner_kind,timezone,world_id,agent_id,revision,active) VALUES(?,?,?,?,?,?,?,?,1,1)")
            .bind(&definition.id).bind(scope_name(definition.spec.scope)).bind(unit_name(definition.spec.unit)).bind(refill_name(definition.spec.refill))
            .bind(owner_name(definition.owner_kind)).bind(&definition.timezone).bind(&definition.world_id).bind(&definition.agent_id)
            .execute(&mut **tx).await.map_err(storage)?;
        if let Some(window) = window {
            sqlx::query(
                "UPDATE budget_periods SET starts_ms=?,ends_ms=? WHERE account_id=? AND sequence=1",
            )
            .bind(window.start_ms())
            .bind(window.end_ms())
            .bind(&definition.id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }
        sqlx::query("INSERT INTO budget_period_calendars VALUES(?,1,?)")
            .bind(&definition.id)
            .bind(&definition.timezone)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Self::account_snapshot_in(tx, &definition.id).await
    }

    async fn account_snapshot_in(
        tx: &mut Transaction<'_, Sqlite>,
        account: &str,
    ) -> Result<AccountSnapshot, Error> {
        let row = sqlx::query(
            "SELECT scope,unit,active FROM budget_account_definitions WHERE account_id=?",
        )
        .bind(account)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if row.get::<i64, _>(2) != 1 {
            return Err(Error::StaleBudgetSnapshot);
        }
        let period = Self::current_period_in(tx, account).await?;
        Ok(AccountSnapshot {
            id: account.into(),
            scope: scope_value(row.get(0))?,
            unit: unit_value(row.get(1))?,
            period: u64::try_from(period.sequence).map_err(|_| Error::Storage)?,
            revision: period.revision,
            balance: period.balance,
            unabsorbed_debt: Self::unpaid_debt_in(tx, account).await?,
        })
    }

    pub(crate) async fn owned_scopes_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        agent: Option<&str>,
    ) -> Result<Vec<AccountSnapshot>, Error> {
        let policy = Self::money_policy_in(tx, world).await?;
        if policy.mode == "Unconfigured" {
            return Err(Error::GateClosed);
        }
        let ids:Vec<String>=sqlx::query_scalar("SELECT account_id FROM budget_account_definitions WHERE active=1 AND ((scope='activity' AND owner_kind=? AND COALESCE(agent_id,world_id)=?) OR (scope IN ('app_daily','app_monthly') AND owner_kind='app') OR (scope IN ('world_daily','world_monthly') AND owner_kind='world' AND world_id=?))")
            .bind(if agent.is_some(){"agent"}else{"connection_test"}).bind(agent.unwrap_or(world)).bind(world)
            .fetch_all(&mut **tx).await.map_err(storage)?;
        let ids = if policy.mode == "Uncapped" {
            let mut activity = Vec::new();
            for id in ids {
                if Self::account_snapshot_in(tx, &id).await?.scope == BudgetScope::Activity {
                    activity.push(id);
                }
            }
            activity
        } else {
            ids
        };
        if ids.len() != if policy.mode == "Uncapped" { 1 } else { 5 } {
            return Err(Error::GateClosed);
        }
        let mut scopes = Vec::with_capacity(5);
        for id in ids {
            scopes.push(Self::account_snapshot_in(tx, &id).await?);
        }
        scopes.sort_by_key(|s| s.scope);
        Ok(scopes)
    }

    pub async fn budget_accounts_for_agent(
        &self,
        agent: &str,
    ) -> Result<Vec<AccountSnapshot>, Error> {
        AgentId::parse(agent)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let accounts = Self::owned_scopes_in(&mut tx, &world, Some(agent)).await?;
        tx.commit().await.map_err(storage)?;
        Ok(accounts)
    }

    pub async fn budget_accounts_for_connection_test(
        &self,
        world: &str,
    ) -> Result<Vec<AccountSnapshot>, Error> {
        WorldId::parse(world)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let accounts = Self::owned_scopes_in(&mut tx, world, None).await?;
        tx.commit().await.map_err(storage)?;
        Ok(accounts)
    }

    pub(crate) async fn check_budget_bindings_in(
        tx: &mut Transaction<'_, Sqlite>,
        plan: &[PlannedReservation],
    ) -> Result<(), Error> {
        let mut activity_world = None;
        let mut worlds = Vec::new();
        for reservation in plan {
            let row = sqlx::query(
                "SELECT scope,world_id,active FROM budget_account_definitions WHERE account_id=?",
            )
            .bind(&reservation.account_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::GateClosed)?;
            if row.get::<i64, _>(2) != 1 {
                return Err(Error::StaleBudgetSnapshot);
            }
            let scope = scope_value(row.get(0))?;
            if scope != reservation.scope {
                return Err(Error::InvalidInput);
            }
            let world: Option<String> = row.get(1);
            match scope {
                BudgetScope::Activity => activity_world = world,
                BudgetScope::WorldDaily | BudgetScope::WorldMonthly => worlds.push(world),
                BudgetScope::AppDaily | BudgetScope::AppMonthly => {}
            }
        }
        if plan.len() == 1 {
            let world = activity_world.as_deref().ok_or(Error::InvalidInput)?;
            if Self::money_policy_in(tx, world).await?.mode != "Uncapped" {
                return Err(Error::GateClosed);
            }
        }
        if activity_world.is_none() || worlds.iter().any(|w| *w != activity_world) {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn fixture() -> (SqliteStore, BudgetDefinition) {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let catalog = s.catalog().await.unwrap();
        let d = BudgetDefinition {
            id: uuid::Uuid::new_v4().to_string(),
            owner_kind: BudgetOwnerKind::Agent,
            world_id: Some(catalog.world.unwrap().id),
            agent_id: Some(catalog.agents[0].id.clone()),
            spec: BudgetAccountSpec {
                scope: BudgetScope::Activity,
                unit: BudgetUnit::Requests,
                refill: RefillKind::Manual,
                capacity: 10,
            },
            timezone: "UTC".into(),
        };
        (s, d)
    }

    #[tokio::test]
    async fn definition_failure_rolls_back_initial_grant_period_and_quantity_journal() {
        let (s, d) = fixture().await;
        sqlx::raw_sql("CREATE TRIGGER fail_definition BEFORE INSERT ON budget_account_definitions BEGIN SELECT RAISE(ABORT,'injected'); END;")
            .execute(&s.pool).await.unwrap();
        assert_eq!(s.create_budget_account(&d, 0).await, Err(Error::Storage));
        let counts:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM budget_accounts WHERE id=?),(SELECT count(*) FROM budget_periods WHERE account_id=?),(SELECT count(*) FROM budget_period_entries WHERE account_id=?)")
            .bind(&d.id).bind(&d.id).bind(&d.id).fetch_one(&s.pool).await.unwrap();
        assert_eq!(counts, (0, 0, 0));
        sqlx::raw_sql("DROP TRIGGER fail_definition")
            .execute(&s.pool)
            .await
            .unwrap();
        assert_eq!(
            s.create_budget_account(&d, 0)
                .await
                .unwrap()
                .balance
                .granted(),
            10
        );
    }

    #[tokio::test]
    async fn unit_owner_or_scope_identity_cannot_relabel_existing_history() {
        let (s, d) = fixture().await;
        s.create_budget_account(&d, 0).await.unwrap();
        assert!(sqlx::query(
            "UPDATE budget_account_definitions SET unit='tokens' WHERE account_id=?"
        )
        .bind(&d.id)
        .execute(&s.pool)
        .await
        .is_err());
        assert!(sqlx::query("UPDATE budget_account_definitions SET owner_kind='connection_test',agent_id=NULL WHERE account_id=?")
            .bind(&d.id).execute(&s.pool).await.is_err());
        let unit: String =
            sqlx::query_scalar("SELECT unit FROM budget_account_definitions WHERE account_id=?")
                .bind(&d.id)
                .fetch_one(&s.pool)
                .await
                .unwrap();
        assert_eq!(unit, "requests");
        assert_eq!(s.balance(&d.id).await.unwrap(), (10, 0, 0));
    }
}
