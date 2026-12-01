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
    execution: String,
    agent: String,
    memory_revision: i64,
    fingerprint: String,
    input: String,
    output: u32,
}
impl MemoryDraftSource {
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
    pub(crate) async fn validate_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        dispatch: bool,
    ) -> Result<(), Error> {
        let current = binding_in(tx, &self.job, &self.execution).await?;
        if current.fingerprint != self.fingerprint {
            return Err(Error::StaleBudgetSnapshot);
        }
        if dispatch {
            let linked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_memory_wave_executions WHERE execution_id=? AND job_id=?)").bind(&self.execution).bind(&self.job).fetch_one(&mut **tx).await.map_err(storage)?;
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
    let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
        .bind(&job.agent_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    crate::resource_ledger::ResourceLedger::normal_commit_guard_in(tx, &world).await
}
async fn binding_in(
    tx: &mut Transaction<'_, Sqlite>,
    job_id: &str,
    execution: &str,
) -> Result<MemoryDraftSource, Error> {
    let job = snapshot::job_in(tx, job_id).await?;
    if job.context.prompt_revision != RESOURCE_SUMMARY_REVISION {
        return Err(Error::GateClosed);
    }
    steps::context_current(tx, &job).await?;
    let row=sqlx::query("SELECT s.id,s.generation,s.job_generation,a.generation AS attempt_generation,a.job_generation AS attempt_job_generation FROM memory_steps s JOIN memory_attempts a ON a.execution_id=s.selected_execution_id JOIN memory_jobs j ON j.id=s.job_id WHERE s.job_id=? AND a.execution_id=? AND s.status='Prepared' AND a.state='Prepared' AND j.status='Running'").bind(job_id).bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    if row.get::<i64, _>("generation") != row.get::<i64, _>("attempt_generation")
        || row.get::<i64, _>("job_generation") != job.generation
        || row.get::<i64, _>("attempt_job_generation") != job.generation
    {
        return Err(Error::Conflict);
    }
    let step = steps::step_in(tx, &row.get::<String, _>("id")).await?;
    frontier::validate_step_in(tx, &job, &step).await?;
    let request = runner::summary_request(
        &job,
        &step.ranges,
        execution,
        step.output_limit,
        step.source_tokens,
    )?;
    let fingerprint=hash(&serde_json::json!({"job":job.id,"jobGeneration":job.generation,"expectedHead":job.expected_head_revision,"step":step.id,"stepGeneration":step.generation,"inputHash":hash(&request.input),"output":request.max_output}).to_string());
    Ok(MemoryDraftSource {
        job: job.id,
        execution: execution.into(),
        agent: job.agent_id,
        memory_revision: job.expected_head_revision,
        fingerprint,
        input: request.input,
        output: request.max_output,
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
