//! Generation-2 bindings for the existing finite Memory planner. No HTTP or
//! renderer-supplied source text. Whole-wave admission grants dispatch later.
use super::*;
use crate::{
    dispatch_permit::SignalPermit, generation2::Generation2Store,
    resource_binding::NativeResourceDraft,
};
use sqlx::{Row, Sqlite, Transaction};
pub(crate) struct MemoryDraftSource {
    job: String,
    step: String,
    execution: String,
    agent: String,
    memory_revision: i64,
    fingerprint: String,
    input: String,
    output: u32,
    rating_ids: Option<Vec<String>>,
    contextual: bool,
}
impl MemoryDraftSource {
    pub(crate) fn job(&self) -> &str {
        &self.job
    }
    pub(crate) fn step(&self) -> &str {
        &self.step
    }
    pub(crate) fn agent(&self) -> &str {
        &self.agent
    }
    pub(crate) fn execution(&self) -> &str {
        &self.execution
    }
    pub(crate) fn memory_revision(&self) -> i64 {
        self.memory_revision
    }
    pub(crate) fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub(crate) fn input(&self) -> &str {
        &self.input
    }
    pub(crate) fn output(&self) -> u32 {
        self.output
    }
    pub(crate) fn ratings_valid(&self, body: &str) -> bool {
        self.rating_ids
            .as_ref()
            .is_none_or(|ids| super::h1::ratings(body, ids.iter().map(String::as_str)).is_ok())
    }
    pub(crate) fn is_h1(&self) -> bool {
        self.rating_ids.is_some()
    }

    pub(crate) async fn require_pressure_target_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<(), Error> {
        if self.contextual {
            crate::generation2::require_memory_pressure_target_in(tx, &self.agent).await?;
        }
        Ok(())
    }

