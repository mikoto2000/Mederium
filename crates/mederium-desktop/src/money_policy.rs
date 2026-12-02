//! Remaining private helpers for the retiring fixed-budget graph.
//! Current G2 admission, token caps and Unknown protection live in resource_ledger.
use crate::storage::SqliteStore;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PolicyBinding {
    pub mode: String,
    pub revision: i64,
}
impl SqliteStore {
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
