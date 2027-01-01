use super::*;
use crate::resource_ledger::{ResourceConnectionIssue, ResourceLedger};
use serde::{Deserializer, Serializer};
use sqlx::Row;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    pub period_id: String,
    pub capacity: i64,
    pub consumed: i64,
    pub held: i64,
    pub available: i64,
    pub guarded: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UseView {
    pub operation_id: String,
    pub world_id: String,
    pub place_id: Option<String>,
    pub period_id: String,
    pub purpose: String,
    pub connection_name: String,
    pub model: String,
    pub upper: i64,
    #[serde(serialize_with = "serialize_known_usage")]
    pub known: Option<i64>,
    pub usage_revision: i64,
    pub accounted: i64,
    pub communication: String,
    pub settlement: String,
    pub overrun: bool,
    pub overrun_cleared: bool,
    pub coverage: Vec<reports::Position>,
    pub used_ms: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePage {
    pub rows: Vec<UseView>,
    pub next_before_id: Option<String>,
}

fn usage_view(row: sqlx::sqlite::SqliteRow) -> Result<UseView, Error> {
    Ok(UseView {
        operation_id: row.get("id"),
        world_id: row.get("world_id"),
        place_id: row.get("place_id"),
        period_id: row.get("period_id"),
        purpose: row.get("purpose"),
        connection_name: row.get("connection_name"),
        model: row.get("model"),
        upper: row.get("upper"),
        known: row.get("known"),
        usage_revision: row.get("usage_revision"),
        accounted: row.get("accounted"),
        communication: row.get("communication"),
        settlement: row.get("settlement"),
        overrun: row.get("overrun"),
        overrun_cleared: row.get("overrun_cleared"),
        coverage: serde_json::from_str(row.get("coverage")).map_err(|_| Error::Storage)?,
        used_ms: row.get("used_ms"),
    })
}

// The renderer returns the previous known quantity when approving a correction.
fn serialize_known_usage<S: Serializer>(
    known: &Option<i64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    known
        .map(|quantity| quantity.to_string())
        .serialize(serializer)
}

fn deserialize_known_usage<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<i64>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|value| {
            let quantity = value.parse::<i64>().map_err(serde::de::Error::custom)?;
            if quantity < 0 || value != quantity.to_string() {
                return Err(serde::de::Error::custom(
                    "expected a nonnegative decimal quantity",
                ));
            }
            Ok(quantity)
        })
        .transpose()
}

const GUARDED: &str = "Claimed";

pub(crate) async fn budget_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
) -> Result<Option<BudgetView>, Error> {
    sqlx::query_as::<_, (String, i64, i64, i64, bool)>(
        "SELECT p.id,p.capacity,p.consumed,p.held,EXISTS(
           SELECT 1 FROM companion_executions e WHERE e.world_id=p.world_id
           AND (e.settlement='Held' OR (e.overrun=1 AND e.overrun_cleared=0))
         ) FROM companion_periods p
         WHERE p.world_id=? AND p.closed=0",
    )
    .bind(world)
    .fetch_optional(&mut **tx)
    .await
    .map(|r| {
        r.map(
            |(period_id, capacity, consumed, held, guarded)| BudgetView {
                period_id,
                capacity,
                consumed,
                held,
                available: if guarded {
                    0
                } else {
                    capacity
                        .saturating_sub(consumed)
                        .saturating_sub(held)
                        .max(0)
                },
                guarded,
            },
        )
    })
    .map_err(storage)
}

/// Issue #340: a world without a companion budget period gets an open period
/// at first use so usage can still be attributed. A budget capacity is no
/// longer required to send; capacity 0 keeps historical accounting shapes valid.
pub(crate) async fn ensure_budget_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    now: i64,
) -> Result<BudgetView, Error> {
    if let Some(view) = budget_in(tx, world).await? {
        return Ok(view);
    }
    if now < 0 {
        return Err(Error::InvalidInput);
    }
    sqlx::query("INSERT INTO companion_periods(id,world_id,capacity,starts_ms) VALUES(?,?,0,?)")
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(world)
        .bind(now)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    budget_in(tx, world).await?.ok_or(Error::InvariantViolation)
}