    pub(crate) fn check_output_budget(
        &self,
        model: &crate::resource_model::LoadedTokenModel,
    ) -> Result<(), Error> {
        if let Some(ids) = &self.rating_ids {
            h1::check_output_budget(model, ids.len(), self.output)?;
        }
        Ok(())
    }
    pub(crate) async fn record_candidate(
        &self,
        store: &Generation2Store,
        text: &str,
    ) -> Result<(), Error> {
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        self.validate_in(&mut tx, true).await?;
        let job = snapshot::job_in(&mut tx, &self.job).await?;
        let step = steps::step_in(&mut tx, &self.step).await?;
        let attempt = MemoryAttempt {
            job_id: self.job.clone(),
            step_id: self.step.clone(),
            execution_id: self.execution.clone(),
            job_generation: job.generation,
            step_generation: step.generation,
            fresh: true,
            postprocess: false,
        };
        tx.commit().await.map_err(storage)?;
        store
            .native_catalog()
            .record_memory_candidate(&attempt, text)
            .await
    }
    pub(crate) async fn validate_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        dispatch: bool,
    ) -> Result<(), Error> {
        let current = binding_in(tx, &self.job, &self.execution).await?;
        if !dispatch {
            current.require_pressure_target_in(tx).await?;
        }
        if current.fingerprint != self.fingerprint {
            return Err(Error::StaleBudgetSnapshot);
        }
        if dispatch {
            let linked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_memory_wave_executions WHERE execution_id=?1 AND job_id=?2 UNION ALL SELECT 1 FROM resource_memory_recovery_executions e JOIN resource_memory_recovery_approvals a ON a.review_id=e.review_id WHERE e.execution_id=?1 AND a.job_id=?2)").bind(&self.execution).bind(&self.job).fetch_one(&mut **tx).await.map_err(storage)?;
            if !linked {
                return Err(Error::GateClosed);
            }
        }
        Ok(())
    }
}
pub(super) async fn guard_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
) -> Result<(), Error> {
    let recovery_active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_runs WHERE state='Active')",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if recovery_active {
        return Err(Error::GateClosed);
    }
    let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
        .bind(&job.agent_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    crate::resource_ledger::ResourceLedger::postpaid_guard_in(tx, &world).await
}
pub(super) async fn binding_in(
    tx: &mut Transaction<'_, Sqlite>,
    job_id: &str,
    execution: &str,
) -> Result<MemoryDraftSource, Error> {
    let job = snapshot::job_in(tx, job_id).await?;
    job.require_current_summary_revision()?;
    let reset_required: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM memory_h1_reset_required x JOIN agents a ON a.world_id=x.world_id WHERE a.id=?)"
    ).bind(&job.agent_id).fetch_one(&mut **tx).await.map_err(storage)?;
    if reset_required {
        return Err(Error::GateClosed);
    }
    steps::context_current(tx, &job).await?;
    if snapshot::head_in(tx, &job.agent_id).await?.revision != job.expected_head_revision {
        return Err(Error::StaleBudgetSnapshot);
    }
    let row=sqlx::query("SELECT s.id,s.generation,s.job_generation,a.generation AS attempt_generation,a.job_generation AS attempt_job_generation FROM memory_steps s JOIN memory_attempts a ON a.execution_id=s.selected_execution_id JOIN memory_jobs j ON j.id=s.job_id WHERE s.job_id=? AND a.execution_id=? AND s.status='Prepared' AND a.state='Prepared' AND j.status='Running'").bind(job_id).bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    if row.get::<i64, _>("generation") != row.get::<i64, _>("attempt_generation")
        || row.get::<i64, _>("job_generation") != job.generation
        || row.get::<i64, _>("attempt_job_generation") != job.generation
    {
        return Err(Error::Conflict);
    }
    let step = steps::step_in(tx, &row.get::<String, _>("id")).await?;
    frontier::validate_step_in(tx, &job, &step).await?;
    let request = payload::summary_request(
        &job,
        &step.ranges,
        execution,
        step.output_limit,
        step.source_tokens,
        steps::is_capacity_retry_in(tx, execution).await?,
    )?;
    let fingerprint=hash(&serde_json::json!({"job":job.id,"jobGeneration":job.generation,"expectedHead":job.expected_head_revision,"step":step.id,"stepGeneration":step.generation,"inputHash":hash(&request.input),"output":request.max_output}).to_string());
    let rating_ids = job.is_h1().then(|| {
        job.context
            .h1_candidates
            .iter()
            .map(super::h1::Candidate::id)
            .collect()
    });
    let contextual = job.is_h1() && job.options().token_pressure;
    Ok(MemoryDraftSource {
        job: job.id,
        step: step.id,
        execution: execution.into(),
        agent: job.agent_id,
        memory_revision: job.expected_head_revision,
        fingerprint,
        input: request.input,
        output: request.max_output,
        rating_ids,
        contextual,
    })
}
impl Generation2Store {
    pub async fn prepare_resource_summary_draft(
        &self,
        job: &str,
        execution: &str,
        signal: SignalPermit,
    ) -> Result<NativeResourceDraft, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let binding = binding_in(&mut tx, job, execution).await?;
        let draft = NativeResourceDraft::for_memory_in(self, &mut tx, signal, binding).await?;
        tx.commit().await.map_err(storage)?;
        Ok(draft)
    }
}

/// Native-only opaque requests. There is no serialization or renderer constructor.
pub struct ResourceMemoryWaveAttempt {
    pub draft: NativeResourceDraft,
    pub reservation: crate::resource_ledger::ReservedResourceRequest,
}
pub struct ResourceMemoryWave {
    pub attempts: Vec<ResourceMemoryWaveAttempt>,
    /// Job IDs delayed by personal energy. No generation reservation was made.
    pub skipped: Vec<String>,
}
#[derive(Debug)]
pub enum ResourceMemoryWaveFailure {
    Native(Error),
    EnergyRequestExceedsCapacity { agent_id: String },
}
impl From<Error> for ResourceMemoryWaveFailure {
    fn from(error: Error) -> Self {
        Self::Native(error)
    }
}
#[cfg(all(
    windows,
    any(feature = "app-shell", feature = "local-evaluation-cli", test)
))]
pub(crate) struct EvaluationCapacityRetry {
    pub root: String,
    pub previous: String,
    pub ordinal: u8,
    pub elapsed_ms: i64,
}

