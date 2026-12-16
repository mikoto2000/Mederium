//! Non-generative, finite Memory measurements. Cached numbers are progress
//! metrics only; they never grant generation or resource reservation authority.
use super::*;
use crate::{
    dispatch_permit::{DispatchPermit, SignalPermit},
    generation2::Generation2Store,
    resource_binding::NativeResourceDraft,
    resource_ledger::CountedResourceInput,
};
use mederium_engine::inference::Request;
use sqlx::{Sqlite, Transaction};
pub enum MemoryCountPreparation {
    Cached(MemoryMeasured),
    Ready(Box<NativeResourceDraft>),
}
pub(crate) struct MemoryCountSource {
    job: String,
    job_generation: i64,
    execution: String,
    agent: String,
    memory_revision: i64,
    key: String,
    content_hash: String,
    request_hash: String,
    input: String,
    output: u32,
    ratings: bool,
}
impl MemoryCountSource {
    pub(crate) fn job(&self) -> &str {
        &self.job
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
    pub(crate) fn input(&self) -> &str {
        &self.input
    }
    pub(crate) fn ratings(&self) -> bool {
        self.ratings
    }
    pub(crate) fn output(&self) -> u32 {
        self.output
    }
    pub(crate) fn fingerprint(&self) -> String {
        hash(&serde_json::json!({"job":self.job,"generation":self.job_generation,"key":self.key,"request":self.request_hash,"content":self.content_hash}).to_string())
    }
    pub(crate) async fn validate_in(&self, tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
        let job = snapshot::job_in(tx, &self.job).await?;
        validate_job_in(tx, &job).await?;
        if self.ratings {
            job.require_pressure_target_in(tx).await?;
        }
        let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_measurements WHERE execution_id=? AND job_id=? AND job_generation=? AND measurement_key=? AND content_hash=? AND request_hash=? AND state IN ('Pending','Complete'))").bind(&self.execution).bind(&self.job).bind(self.job_generation).bind(&self.key).bind(&self.content_hash).bind(&self.request_hash).fetch_one(&mut **tx).await.map_err(storage)?;
        if !valid || job.generation != self.job_generation || job.measurement_key() != self.key {
            return Err(Error::StaleBudgetSnapshot);
        }
        Ok(())
    }
}
async fn validate_job_in(tx: &mut Transaction<'_, Sqlite>, job: &MemoryJob) -> Result<(), Error> {
    job.require_current_summary_revision()?;
    let reset_required: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM memory_h1_reset_required x JOIN agents a ON a.world_id=x.world_id WHERE a.id=?)"
    ).bind(&job.agent_id).fetch_one(&mut **tx).await.map_err(storage)?;
    if reset_required {
        return Err(Error::GateClosed);
    }
    steps::context_current(tx, job).await?;
    if snapshot::head_in(tx, &job.agent_id).await?.revision != job.expected_head_revision {
        return Err(Error::StaleBudgetSnapshot);
    }
    let state: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
        .bind(&job.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if !matches!(
        state.as_str(),
        "Preparing" | "Running" | "BudgetWaiting" | "ResultMissing"
    ) {
        return Err(Error::GateClosed);
    }
    Ok(())
}
impl Generation2Store {
    pub async fn prepare_resource_memory_meter(
        &self,
        job: &str,
        text: &str,
        signal: SignalPermit,
    ) -> Result<MemoryCountPreparation, Error> {
        let request = payload::meter_request(text);
        self.prepare_resource_memory_count(job, &request, text, signal, None)
            .await
    }
    /// Native finite-planner request only. This endpoint can only count input;
    /// the resulting draft categorically rejects every generation dispatch.
    pub async fn prepare_resource_memory_fit(
        &self,
        job: &str,
        request: &Request,
        signal: SignalPermit,
    ) -> Result<MemoryCountPreparation, Error> {
        self.prepare_resource_memory_count(job, request, &request.input, signal, None)
            .await
    }
    pub(super) async fn prepare_recovery_memory_count(
        &self,
        job: &str,
        request: &Request,
        text: &str,
        signal: SignalPermit,
        recovery: &ActiveResourceMemoryRecovery,
    ) -> Result<MemoryCountPreparation, Error> {
        self.prepare_resource_memory_count(job, request, text, signal, Some(recovery))
            .await
    }
    async fn prepare_resource_memory_count(
        &self,
        job_id: &str,
        request: &Request,
        text: &str,
        signal: SignalPermit,
        recovery: Option<&ActiveResourceMemoryRecovery>,
    ) -> Result<MemoryCountPreparation, Error> {
        if !signal.is_current()
            || request.input.len() > 1024 * 1024
            || request.max_output == 0
            || request.purpose != mederium_engine::inference::Purpose::Summary
        {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let recovery_binding = match recovery {
            Some(active) => Some(active.binding_in(self, &mut tx, job_id).await?),
            None => None,
        };
        let job = snapshot::job_in(&mut tx, job_id).await?;
        validate_job_in(&mut tx, &job).await?;
        if request.max_output > job.options().output_limit {
            return Err(Error::InvalidInput);
        }
        let model = crate::resource_model::load_in(
            &mut tx,
            job.context
                .profile_id
                .as_deref()
                .ok_or(Error::ModelContractMissing)?,
        )
        .await?;
        let ratings = job.is_h1() && request.input.starts_with('[');
        if ratings {
            job.require_pressure_target_in(&mut tx).await?;
            h1::check_output_budget(&model, job.context.h1_candidates.len(), request.max_output)?;
        }
        let expected_payload = crate::resource_payload::FrozenResourcePayload::for_memory_job(
            &model.profile().model_id,
            request.max_output,
            &request.input,
            ratings,
        )?;
        let expected_payload = crate::resource_binding::bind_payload(&model, expected_payload)?;
        let estimated = if job.options().measurement_method == "LocalApproximation" {
            Some(
                i64::try_from(expected_payload.generation_body().len().div_ceil(4))
                    .map_err(|_| Error::Overflow)?,
            )
        } else {
            None
        };
        let expected_payload_sha = expected_payload.payload_sha256();
        let key = job.measurement_key();
        let content_hash = hash(text);
        let request_hash = hash(
            &serde_json::json!({"input":request.input,"output":request.max_output}).to_string(),
        );
        let prior:Option<(String,String,String,Option<i64>)>=sqlx::query_as("SELECT execution_id,content_hash,state,tokens FROM memory_measurements WHERE job_id=? AND job_generation=? AND measurement_key=? AND request_hash=?").bind(job_id).bind(job.generation).bind(&key).bind(&request_hash).fetch_optional(&mut *tx).await.map_err(storage)?;
        if let Some((execution, expected, state, tokens)) = prior {
            if expected != content_hash {
                return Err(Error::Conflict);
            }
            let receipt = if let Some(estimate) = estimated {
                Some(estimate)
            } else if matches!(state.as_str(), "Pending" | "Complete") {
                sqlx::query_scalar::<_,i64>("SELECT f.input_tokens FROM resource_metadata_counts m JOIN resource_metadata_headers h ON h.count_id=m.id JOIN resource_metadata_completions f ON f.count_id=m.id WHERE m.generation_id=? AND m.generation_sha256=? AND h.status BETWEEN 200 AND 299 AND f.status='Complete'").bind(&execution).bind(&expected_payload_sha).fetch_optional(&mut *tx).await.map_err(storage)?
            } else {
                None
            };
            if state == "Complete" && tokens != receipt {
                return Err(Error::Storage);
            }
            let tokens = receipt;
            if let Some(tokens) = tokens {
                sqlx::query("UPDATE memory_measurements SET state='Complete',tokens=? WHERE execution_id=? AND state='Pending'").bind(tokens).bind(&execution).execute(&mut *tx).await.map_err(storage)?;
                tx.commit().await.map_err(storage)?;
                return Ok(MemoryCountPreparation::Cached(MemoryMeasured {
                    key,
                    content_hash,
                    tokens: u64::try_from(tokens).map_err(|_| Error::Storage)?,
                }));
            }
            return Err(Error::AlreadySent);
        }
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_measurements WHERE job_id=? AND job_generation=?",
        )
        .bind(job_id)
        .bind(job.generation)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if count >= 1024 {
            return Err(Error::GateClosed);
        }
        let execution = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO memory_measurements(execution_id,job_id,job_generation,measurement_key,content_hash,request_hash) VALUES(?,?,?,?,?,?)").bind(&execution).bind(job_id).bind(job.generation).bind(&key).bind(&content_hash).bind(&request_hash).execute(&mut *tx).await.map_err(storage)?;
        if let Some(tokens) = estimated {
            sqlx::query(
                "UPDATE memory_measurements SET state='Complete',tokens=? WHERE execution_id=?",
            )
            .bind(tokens)
            .bind(&execution)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            tx.commit().await.map_err(storage)?;
            return Ok(MemoryCountPreparation::Cached(MemoryMeasured {
                key,
                content_hash,
                tokens: u64::try_from(tokens).map_err(|_| Error::Overflow)?,
            }));
        }
        let source = MemoryCountSource {
            job: job_id.into(),
            job_generation: job.generation,
            execution,
            agent: job.agent_id,
            memory_revision: job.expected_head_revision,
            key,
            content_hash,
            request_hash,
            input: request.input.clone(),
            output: request.max_output,
            ratings,
        };
        let draft = NativeResourceDraft::for_memory_count_with_recovery_in(
            self,
            &mut tx,
            signal,
            source,
            recovery_binding,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(MemoryCountPreparation::Ready(Box::new(draft)))
    }
    pub async fn complete_resource_memory_count(
        &self,
        draft: Box<NativeResourceDraft>,
        counted: CountedResourceInput,
    ) -> Result<MemoryMeasured, Error> {
        draft.validate_source(self).await?;
        let source = draft.memory_count_source()?;
        if counted.generation_id() != source.execution {
            return Err(Error::StaleBudgetSnapshot);
        }
        let tokens = counted.measured_input(draft.payload(), draft.token_contract())?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        source.validate_in(&mut tx).await?;
        let receipt:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_metadata_counts m JOIN resource_metadata_headers h ON h.count_id=m.id JOIN resource_metadata_completions f ON f.count_id=m.id WHERE m.generation_id=? AND m.generation_sha256=? AND h.status BETWEEN 200 AND 299 AND f.status='Complete' AND f.input_tokens=?)").bind(&source.execution).bind(draft.payload().payload_sha256()).bind(tokens).fetch_one(&mut *tx).await.map_err(storage)?;
        if !receipt {
            return Err(Error::GateClosed);
        }
        sqlx::query("UPDATE memory_measurements SET state='Complete',tokens=? WHERE execution_id=? AND state='Pending'").bind(tokens).bind(&source.execution).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(MemoryMeasured {
            key: source.key.clone(),
            content_hash: source.content_hash.clone(),
            tokens: u64::try_from(tokens).map_err(|_| Error::Storage)?,
        })
    }
}