impl Generation2Store {
    pub async fn companion_budget(&self, world: &str) -> Result<Option<BudgetView>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        ensure_target(
            &mut tx,
            &Target {
                world_id: world.into(),
                place_id: None,
            },
        )
        .await?;
        budget_in(&mut tx, world).await
    }

    pub(crate) async fn new_companion_period(
        &self,
        world: &str,
        expected: Option<&str>,
        capacity: i64,
        id: uuid::Uuid,
        now: i64,
    ) -> Result<BudgetView, Error> {
        if !(0..=1_000_000_000_000).contains(&capacity) || now < 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        ensure_target(
            &mut tx,
            &Target {
                world_id: world.into(),
                place_id: None,
            },
        )
        .await?;
        let current = budget_in(&mut tx, world).await?;
        if current.as_ref().map(|p| p.period_id.as_str()) != expected {
            return Err(Error::StaleBudgetSnapshot);
        }
        sqlx::query("UPDATE companion_periods SET closed=1 WHERE world_id=? AND closed=0")
            .bind(world)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "INSERT INTO companion_periods(id,world_id,capacity,starts_ms) VALUES(?,?,?,?)",
        )
        .bind(id.to_string())
        .bind(world)
        .bind(capacity)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let view = budget_in(&mut tx, world)
            .await?
            .ok_or(Error::InvariantViolation)?;
        tx.commit().await.map_err(storage)?;
        Ok(view)
    }

    pub async fn companion_usage(&self, world: &str) -> Result<Vec<UseView>, Error> {
        WorldId::parse(world)?;
        let rows = sqlx::query(
            "SELECT id,world_id,place_id,period_id,purpose,connection_name,model,
                    upper,known,usage_revision,accounted,communication,settlement,overrun,overrun_cleared,coverage,used_ms
             FROM companion_executions WHERE world_id=? ORDER BY used_ms DESC,id DESC LIMIT 100",
        )
        .bind(world)
        .fetch_all(&self.resources().pool)
        .await
        .map_err(storage)?;
        rows.into_iter().map(usage_view).collect()
    }

    pub async fn companion_usage_page(
        &self,
        world: &str,
        period_id: Option<&str>,
        before_id: Option<&str>,
    ) -> Result<UsagePage, Error> {
        const PAGE_SIZE: usize = 20;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        ensure_target(
            &mut tx,
            &Target {
                world_id: world.into(),
                place_id: None,
            },
        )
        .await?;
        if let Some(period) = period_id {
            let owns_period: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM companion_periods WHERE world_id=? AND id=?)",
            )
            .bind(world)
            .bind(period)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if !owns_period {
                return Err(Error::InvalidInput);
            }
        }
        let before_ms: Option<i64> = if let Some(id) = before_id {
            // The cursor carries only an ID. Read its immutable ordering key
            // inside the same snapshot, with the same ownership constraints.
            Some(
                sqlx::query_scalar(
                    "SELECT used_ms FROM companion_executions
                     WHERE world_id=?1 AND id=?2 AND (?3 IS NULL OR period_id=?3)",
                )
                .bind(world)
                .bind(id)
                .bind(period_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .ok_or(Error::InvalidInput)?,
            )
        } else {
            None
        };
        let mut rows = sqlx::query(
            "SELECT id,world_id,place_id,period_id,purpose,connection_name,model,
                    upper,known,usage_revision,accounted,communication,settlement,overrun,overrun_cleared,coverage,used_ms
             FROM companion_executions
             WHERE world_id=?1 AND (?2 IS NULL OR period_id=?2)
               AND (?3 IS NULL OR (used_ms,id)<(?3,?4))
             ORDER BY used_ms DESC,id DESC LIMIT ?5",
        )
        .bind(world)
        .bind(period_id)
        .bind(before_ms)
        .bind(before_id)
        .bind(PAGE_SIZE as i64 + 1)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let next_before_id = if rows.len() > PAGE_SIZE {
            rows.truncate(PAGE_SIZE);
            rows.last().map(|row| row.get("id"))
        } else {
            None
        };
        let rows = rows.into_iter().map(usage_view).collect::<Result<_, _>>()?;
        tx.commit().await.map_err(storage)?;
        Ok(UsagePage {
            rows,
            next_before_id,
        })
    }
}