#[cfg(all(
    windows,
    any(feature = "app-shell", feature = "local-evaluation-cli", test)
))]
impl EvaluationCapacityRetry {
    async fn link_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        draft: &NativeResourceDraft,
    ) -> Result<(), Error> {
        use crate::local_evaluation::selected::{accounting, intake};
        let previous_identity: Option<String> = sqlx::query_scalar(
            "SELECT previous.identity
             FROM memory_capacity_retries c
             JOIN memory_attempts a ON a.execution_id=c.execution_id
             JOIN memory_attempts p ON p.execution_id=c.original_execution_id
                 AND p.step_id=a.step_id AND p.job_generation=a.job_generation
             JOIN memory_steps s ON s.id=a.step_id AND s.job_id=c.job_id
                 AND s.selected_execution_id=a.execution_id
             JOIN resource_executions new_exec ON new_exec.id=a.execution_id
             JOIN resource_executions previous ON previous.id=p.execution_id
                 AND previous.agent_id=new_exec.agent_id AND previous.world_id=new_exec.world_id
                 AND previous.purpose='Summary' AND new_exec.purpose='Summary'
                 AND previous.period_id=new_exec.period_id
                 AND previous.configuration_revision=new_exec.configuration_revision
             WHERE c.execution_id=?1 AND c.original_execution_id=?2
             AND ?2=COALESCE((SELECT execution_id FROM selected_evaluation_retries
                              WHERE root_execution_id=?3 ORDER BY ordinal DESC LIMIT 1),?3)
             AND ?4=1+COALESCE((SELECT ordinal FROM selected_evaluation_retries
                               WHERE execution_id=?2),0)",
        )
        .bind(draft.generation_id())
        .bind(&self.previous)
        .bind(&self.root)
        .bind(self.ordinal)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let previous_identity = previous_identity.ok_or(Error::GateClosed)?;
        let mut previous: crate::resource_ledger::NativeRequestFacts =
            serde_json::from_str(&previous_identity).map_err(|_| Error::Storage)?;
        let current = draft.identity().facts();
        // Native binding has rederived the same frozen step with the existing
        // capacity adjustment. The step revision and its adjusted payload advance.
        previous.safety_sha256 = current.safety_sha256.clone();
        previous.payload_sha256 = current.payload_sha256.clone();
        if &previous != current {
            return Err(Error::StaleBudgetSnapshot);
        }
        if accounting::retryable_attempt_in(tx, &self.previous)
            .await?
            .as_deref()
            != Some(MemoryFailure::LongCapacityExceeded.code())
        {
            return Err(Error::AccountingReviewRequired);
        }
        intake::link_retry_in(
            tx,
            draft.generation_id(),
            &intake::RetryLink {
                root: &self.root,
                previous: &self.previous,
                ordinal: self.ordinal,
                wait_ms: intake::RETRY_DELAYS
                    .get(usize::from(self.ordinal.saturating_sub(1)))
                    .ok_or(Error::InvariantViolation)?
                    * 1000,
                elapsed_ms: self.elapsed_ms,
            },
            MemoryFailure::LongCapacityExceeded.code(),
        )
        .await
    }
}

pub(super) struct PreparedMemoryWaveDraft {
    pub draft: NativeResourceDraft,
    pub counted: Option<crate::resource_ledger::CountedResourceInput>,
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    pub capacity_retry: Option<EvaluationCapacityRetry>,
}

