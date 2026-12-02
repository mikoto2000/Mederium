//! Explicit monetary protection policy; no HTTP and no secret material.
use crate::{
    model_contract_storage::{latest_contract_revision_in, profile_in},
    storage::SqliteStore,
};
use mederium_domain::{
    configuration::{ConnectionId, ModelProfileId, WorldId},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoneyPolicyChoice {
    pub profile_revision: Option<i64>,
    pub connection_revision: Option<i64>,
    pub contract_revision: Option<i64>,
    pub world_id: String,
    pub profile_id: Option<String>,
    pub mode: String,
    pub revision: i64,
    pub confirmed: bool,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyPolicyView {
    pub mode: String,
    pub revision: i64,
    pub approved_profiles: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PolicyBinding {
    pub mode: String,
    pub revision: i64,
}
impl SqliteStore {
    pub async fn money_policy(&self, world: &str) -> Result<MoneyPolicyView, Error> {
        WorldId::parse(world)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let binding = Self::money_policy_in(&mut tx, world).await?;
        let profiles: Vec<String> =
            sqlx::query_scalar("SELECT profile_id FROM uncapped_consents WHERE world_id=?")
                .bind(world)
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?;
        let mut approved_profiles = Vec::new();
        for id in profiles {
            if Self::check_money_policy_in(&mut tx, world, &id)
                .await
                .is_ok()
            {
                approved_profiles.push(id);
            }
        }
        tx.commit().await.map_err(storage)?;
        Ok(MoneyPolicyView {
            mode: binding.mode,
            revision: binding.revision,
            approved_profiles,
        })
    }
    pub(crate) async fn money_policy_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
    ) -> Result<PolicyBinding, Error> {
        if let Some((mode, revision)) = sqlx::query_as::<_, (String, i64)>(
            "SELECT mode,revision FROM money_policies WHERE world_id=?",
        )
        .bind(world)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        {
            return Ok(PolicyBinding { mode, revision });
        }
        // Legacy native setup can predate the settings DTO. Never infer opt-out.
        let old:i64=sqlx::query_scalar("SELECT count(*) FROM budget_account_definitions WHERE active=1 AND ((owner_kind='app' AND scope IN ('app_daily','app_monthly')) OR (world_id=? AND owner_kind='world' AND scope IN ('world_daily','world_monthly')))").bind(world).fetch_one(&mut **tx).await.map_err(storage)?;
        Ok(PolicyBinding {
            mode: if old == 4 {
                "Protected"
            } else {
                "Unconfigured"
            }
            .into(),
            revision: 0,
        })
    }
    pub(crate) async fn check_money_policy_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        profile: &str,
    ) -> Result<PolicyBinding, Error> {
        let policy = Self::money_policy_in(tx, world).await?;
        match policy.mode.as_str() {
            "Protected" => {}
            "Uncapped" => {
                let p = profile_in(tx, profile).await?;
                let cr: i64 = sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
                    .bind(&p.connection_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
                let contract = latest_contract_revision_in(tx, profile).await?;
                let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM uncapped_consents WHERE world_id=? AND profile_id=? AND policy_revision=? AND profile_revision=? AND connection_revision=? AND contract_revision=?)").bind(world).bind(profile).bind(policy.revision).bind(p.revision).bind(cr).bind(contract).fetch_one(&mut **tx).await.map_err(storage)?;
                if !valid {
                    return Err(Error::GateClosed);
                }
            }
            _ => return Err(Error::GateClosed),
        }
        Ok(policy)
    }
    pub async fn save_money_policy(
        &self,
        command: &str,
        value: &MoneyPolicyChoice,
        now: i64,
    ) -> Result<(), Error> {
        ConnectionId::parse(command)?;
        WorldId::parse(&value.world_id)?;
        if !value.confirmed
            || value.revision < 0
            || !matches!(value.mode.as_str(), "Protected" | "Uncapped")
        {
            return Err(Error::InvalidInput);
        }
        if let Some(id) = &value.profile_id {
            ModelProfileId::parse(id)?;
        }
        let input = serde_json::to_string(value).map_err(|_| Error::InvalidInput)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<String> =
            sqlx::query_scalar("SELECT input_json FROM money_policy_receipts WHERE command_id=?")
                .bind(command)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == input {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let old = Self::money_policy_in(&mut tx, &value.world_id).await?;
        if old.revision != value.revision {
            return Err(Error::Conflict);
        }
        let next = if old.mode == value.mode && old.revision > 0 {
            old.revision
        } else {
            old.revision.checked_add(1).ok_or(Error::Overflow)?
        };
        if old.mode != value.mode {
            Self::check_guard(&mut tx).await?;
            // Opt-out is never an escape from a monetary hold, debt or negative balance.
            let unresolved:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE d.unit='money' AND r.state IN ('Held','Unknown')) OR EXISTS(SELECT 1 FROM executions WHERE transport_status IN ('NotSent','SendIntentRecorded'))").fetch_one(&mut *tx).await.map_err(storage)?;
            if unresolved {
                return Err(Error::AccountingReviewRequired);
            }
            let money: Vec<String> = sqlx::query_scalar(
                "SELECT account_id FROM budget_account_definitions WHERE unit='money'",
            )
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
            for id in money {
                if Self::current_period_in(&mut tx, &id)
                    .await?
                    .balance
                    .available()?
                    < 0
                    || Self::unpaid_debt_in(&mut tx, &id).await? > 0
                {
                    return Err(Error::AccountingReviewRequired);
                }
            }
            if value.mode == "Protected" {
                Self::catch_up_uncapped_in(&mut tx, &value.world_id, now).await?;
            }
        }
        sqlx::query("INSERT INTO money_policies VALUES(?,?,?) ON CONFLICT(world_id) DO UPDATE SET mode=excluded.mode,revision=excluded.revision").bind(&value.world_id).bind(&value.mode).bind(next).execute(&mut *tx).await.map_err(storage)?;
        if value.mode == "Uncapped" {
            if let Some(id) = &value.profile_id {
                let p = profile_in(&mut tx, id).await?;
                let cr: i64 = sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
                    .bind(&p.connection_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
                let contract = latest_contract_revision_in(&mut tx, id).await?;
                if value.profile_revision != Some(p.revision)
                    || value.connection_revision != Some(cr)
                    || value.contract_revision != Some(contract)
                {
                    return Err(Error::StaleBudgetSnapshot);
                }
                if contract <= 0 {
                    return Err(Error::GateClosed);
                }
                sqlx::query("INSERT INTO uncapped_consents VALUES(?,?,?,?,?,?,?) ON CONFLICT(world_id,profile_id) DO UPDATE SET policy_revision=excluded.policy_revision,profile_revision=excluded.profile_revision,connection_revision=excluded.connection_revision,contract_revision=excluded.contract_revision,confirmed_ms=excluded.confirmed_ms").bind(&value.world_id).bind(id).bind(next).bind(p.revision).bind(cr).bind(contract).bind(now).execute(&mut *tx).await.map_err(storage)?;
            }
        }
        sqlx::query("INSERT INTO money_policy_receipts VALUES(?,?)")
            .bind(command)
            .bind(input)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub(crate) async fn catch_up_uncapped_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        now: i64,
    ) -> Result<(), Error> {
        let ids:Vec<String>=sqlx::query_scalar("SELECT account_id FROM budget_account_definitions WHERE active=1 AND ((owner_kind='app' AND scope IN ('app_daily','app_monthly')) OR (world_id=? AND owner_kind='world' AND scope IN ('world_daily','world_monthly')))").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
        if ids.len() != 4 {
            return Err(Error::GateClosed);
        }
        for id in ids {
            let current = Self::current_period_in(tx, &id).await?;
            let window = current.window.ok_or(Error::GateClosed)?;
            if !window.contains(now) {
                return Err(Error::StaleBudgetSnapshot);
            }
            let app: bool = sqlx::query_scalar(
                "SELECT owner_kind='app' FROM budget_account_definitions WHERE account_id=?",
            )
            .bind(&id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            let missing:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_execution_bindings b JOIN executions e ON e.id=b.execution_id WHERE json_extract(b.snapshot_json,'$.money_policy.mode')='Uncapped' AND json_extract(b.snapshot_json,'$.validated_at_ms')>=? AND json_extract(b.snapshot_json,'$.validated_at_ms')<? AND (? OR json_extract(b.snapshot_json,'$.world_id')=?) AND e.transport_status NOT IN ('NotSent','CancelledBeforeSend') AND NOT EXISTS(SELECT 1 FROM fee_facts f WHERE f.execution_id=b.execution_id))").bind(window.start_ms()).bind(window.end_ms()).bind(app).bind(world).fetch_one(&mut **tx).await.map_err(storage)?;
            if missing {
                return Err(Error::AccountingReviewRequired);
            }
            let facts=sqlx::query("SELECT f.execution_id,f.amount_nano_usd,f.source FROM fee_facts f WHERE f.protection='Uncapped' AND (? OR f.world_id=?) AND f.occurred_ms>=? AND f.occurred_ms<? AND f.revision=(SELECT max(n.revision) FROM fee_facts n WHERE n.execution_id=f.execution_id) AND NOT EXISTS(SELECT 1 FROM money_policy_catchups c WHERE c.execution_id=f.execution_id AND c.account_id=?)").bind(app).bind(world).bind(window.start_ms()).bind(window.end_ms()).bind(&id).fetch_all(&mut **tx).await.map_err(storage)?;
            for fact in facts {
                if fact.get::<String, _>(2) == "Estimated" {
                    return Err(Error::AccountingReviewRequired);
                }
                let amount: Option<i64> = fact.get(1);
                let amount = amount.ok_or(Error::AccountingReviewRequired)?;
                if amount
                    > Self::current_period_in(tx, &id)
                        .await?
                        .balance
                        .available()?
                {
                    return Err(Error::BudgetInsufficient);
                }
                let execution: String = fact.get(0);
                sqlx::query("INSERT INTO money_policy_catchups VALUES(?,?,?,?)")
                    .bind(&execution)
                    .bind(&id)
                    .bind(current.sequence)
                    .bind(amount)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
                // Attach a zero-held historical constraint to the original execution.
                // Canonical settlement now owns later corrections and period debt too.
                sqlx::query("INSERT INTO reservations VALUES(?,?,0,0,0,0,'Held')")
                    .bind(&execution)
                    .bind(&id)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
                let revision: i64 =
                    sqlx::query_scalar("SELECT max(revision) FROM fee_facts WHERE execution_id=?")
                        .bind(&execution)
                        .fetch_one(&mut **tx)
                        .await
                        .map_err(storage)?;
                Self::settle_in(tx, &execution, &id, revision, amount).await?;
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod migration_tests {
    use super::*;
    use crate::budget_definitions::BudgetDefinition;
    use crate::budget_management::{ActivityBudgetDto, GlobalBudgetDto};
    use mederium_domain::budget::*;
    #[tokio::test]
    async fn upgrade_preserves_legacy_money_activity_unknown_hold_and_protected_caps() {
        let path = std::env::temp_dir().join(format!(
            "mederium-budget-migration-{}.db",
            uuid::Uuid::new_v4()
        ));
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true)
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        sqlx::query("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT").execute(&pool).await.unwrap();
        for (i, source) in crate::storage::MIGRATIONS.into_iter().take(35).enumerate() {
            sqlx::raw_sql(source).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO schema_migrations VALUES(?,?)")
                .bind((i + 1) as i64)
                .bind(source)
                .execute(&pool)
                .await
                .unwrap();
        }
        let old = SqliteStore { pool };
        old.load_samples().await.unwrap();
        let catalog = old.catalog().await.unwrap();
        let world = catalog.world.as_ref().unwrap().id.clone();
        let agent = catalog.agents[0].id.clone();
        let mut ids = Vec::new();
        for scope in [
            BudgetScope::Activity,
            BudgetScope::AppDaily,
            BudgetScope::AppMonthly,
            BudgetScope::WorldDaily,
            BudgetScope::WorldMonthly,
        ] {
            let id = uuid::Uuid::new_v4().to_string();
            let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
            if scope == BudgetScope::Activity {
                // Historical schema35 input, not a product creation path.
                sqlx::query("INSERT INTO budget_accounts VALUES(?,50,50,0,0,1)")
                    .bind(&id)
                    .execute(&old.pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO budget_account_definitions(account_id,scope,unit,refill,owner_kind,timezone,world_id,agent_id,revision,active) VALUES(?,'activity','money','manual','agent','UTC',?,?,1,1)").bind(&id).bind(&world).bind(&agent).execute(&old.pool).await.unwrap();
                sqlx::query("INSERT INTO budget_period_calendars VALUES(?,1,'UTC')")
                    .bind(&id)
                    .execute(&old.pool)
                    .await
                    .unwrap();
                ids.push(id);
                continue;
            }
            old.create_budget_account(
                &BudgetDefinition {
                    id: id.clone(),
                    owner_kind: if scope == BudgetScope::Activity {
                        BudgetOwnerKind::Agent
                    } else if app {
                        BudgetOwnerKind::App
                    } else {
                        BudgetOwnerKind::World
                    },
                    world_id: (!app).then(|| world.clone()),
                    agent_id: (scope == BudgetScope::Activity).then(|| agent.clone()),
                    timezone: "UTC".into(),
                    spec: BudgetAccountSpec {
                        scope,
                        unit: BudgetUnit::MoneyNanoUsd,
                        capacity: 50,
                        refill: match scope {
                            BudgetScope::Activity => RefillKind::Manual,
                            BudgetScope::AppDaily | BudgetScope::WorldDaily => RefillKind::Daily,
                            _ => RefillKind::Monthly,
                        },
                    },
                },
                0,
            )
            .await
            .unwrap();
            ids.push(id);
        }
        let activity = ActivityBudgetDto {
            id: agent.clone(),
            account_id: ids[0].clone(),
            unit: "money".into(),
            refill: "manual".into(),
            capacity: "0.00000005".into(),
            timezone: "UTC".into(),
            new_account: false,
            revision: 1,
        };
        sqlx::query("INSERT INTO budget_activity_settings VALUES(?,?,1,?)")
            .bind(&agent)
            .bind(&ids[0])
            .bind(serde_json::to_string(&activity).unwrap())
            .execute(&old.pool)
            .await
            .unwrap();
        let global = GlobalBudgetDto {
            id: world.clone(),
            app_daily_id: ids[1].clone(),
            app_monthly_id: ids[2].clone(),
            world_daily_id: ids[3].clone(),
            world_monthly_id: ids[4].clone(),
            app_daily: "0.00000005".into(),
            app_monthly: "0.00000005".into(),
            world_daily: "0.00000005".into(),
            world_monthly: "0.00000005".into(),
            linked: true,
            apply_current: false,
            timezone: "UTC".into(),
            revision: 1,
        };
        sqlx::query("INSERT INTO budget_global_settings VALUES(1,?,1,1,?,?,?,?,?)")
            .bind(&world)
            .bind(&ids[1])
            .bind(&ids[2])
            .bind(&ids[3])
            .bind(&ids[4])
            .bind(serde_json::to_string(&global).unwrap())
            .execute(&old.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO executions(id,transport_status) VALUES('legacy-unknown','Interrupted')",
        )
        .execute(&old.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO reservations VALUES('legacy-unknown',?,3,3,0,0,'Unknown')")
            .bind(&ids[0])
            .execute(&old.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE budget_accounts SET held=3,revision=revision+1 WHERE id=?")
            .bind(&ids[0])
            .execute(&old.pool)
            .await
            .unwrap();
        old.pool.close().await;
        let upgraded = SqliteStore::open(&path).await.unwrap();
        assert_eq!(
            upgraded.money_policy(&world).await.unwrap().mode,
            "Protected"
        );
        assert_eq!(
            upgraded
                .activity_budget_settings(&agent)
                .await
                .unwrap()
                .unwrap()
                .unit,
            "money"
        );
        assert_eq!(upgraded.balance(&ids[0]).await.unwrap(), (50, 0, 3));
        assert_eq!(
            upgraded
                .reservation_state("legacy-unknown", &ids[0])
                .await
                .unwrap(),
            "Unknown"
        );
        assert_eq!(
            serde_json::to_value(upgraded.catalog().await.unwrap()).unwrap(),
            serde_json::to_value(catalog).unwrap()
        );
        assert_eq!(
            upgraded
                .global_budget_settings(&world)
                .await
                .unwrap()
                .unwrap(),
            global
        );
        assert_eq!(activity.normalize(), Err(Error::InvalidInput));
        upgraded.pool.close().await;
        std::fs::remove_file(path).unwrap();
    }
}
