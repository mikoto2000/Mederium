//! Explicit finite token-only Memory recovery; approval is not execution.
use super::*;
use crate::{
    dispatch_permit::{DispatchPermit, SignalPermit},
    generation2::Generation2Store,
    resource_ledger::ResourceClockSession,
};
use mederium_domain::budget::ClockReading;
use sqlx::{Row, Sqlite, Transaction};
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceMemoryRecoveryReview {
    pub review_id: String,
    pub job_id: String,
    pub agent_id: String,
    pub choice: MemoryRecoveryChoice,
    pub max_generations: u16,
    pub max_metadata_requests: u16,
    pub max_tokens: String,
    pub connection_name: String,
    pub model_id: String,
    pub model_name: String,
    pub expires_at_ms: i64,
}
pub struct PreparedResourceMemoryRecovery {
    owner: uuid::Uuid,
    signal: SignalPermit,
    view: ResourceMemoryRecoveryReview,
}
impl PreparedResourceMemoryRecovery {
    pub fn review(&self) -> &ResourceMemoryRecoveryReview {
        &self.view
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceMemoryRecoveryReceipt {
    pub review_id: String,
    pub job_id: String,
    pub generation: i64,
}
pub struct ApprovedResourceMemoryRecovery {
    pub receipt: ResourceMemoryRecoveryReceipt,
    pub grant: Option<ResourceMemoryRecoveryGrant>,
}
/// Native owner/session capability. No Clone, Debug, Deserialize or HTTP API.
pub struct ResourceMemoryRecoveryGrant {
    owner: uuid::Uuid,
    signal: SignalPermit,
    review: String,
}
async fn stopped(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
    let ready:bool=sqlx::query_scalar("SELECT lifecycle IN ('Paused','Stopped') AND run_intent=0 AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL) FROM checkpoint WHERE singleton=1").fetch_one(&mut **tx).await.map_err(storage)?;
    if ready {
        Ok(())
    } else {
        Err(Error::GateClosed)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum RecoveryAction {
    Continue,
    Reevaluate,
}
impl RecoveryAction {
    fn name(self) -> &'static str {
        match self {
            Self::Continue => "Continue",
            Self::Reevaluate => "Reevaluate",
        }
    }
    fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "Continue" => Ok(Self::Continue),
            "Reevaluate" => Ok(Self::Reevaluate),
            _ => Err(Error::Storage),
        }
    }
}
async fn fingerprint_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    source: &str,
    action: RecoveryAction,
) -> Result<String, Error> {
    let state: (i64, String, i64, Option<String>, String) = sqlx::query_as(
        "SELECT generation,status,started_steps,failure,snapshot_hash FROM memory_jobs WHERE id=?",
    )
    .bind(&job.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    // Re-evaluation never adopts the old DAG. Inspect only bounded metadata,
    // so an oversized abandoned job cannot prevent an explicit fresh snapshot.
    let head: (i64, i64) =
        sqlx::query_as("SELECT revision,compacted_through FROM memory_heads WHERE agent_id=?")
            .bind(&job.agent_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if action == RecoveryAction::Continue && head.0 != job.expected_head_revision {
        return Err(Error::Conflict);
    }
    let frontier = if action == RecoveryAction::Reevaluate {
        let metadata: Option<(i64, i64)> = sqlx::query_as(
            "SELECT revision,length(CAST(nodes_json AS BLOB)) FROM memory_frontiers WHERE job_id=?",
        )
        .bind(&job.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        serde_json::to_value(metadata).map_err(|_| Error::Storage)?
    } else {
        let current: Option<(i64, String)> =
            sqlx::query_as("SELECT revision,nodes_json FROM memory_frontiers WHERE job_id=?")
                .bind(&job.id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        serde_json::to_value(current).map_err(|_| Error::Storage)?
    };
    let steps:Vec<(String,i64,String,Option<String>)>=sqlx::query_as("SELECT id,generation,status,selected_execution_id FROM memory_steps WHERE job_id=? ORDER BY ordinal").bind(&job.id).fetch_all(&mut **tx).await.map_err(storage)?;
    let sources = if action == RecoveryAction::Reevaluate {
        let metadata: (i64,i64,Option<i64>) = sqlx::query_as("SELECT count(*),COALESCE(sum(length(CAST(text AS BLOB))),0),max(ordinal) FROM memory_sources WHERE job_id=?")
            .bind(&job.id).fetch_one(&mut **tx).await.map_err(storage)?;
        serde_json::to_value(metadata).map_err(|_| Error::Storage)?
    } else {
        let verified: Vec<_> = job
            .sources
            .iter()
            .map(|s| (&s.id, &s.content_hash, hash(&s.text)))
            .collect();
        serde_json::to_value(verified).map_err(|_| Error::Storage)?
    };
    Ok(hash(&serde_json::json!({"job":state,"source":source,"head":[head.0,head.1],"frontier":frontier,"steps":steps,"sources":sources}).to_string()))
}
async fn check_time(
    tx: &mut Transaction<'_, Sqlite>,
    row: &sqlx::sqlite::SqliteRow,
    clock: &ResourceClockSession,
    now: ClockReading,
) -> Result<(), Error> {
    let mono = i64::try_from(now.monotonic_ms).map_err(|_| Error::Overflow)?;
    if row.get::<String, _>("session_id") != clock.review_session()
        || mono < row.get::<i64, _>("created_mono")
        || mono >= row.get::<i64, _>("expires_mono")
        || crate::resource_ledger::ResourceLedger::recovery_clock_epoch_in(tx).await?
            != row.get::<i64, _>("clock_epoch")
    {
        Err(Error::GateClosed)
    } else {
        Ok(())
    }
}
async fn advance_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    command: &str,
    max_steps: u16,
    fingerprint: &str,
) -> Result<i64, Error> {
    let next = job.generation.checked_add(1).ok_or(Error::Overflow)?;
    let mut frontier = frontier::read_in(tx, job).await?;
    let old_frontier = serde_json::to_string(&frontier.nodes).map_err(|_| Error::Storage)?;
    // A received Unknown candidate remains preserved, but cannot be adopted as
    // known work or selected for cost-free postprocessing by this approval.
    let postprocess: Option<String> = sqlx::query_scalar(
        "SELECT s.id FROM memory_steps s
         JOIN memory_attempts a ON a.execution_id=s.selected_execution_id AND a.step_id=s.id
         JOIN memory_candidates c ON c.execution_id=a.execution_id
         JOIN resource_effective_usage u ON u.execution_id=c.execution_id
         WHERE s.job_id=? AND u.total IS NOT NULL
           AND NOT EXISTS (
             SELECT 1 FROM resource_required_accounts account
             WHERE account.execution_id=u.execution_id AND NOT EXISTS (
               SELECT 1 FROM resource_account_versions v WHERE v.execution_id=account.execution_id
                 AND v.account=account.account AND v.usage_revision=u.revision
             )
           )
           AND (
             (s.status='Prepared' AND a.state='Prepared')
             OR (s.status='ResultMissing' AND a.state='Rejected' AND a.failure=?
               AND EXISTS (
                 SELECT 1 FROM resource_memory_recovery_executions x
                 JOIN resource_memory_recovery_approvals p ON p.review_id=x.review_id
                 JOIN resource_memory_recovery_reviews q ON q.id=p.review_id
                 JOIN resource_memory_recovery_runs r ON r.review_id=q.id AND r.state='Finished'
                 JOIN resource_dispatch_claims d ON d.execution_id=x.execution_id
                 JOIN resource_generation_timings t ON t.execution_id=x.execution_id
                 JOIN resource_header_facts h ON h.execution_id=x.execution_id
                 JOIN resource_result_facts result ON result.execution_id=x.execution_id
                 JOIN resource_communication_facts comm ON comm.execution_id=x.execution_id
                 WHERE x.execution_id=a.execution_id AND x.step_id=s.id AND p.job_id=s.job_id
                   AND h.http_status BETWEEN 200 AND 299
                   AND result.status='Valid' AND comm.status='Response'
                   AND d.claimed_ms < json_extract(q.view_json,'$.expiresAtMs')
                   AND t.elapsed_ms >= json_extract(q.view_json,'$.expiresAtMs') - d.claimed_ms
               )
             )
           )
         ORDER BY s.ordinal LIMIT 1",
    )
    .bind(&job.id)
    .bind(MemoryFailure::SummaryValidationFailed.code())
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let started: i64 = sqlx::query_scalar("SELECT started_steps FROM memory_jobs WHERE id=?")
        .bind(&job.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let measured: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM memory_measurements WHERE job_id=? AND job_generation=?",
    )
    .bind(&job.id)
    .bind(job.generation)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query("INSERT INTO memory_generation_receipts(command_id,job_id,old_generation,new_generation,old_started_steps,old_measurements,max_steps,postprocess_step_id,old_frontier_json,fingerprint) VALUES(?,?,?,?,?,?,?,?,?,?)")
        .bind(command)
        .bind(&job.id)
        .bind(job.generation)
        .bind(next)
        .bind(started)
        .bind(measured)
        .bind(i64::from(max_steps))
        .bind(&postprocess)
        .bind(&old_frontier)
        .bind(fingerprint)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    for node in &mut frontier.nodes {
        node.depth = 0;
    }
    frontier::write_in(tx, &job.id, frontier.revision, &frontier.nodes).await?;
    if let Some(step) = &postprocess {
        // A legacy rejection is reopened only for postprocessing. Its original
        // execution, dispatch claim, recorded response and account rows remain.
        sqlx::query("UPDATE memory_attempts SET state='Prepared' WHERE state='Rejected' AND execution_id=(SELECT selected_execution_id FROM memory_steps WHERE id=?)")
            .bind(step).execute(&mut **tx).await.map_err(storage)?;
        sqlx::query("UPDATE memory_steps SET status='Prepared',frontier_revision=CASE WHEN frontier_revision IS NOT NULL THEN ? END WHERE id=?")
            .bind(frontier.revision.checked_add(1).ok_or(Error::Overflow)?).bind(step).execute(&mut **tx).await.map_err(storage)?;
    }
    sqlx::query("UPDATE memory_attempts SET state='ResultMissing',failure='MemoryResultMissing' WHERE state='Prepared' AND step_id IN (SELECT id FROM memory_steps WHERE job_id=? AND id IS NOT ?)").bind(&job.id).bind(&postprocess).execute(&mut **tx).await.map_err(storage)?;
    sqlx::query("UPDATE memory_steps SET status='ResultMissing' WHERE status='Prepared' AND job_id=? AND id IS NOT ?").bind(&job.id).bind(&postprocess).execute(&mut **tx).await.map_err(storage)?;
    let changed=sqlx::query("UPDATE memory_jobs SET generation=?,started_steps=0,status='Running',failure=NULL WHERE id=? AND generation=?").bind(next).bind(&job.id).bind(job.generation).execute(&mut **tx).await.map_err(storage)?.rows_affected();
    if changed != 1 {
        return Err(Error::Conflict);
    }
    Ok(next)
}
async fn check_recovery_version(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    action: RecoveryAction,
) -> Result<(), Error> {
    if job.require_current_summary_revision().is_ok() {
        return Ok(());
    }
    if action == RecoveryAction::Reevaluate {
        let migrated: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM memory_capacity_legacy_jobs WHERE job_id=?)",
        )
        .bind(&job.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if migrated {
            return Ok(());
        }
    }
    Err(Error::GateClosed)
}

impl Generation2Store {
    pub async fn prepare_resource_memory_recovery(
        &self,
        job_id: &str,
        choice: MemoryRecoveryChoice,
        signal: SignalPermit,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<PreparedResourceMemoryRecovery, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let (action, max) = match choice {
            MemoryRecoveryChoice::Continue { max_steps } if (1..=128).contains(&max_steps) => {
                (RecoveryAction::Continue, max_steps)
            }
            MemoryRecoveryChoice::Reevaluate => (RecoveryAction::Reevaluate, 8),
            _ => return Err(Error::InvalidInput),
        };
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        stopped(&mut tx).await?;
        let job =
            snapshot::load_job_in(&mut tx, job_id, action == RecoveryAction::Continue).await?;
        check_recovery_version(&mut tx, &job, action).await?;
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(job_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if matches!(status.as_str(), "Committed" | "Superseded") {
            return Err(Error::Conflict);
        }
        if action == RecoveryAction::Continue {
            steps::context_current(&mut tx, &job).await?;
        }
        let source =
            crate::resource_binding::recovery_model_source_in(&mut tx, &job.agent_id).await?;
        let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
            .bind(&job.agent_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let budget = self
            .resources()
            .recovery_budget_snapshot_in(&mut tx, &world, clock, now)
            .await?;
        let fingerprint = fingerprint_in(&mut tx, &job, &source.fingerprint, action).await?;
        let created = i64::try_from(now.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let tokens = i64::from(source.context_limit)
            .checked_mul(i64::from(max))
            .ok_or(Error::Overflow)?;
        let view = ResourceMemoryRecoveryReview {
            review_id: uuid::Uuid::new_v4().to_string(),
            job_id: job_id.into(),
            agent_id: job.agent_id,
            choice,
            max_generations: max,
            max_metadata_requests: 1024u16.checked_add(max).ok_or(Error::Overflow)?,
            max_tokens: tokens.to_string(),
            connection_name: source.connection_name,
            model_id: source.model_id,
            model_name: source.model_name,
            expires_at_ms: now.utc_ms.checked_add(300000).ok_or(Error::Overflow)?,
        };
        let epoch =
            crate::resource_ledger::ResourceLedger::recovery_clock_epoch_in(&mut tx).await?;
        sqlx::query(
            "INSERT INTO resource_memory_recovery_reviews VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&view.review_id)
        .bind(job_id)
        .bind(world)
        .bind(job.generation)
        .bind(action.name())
        .bind(source.fingerprint)
        .bind(fingerprint)
        .bind(budget.encoded)
        .bind(clock.review_session())
        .bind(epoch)
        .bind(created)
        .bind(expires)
        .bind(i64::from(max))
        .bind(i64::from(view.max_metadata_requests))
        .bind(tokens)
        .bind(serde_json::to_string(&view).map_err(|_| Error::Storage)?)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(PreparedResourceMemoryRecovery {
            owner: self.resources().owner_instance(),
            signal,
            view,
        })
    }
    pub async fn approve_resource_memory_recovery(
        &self,
        command: &str,
        prepared: &PreparedResourceMemoryRecovery,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<ApprovedResourceMemoryRecovery, Error> {
        uuid::Uuid::parse_str(command).map_err(|_| Error::InvalidInput)?;
        if prepared.owner != self.resources().owner_instance() {
            return Err(Error::GateClosed);
        }
        let semantic = serde_json::json!({"reviewId":prepared.view.review_id}).to_string();
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return if operation == "ApproveMemoryRecovery" && request == semantic {
                Ok(ApprovedResourceMemoryRecovery {
                    receipt: serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
                    grant: None,
                })
            } else {
                Err(Error::Conflict)
            };
        }
        if !prepared.signal.is_current() {
            return Err(Error::GateClosed);
        }
        stopped(&mut tx).await?;
        let row = sqlx::query("SELECT * FROM resource_memory_recovery_reviews WHERE id=?")
            .bind(&prepared.view.review_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        check_time(&mut tx, &row, clock, now).await?;
        let action = RecoveryAction::parse(&row.get::<String, _>("action"))?;
        let job = snapshot::load_job_in(
            &mut tx,
            &prepared.view.job_id,
            action == RecoveryAction::Continue,
        )
        .await?;
        check_recovery_version(&mut tx, &job, action).await?;
        if action == RecoveryAction::Continue {
            steps::context_current(&mut tx, &job).await?;
        }
        let source =
            crate::resource_binding::recovery_model_source_in(&mut tx, &job.agent_id).await?;
        let budget = self
            .resources()
            .recovery_budget_snapshot_in(&mut tx, &row.get::<String, _>("world_id"), clock, now)
            .await?;
        if budget.encoded != row.get::<String, _>("budget_snapshot")
            || fingerprint_in(&mut tx, &job, &source.fingerprint, action).await?
                != row.get::<String, _>("fingerprint")
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let next = match action {
            RecoveryAction::Continue => {
                advance_in(
                    &mut tx,
                    &job,
                    command,
                    prepared.view.max_generations,
                    &row.get::<String, _>("fingerprint"),
                )
                .await?;
                snapshot::job_in(&mut tx, &job.id).await?
            }
            RecoveryAction::Reevaluate => {
                let changed = sqlx::query("UPDATE memory_jobs SET status='Superseded' WHERE id=? AND status NOT IN ('Committed','Superseded')")
                    .bind(&job.id).execute(&mut *tx).await.map_err(storage)?.rows_affected();
                if changed != 1 {
                    return Err(Error::Conflict);
                }
                let options = MemoryJobOptions {
                    token_pressure: true,
                    selection_reason: Some(super::MemorySelectionReason::Recovery),
                    mode: "Native".into(),
                    context_limit: source.context_limit,
                    target_tokens: source.output_limit.min(512),
                    output_limit: source.output_limit,
                    measurement_method: source.measurement_method.into(),
                    max_depth: 16,
                    max_steps: prepared.view.max_generations,
                };
                snapshot::capture_job_in(
                    &mut tx,
                    &uuid::Uuid::new_v4().to_string(),
                    &job.agent_id,
                    &options,
                )
                .await?
                .ok_or(Error::Conflict)?
            }
        };
        let activation = fingerprint_in(
            &mut tx,
            &next,
            &source.fingerprint,
            RecoveryAction::Continue,
        )
        .await?;
        let receipt = ResourceMemoryRecoveryReceipt {
            review_id: prepared.view.review_id.clone(),
            job_id: next.id,
            generation: next.generation,
        };
        sqlx::query("INSERT INTO resource_commands VALUES(?,'ApproveMemoryRecovery',?,?)")
            .bind(command)
            .bind(semantic)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_memory_recovery_approvals VALUES(?,?,?,?,?)")
            .bind(&receipt.review_id)
            .bind(command)
            .bind(&receipt.job_id)
            .bind(receipt.generation)
            .bind(activation)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ApprovedResourceMemoryRecovery {
            grant: Some(ResourceMemoryRecoveryGrant {
                owner: self.resources().owner_instance(),
                signal: prepared.signal.clone(),
                review: receipt.review_id.clone(),
            }),
            receipt,
        })
    }
}
/// One native operation, with no serialization, cloning or automatic restart.
pub struct ActiveResourceMemoryRecovery {
    owner: uuid::Uuid,
    signal: SignalPermit,
    review: String,
}
async fn validate_activation_in(
    tx: &mut Transaction<'_, Sqlite>,
    review: &str,
    store: &Generation2Store,
    clock: &ResourceClockSession,
    now: ClockReading,
) -> Result<(), Error> {
    let row=sqlx::query("SELECT q.*,a.job_id AS active_job_id,a.activation_fingerprint,a.generation AS approved_generation FROM resource_memory_recovery_reviews q JOIN resource_memory_recovery_approvals a ON a.review_id=q.id WHERE q.id=?").bind(review).fetch_one(&mut **tx).await.map_err(storage)?;
    check_time(tx, &row, clock, now).await?;
    let job = snapshot::job_in(tx, &row.get::<String, _>("active_job_id")).await?;
    let source = crate::resource_binding::recovery_model_source_in(tx, &job.agent_id).await?;
    let budget = store
        .resources()
        .recovery_budget_snapshot_in(tx, &row.get::<String, _>("world_id"), clock, now)
        .await?;
    if job.generation != row.get::<i64, _>("approved_generation")
        || budget.encoded != row.get::<String, _>("budget_snapshot")
        || fingerprint_in(tx, &job, &source.fingerprint, RecoveryAction::Continue).await?
            != row.get::<String, _>("activation_fingerprint")
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(())
}
impl ResourceMemoryRecoveryGrant {
    pub(crate) fn signal(&self) -> &SignalPermit {
        &self.signal
    }

    /// Validates only activation before any work. It grants no direct request.
    pub async fn validate_approval(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<(), Error> {
        if self.owner != store.resources().owner_instance() || !self.signal.is_current() {
            return Err(Error::GateClosed);
        }
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        stopped(&mut tx).await?;
        validate_activation_in(&mut tx, &self.review, store, clock, now).await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn activate(
        self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<ActiveResourceMemoryRecovery, Error> {
        if self.owner != store.resources().owner_instance() || !self.signal.is_current() {
            return Err(Error::GateClosed);
        }
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        stopped(&mut tx).await?;
        let spent: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_runs WHERE review_id=?)",
        )
        .bind(&self.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if spent {
            return Err(Error::AlreadySent);
        }
        validate_activation_in(&mut tx, &self.review, store, clock, now).await?;
        sqlx::query("INSERT INTO resource_memory_recovery_runs VALUES(?,'Active')")
            .bind(&self.review)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ActiveResourceMemoryRecovery {
            owner: self.owner,
            signal: self.signal,
            review: self.review,
        })
    }
}
/// Only a native active operation can construct this job-specific binding.
#[derive(PartialEq, Eq)]
pub(crate) struct RecoveryDraftBinding {
    review: String,
    job: String,
    generation: i64,
}
impl RecoveryDraftBinding {
    pub(crate) fn job(&self) -> &str {
        &self.job
    }

    async fn validate_live_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<sqlx::sqlite::SqliteRow, Error> {
        self.validate_source_in(tx).await?;
        let row = sqlx::query("SELECT * FROM resource_memory_recovery_reviews WHERE id=?")
            .bind(&self.review)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        check_time(tx, &row, clock, now).await?;
        store
            .resources()
            .check_memory_recovery_budget_in(tx, &self.review, clock, now)
            .await?;
        Ok(row)
    }
    pub(crate) async fn validate_count(
        &self,
        store: &Generation2Store,
        draft: &crate::resource_binding::NativeResourceDraft,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<(), Error> {
        if draft.recovery_binding() != Some(self) {
            return Err(Error::GateClosed);
        }
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        let row = self.validate_live_in(&mut tx, store, clock, now).await?;
        draft.validate_source_in(store, &mut tx).await?;
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM resource_memory_recovery_metadata WHERE review_id=?",
        )
        .bind(&self.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let linked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_metadata WHERE review_id=? AND generation_id=?)").bind(&self.review).bind(draft.generation_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        if count >= row.get::<i64, _>("max_metadata_requests") && !linked {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)
    }
    pub(crate) async fn link_count(
        &self,
        store: &Generation2Store,
        count: &crate::resource_ledger::ReservedMetadataCount,
        draft: &crate::resource_binding::NativeResourceDraft,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<(), Error> {
        if draft.recovery_binding() != Some(self) {
            return Err(Error::GateClosed);
        }
        count.check_owner(store.resources())?;
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let row = self.validate_live_in(&mut tx, store, clock, now).await?;
        draft.validate_source_in(store, &mut tx).await?;
        let expected =
            serde_json::to_string(draft.identity().facts()).map_err(|_| Error::Storage)?;
        let actual:Option<(String,String)>=sqlx::query_as("SELECT generation_id,identity FROM resource_metadata_counts WHERE id=? AND NOT EXISTS(SELECT 1 FROM resource_metadata_claims WHERE count_id=?)").bind(count.count_id()).bind(count.count_id()).fetch_optional(&mut *tx).await.map_err(storage)?;
        if actual != Some((draft.generation_id().into(), expected)) {
            return Err(Error::GateClosed);
        }
        let linked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_metadata WHERE count_id=? OR generation_id=?)").bind(count.count_id()).bind(draft.generation_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        if linked {
            return Err(Error::AlreadySent);
        }
        let used: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM resource_memory_recovery_metadata WHERE review_id=?",
        )
        .bind(&self.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if used >= row.get::<i64, _>("max_metadata_requests") {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO resource_memory_recovery_metadata VALUES(?,?,?)")
            .bind(&self.review)
            .bind(count.count_id())
            .bind(draft.generation_id())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn validate_source_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<(), Error> {
        stopped(tx).await?;
        let active: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_runs r JOIN resource_memory_recovery_approvals a ON a.review_id=r.review_id WHERE r.review_id=? AND r.state='Active' AND a.job_id=? AND a.generation=?)").bind(&self.review).bind(&self.job).bind(self.generation).fetch_one(&mut **tx).await.map_err(storage)?;
        if !active {
            return Err(Error::GateClosed);
        }
        let job = snapshot::job_in(tx, &self.job).await?;
        steps::context_current(tx, &job).await?;
        if job.generation != self.generation
            || snapshot::head_in(tx, &job.agent_id).await?.revision != job.expected_head_revision
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let expected: String = sqlx::query_scalar(
            "SELECT source_hash FROM resource_memory_recovery_reviews WHERE id=?",
        )
        .bind(&self.review)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if crate::resource_binding::recovery_model_source_in(tx, &job.agent_id)
            .await?
            .fingerprint
            != expected
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        Ok(())
    }
}
pub(super) struct MemoryWorkflowPermit<'a> {
    active: &'a ActiveResourceMemoryRecovery,
    store: &'a Generation2Store,
    clock: &'a ResourceClockSession,
    now: ClockReading,
}
impl MemoryWorkflowPermit<'_> {
    pub(super) async fn validate_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        job: &MemoryJob,
    ) -> Result<(), Error> {
        let binding = self.active.binding_in(self.store, tx, &job.id).await?;
        binding
            .validate_live_in(tx, self.store, self.clock, self.now)
            .await?;
        Ok(())
    }

    pub(super) async fn validate_finalization_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        job: &MemoryJob,
    ) -> Result<(), Error> {
        let binding = self.active.binding_in(self.store, tx, &job.id).await?;
        binding.validate_source_in(tx).await?;
        self.store
            .resources()
            .check_memory_recovery_finalization_in(tx, &binding.review, self.clock, self.now)
            .await
    }
}
/// Call after reconciling execution facts. At startup the exclusive datastore
/// owner also retires approvals that never reached activation.
pub(crate) async fn close_recoveries_in(
    tx: &mut Transaction<'_, Sqlite>,
    review: Option<&str>,
) -> Result<(), Error> {
    sqlx::query(
        "UPDATE memory_jobs SET status='ResultMissing',failure=?
         WHERE status IN ('Preparing','Running','Ready')
           AND EXISTS (
             SELECT 1 FROM resource_memory_recovery_approvals a
             LEFT JOIN resource_memory_recovery_runs r ON r.review_id=a.review_id
             WHERE a.job_id=memory_jobs.id AND a.generation=memory_jobs.generation
               AND (?2 IS NULL OR a.review_id=?2)
               AND (r.state='Active' OR (?2 IS NULL AND r.review_id IS NULL))
           )",
    )
    .bind(MemoryFailure::Interrupted.code())
    .bind(review)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "UPDATE resource_memory_recovery_runs SET state='Finished'
         WHERE state='Active' AND (?1 IS NULL OR review_id=?1)",
    )
    .bind(review)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    if review.is_none() {
        sqlx::query(
            "INSERT INTO resource_memory_recovery_runs(review_id,state)
             SELECT a.review_id,'Finished' FROM resource_memory_recovery_approvals a
             WHERE NOT EXISTS (SELECT 1 FROM resource_memory_recovery_runs r
                               WHERE r.review_id=a.review_id)",
        )
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }
    Ok(())
}

impl ActiveResourceMemoryRecovery {
    pub(crate) fn is_current(&self) -> bool {
        self.signal.is_current()
    }
    pub(crate) fn review_id(&self) -> &str {
        &self.review
    }
    pub(crate) async fn job_id(&self, store: &Generation2Store) -> Result<String, Error> {
        if self.owner != store.resources().owner_instance() {
            return Err(Error::GateClosed);
        }
        sqlx::query_scalar(
            "SELECT job_id FROM resource_memory_recovery_approvals WHERE review_id=?",
        )
        .bind(&self.review)
        .fetch_one(&store.resources().pool)
        .await
        .map_err(storage)
    }

    pub async fn prepare_summary_draft(
        &self,
        store: &Generation2Store,
        job: &str,
        execution: &str,
    ) -> Result<crate::resource_binding::NativeResourceDraft, Error> {
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        let recovery = self.binding_in(store, &mut tx, job).await?;
        let source = resource::binding_in(&mut tx, job, execution).await?;
        let draft = crate::resource_binding::NativeResourceDraft::for_memory_with_recovery_in(
            store,
            &mut tx,
            self.signal.clone(),
            source,
            Some(recovery),
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(draft)
    }
    pub async fn reserve_summary(
        &self,
        store: &Generation2Store,
        draft: crate::resource_binding::NativeResourceDraft,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<ResourceMemoryWaveAttempt, Error> {
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let binding = self
            .binding_in(store, &mut tx, draft.memory_source()?.job())
            .await?;
        if draft.recovery_binding() != Some(&binding) {
            return Err(Error::GateClosed);
        }
        draft.validate_source_in(store, &mut tx).await?;
        binding.validate_live_in(&mut tx, store, clock, now).await?;
        let request = draft.postpaid_summary_request()?;
        let reservation = store
            .resources()
            .reserve_memory_recovery_in(&mut tx, &self.review, request, clock, now)
            .await?;
        tx.commit().await.map_err(storage)?;
        Ok(ResourceMemoryWaveAttempt { draft, reservation })
    }

    pub(super) fn workflow<'a>(
        &'a self,
        store: &'a Generation2Store,
        clock: &'a ResourceClockSession,
        now: ClockReading,
    ) -> MemoryWorkflowPermit<'a> {
        MemoryWorkflowPermit {
            active: self,
            store,
            clock,
            now,
        }
    }
    pub async fn start_attempt(
        &self,
        store: &Generation2Store,
        step: &str,
        execution: &str,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<MemoryAttempt, Error> {
        let permit = self.workflow(store, clock, now);
        store
            .native_catalog()
            .start_memory_attempt_with_workflow(
                &uuid::Uuid::new_v4().to_string(),
                step,
                0,
                execution,
                None,
                Some(&permit),
            )
            .await
    }

    pub(super) async fn binding_in(
        &self,
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
        job: &str,
    ) -> Result<RecoveryDraftBinding, Error> {
        if self.owner != store.resources().owner_instance() || !self.signal.is_current() {
            return Err(Error::GateClosed);
        }
        let row: Option<(String, i64)> = sqlx::query_as(
            "SELECT job_id,generation FROM resource_memory_recovery_approvals WHERE review_id=?",
        )
        .bind(&self.review)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let Some((approved, generation)) = row else {
            return Err(Error::GateClosed);
        };
        if approved != job {
            return Err(Error::GateClosed);
        }
        let binding = RecoveryDraftBinding {
            review: self.review.clone(),
            job: approved,
            generation,
        };
        binding.validate_source_in(tx).await?;
        Ok(binding)
    }
    pub async fn prepare_meter(
        &self,
        store: &Generation2Store,
        job: &str,
        text: &str,
    ) -> Result<MemoryCountPreparation, Error> {
        store
            .prepare_recovery_memory_count(
                job,
                &payload::meter_request(text),
                text,
                self.signal.clone(),
                self,
            )
            .await
    }
    pub async fn prepare_fit(
        &self,
        store: &Generation2Store,
        job: &str,
        request: &mederium_engine::inference::Request,
    ) -> Result<MemoryCountPreparation, Error> {
        store
            .prepare_recovery_memory_count(job, request, &request.input, self.signal.clone(), self)
            .await
    }

    pub async fn validate(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<(), Error> {
        if self.owner != store.resources().owner_instance() || !self.signal.is_current() {
            return Err(Error::GateClosed);
        }
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        stopped(&mut tx).await?;
        let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_runs WHERE review_id=? AND state='Active')").bind(&self.review).fetch_one(&mut *tx).await.map_err(storage)?;
        if !active {
            return Err(Error::GateClosed);
        }
        let job: String = sqlx::query_scalar(
            "SELECT job_id FROM resource_memory_recovery_approvals WHERE review_id=?",
        )
        .bind(&self.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        self.binding_in(store, &mut tx, &job)
            .await?
            .validate_live_in(&mut tx, store, clock, now)
            .await?;
        tx.commit().await.map_err(storage)
    }
    /// Close bookkeeping even after cancellation/expiry; never refunds a quota.
    pub async fn finish(&self, store: &Generation2Store) -> Result<(), Error> {
        if self.owner != store.resources().owner_instance() {
            return Err(Error::GateClosed);
        }
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        close_recoveries_in(&mut tx, Some(&self.review)).await?;
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::memory::MemoryRecoveryChoice;
    use mederium_domain::{budget::ClockReading, Error};
    pub(crate) async fn hold_unknown_summary_fixture(
        store: &crate::generation2::Generation2Store,
        agent: &str,
        world: &str,
        clock: &crate::resource_ledger::ResourceClockSession,
    ) -> String {
        use crate::resource_ledger::*;
        use mederium_domain::resources::usage::{
            BoundEvidence, NormalizedUsage, Report, ReservationBound,
        };
        let catalog = store.catalog().await.unwrap();
        let profile = &catalog.profiles[0];
        let connection = &catalog.connections[0];
        let payload = crate::resource_payload::FrozenResourcePayload::for_summary(
            &profile.model_id,
            512,
            "conditional owned Memory",
        )
        .unwrap();
        let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: connection.id.clone(),
            connection_name: connection.name.clone(),
            profile_id: profile.id.clone(),
            model_id: profile.model_id.clone(),
            model_name: "conditional fixed model".into(),
            connection_revision: connection.revision,
            profile_revision: profile.revision,
            count_towards_world_budget: true,
            contract_revision: 1,
            route_revision: 1,
            credential_revision: None,
            agent_revision: Some(catalog.agents[0].revision),
            memory_revision: Some(0),
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: "a".repeat(64),
        })
        .unwrap();
        let request = PreparedResourceRequest::from_native_snapshot(
            &uuid::Uuid::new_v4().to_string(),
            Some(agent),
            None,
            TokenPurpose::Summary,
            ReservationBound::new(37, 512, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            identity.clone(),
        )
        .unwrap();
        let balance = store.resources().world(world).await.unwrap().unwrap();
        let reserved = store
            .resources()
            .reserve_cohort(world, balance.revision, vec![request], clock, 1000)
            .await
            .unwrap()
            .remove(0);
        // Simulate a Summary created before the speech-energy cutover.
        sqlx::query(
            "INSERT INTO resource_required_accounts(execution_id,account) VALUES(?,'Energy')",
        )
        .bind(reserved.execution_id())
        .execute(&store.resources().pool)
        .await
        .unwrap();
        store
            .resources()
            .record_send_intent(&reserved, clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&reserved, &identity, clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Interrupted,
                    result: ResultFact::Missing,
                    usage: ResourceUsage::Normalized(
                        NormalizedUsage::resolve(Report::Missing, None, None).unwrap(),
                    ),
                },
            )
            .await
            .unwrap();
        assert_eq!(
            store
                .resources()
                .settle_world(reserved.execution_id())
                .await
                .err(),
            Some(Error::AccountingReviewRequired)
        );
        assert_eq!(
            store
                .resources()
                .settle_energy(reserved.execution_id())
                .await
                .err(),
            Some(Error::AccountingReviewRequired)
        );
        reserved.execution_id().to_owned()
    }
    #[tokio::test]
    async fn memory_review_identifies_the_required_model_check_and_keeps_unknown_usage() {
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        let execution = hold_unknown_summary_fixture(&store, &agents[0], &world, &clock).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let choice = MemoryRecoveryChoice::Continue { max_steps: 4 };
        assert_eq!(
            store
                .prepare_resource_memory_recovery(
                    &jobs[0],
                    choice.clone(),
                    signal.permit(),
                    &clock,
                    now
                )
                .await
                .err(),
            Some(Error::ConnectionResponseCheckRequired)
        );
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            now,
        )
        .await;
        assert!(store
            .prepare_resource_memory_recovery(&jobs[0], choice, signal.permit(), &clock, now)
            .await
            .is_ok());
        let state: (String, Option<i64>) = sqlx::query_as(
            "SELECT status,total FROM resource_effective_usage WHERE execution_id=?",
        )
        .bind(execution)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!(state, ("Unknown".to_owned(), None));
    }

    #[tokio::test]
    async fn finite_resource_memory_approval_preserves_sources_and_does_not_reserve_or_send() {
        let (store, signal, clock, jobs, _, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        assert!(matches!(
            store
                .prepare_resource_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 4 },
                    signal.permit(),
                    &clock,
                    now
                )
                .await,
            Err(Error::GateClosed)
        ));
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let baseline = store.resources().world(&world).await.unwrap().unwrap();
        let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let sources: Vec<(String, String)> = sqlx::query_as(
            "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY ordinal",
        )
        .bind(&jobs[0])
        .fetch_all(&store.resources().pool)
        .await
        .unwrap();
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 4 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        assert_eq!(prepared.review().max_generations, 4);
        assert_eq!(prepared.review().max_metadata_requests, 1028);
        assert_eq!(prepared.review().max_tokens, "16384");
        let command = uuid::Uuid::new_v4().to_string();
        let approved = store
            .approve_resource_memory_recovery(&command, &prepared, &clock, now)
            .await
            .unwrap();
        assert_eq!(approved.receipt.generation, 2);
        assert!(approved.grant.is_some());
        let replay = store
            .approve_resource_memory_recovery(&command, &prepared, &clock, now)
            .await
            .unwrap();
        assert_eq!(replay.receipt, approved.receipt);
        assert!(replay.grant.is_none());
        assert!(matches!(
            store
                .approve_resource_memory_recovery(
                    &uuid::Uuid::new_v4().to_string(),
                    &prepared,
                    &clock,
                    now
                )
                .await,
            Err(Error::StaleBudgetSnapshot)
        ));
        assert_eq!(
            store
                .native_catalog()
                .memory_job(&jobs[0])
                .await
                .unwrap()
                .generation,
            2
        );
        let balance = store.resources().world(&world).await.unwrap().unwrap();
        assert_eq!(
            (balance.consumed, balance.held),
            (baseline.consumed, baseline.held)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            executions
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_as::<_, (String, String)>(
                "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY ordinal"
            )
            .bind(&jobs[0])
            .fetch_all(&store.resources().pool)
            .await
            .unwrap(),
            sources
        );
        assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    }
    #[tokio::test]
    async fn resource_memory_recovery_activation_rejects_restarted_clock_expiry_and_budget_edits() {
        let (store, signal, clock, jobs, _, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 4 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap();
        let grant = approved.grant.unwrap();
        grant.validate_approval(&store, &clock, now).await.unwrap();
        let restarted = store.resources().clock_session().await.unwrap();
        assert_eq!(
            grant.validate_approval(&store, &restarted, now).await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            grant
                .validate_approval(
                    &store,
                    &clock,
                    ClockReading {
                        utc_ms: 1000,
                        monotonic_ms: 300000
                    }
                )
                .await,
            Err(Error::GateClosed)
        );
        let balance = store.resources().world(&world).await.unwrap().unwrap();
        let mut configuration = balance.configuration;
        configuration.policy = mederium_domain::resources::world::Policy::capped(
            110000,
            mederium_domain::resources::world::Cycle::Manual,
        )
        .unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world,
                balance.revision,
                configuration,
                1000,
            )
            .await
            .unwrap();
        assert_eq!(
            grant.validate_approval(&store, &clock, now).await,
            Err(Error::StaleBudgetSnapshot)
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_job(&jobs[0])
                .await
                .unwrap()
                .generation,
            2
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn stale_resource_memory_review_does_not_advance_the_job_or_create_an_approval() {
        let (store, signal, clock, jobs, _, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 4 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let balance = store.resources().world(&world).await.unwrap().unwrap();
        let mut configuration = balance.configuration;
        configuration.policy = mederium_domain::resources::world::Policy::capped(
            110000,
            mederium_domain::resources::world::Cycle::Manual,
        )
        .unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world,
                balance.revision,
                configuration,
                1000,
            )
            .await
            .unwrap();
        assert!(matches!(
            store
                .approve_resource_memory_recovery(
                    &uuid::Uuid::new_v4().to_string(),
                    &prepared,
                    &clock,
                    now
                )
                .await,
            Err(Error::StaleBudgetSnapshot)
        ));
        assert_eq!(
            store
                .native_catalog()
                .memory_job(&jobs[0])
                .await
                .unwrap()
                .generation,
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_approvals")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn approval_preserves_old_unknown_without_creating_world_or_energy_holds() {
        use crate::resource_ledger::*;
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        hold_unknown_summary_fixture(&store, &agents[0], &world, &clock).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            now,
        )
        .await;
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 4 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap();
        approved
            .grant
            .unwrap()
            .validate_approval(&store, &clock, now)
            .await
            .unwrap();
        assert_eq!(
            store.resources().world(&world).await.unwrap().unwrap().held,
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT held FROM resident_energy WHERE agent_id=?")
                .bind(&agents[0])
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let mut tx = store.resources().pool.begin().await.unwrap();
        assert_eq!(
            ResourceLedger::normal_commit_guard_in(&mut tx, &world).await,
            Ok(())
        );
        tx.commit().await.unwrap();
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn reevaluation_captures_current_model_and_prompt_without_replacing_old_sources_or_head()
    {
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let mut profile = store.catalog().await.unwrap().profiles.remove(0);
        profile.context_limit = 8192;
        store.save_profile(profile.clone()).await.unwrap();
        store
            .save_token_model(
                &uuid::Uuid::new_v4().to_string(),
                crate::resource_model::TokenModelSetting {
                    profile_id: profile.id.clone(),
                    profile_revision: 2,
                    connection_revision: 1,
                    revision: 1,
                    model_name: "new frozen model".into(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "OpenAIExactInputTokens".into(),
                    total_output_confirmed: true,
                    evidence_source: "offline fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        assert!(matches!(
            store
                .prepare_resource_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 4 },
                    signal.permit(),
                    &clock,
                    now
                )
                .await,
            Err(Error::Conflict)
        ));
        let old_sources: Vec<(String, String)> = sqlx::query_as(
            "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY ordinal",
        )
        .bind(&jobs[0])
        .fetch_all(&store.resources().pool)
        .await
        .unwrap();
        let balance = store.resources().world(&world).await.unwrap().unwrap();
        let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Reevaluate,
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        assert_eq!(prepared.review().max_generations, 8);
        assert_eq!(prepared.review().max_tokens, "65536");
        let command = uuid::Uuid::new_v4().to_string();
        let approved = store
            .approve_resource_memory_recovery(&command, &prepared, &clock, now)
            .await
            .unwrap();
        assert_ne!(approved.receipt.job_id, jobs[0]);
        assert_eq!(approved.receipt.generation, 1);
        approved
            .grant
            .as_ref()
            .unwrap()
            .validate_approval(&store, &clock, now)
            .await
            .unwrap();
        let new = store
            .native_catalog()
            .memory_job(&approved.receipt.job_id)
            .await
            .unwrap();
        assert_eq!(new.context.profile_revision, Some(2));
        assert_eq!(new.options().context_limit, 8192);
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT status FROM memory_jobs WHERE id=?")
                .bind(&jobs[0])
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            "Superseded"
        );
        assert_eq!(
            sqlx::query_as::<_, (String, String)>(
                "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY ordinal"
            )
            .bind(&jobs[0])
            .fetch_all(&store.resources().pool)
            .await
            .unwrap(),
            old_sources
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
        let after = store.resources().world(&world).await.unwrap().unwrap();
        assert_eq!(
            (after.consumed, after.held),
            (balance.consumed, balance.held)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            executions
        );
        assert!(store
            .approve_resource_memory_recovery(&command, &prepared, &clock, now)
            .await
            .unwrap()
            .grant
            .is_none());
    }
    #[tokio::test]
    async fn reevaluation_snapshot_failure_rolls_back_supersession_and_can_be_reapproved() {
        let (store, signal, clock, jobs, agents, _) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Reevaluate,
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let original: Vec<(String, String)> =
            sqlx::query_as("SELECT id,content_hash FROM memory_sources ORDER BY id")
                .fetch_all(&store.resources().pool)
                .await
                .unwrap();
        let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_jobs")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        sqlx::query("CREATE TRIGGER fail_recovery_snapshot BEFORE INSERT ON memory_sources BEGIN SELECT RAISE(ABORT,'snapshot fault'); END").execute(&store.resources().pool).await.unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        assert!(matches!(
            store
                .approve_resource_memory_recovery(&command, &prepared, &clock, now)
                .await,
            Err(Error::Storage)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT status FROM memory_jobs WHERE id=?")
                .bind(&jobs[0])
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            "Preparing"
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_jobs")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            count
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_approvals")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_as::<_, (String, String)>(
                "SELECT id,content_hash FROM memory_sources ORDER BY id"
            )
            .fetch_all(&store.resources().pool)
            .await
            .unwrap(),
            original
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
        sqlx::query("DROP TRIGGER fail_recovery_snapshot")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(&command, &prepared, &clock, now)
            .await
            .unwrap();
        approved
            .grant
            .unwrap()
            .validate_approval(&store, &clock, now)
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            executions
        );
    }
    #[tokio::test]
    async fn a_finite_memory_approval_has_one_durable_activation_and_never_starts_normal_activity()
    {
        let (store, signal, clock, jobs, _, _) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap();
        let grant = approved.grant.unwrap();
        let duplicate = super::ResourceMemoryRecoveryGrant {
            owner: grant.owner,
            signal: grant.signal.clone(),
            review: grant.review.clone(),
        };
        let active = grant.activate(&store, &clock, now).await.unwrap();
        active.validate(&store, &clock, now).await.unwrap();
        assert!(matches!(
            duplicate.activate(&store, &clock, now).await,
            Err(Error::AlreadySent)
        ));
        assert_eq!(store.lifecycle().await.unwrap(), "Paused");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT run_intent FROM checkpoint")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        active.finish(&store).await.unwrap();
        assert_eq!(
            active.validate(&store, &clock, now).await,
            Err(Error::GateClosed)
        );
    }
    #[tokio::test]
    async fn recovery_counts_are_bound_to_the_approved_job_and_preserve_its_prompt() {
        let (store, signal, clock, jobs, _, _) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap();
        let active = approved
            .grant
            .unwrap()
            .activate(&store, &clock, now)
            .await
            .unwrap();
        assert!(matches!(
            active
                .prepare_meter(&store, &jobs[1], "own bounded memory")
                .await,
            Err(Error::GateClosed)
        ));
        let super::MemoryCountPreparation::Ready(draft) = active
            .prepare_meter(&store, &jobs[0], "own bounded memory")
            .await
            .unwrap()
        else {
            panic!("first count is pending")
        };
        assert_eq!(draft.payload().version(), "summary-capacity-v1");
        draft.validate_source(&store).await.unwrap();
        assert_eq!(
            draft.validate_dispatch_source(&store).await,
            Err(Error::GateClosed)
        );
        active.finish(&store).await.unwrap();
        assert_eq!(draft.validate_source(&store).await, Err(Error::GateClosed));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn finite_recovery_count_links_are_once_only_and_reject_unrelated_receipts() {
        let (store, signal, clock, jobs, _, _) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 1 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let active = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap()
            .grant
            .unwrap()
            .activate(&store, &clock, now)
            .await
            .unwrap();
        let super::MemoryCountPreparation::Ready(draft) = active
            .prepare_meter(&store, &jobs[0], "bounded own memory")
            .await
            .unwrap()
        else {
            panic!()
        };
        let count = store
            .resources()
            .prepare_metadata_count(
                &uuid::Uuid::new_v4().to_string(),
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let binding = draft.recovery_binding().unwrap();
        binding
            .link_count(&store, &count, &draft, &clock, now)
            .await
            .unwrap();
        assert!(matches!(
            binding
                .link_count(&store, &count, &draft, &clock, now)
                .await,
            Err(Error::AlreadySent)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_metadata")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        let super::MemoryCountPreparation::Ready(next) = active
            .prepare_meter(&store, &jobs[0], "other own memory")
            .await
            .unwrap()
        else {
            panic!()
        };
        let other = store
            .resources()
            .prepare_metadata_count(
                &uuid::Uuid::new_v4().to_string(),
                next.generation_id(),
                next.payload(),
                next.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        assert_eq!(
            binding
                .link_count(&store, &other, &draft, &clock, now)
                .await,
            Err(Error::GateClosed)
        );
        active.finish(&store).await.unwrap();
        assert_eq!(
            next.recovery_binding()
                .unwrap()
                .link_count(&store, &other, &next, &clock, now)
                .await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn only_the_active_approved_job_can_start_new_memory_work_while_old_unknown_is_retained()
    {
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        hold_unknown_summary_fixture(&store, &agents[0], &world, &clock).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            now,
        )
        .await;
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let active = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap()
            .grant
            .unwrap()
            .activate(&store, &clock, now)
            .await
            .unwrap();
        let job = store.native_catalog().memory_job(&jobs[0]).await.unwrap();
        let frontier = store
            .native_catalog()
            .memory_frontier(&jobs[0])
            .await
            .unwrap();
        let step = store
            .native_catalog()
            .plan_frontier_step(
                &uuid::Uuid::new_v4().to_string(),
                &jobs[0],
                job.generation,
                frontier.revision,
                0,
                frontier.nodes.len(),
                512,
            )
            .await
            .unwrap();
        let execution = uuid::Uuid::new_v4().to_string();
        assert!(matches!(
            store
                .native_catalog()
                .start_memory_attempt(
                    &uuid::Uuid::new_v4().to_string(),
                    &step.id,
                    0,
                    &execution,
                    None
                )
                .await,
            Err(Error::GateClosed)
        ));
        let attempt = active
            .start_attempt(&store, &step.id, &execution, &clock, now)
            .await
            .unwrap();
        assert_eq!(attempt.execution_id(), execution);
        active.validate(&store, &clock, now).await.unwrap();
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
        let mut tx = store.resources().pool.begin().await.unwrap();
        assert_eq!(
            crate::resource_ledger::ResourceLedger::normal_commit_guard_in(&mut tx, &world).await,
            Ok(())
        );
        tx.commit().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn a_new_summary_preserves_old_unknown_and_only_charges_its_own_known_usage() {
        use crate::resource_ledger::*;
        use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
        for unknown in [false, true] {
            let (store, signal, clock, jobs, agents, world) =
                crate::memory::resource_runner::tests::fixture_mode(20, true).await;
            let old = hold_unknown_summary_fixture(&store, &agents[0], &world, &clock).await;
            sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let now = ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            };
            crate::resource_stamina_retry::tests::confirm_connection_fixture(
                &store,
                signal.permit(),
                &clock,
                now,
            )
            .await;
            let prepared = store
                .prepare_resource_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 1 },
                    signal.permit(),
                    &clock,
                    now,
                )
                .await
                .unwrap();
            let active = store
                .approve_resource_memory_recovery(
                    &uuid::Uuid::new_v4().to_string(),
                    &prepared,
                    &clock,
                    now,
                )
                .await
                .unwrap()
                .grant
                .unwrap()
                .activate(&store, &clock, now)
                .await
                .unwrap();
            let job = store.native_catalog().memory_job(&jobs[0]).await.unwrap();
            let frontier = store
                .native_catalog()
                .memory_frontier(&jobs[0])
                .await
                .unwrap();
            let step = store
                .native_catalog()
                .plan_frontier_step(
                    &uuid::Uuid::new_v4().to_string(),
                    &jobs[0],
                    job.generation,
                    frontier.revision,
                    0,
                    frontier.nodes.len(),
                    512,
                )
                .await
                .unwrap();
            let execution = uuid::Uuid::new_v4().to_string();
            active
                .start_attempt(&store, &step.id, &execution, &clock, now)
                .await
                .unwrap();
            let draft = active
                .prepare_summary_draft(&store, &jobs[0], &execution)
                .await
                .unwrap();
            let balance = store.resources().world(&world).await.unwrap().unwrap();
            let attempt = active
                .reserve_summary(&store, draft, &clock, now)
                .await
                .unwrap();
            attempt
                .draft
                .validate_dispatch_source(&store)
                .await
                .unwrap();
            store
                .resources()
                .record_send_intent(&attempt.reservation, &clock, 1000)
                .await
                .unwrap();
            let claim = store
                .resources()
                .claim_dispatch(&attempt.reservation, attempt.draft.identity(), &clock, 1000)
                .await
                .unwrap();
            store.resources().record_headers(&claim, 200).await.unwrap();
            store
                .resources()
                .record_outcome(
                    &claim,
                    NativeOutcome {
                        communication: CommunicationFact::Response,
                        result: ResultFact::Valid,
                        usage: ResourceUsage::Normalized(
                            NormalizedUsage::resolve(
                                if unknown {
                                    Report::Missing
                                } else {
                                    Report::Valid(
                                        ReportedUsage::new(Some(37), Some(3), None, None, Some(40))
                                            .unwrap(),
                                    )
                                },
                                None,
                                None,
                            )
                            .unwrap(),
                        ),
                    },
                )
                .await
                .unwrap();
            attempt
                .draft
                .record_summary_candidate(&store, "私は庭を眺めた。")
                .await
                .unwrap();
            if unknown {
                assert_eq!(
                    active.validate(&store, &clock, now).await,
                    Err(Error::AccountingReviewRequired)
                );
                assert!(store.resources().settle_world(&execution).await.is_err());
            } else {
                store.resources().settle_world(&execution).await.unwrap();
                store.resources().settle_energy(&execution).await.unwrap();
                active.validate(&store, &clock, now).await.unwrap();
            }
            let after = store.resources().world(&world).await.unwrap().unwrap();
            assert_eq!(
                after.consumed,
                balance.consumed + if unknown { 0 } else { 40 }
            );
            assert_eq!(after.held, 0);
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT held FROM resource_world_account_state WHERE execution_id=?"
                )
                .bind(&old)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
                0
            );
            assert_eq!(
                store
                    .native_catalog()
                    .memory_head(&agents[0])
                    .await
                    .unwrap()
                    .revision,
                0
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM memory_candidates WHERE execution_id=?"
                )
                .bind(&execution)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
                1
            );
        }
    }
    #[tokio::test]
    async fn an_explicit_clock_confirmation_invalidates_an_earlier_memory_approval_epoch() {
        let (store, signal, mut clock, jobs, _, _) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let active = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap()
            .grant
            .unwrap()
            .activate(&store, &clock, now)
            .await
            .unwrap();
        store
            .resources()
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 999,
                    monotonic_ms: 10,
                },
            )
            .await
            .unwrap();
        let confirmed = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 20,
        };
        let review = store
            .resources()
            .prepare_clock_review(&clock, confirmed)
            .await
            .unwrap();
        store
            .resources()
            .approve_clock_review(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                &mut clock,
                confirmed,
            )
            .await
            .unwrap();
        assert_eq!(
            active.validate(&store, &clock, confirmed).await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
}