impl Generation2Store {
    pub async fn reserve_resource_memory_wave(
        &self,
        drafts: Vec<(
            NativeResourceDraft,
            crate::resource_ledger::CountedResourceInput,
        )>,
        clock: &crate::resource_ledger::ResourceClockSession,
        utc: i64,
    ) -> Result<ResourceMemoryWave, ResourceMemoryWaveFailure> {
        self.reserve_prepared_memory_wave(
            drafts
                .into_iter()
                .map(|(draft, counted)| PreparedMemoryWaveDraft {
                    draft,
                    counted: Some(counted),
                    #[cfg(all(
                        windows,
                        any(feature = "app-shell", feature = "local-evaluation-cli", test)
                    ))]
                    capacity_retry: None,
                })
                .collect(),
            clock,
            utc,
        )
        .await
    }

    pub(super) async fn reserve_prepared_memory_wave(
        &self,
        drafts: Vec<PreparedMemoryWaveDraft>,
        clock: &crate::resource_ledger::ResourceClockSession,
        utc: i64,
    ) -> Result<ResourceMemoryWave, ResourceMemoryWaveFailure> {
        use crate::resource_ledger::ResourceLedger;
        use mederium_domain::resources::energy::{Energy, EnergyAdmission, StaminaLevel};
        use std::collections::BTreeSet;
        if drafts.is_empty() {
            return Err(Error::InvalidInput.into());
        }
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let running: bool =
            sqlx::query_scalar("SELECT lifecycle='Running' FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if !running {
            return Err(Error::GateClosed.into());
        }
        let world = drafts[0].draft.world_id().to_owned();
        if drafts.iter().all(|proposal| proposal.counted.is_none()) {
            ResourceLedger::postpaid_guard_in(&mut tx, &world).await?;
        } else {
            ResourceLedger::normal_commit_guard_in(&mut tx, &world).await?;
        }
        let revision: i64 =
            sqlx::query_scalar("SELECT revision FROM world_token_settings WHERE world_id=?")
                .bind(&world)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let expected:Vec<String>=sqlx::query_scalar("SELECT j.id FROM memory_jobs j JOIN agents a ON a.id=j.agent_id JOIN memberships m ON m.agent_id=a.id AND m.present=1 JOIN selected_resident_placements p ON p.agent_id=a.id JOIN resource_residents r ON r.agent_id=a.id AND r.state='Assessed' WHERE a.world_id=? AND json_extract(j.context_json,'$.prompt_revision') IN (?,?) AND j.status IN ('Preparing','Running','BudgetWaiting') ORDER BY j.id").bind(&world).bind(RESOURCE_SUMMARY_REVISION).bind(h1::REVISION).fetch_all(&mut *tx).await.map_err(storage)?;
        // MemoryContext currently stores Rust snake_case field names. Comparing
        // every active job prevents an ID-order funded prefix.
        let expected: BTreeSet<_> = expected.into_iter().collect();
        let mut jobs = BTreeSet::new();
        let mut owners = BTreeSet::new();
        let mut eligible = Vec::new();
        let mut requests = Vec::new();
        let mut skipped = Vec::new();
        let mut participants = Vec::new();
        for proposal in drafts {
            let draft = &proposal.draft;
            draft.validate_source_in(self, &mut tx).await?;
            let binding = draft.memory_source()?;
            if draft.world_id() != world
                || !jobs.insert(binding.job().to_owned())
                || !owners.insert(binding.agent().to_owned())
            {
                return Err(Error::InvalidInput.into());
            }
            let request = match proposal.counted {
                Some(counted) => {
                    let request = draft.summary_request(counted)?;
                    self.resources()
                        .check_turn_count_in(&mut tx, &request, clock, utc)
                        .await?;
                    request
                }
                None => draft.postpaid_summary_request()?,
            };
            let row=sqlx::query("SELECT a.stamina_level,e.capacity,e.raw,e.held FROM resident_energy e JOIN resident_assessments a USING(agent_id) WHERE e.agent_id=?").bind(binding.agent()).fetch_one(&mut *tx).await.map_err(storage)?;
            let energy = Energy::restore_assessed(
                StaminaLevel::new(
                    u8::try_from(row.get::<i64, _>("stamina_level")).map_err(|_| Error::Storage)?,
                )?,
                row.get("capacity"),
                row.get("raw"),
                row.get("held"),
            )?;
            match request.energy_admission(energy)? {
                EnergyAdmission::ExceedsCapacity => {
                    return Err(ResourceMemoryWaveFailure::EnergyRequestExceedsCapacity {
                        agent_id: binding.agent().into(),
                    })
                }
                EnergyAdmission::Insufficient => {
                    skipped.push(binding.job().into());
                }
                EnergyAdmission::Ready => {
                    participants.push(serde_json::json!({"job":binding.job(),"step":binding.step(),"execution":draft.generation_id(),"source":binding.fingerprint()}));
                    requests.push(request);
                    eligible.push((
                        proposal.draft,
                        #[cfg(all(
                            windows,
                            any(feature = "app-shell", feature = "local-evaluation-cli", test)
                        ))]
                        proposal.capacity_retry,
                    ));
                }
            }
        }
        if jobs != expected {
            return Err(Error::StaleBudgetSnapshot.into());
        }
        if requests.is_empty() {
            tx.commit().await.map_err(storage)?;
            return Ok(ResourceMemoryWave {
                attempts: vec![],
                skipped,
            });
        }
        let reserved = self
            .resources()
            .reserve_turn_in(&mut tx, &world, revision, requests, clock, utc)
            .await?;
        let wave = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_memory_waves VALUES(?,?,?)")
            .bind(&wave)
            .bind(&world)
            .bind(serde_json::to_string(&participants).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let mut attempts = Vec::new();
        for (proposal, reservation) in eligible.into_iter().zip(reserved) {
            let draft = proposal.0;
            if draft.generation_id() != reservation.execution_id() {
                return Err(Error::InvariantViolation.into());
            }
            let binding = draft.memory_source()?;
            sqlx::query("INSERT INTO resource_memory_wave_executions VALUES(?,?,?,?)")
                .bind(draft.generation_id())
                .bind(&wave)
                .bind(binding.job())
                .bind(binding.step())
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            #[cfg(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            ))]
            if let Some(retry) = proposal.1 {
                retry.link_in(&mut tx, &draft).await?;
                draft.validate_dispatch_source_in(self, &mut tx).await?;
            }
            attempts.push(ResourceMemoryWaveAttempt { draft, reservation });
        }
        tx.commit().await.map_err(storage)?;
        Ok(ResourceMemoryWave { attempts, skipped })
    }
}

