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
    pub retained_holds: String,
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
    let head = snapshot::head_in(tx, &job.agent_id).await?;
    if action == RecoveryAction::Continue && head.revision != job.expected_head_revision {
        return Err(Error::Conflict);
    }
    let frontier: Option<(i64, String)> =
        sqlx::query_as("SELECT revision,nodes_json FROM memory_frontiers WHERE job_id=?")
            .bind(&job.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    let steps:Vec<(String,i64,String,Option<String>)>=sqlx::query_as("SELECT id,generation,status,selected_execution_id FROM memory_steps WHERE job_id=? ORDER BY ordinal").bind(&job.id).fetch_all(&mut **tx).await.map_err(storage)?;
    let sources: Vec<_> = job
        .sources
        .iter()
        .map(|s| (&s.id, &s.content_hash, hash(&s.text)))
        .collect();
    Ok(hash(&serde_json::json!({"job":state,"source":source,"head":[head.revision,head.compacted_through],"frontier":frontier,"steps":steps,"sources":sources}).to_string()))
}
fn check_time(
    row: &sqlx::sqlite::SqliteRow,
    clock: &ResourceClockSession,
    now: ClockReading,
) -> Result<(), Error> {
    let mono = i64::try_from(now.monotonic_ms).map_err(|_| Error::Overflow)?;
    if row.get::<String, _>("session_id") != clock.review_session()
        || mono < row.get::<i64, _>("created_mono")
        || mono >= row.get::<i64, _>("expires_mono")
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
    let postprocess:Option<String>=sqlx::query_scalar("SELECT s.id FROM memory_steps s JOIN memory_candidates c ON c.execution_id=s.selected_execution_id JOIN resource_effective_usage u ON u.execution_id=c.execution_id WHERE s.job_id=? AND s.status='Prepared' AND u.total IS NOT NULL AND NOT EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=u.execution_id AND NOT EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)) ORDER BY s.ordinal LIMIT 1").bind(&job.id).fetch_optional(&mut **tx).await.map_err(storage)?;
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
    sqlx::query("INSERT INTO memory_generation_receipts VALUES(?,?,?,?,?,?,?,NULL,?,?,?)")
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
        sqlx::query("UPDATE memory_steps SET frontier_revision=? WHERE id=? AND frontier_revision IS NOT NULL").bind(frontier.revision.checked_add(1).ok_or(Error::Overflow)?).bind(step).execute(&mut **tx).await.map_err(storage)?;
    }
    sqlx::query("UPDATE memory_attempts SET state='ResultMissing',failure='MemoryResultMissing' WHERE state='Prepared' AND step_id IN (SELECT id FROM memory_steps WHERE job_id=? AND id IS NOT ?)").bind(&job.id).bind(&postprocess).execute(&mut **tx).await.map_err(storage)?;
    sqlx::query("UPDATE memory_steps SET status='ResultMissing' WHERE status='Prepared' AND job_id=? AND id IS NOT ?").bind(&job.id).bind(&postprocess).execute(&mut **tx).await.map_err(storage)?;
    let changed=sqlx::query("UPDATE memory_jobs SET generation=?,started_steps=0,status='Running',failure=NULL WHERE id=? AND generation=?").bind(next).bind(&job.id).bind(job.generation).execute(&mut **tx).await.map_err(storage)?.rows_affected();
    if changed != 1 {
        return Err(Error::Conflict);
    }
    Ok(next)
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
        let job = snapshot::job_in(&mut tx, job_id).await?;
        if job.context.prompt_revision != RESOURCE_SUMMARY_REVISION {
            return Err(Error::GateClosed);
        }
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
            retained_holds: budget.retained_holds.to_string(),
            connection_name: source.connection_name,
            model_id: source.model_id,
            model_name: source.model_name,
            expires_at_ms: now.utc_ms.checked_add(300000).ok_or(Error::Overflow)?,
        };
        sqlx::query(
            "INSERT INTO resource_memory_recovery_reviews VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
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
        check_time(&row, clock, now)?;
        let action = RecoveryAction::parse(&row.get::<String, _>("action"))?;
        let job = snapshot::job_in(&mut tx, &prepared.view.job_id).await?;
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
                    mode: "Native".into(),
                    context_limit: source.context_limit,
                    target_tokens: source.output_limit.min(512),
                    output_limit: source.output_limit,
                    measurement_method: "OpenAIExactInputTokens".into(),
                    max_depth: 16,
                    max_steps: prepared.view.max_generations,
                };
                snapshot::capture_job_in(
                    &mut tx,
                    &uuid::Uuid::new_v4().to_string(),
                    &job.agent_id,
                    &options,
                    true,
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
impl ResourceMemoryRecoveryGrant {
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
        let row=sqlx::query("SELECT q.*,a.job_id AS active_job_id,a.activation_fingerprint,a.generation AS approved_generation FROM resource_memory_recovery_reviews q JOIN resource_memory_recovery_approvals a ON a.review_id=q.id WHERE q.id=?").bind(&self.review).fetch_one(&mut *tx).await.map_err(storage)?;
        check_time(&row, clock, now)?;
        let job = snapshot::job_in(&mut tx, &row.get::<String, _>("active_job_id")).await?;
        let source =
            crate::resource_binding::recovery_model_source_in(&mut tx, &job.agent_id).await?;
        let budget = store
            .resources()
            .recovery_budget_snapshot_in(&mut tx, &row.get::<String, _>("world_id"), clock, now)
            .await?;
        if job.generation != row.get::<i64, _>("approved_generation")
            || budget.encoded != row.get::<String, _>("budget_snapshot")
            || fingerprint_in(&mut tx, &job, &source.fingerprint, RecoveryAction::Continue).await?
                != row.get::<String, _>("activation_fingerprint")
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        tx.commit().await.map_err(storage)
    }
}
#[cfg(test)]
mod tests {
    use crate::memory::MemoryRecoveryChoice;
    use mederium_domain::{budget::ClockReading, Error};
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
    async fn approval_keeps_old_unknown_world_and_energy_holds_and_does_not_open_normal_work() {
        use crate::resource_ledger::*;
        use mederium_domain::resources::usage::{
            BoundEvidence, NormalizedUsage, Report, ReservationBound,
        };
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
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
            Some(&agents[0]),
            None,
            TokenPurpose::Summary,
            ReservationBound::new(37, 512, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            identity.clone(),
        )
        .unwrap();
        let balance = store.resources().world(&world).await.unwrap().unwrap();
        let reserved = store
            .resources()
            .reserve_cohort(&world, balance.revision, vec![request], &clock, 1000)
            .await
            .unwrap()
            .remove(0);
        store
            .resources()
            .record_send_intent(&reserved, &clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&reserved, &identity, &clock, 1000)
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
        assert_eq!(prepared.review().retained_holds, "549");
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
            549
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT held FROM resident_energy WHERE agent_id=?")
                .bind(&agents[0])
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            549
        );
        let mut tx = store.resources().pool.begin().await.unwrap();
        assert_eq!(
            ResourceLedger::normal_commit_guard_in(&mut tx, &world).await,
            Err(Error::AccountingReviewRequired)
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
    async fn reevaluation_captures_the_current_model_without_replacing_the_old_sources_or_head() {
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
}