pub(super) async fn check_model_contract_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    model: &crate::resource_model::LoadedTokenModel,
) -> Result<(), Error> {
    let stale: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM companion_stale_contracts
         WHERE world_id=? AND profile_id=? AND connection_id=? AND model=? AND through_revision>=?)",
    )
    .bind(world)
    .bind(&model.profile().id)
    .bind(&model.connection().id)
    .bind(&model.profile().model_id)
    .bind(model.contract().revision())
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if stale {
        return Err(Error::ModelContractChanged);
    }
    Ok(())
}

pub(crate) struct ClaimRecord<'a> {
    pub id: &'a str,
    pub target: &'a Target,
    pub period: &'a str,
    pub purpose: &'a str,
    pub model: &'a crate::resource_ledger::NativeRequestFacts,
    pub upper: i64,
    pub now: i64,
    pub coverage: &'a [reports::Position],
}

/// The writer transaction checks current authorization and writes the hold and
/// the single durable claim before the first possible wire poll.
pub(crate) async fn admit(
    tx: &mut Transaction<'_, Sqlite>,
    claim: ClaimRecord<'_>,
) -> Result<(), Error> {
    let budget = ensure_budget_in(tx, &claim.target.world_id, claim.now).await?;
    if budget.period_id != claim.period {
        return Err(Error::StaleBudgetSnapshot);
    }
    if budget.guarded {
        return Err(Error::AccountingReviewRequired);
    }
    // Issue #340: the companion budget capacity no longer blocks claiming.
    let _ = claim.upper;
    let cancelled: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM companion_cancelled WHERE id=?)")
            .bind(claim.id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if cancelled {
        return Err(Error::GateClosed);
    }
    let sent: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM companion_executions WHERE id=?)")
            .bind(claim.id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if sent {
        return Err(Error::AlreadySent);
    }
    sqlx::query("UPDATE companion_periods SET held=held+? WHERE id=?")
        .bind(claim.upper)
        .bind(claim.period)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query(
        "INSERT INTO companion_executions(id,world_id,place_id,period_id,purpose,connection_id,
           connection_name,profile_id,model,contract_revision,upper,used_ms,coverage)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(claim.id)
    .bind(&claim.target.world_id)
    .bind(&claim.target.place_id)
    .bind(claim.period)
    .bind(claim.purpose)
    .bind(&claim.model.connection_id)
    .bind(&claim.model.connection_name)
    .bind(&claim.model.profile_id)
    .bind(&claim.model.model_id)
    .bind(claim.model.contract_revision)
    .bind(claim.upper)
    .bind(claim.now)
    .bind(serde_json::to_string(claim.coverage).map_err(|_| Error::Storage)?)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

pub(crate) async fn record(
    ledger: &ResourceLedger,
    id: &str,
    communication: &str,
    result: &str,
    usage: Option<i64>,
    issue: Option<ResourceConnectionIssue>,
) -> Result<(), Error> {
    let mut tx = ledger
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(storage)?;
    let update = sqlx::query(
        "UPDATE companion_executions SET communication=?,result=?,known=?,reported=?
         WHERE id=? AND communication=? AND (?<>'NotDispatched' OR http_status IS NULL)",
    )
    .bind(communication)
    .bind(result)
    .bind(usage)
    .bind(usage)
    .bind(id)
    .bind(GUARDED)
    .bind(communication)
    .execute(&mut *tx)
    .await
    .map_err(storage)?;
    if update.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    if let Some(issue) = issue {
        ResourceLedger::quarantine_companion_in(&mut tx, id, issue).await?;
    }
    tx.commit().await.map_err(storage)
}

pub(crate) async fn settle(ledger: &ResourceLedger, id: &str) -> Result<bool, Error> {
    let mut tx = ledger
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(storage)?;
    let overrun = settle_in(&mut tx, id).await?;
    tx.commit().await.map_err(storage)?;
    Ok(overrun)
}

async fn settle_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<bool, Error> {
    let (period, upper, usage, accounted, state, overrun): (String, i64, Option<i64>, i64, String, bool) =
        sqlx::query_as("SELECT period_id,upper,known,accounted,settlement,overrun FROM companion_executions WHERE id=?")
        .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    let usage = usage.ok_or(Error::AccountingReviewRequired)?;
    if state == "Settled" && usage == accounted {
        return Ok(overrun);
    }
    let (consumed, held): (i64, i64) =
        sqlx::query_as("SELECT consumed,held FROM companion_periods WHERE id=?")
            .bind(&period)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let next = mederium_domain::settlement(
        consumed,
        held,
        if state == "Held" { upper } else { 0 },
        accounted,
        usage,
    )?;
    sqlx::query("UPDATE companion_periods SET consumed=?,held=? WHERE id=?")
        .bind(next.consumed)
        .bind(next.held)
        .bind(&period)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    if usage > upper && usage > accounted {
        sqlx::query(
            "INSERT INTO companion_stale_contracts(world_id,profile_id,connection_id,model,through_revision)
             SELECT e.world_id,p.id,e.connection_id,e.model,max(v.revision)
             FROM companion_executions e
             JOIN active_model_profiles p ON p.connection_id=e.connection_id AND p.data->>'modelId'=e.model
             JOIN resource_token_model_versions v ON v.profile_id=p.id
             WHERE e.id=?
             GROUP BY e.world_id,p.id,e.connection_id,e.model
             ON CONFLICT(world_id,profile_id,connection_id,model) DO UPDATE
             SET through_revision=max(companion_stale_contracts.through_revision,excluded.through_revision)",
        )
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }
    let overrun = overrun || usage > upper;
    sqlx::query(
        "UPDATE companion_executions SET accounted=?1,settlement='Settled',overrun=?2,
         overrun_cleared=CASE WHEN ?1>upper AND ?1>accounted THEN 0 ELSE overrun_cleared END,
         recovery_profile_id=CASE WHEN ?1>upper AND ?1>accounted THEN NULL ELSE recovery_profile_id END,
         recovery_contract_revision=CASE WHEN ?1>upper AND ?1>accounted THEN NULL ELSE recovery_contract_revision END
         WHERE id=?3",
    )
    .bind(usage)
    .bind(overrun)
    .bind(id)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(overrun)
}

pub(crate) async fn recover(ledger: &ResourceLedger) -> Result<(), Error> {
    let mut tx = ledger
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(storage)?;
    let interrupted: Vec<String> = sqlx::query_scalar(
        "UPDATE companion_executions SET communication='Interrupted',result='Unavailable'
         WHERE communication='Claimed' RETURNING id",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;
    for id in interrupted {
        ResourceLedger::quarantine_companion_in(
            &mut tx,
            &id,
            ResourceConnectionIssue::RecoveredUnknown,
        )
        .await?;
    }
    let known: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM companion_executions WHERE known IS NOT NULL AND settlement='Held'",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;
    for id in known {
        match settle_in(&mut tx, &id).await {
            Ok(_) => {}
            // The checked addition fails before settlement writes. The saved
            // quantity and hold stay available for an explicit correction.
            Err(Error::Overflow) => continue,
            Err(error) => return Err(error),
        }
    }
    tx.commit().await.map_err(storage)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Correction {
    pub world_id: String,
    pub operation_id: String,
    pub approval_id: String,
    #[serde(default, deserialize_with = "deserialize_known_usage")]
    pub previously_known: Option<i64>,
    pub previous_revision: i64,
    pub confirmed_total: i64,
    pub provider_ended: bool,
}

impl Generation2Store {
    pub async fn correct_companion_usage(&self, review: Correction) -> Result<(), Error> {
        if !review.provider_ended || !(0..=1_000_000_000_000).contains(&review.confirmed_total) {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let approval =
            uuid::Uuid::parse_str(&review.approval_id).map_err(|_| Error::InvalidInput)?;
        if approval.to_string() != review.approval_id || approval.is_nil() {
            return Err(Error::InvalidInput);
        }
        let previous: Option<(String, String, Option<i64>, i64, i64)> = sqlx::query_as(
            "SELECT e.world_id,c.execution_id,c.previous_total,c.previous_revision,c.total
             FROM companion_usage_corrections c JOIN companion_executions e ON e.id=c.execution_id
             WHERE c.approval_id=?",
        )
        .bind(&review.approval_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some(previous) = previous {
            return if previous
                == (
                    review.world_id,
                    review.operation_id,
                    review.previously_known,
                    review.previous_revision,
                    review.confirmed_total,
                ) {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let (known, revision, communication, settlement): (Option<i64>, i64, String, String) = sqlx::query_as(
            "SELECT known,usage_revision,communication,settlement FROM companion_executions WHERE world_id=? AND id=?",
        )
        .bind(&review.world_id).bind(&review.operation_id)
        .fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
        if !matches!(communication.as_str(), "Interrupted" | "Response") {
            return Err(Error::GateClosed);
        }
        if known != review.previously_known || revision != review.previous_revision {
            return Err(Error::StaleBudgetSnapshot);
        }
        if known == Some(review.confirmed_total) && settlement == "Settled" {
            return Ok(());
        }
        if known != Some(review.confirmed_total) {
            sqlx::query(
                "INSERT INTO companion_usage_corrections(approval_id,execution_id,previous_total,previous_revision,total,source)
                 VALUES(?,?,?,?,?,'ProviderStatement')",
            )
            .bind(&review.approval_id)
            .bind(&review.operation_id)
            .bind(known)
            .bind(revision)
            .bind(review.confirmed_total)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            sqlx::query("UPDATE companion_executions SET known=?,usage_revision=usage_revision+1 WHERE id=?")
                .bind(review.confirmed_total)
                .bind(&review.operation_id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        settle_in(&mut tx, &review.operation_id).await?;
        tx.commit().await.map_err(storage)
    }

    pub async fn repair_companion_usage(&self, world: &str, operation: &str) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let found: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM companion_executions WHERE world_id=? AND id=? AND known IS NOT NULL)")
            .bind(world).bind(operation).fetch_one(&mut *tx).await.map_err(storage)?;
        if !found {
            return Err(Error::InvalidInput);
        }
        settle_in(&mut tx, operation).await?;
        tx.commit().await.map_err(storage)
    }

    pub async fn acknowledge_companion_overrun(
        &self,
        world: &str,
        operation: &str,
    ) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let (profile, connection, model_id, revision): (Option<String>, String, String, Option<i64>) = sqlx::query_as(
            "SELECT CASE WHEN recovery_profile_id=profile_id OR NOT EXISTS(
                 SELECT 1 FROM active_model_profiles p WHERE p.id=companion_executions.profile_id
             ) THEN recovery_profile_id END, connection_id,model,recovery_contract_revision
             FROM companion_executions
             WHERE world_id=?1 AND id=?2 AND settlement='Settled' AND overrun=1 AND overrun_cleared=0
             AND NOT EXISTS(SELECT 1 FROM companion_executions e WHERE e.world_id=?1 AND e.settlement='Held')",
        )
        .bind(world).bind(operation).fetch_optional(&mut *tx).await.map_err(storage)?
        .ok_or(Error::AccountingReviewRequired)?;
        let profile = profile.ok_or(Error::ModelContractChanged)?;
        let updated = crate::resource_model::load_in(&mut tx, &profile).await?;
        if updated.connection().id != connection
            || updated.profile().model_id != model_id
            || Some(updated.contract().revision()) != revision
        {
            return Err(Error::ModelContractChanged);
        }
        check_model_contract_in(&mut tx, world, &updated).await?;
        sqlx::query("UPDATE companion_executions SET overrun_cleared=1 WHERE id=?")
            .bind(operation)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}