#[cfg(all(
    windows,
    any(feature = "app-shell", feature = "local-evaluation-cli", test)
))]
impl Generation2Store {
    pub(crate) async fn reserve_evaluation_memory_retry(
        &self,
        previous: &ResourceMemoryWaveAttempt,
        old: &MemoryAttempt,
        retry: &crate::local_evaluation::selected::intake::RetryLink<'_>,
        clock: &crate::resource_ledger::ResourceClockSession,
        utc: i64,
    ) -> Result<(MemoryAttempt, ResourceMemoryWaveAttempt), Error> {
        use crate::local_evaluation::selected::{accounting, intake};
        if old.execution_id() != retry.previous
            || previous.reservation.execution_id() != retry.previous
            || old.job_id != previous.draft.memory_source()?.job()
            || old.step_id != previous.draft.memory_source()?.step()
            || previous.draft.recovery_binding().is_some()
        {
            return Err(Error::GateClosed);
        }
        let pool = &self.resources().pool;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(storage)?;
        previous
            .draft
            .validate_dispatch_source_in(self, &mut tx)
            .await?;
        let reason = accounting::retryable_attempt_in(&mut tx, retry.previous)
            .await?
            .ok_or(Error::AccountingReviewRequired)?;
        let budget_revision: Option<i64> = sqlx::query_scalar(
            "SELECT w.revision FROM resource_executions e
             JOIN world_token_settings w ON w.world_id=e.world_id
                 AND w.current_period=e.period_id AND w.revision=e.configuration_revision
             JOIN memory_attempts o ON o.execution_id=?1
             JOIN memory_attempts p ON p.execution_id=e.id AND p.step_id=o.step_id
                 AND p.job_generation=o.job_generation
             WHERE e.id=?2 AND e.purpose='Summary'
               AND e.id=COALESCE((SELECT a.execution_id FROM selected_evaluation_retries a
                                  WHERE a.root_execution_id=?1 ORDER BY a.ordinal DESC LIMIT 1),?1)
               AND ?3=1+COALESCE((SELECT a.ordinal FROM selected_evaluation_retries a WHERE a.execution_id=e.id),0)
               AND NOT EXISTS(SELECT 1 FROM memory_candidates c WHERE c.execution_id=e.id)",
        )
        .bind(retry.root).bind(retry.previous).bind(retry.ordinal)
        .fetch_optional(&mut *tx).await.map_err(storage)?;
        let revision = budget_revision.ok_or(Error::GateClosed)?;
        let catalog = self.native_catalog();
        catalog
            .fail_memory_attempt_in(&mut tx, old, MemoryFailure::SummaryValidationFailed)
            .await?;
        let execution_id = uuid::Uuid::new_v4().to_string();
        let lease = catalog
            .start_memory_attempt_in(
                &mut tx,
                &uuid::Uuid::new_v4().to_string(),
                &old.step_id,
                old.step_generation,
                &execution_id,
                Some(old.execution_id()),
                None,
            )
            .await?;
        let binding = binding_in(&mut tx, &old.job_id, &execution_id).await?;
        let draft = NativeResourceDraft::for_memory_in(
            self,
            &mut tx,
            previous.draft.signal().clone(),
            binding,
        )
        .await?;
        // The step generation advances under this transaction. All other
        // bound payload, model and safety source facts must stay identical.
        let mut prior = previous.draft.identity().facts().clone();
        prior.safety_sha256 = draft.identity().facts().safety_sha256.clone();
        if &prior != draft.identity().facts() {
            return Err(Error::StaleBudgetSnapshot);
        }
        let reservation = self
            .resources()
            .reserve_turn_in(
                &mut tx,
                draft.world_id(),
                revision,
                vec![draft.postpaid_summary_request()?],
                clock,
                utc,
            )
            .await?
            .pop()
            .ok_or(Error::InvariantViolation)?;
        let source = draft.memory_source()?;
        let wave = uuid::Uuid::new_v4().to_string();
        let participants = serde_json::json!([{
            "job":source.job(), "step":source.step(), "execution":execution_id, "source":source.fingerprint(),
        }]);
        sqlx::query("INSERT INTO resource_memory_waves VALUES(?,?,?)")
            .bind(&wave)
            .bind(draft.world_id())
            .bind(participants.to_string())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_memory_wave_executions VALUES(?,?,?,?)")
            .bind(&execution_id)
            .bind(&wave)
            .bind(source.job())
            .bind(source.step())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        intake::link_retry_in(&mut tx, &execution_id, retry, &reason).await?;
        draft.validate_dispatch_source_in(self, &mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok((lease, ResourceMemoryWaveAttempt { draft, reservation }))
    }
}

#[cfg(test)]
pub(crate) fn fixture_measurement(job: &MemoryJob, text: &str, tokens: u64) -> MemoryMeasured {
    MemoryMeasured {
        key: job.measurement_key(),
        content_hash: hash(text),
        tokens,
    }
}

pub(super) async fn accounted_with_workflow_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    execution: &str,
    workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
) -> Result<(), Error> {
    match workflow {
        Some(permit) => permit.validate_finalization_in(tx, job).await?,
        None => guard_in(tx, job).await?,
    };
    let ready:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_effective_usage u WHERE u.execution_id=? AND u.total IS NOT NULL AND NOT EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=u.execution_id AND NOT EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)))").bind(execution).fetch_one(&mut **tx).await.map_err(storage)?;
    if !ready {
        return Err(Error::AccountingReviewRequired);
    }
    Ok(())
}
