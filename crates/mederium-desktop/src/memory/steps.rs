use super::*;
use crate::storage::SqliteStore;
use mederium_domain::memory::JobLimits;
use sqlx::{Row, Sqlite, Transaction};

pub(super) async fn is_capacity_retry_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
) -> Result<bool, Error> {
    sqlx::query_scalar(
        "WITH RECURSIVE lineage(id,step,generation,depth) AS (
            SELECT execution_id,step_id,job_generation,0 FROM memory_attempts WHERE execution_id=?
            UNION ALL
            SELECT p.execution_id,p.step_id,p.job_generation,l.depth+1
            FROM lineage l JOIN memory_attempts a ON a.execution_id=l.id
            JOIN memory_attempts p ON p.execution_id=a.replaces_execution_id
            WHERE p.step_id=l.step AND p.job_generation=l.generation AND l.depth<3
         ) SELECT EXISTS(SELECT 1 FROM lineage l JOIN memory_capacity_retries c ON c.execution_id=l.id)",
    )
        .bind(execution)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)
}

pub(super) async fn context_current(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
) -> Result<(), Error> {
    let effective_profile =
        crate::resource_model::effective_profile_id_for_agent_in(tx, &job.agent_id)
            .await
            .ok();
    let row: (i64,i64,Option<String>,String) = sqlx::query_as("SELECT a.revision,w.revision,a.model_profile_id,(SELECT mode FROM inference_mode WHERE singleton=1) FROM agents a JOIN worlds w ON w.id=a.world_id WHERE a.id=?")
        .bind(&job.agent_id).fetch_one(&mut **tx).await.map_err(storage)?;
    if row.0 != job.context.agent_revision
        || row.1 != job.context.world_revision
        || row.3 != job.context.options.mode
        || job.context.options.mode != "Native"
        || job.require_current_summary_revision().is_err()
    {
        return Err(Error::Conflict);
    }
    let place:String=sqlx::query_scalar("SELECT json_extract(p.data,'$.markdown') FROM places p JOIN resident_placements r ON p.id=r.place_id WHERE r.agent_id=?")
        .bind(&job.agent_id).fetch_one(&mut **tx).await.map_err(storage)?;
    if place != job.context.place {
        return Err(Error::Conflict);
    }
    if job.context.capacity.as_ref()
        != Some(&snapshot::resident_capacity_in(tx, &job.agent_id).await?)
    {
        return Err(Error::Conflict);
    }
    if row.2 != job.context.profile_id
        && !(row.2.is_none() && effective_profile == job.context.profile_id)
    {
        return Err(Error::Conflict);
    }
    let profile = job
        .context
        .profile_id
        .as_deref()
        .ok_or(Error::ModelContractMissing)?;
    let model = crate::resource_model::load_in(tx, profile).await?;
    if Some(model.profile().revision) != job.context.profile_revision
        || Some(model.contract().revision()) != job.context.contract_revision
    {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub(super) const MAX_PLAN_RANGES: usize = 4096;

pub(super) async fn range_input(
    tx: &mut Transaction<'_, Sqlite>,
    job: &str,
    ranges: &[MemoryRange],
) -> Result<String, Error> {
    if ranges.is_empty() || ranges.len() > MAX_PLAN_RANGES {
        return Err(Error::InvalidInput);
    }
    let mut pieces = vec![];
    let mut used = std::collections::BTreeMap::<String, Vec<(usize, usize)>>::new();
    let mut bytes = 0usize;
    for range in ranges {
        let row: (String, String, String) =
            sqlx::query_as("SELECT job_id,text,content_hash FROM memory_sources WHERE id=?")
                .bind(&range.source_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        if row.0 != job || hash(&row.1) != row.2 || range.start >= range.end {
            return Err(Error::InvalidInput);
        }
        let part = row
            .1
            .get(range.start..range.end)
            .ok_or(Error::InvalidInput)?;
        bytes = bytes.checked_add(part.len() + 1).ok_or(Error::Overflow)?;
        if bytes > 1024 * 1024 {
            return Err(Error::InvalidInput);
        }
        used.entry(range.source_id.clone())
            .or_default()
            .push((range.start, range.end));
        pieces.push(part.to_owned());
    }
    for intervals in used.values_mut() {
        intervals.sort_unstable();
        if intervals.windows(2).any(|w| w[0].1 > w[1].0) {
            return Err(Error::InvalidInput);
        }
    }
    Ok(pieces.join("\n"))
}
pub(super) async fn step_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<MemoryStep, Error> {
    let row=sqlx::query("SELECT job_id,generation,depth,status,ranges_json,output_source_id,input_hash,output_limit,job_generation,ordinal,input_tokens FROM memory_steps WHERE id=?")
        .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    let job_id: String = row.get(0);
    let ranges: Vec<MemoryRange> =
        serde_json::from_str(&row.get::<String, _>(4)).map_err(|_| Error::Storage)?;
    let input = range_input(tx, &job_id, &ranges).await?;
    if hash(&input) != row.get::<String, _>(6) {
        return Err(Error::Storage);
    }
    let raw_limit: i64 = row.get(7);
    let output_limit = if raw_limit == 0 {
        snapshot::job_in(tx, &job_id).await?.options().target_tokens
    } else {
        u32::try_from(raw_limit).map_err(|_| Error::Storage)?
    };
    Ok(MemoryStep {
        job_generation: row.get(8),
        ordinal: row.get(9),
        id: id.into(),
        job_id,
        generation: row.get(1),
        depth: row.get::<i64, _>(2) as u8,
        status: row.get(3),
        ranges,
        input,
        output_source: row.get(5),
        output_limit,
        source_tokens: row
            .get::<Option<i64>, _>(10)
            .map(u64::try_from)
            .transpose()
            .map_err(|_| Error::Storage)?,
    })
}
fn key(job: &MemoryJob) -> String {
    format!(
        "memory-meter-v1:{}:{}:{}:{}:{}",
        job.context.options.measurement_method,
        job.context.profile_id.as_deref().unwrap_or_default(),
        job.context.profile_revision.unwrap_or(0),
        job.context.contract_revision.unwrap_or(0),
        payload::SUMMARY_VERSION
    )
}
impl MemoryJob {
    pub(super) fn measurement_key(&self) -> String {
        key(self)
    }
}

impl SqliteStore {
    pub async fn memory_step(&self, id: &str) -> Result<MemoryStep, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let step = step_in(&mut tx, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(step)
    }
    pub(super) async fn plan_memory_step_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        job_id: &str,
        generation: i64,
        ranges: &[MemoryRange],
        depth: u8,
    ) -> Result<MemoryStep, Error> {
        if id.is_empty() || id.len() > 128 {
            return Err(Error::InvalidInput);
        }
        let job = snapshot::job_in(tx, job_id).await?;
        context_current(tx, &job).await?;
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(job_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if job.generation != generation
            || !matches!(status.as_str(), "Preparing" | "Running")
            || depth == 0
            || depth > job.options().max_depth
        {
            return Err(Error::Conflict);
        }
        let input = range_input(tx, job_id, ranges).await?;
        for range in ranges {
            let producer: Option<String> =
                sqlx::query_scalar("SELECT producer_step_id FROM memory_sources WHERE id=?")
                    .bind(&range.source_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
            if let Some(parent) = producer {
                let parent = step_in(tx, &parent).await?;
                if parent.status != "Accepted"
                    || parent.job_generation > job.generation
                    || (parent.job_generation == job.generation && parent.depth >= depth)
                {
                    return Err(Error::Conflict);
                }
            }
        }
        let ordinal: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_steps WHERE job_id=?")
            .bind(job_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        let planned: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_steps WHERE job_id=? AND job_generation=?",
        )
        .bind(job_id)
        .bind(job.generation)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if planned >= 1024 {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO memory_steps(id,job_id,ordinal,depth,ranges_json,input_hash,job_generation) VALUES(?,?,?,?,?,?,?)")
            .bind(id).bind(job_id).bind(ordinal).bind(i64::from(depth)).bind(serde_json::to_string(ranges).map_err(|_|Error::InvalidInput)?).bind(hash(&input)).bind(job.generation).execute(&mut **tx).await.map_err(storage)?;
        step_in(tx, id).await
    }
    pub async fn start_memory_attempt(
        &self,
        command: &str,
        step_id: &str,
        expected: i64,
        execution: &str,
        replaces: Option<&str>,
    ) -> Result<MemoryAttempt, Error> {
        self.start_memory_attempt_with_workflow(
            command, step_id, expected, execution, replaces, None,
        )
        .await
    }
    pub(super) async fn start_memory_attempt_with_workflow(
        &self,
        command: &str,
        step_id: &str,
        expected: i64,
        execution: &str,
        replaces: Option<&str>,
        workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
    ) -> Result<MemoryAttempt, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let result = self
            .start_memory_attempt_in(
                &mut tx, command, step_id, expected, execution, replaces, workflow,
            )
            .await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn start_memory_attempt_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        step_id: &str,
        expected: i64,
        execution: &str,
        replaces: Option<&str>,
        workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
    ) -> Result<MemoryAttempt, Error> {
        if command.is_empty()
            || execution.is_empty()
            || command.len() > 128
            || execution.len() > 128
        {
            return Err(Error::InvalidInput);
        }
        let fingerprint = serde_json::to_string(&(step_id, expected, execution, replaces))
            .map_err(|_| Error::InvalidInput)?;
        let step = step_in(tx, step_id).await?;
        let job = snapshot::job_in(tx, &step.job_id).await?;
        let prior: Option<String> = sqlx::query_scalar(
            "SELECT fingerprint FROM memory_attempt_commands WHERE command_id=?",
        )
        .bind(command)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        if let Some(prior) = prior {
            if prior != fingerprint {
                return Err(Error::Conflict);
            }
            return Ok(MemoryAttempt {
                job_id: job.id,
                step_id: step.id,
                execution_id: execution.into(),
                job_generation: job.generation,
                step_generation: step.generation,
                fresh: false,
                postprocess: false,
            });
        }
        match workflow {
            Some(permit) => permit.validate_in(tx, &job).await?,
            None => resource::guard_in(tx, &job).await?,
        };
        context_current(tx, &job).await?;
        frontier::validate_step_in(tx, &job, &step).await?;
        let row: (String, i64) =
            sqlx::query_as("SELECT status,started_steps FROM memory_jobs WHERE id=?")
                .bind(&job.id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        if matches!(row.0.as_str(), "Committed" | "Superseded")
            || step.job_generation != job.generation
            || step.generation != expected
            || step.status == "Accepted"
        {
            return Err(Error::Conflict);
        }
        let selected: Option<String> =
            sqlx::query_scalar("SELECT selected_execution_id FROM memory_steps WHERE id=?")
                .bind(step_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        match (replaces, selected) {
            (None, None)
                if expected == 0
                    && step.status == "Planned"
                    && matches!(row.0.as_str(), "Preparing" | "Running") => {}
            (Some(old), Some(selected)) if selected == old => {
                let state: String =
                    sqlx::query_scalar("SELECT state FROM memory_attempts WHERE execution_id=?")
                        .bind(old)
                        .fetch_one(&mut **tx)
                        .await
                        .map_err(storage)?;
                if !matches!(state.as_str(), "ResultMissing" | "Rejected") {
                    return Err(Error::Conflict);
                }
            }
            _ => return Err(Error::Conflict),
        }
        let mut limits = JobLimits::restore(
            job.options().max_depth,
            job.options().max_steps,
            u16::try_from(row.1).map_err(|_| Error::Storage)?,
        )?;
        limits.start_step(step.depth)?;
        let next = expected.checked_add(1).ok_or(Error::Overflow)?;
        let lineage = if let Some(old) = replaces {
            Some(old.to_owned())
        } else if job.generation > 1 {
            let started:i64=sqlx::query_scalar("SELECT count(*) FROM memory_attempts WHERE job_generation=? AND step_id IN (SELECT id FROM memory_steps WHERE job_id=?)").bind(job.generation).bind(&job.id).fetch_one(&mut **tx).await.map_err(storage)?;
            if started == 0 {
                sqlx::query_scalar("SELECT a.execution_id FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id WHERE s.job_id=? AND a.job_generation<? AND s.selected_execution_id=a.execution_id AND a.state IN ('ResultMissing','Rejected') ORDER BY a.job_generation DESC,s.ordinal DESC LIMIT 1").bind(&job.id).bind(job.generation).fetch_optional(&mut **tx).await.map_err(storage)?
            } else {
                None
            }
        } else {
            None
        };
        let capacity_retry = if let Some(replaced) = replaces {
            let failure: Option<String> =
                sqlx::query_scalar("SELECT failure FROM memory_attempts WHERE execution_id=?")
                    .bind(replaced)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
            if failure.as_deref() == Some(MemoryFailure::LongCapacityExceeded.code()) {
                if job.is_h1() || workflow.is_some() {
                    return Err(Error::GateClosed);
                }
                resource::accounted_with_workflow_in(tx, &job, replaced, None).await?;
                let eligible: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM resource_effective_usage WHERE execution_id=? AND total IS NOT NULL
                     AND (json_extract(evidence, '$.reported.total') IS NOT NULL OR
                          (json_extract(evidence, '$.reported.input') IS NOT NULL
                           AND json_extract(evidence, '$.reported.output') IS NOT NULL)))
                     AND NOT EXISTS(SELECT 1 FROM memory_capacity_retries WHERE job_id=?)",
                ).bind(replaced).bind(&job.id).fetch_one(&mut **tx).await.map_err(storage)?;
                if !eligible {
                    return Err(Error::GateClosed);
                }
                Some(replaced)
            } else {
                None
            }
        } else {
            None
        };
        sqlx::query("INSERT INTO memory_attempts(execution_id,step_id,generation,replaces_execution_id,state,job_generation) VALUES(?,?,?,?,'Prepared',?)")
            .bind(execution).bind(step_id).bind(next).bind(lineage).bind(job.generation).execute(&mut **tx).await.map_err(storage)?;
        if let Some(replaced) = capacity_retry {
            sqlx::query("INSERT INTO memory_capacity_retries VALUES(?,?,?)")
                .bind(&job.id)
                .bind(replaced)
                .bind(execution)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("UPDATE memory_steps SET generation=?,selected_execution_id=?,status='Prepared' WHERE id=? AND generation=?")
            .bind(next).bind(execution).bind(step_id).bind(expected).execute(&mut **tx).await.map_err(storage)?;
        sqlx::query(
            "UPDATE memory_jobs SET started_steps=?,status='Running',failure=NULL WHERE id=?",
        )
        .bind(i64::from(limits.started_steps()))
        .bind(&job.id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query("INSERT INTO memory_attempt_commands VALUES(?,?,?)")
            .bind(command)
            .bind(fingerprint)
            .bind(execution)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(MemoryAttempt {
            job_id: job.id,
            step_id: step.id,
            execution_id: execution.into(),
            job_generation: job.generation,
            step_generation: next,
            fresh: true,
            postprocess: false,
        })
    }
    pub async fn fail_memory_attempt(
        &self,
        lease: &MemoryAttempt,
        failure: MemoryFailure,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.fail_memory_attempt_in(&mut tx, lease, failure).await?;
        tx.commit().await.map_err(storage)
    }
    pub(super) async fn fail_memory_attempt_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        lease: &MemoryAttempt,
        failure: MemoryFailure,
    ) -> Result<(), Error> {
        if !lease.fresh && !lease.postprocess {
            return Err(Error::GateClosed);
        }
        let generation: i64 = sqlx::query_scalar("SELECT generation FROM memory_jobs WHERE id=?")
            .bind(&lease.job_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if generation != lease.job_generation {
            return Err(Error::Conflict);
        }
        let selected:Option<(String,i64)>=sqlx::query_as("SELECT selected_execution_id,generation FROM memory_steps WHERE id=? AND status='Prepared'")
            .bind(&lease.step_id).fetch_optional(&mut **tx).await.map_err(storage)?;
        if selected != Some((lease.execution_id.clone(), lease.step_generation)) {
            return Err(Error::Conflict);
        }
        let received: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM memory_candidates WHERE execution_id=?)",
        )
        .bind(&lease.execution_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        let postprocess_wait = received
            && matches!(
                failure,
                MemoryFailure::BudgetWaiting
                    | MemoryFailure::InputCountUnavailable
                    | MemoryFailure::Interrupted
                    | MemoryFailure::ProviderFailed
                    | MemoryFailure::ResultMissing
            );
        // A metadata count is not a generation attempt. Once a generation
        // reservation exists, even an unsent terminal ID cannot be reused.
        let unused: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions WHERE id=?")
            .bind(&lease.execution_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        let failure = if !received
            && unused > 0
            && matches!(
                failure,
                MemoryFailure::BudgetWaiting | MemoryFailure::InputCountUnavailable
            ) {
            MemoryFailure::ResultMissing
        } else {
            failure
        };
        let unsent_wait = !received
            && matches!(
                failure,
                MemoryFailure::BudgetWaiting | MemoryFailure::InputCountUnavailable
            )
            && unused == 0;
        let attempt_state = if postprocess_wait || unsent_wait {
            "Prepared"
        } else if received {
            "Rejected"
        } else {
            "ResultMissing"
        };
        sqlx::query("UPDATE memory_attempts SET state=?,failure=? WHERE execution_id=? AND state='Prepared'")
            .bind(attempt_state).bind(failure.code()).bind(&lease.execution_id).execute(&mut **tx).await.map_err(storage)?;
        sqlx::query("UPDATE memory_steps SET status=? WHERE id=?")
            .bind(if postprocess_wait || unsent_wait {
                "Prepared"
            } else {
                failure.status()
            })
            .bind(&lease.step_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE memory_jobs SET status=?,failure=? WHERE id=? AND generation=? AND status NOT IN ('Committed','Superseded')")
            .bind(failure.status()).bind(failure.code()).bind(&lease.job_id).bind(lease.job_generation).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }
    /// Resume only a generation ID which has never had a reservation. A
    /// completed non-generative count can remain evidence for the first send;
    /// it does not revive any cancelled, claimed or uncertain generation.
    pub(super) async fn resume_unsent_memory_attempt(
        &self,
        step_id: &str,
    ) -> Result<Option<MemoryAttempt>, Error> {
        self.resume_unsent_memory_attempt_with_workflow(step_id, None)
            .await
    }
    pub(super) async fn resume_unsent_memory_attempt_with_workflow(
        &self,
        step_id: &str,
        workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
    ) -> Result<Option<MemoryAttempt>, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let step = step_in(&mut tx, step_id).await?;
        let job = snapshot::job_in(&mut tx, &step.job_id).await?;
        match workflow {
            Some(permit) => permit.validate_in(&mut tx, &job).await?,
            None => resource::guard_in(&mut tx, &job).await?,
        };
        if step.job_generation != job.generation {
            return Ok(None);
        }
        context_current(&mut tx, &job).await?;
        frontier::validate_step_in(&mut tx, &job, &step).await?;
        let execution: Option<String> =
            sqlx::query_scalar("SELECT a.execution_id FROM memory_attempts a JOIN memory_steps s ON s.selected_execution_id=a.execution_id JOIN memory_jobs j ON j.id=s.job_id WHERE s.id=? AND s.status='Prepared' AND a.state='Prepared' AND a.generation=s.generation AND a.failure IN ('MemoryBudgetWaiting','MemoryInputCountUnavailable') AND j.status='BudgetWaiting' AND j.failure=a.failure AND NOT EXISTS(SELECT 1 FROM memory_candidates c WHERE c.execution_id=a.execution_id) AND NOT EXISTS(SELECT 1 FROM resource_executions e WHERE e.id=a.execution_id)").bind(step_id).fetch_optional(&mut *tx).await.map_err(storage)?
        ;
        let Some(execution_id) = execution else {
            return Ok(None);
        };
        sqlx::query("UPDATE memory_jobs SET status='Running',failure=NULL WHERE id=?")
            .bind(&job.id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(Some(MemoryAttempt {
            job_id: job.id,
            step_id: step.id,
            execution_id,
            job_generation: job.generation,
            step_generation: step.generation,
            fresh: true,
            postprocess: false,
        }))
    }
    pub async fn accept_memory_result(
        &self,
        lease: &MemoryAttempt,
        text: &str,
        before: MemoryMeasured,
        after: MemoryMeasured,
    ) -> Result<(), Error> {
        self.accept_memory_result_checked(lease, text, before, after, || true)
            .await
    }
    pub(super) async fn accept_memory_result_checked(
        &self,
        lease: &MemoryAttempt,
        text: &str,
        before: MemoryMeasured,
        after: MemoryMeasured,
        current: impl FnOnce() -> bool,
    ) -> Result<(), Error> {
        self.accept_memory_result_with_workflow(lease, text, before, after, current, None)
            .await
    }
    pub(super) async fn accept_memory_result_with_workflow(
        &self,
        lease: &MemoryAttempt,
        text: &str,
        before: MemoryMeasured,
        after: MemoryMeasured,
        current: impl FnOnce() -> bool,
        workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
    ) -> Result<(), Error> {
        if (!lease.fresh && !lease.postprocess)
            || text.trim().is_empty()
            || text.len() > 1024 * 1024
        {
            return Err(Error::InvalidInput);
        }
        if lease.fresh {
            self.record_memory_candidate(lease, text).await?;
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if !current() {
            return Err(Error::GateClosed);
        }
        let job = snapshot::job_in(&mut tx, &lease.job_id).await?;
        context_current(&mut tx, &job).await?;
        let step = step_in(&mut tx, &lease.step_id).await?;
        let selected: Option<String> =
            sqlx::query_scalar("SELECT selected_execution_id FROM memory_steps WHERE id=?")
                .bind(&step.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let job_status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(&job.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if job.generation != lease.job_generation
            || (step.job_generation != job.generation && !lease.postprocess)
            || step.generation != lease.step_generation
            || selected.as_deref() != Some(&lease.execution_id)
            || step.status != "Prepared"
            || job_status != "Running"
        {
            return Err(Error::Conflict);
        }
        let candidate_hash: Option<String> =
            sqlx::query_scalar("SELECT content_hash FROM memory_candidates WHERE execution_id=?")
                .bind(&lease.execution_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if candidate_hash.as_deref() != Some(hash(text).as_str()) {
            return Err(Error::Conflict);
        }
        if before.key != job.measurement_key()
            || after.key != job.measurement_key()
            || before.content_hash != hash(&step.input)
            || after.content_hash != hash(text)
        {
            return Err(Error::InvalidInput);
        }
        JobLimits::new(job.options().max_depth, job.options().max_steps)?
            .accept_summary(after.tokens, step.output_limit)?;
        candidates::validate_execution(&mut tx, &job, &lease.execution_id).await?;
        resource::accounted_with_workflow_in(&mut tx, &job, &lease.execution_id, workflow).await?;
        let selected = if job.is_h1() {
            if !super::h1::covers_all(&job, &step.ranges) {
                return Err(Error::InvalidInput);
            }
            Some(super::h1::materialize_job(&job, text)?)
        } else {
            None
        };
        let text = selected
            .as_ref()
            .map_or(text, |result| result.body.as_str());
        let frontier = frontier::read_in(&mut tx, &job).await?;
        if frontier
            .nodes
            .iter()
            .map(|node| &node.range)
            .eq(step.ranges.iter())
            && mederium_domain::memory::MemoryUnits::from_text(text) > job.long_capacity()?
        {
            return Err(Error::MemoryCapacityExceeded);
        }
        let ordinal: i64 = sqlx::query_scalar(
            "SELECT COALESCE(max(ordinal),-1)+1 FROM memory_sources WHERE job_id=?",
        )
        .bind(&job.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let output_source = format!("{}:output", step.id);
        sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash,producer_step_id) VALUES(?,?,?,'Staging',0,?,?,?)")
            .bind(&output_source).bind(&job.id).bind(ordinal).bind(text).bind(hash(text)).bind(&step.id).execute(&mut *tx).await.map_err(storage)?;
        if let Some(result) = &selected {
            sqlx::query("INSERT INTO memory_h1_results VALUES(?,?,?,?)")
                .bind(&output_source)
                .bind(result.version)
                .bind(&result.entries)
                .bind(hash(&result.entries))
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        frontier::adopt_in(&mut tx, &job, &step, &output_source, text.len()).await?;
        sqlx::query("UPDATE memory_steps SET status='Accepted',output_source_id=?,input_tokens=?,output_tokens=? WHERE id=?")
            .bind(output_source).bind(i64::try_from(before.tokens).map_err(|_|Error::Overflow)?).bind(i64::try_from(after.tokens).map_err(|_|Error::Overflow)?).bind(&step.id).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query(
            "UPDATE memory_attempts SET state='Accepted',failure=NULL WHERE execution_id=?",
        )
        .bind(&lease.execution_id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}

impl SqliteStore {
    /// Freeze the advisory goal before a new attempt. Prepared/replayed
    /// executions retain their original immutable request and existing goal.
    pub(crate) async fn freeze_memory_goal(
        &self,
        id: &str,
        before: &MemoryMeasured,
    ) -> Result<Option<u64>, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let step = step_in(&mut tx, id).await?;
        let job = snapshot::job_in(&mut tx, &step.job_id).await?;
        context_current(&mut tx, &job).await?;
        if step.status != "Planned" {
            return Ok(step.source_tokens);
        }
        if before.key != job.measurement_key() || before.content_hash != hash(&step.input) {
            return Err(Error::InvalidInput);
        }
        if let Some(value) = step.source_tokens {
            if value != before.tokens {
                return Err(Error::Conflict);
            }
        } else {
            let count=sqlx::query("UPDATE memory_steps SET input_tokens=? WHERE id=? AND status='Planned' AND input_tokens IS NULL").bind(i64::try_from(before.tokens).map_err(|_|Error::Overflow)?).bind(id).execute(&mut *tx).await.map_err(storage)?.rows_affected();
            if count != 1 {
                return Err(Error::Conflict);
            }
        }
        tx.commit().await.map_err(storage)?;
        Ok(Some(before.tokens))
    }
}
