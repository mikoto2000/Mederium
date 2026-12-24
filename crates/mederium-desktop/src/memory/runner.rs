pub(crate) use super::payload::summary_request;
use super::*;
use crate::storage::SqliteStore;
use mederium_domain::memory::{next_window, refine_window, NodeState};
use mederium_engine::inference::Request;

pub enum MemoryWorkError {
    Infrastructure(Error),
    Blocked(MemoryFailure),
    InputTooLarge,
}
impl From<Error> for MemoryWorkError {
    fn from(value: Error) -> Self {
        Self::Infrastructure(value)
    }
}
pub enum MemoryRunOutcome {
    Committed,
    Blocked(MemoryFailure),
}

/// Application ports: measurement is explicitly model-bound. A mock scalar
/// meter is never silently substituted for a real tokenizer/count endpoint.
#[allow(async_fn_in_trait)]
pub trait MemoryBackend {
    fn is_current(&self) -> bool {
        true
    }
    /// Workflow ports preserve ordinary admission by default. A native finite
    /// recovery backend must separately supply its opaque transaction permit.
    async fn begin_attempt(
        &mut self,
        store: &SqliteStore,
        step: &str,
        execution: &str,
    ) -> Result<MemoryAttempt, Error> {
        store
            .start_memory_attempt(&uuid::Uuid::new_v4().to_string(), step, 0, execution, None)
            .await
    }
    async fn before_capacity_retry(&mut self, _previous: &MemoryAttempt) -> Result<(), Error> {
        Ok(())
    }
    async fn begin_capacity_retry(
        &mut self,
        store: &SqliteStore,
        previous: &MemoryAttempt,
    ) -> Result<MemoryAttempt, Error> {
        self.before_capacity_retry(previous).await?;
        store
            .start_memory_attempt(
                &uuid::Uuid::new_v4().to_string(),
                &previous.step_id,
                previous.step_generation,
                &uuid::Uuid::new_v4().to_string(),
                Some(previous.execution_id()),
            )
            .await
    }
    async fn resume_unsent(
        &mut self,
        store: &SqliteStore,
        step: &str,
    ) -> Result<Option<MemoryAttempt>, Error> {
        store.resume_unsent_memory_attempt(step).await
    }
    async fn accept_result(
        &mut self,
        store: &SqliteStore,
        lease: &MemoryAttempt,
        text: &str,
        before: MemoryMeasured,
        after: MemoryMeasured,
    ) -> Result<(), Error> {
        store
            .accept_memory_result_checked(lease, text, before, after, || self.is_current())
            .await
    }
    async fn commit_empty(&mut self, store: &SqliteStore, job: &MemoryJob) -> Result<(), Error> {
        store
            .commit_empty_memory_job(&job.id, job.generation, || self.is_current())
            .await
    }
    async fn commit_head(
        &mut self,
        store: &SqliteStore,
        job: &MemoryJob,
        step: &str,
    ) -> Result<(), Error> {
        store
            .commit_memory_head_checked(&job.id, job.generation, step, || self.is_current())
            .await
    }
    fn preferred_cut(&self, _source: &str, _start: usize, _end: usize) -> Option<usize> {
        None
    }
    async fn measure(
        &mut self,
        job: &MemoryJob,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError>;
    async fn fits(&mut self, job: &MemoryJob, request: &Request) -> Result<bool, MemoryWorkError>;
    /// Every execution ID has one send. The returned lease identifies the
    /// actual selected generation, including after an isolated retry.
    async fn generate(
        &mut self,
        job: &MemoryJob,
        request: &Request,
        lease: MemoryAttempt,
    ) -> (MemoryAttempt, Result<String, MemoryWorkError>);
}

fn state_nodes(job: &MemoryJob, frontier: &MemoryFrontier) -> Result<Vec<NodeState>, Error> {
    frontier
        .nodes
        .iter()
        .map(|node| {
            let source = job
                .sources
                .iter()
                .find(|s| s.id == node.range.source_id)
                .ok_or(Error::Storage)?;
            Ok(NodeState {
                ready: node.ready,
                depth: node.depth,
                group: source.turn_number as u64,
            })
        })
        .collect()
}
fn range_text(job: &MemoryJob, ranges: &[MemoryRange]) -> Result<String, Error> {
    ranges
        .iter()
        .map(|range| {
            let source = job
                .sources
                .iter()
                .find(|s| s.id == range.source_id)
                .ok_or(Error::Storage)?;
            source
                .text
                .get(range.start..range.end)
                .map(str::to_owned)
                .ok_or(Error::InvalidInput)
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|pieces| pieces.join("\n"))
}
async fn blocked(
    store: &SqliteStore,
    job: &MemoryJob,
    reason: MemoryFailure,
) -> Result<MemoryRunOutcome, Error> {
    store
        .mark_memory_job_failure(&job.id, job.generation, reason)
        .await?;
    Ok(MemoryRunOutcome::Blocked(reason))
}
async fn work_error(
    store: &SqliteStore,
    job: &MemoryJob,
    error: MemoryWorkError,
) -> Result<MemoryRunOutcome, Error> {
    match error {
        MemoryWorkError::Infrastructure(error) => Err(error),
        MemoryWorkError::Blocked(reason) => blocked(store, job, reason).await,
        MemoryWorkError::InputTooLarge => {
            blocked(store, job, MemoryFailure::ConfigurationBlocked).await
        }
    }
}
fn reason(code: Option<&str>) -> MemoryFailure {
    match code {
        Some("MemoryLongCapacityExceeded") => MemoryFailure::LongCapacityExceeded,
        Some("MemoryLegacyCapacityJob") => MemoryFailure::LegacyCapacityJob,
        Some("MemoryNoProgress") => MemoryFailure::NoProgress,
        Some("MemorySummaryValidationFailed") => MemoryFailure::SummaryValidationFailed,
        Some("MemoryLimitReached") => MemoryFailure::LimitReached,
        Some("MemorySourceRangeLimit") => MemoryFailure::SourceRangeLimit,
        Some("ProviderContextExceeded") => MemoryFailure::ProviderContextExceeded,
        Some("MemoryConfigurationBlocked") => MemoryFailure::ConfigurationBlocked,
        Some("MemoryBudgetWaiting") => MemoryFailure::BudgetWaiting,
        Some("MemoryInputCountUnavailable") => MemoryFailure::InputCountUnavailable,
        _ => MemoryFailure::ResultMissing,
    }
}
impl SqliteStore {
    pub async fn mark_memory_job_failure(
        &self,
        id: &str,
        generation: i64,
        failure: MemoryFailure,
    ) -> Result<(), Error> {
        let changed=sqlx::query("UPDATE memory_jobs SET status=?,failure=? WHERE id=? AND generation=? AND status NOT IN ('Committed','Superseded')")
            .bind(failure.status()).bind(failure.code()).bind(id).bind(generation).execute(&self.pool).await.map_err(storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

/// At most a finite job; successful staging survives every returned failure.
/// The caller controls the world lifecycle and must keep its original fence.
pub async fn run_memory_job<B: MemoryBackend>(
    store: &SqliteStore,
    backend: &mut B,
    job_id: &str,
) -> Result<MemoryRunOutcome, Error> {
    crate::profile::measure(crate::profile::Operation::MemoryCompression, crate::profile::Ids::default(), async {
    let mut capacity_retry = None;
    for _ in 0..4096 {
        if !backend.is_current() {
            return Err(Error::GateClosed);
        }
        let job = store.memory_job(job_id).await?;
        let (status, failure): (String, Option<String>) =
            sqlx::query_as("SELECT status,failure FROM memory_jobs WHERE id=?")
                .bind(job_id)
                .fetch_one(&store.pool)
                .await
                .map_err(storage)?;
        if status == "Committed" {
            return Ok(MemoryRunOutcome::Committed);
        }
        if failure.as_deref() == Some(MemoryFailure::LegacyCapacityJob.code()) {
            return Ok(MemoryRunOutcome::Blocked(MemoryFailure::LegacyCapacityJob));
        }
        if status == "Superseded" {
            return Err(Error::Conflict);
        }
        if status == "ResultMissing" && failure.as_deref() == Some(MemoryFailure::Interrupted.code()) {
            let interrupted_recovery: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM resource_memory_recovery_approvals
                 WHERE job_id=? AND generation=?)",
            ).bind(&job.id).bind(job.generation).fetch_one(&store.pool).await.map_err(storage)?;
            if interrupted_recovery {
                return Ok(MemoryRunOutcome::Blocked(MemoryFailure::Interrupted));
            }
        }
        {
            let mut tx = store.pool.begin().await.map_err(storage)?;
            steps::context_current(&mut tx, &job).await?;
            tx.commit().await.map_err(storage)?;
        }
        if job.source_turn_count > 0 && job.sources.iter().all(|s| s.kind == "PreviousSummary") {
            backend.commit_empty(store,&job).await?;
            return Ok(MemoryRunOutcome::Committed);
        }
        let started: i64 = sqlx::query_scalar("SELECT started_steps FROM memory_jobs WHERE id=?")
            .bind(job_id)
            .fetch_one(&store.pool)
            .await
            .map_err(storage)?;
        let pending:Option<String>=sqlx::query_scalar("SELECT s.id FROM memory_steps s WHERE s.job_id=? AND s.status!='Accepted' AND (s.job_generation=? OR EXISTS(SELECT 1 FROM memory_generation_receipts g WHERE g.job_id=s.job_id AND g.new_generation=? AND g.postprocess_step_id=s.id)) ORDER BY s.ordinal LIMIT 1")
            .bind(job_id).bind(job.generation).bind(job.generation).fetch_optional(&store.pool).await.map_err(storage)?;
        if let Some(id) = pending {
            let step = store.memory_step(&id).await?;
            let candidate = if step.status == "Prepared" {
                store.resume_memory_candidate(&id).await?
            } else {
                None
            };
            let unused = if candidate.is_none() && step.status == "Prepared" {
                if let Some(lease) = capacity_retry.take() {
                    Some(lease)
                } else {
                    backend.resume_unsent(store,&id).await?
                }
            } else {
                None
            };
            let (lease, text, before) = if let Some(candidate) = candidate {
                let before = match backend.measure(&job, &step.input).await {
                    Ok(value) => value,
                    Err(error) => {
                        if let MemoryWorkError::Blocked(reason) = error {
                            store
                                .fail_memory_attempt(&candidate.attempt, reason)
                                .await?;
                            return Ok(MemoryRunOutcome::Blocked(reason));
                        }
                        return work_error(store, &job, error).await;
                    }
                };
                (candidate.attempt, candidate.text, before)
            } else if unused.is_some()
                || (step.status == "Planned"
                    && matches!(status.as_str(), "Preparing" | "Running" | "BudgetWaiting"))
            {
                if unused.is_none() && started >= i64::from(job.options().max_steps) {
                    return blocked(store, &job, MemoryFailure::LimitReached).await;
                }
                if status == "BudgetWaiting" {
                    sqlx::query("UPDATE memory_jobs SET status='Running',failure=NULL WHERE id=?")
                        .bind(job_id)
                        .execute(&store.pool)
                        .await
                        .map_err(storage)?;
                }
                let before = match backend.measure(&job, &step.input).await {
                    Ok(value) => value,
                    Err(error) => return work_error(store, &job, error).await,
                };
                let source_tokens = store.freeze_memory_goal(&step.id, &before).await?;
                let lease = if let Some(unused) = unused {
                    unused
                } else {
                    let execution = uuid::Uuid::new_v4().to_string();
                    backend.begin_attempt(store,&step.id,&execution).await?
                };
                let retry = {
                    let mut tx = store.pool.begin().await.map_err(storage)?;
                    steps::is_capacity_retry_in(&mut tx, lease.execution_id()).await?
                };
                let request = summary_request(
                    &job,
                    &step.ranges,
                    lease.execution_id(),
                    step.output_limit,
                    source_tokens,
                    retry,
                )?;
                if !backend.is_current() {
                    store
                        .fail_memory_attempt(&lease, MemoryFailure::Interrupted)
                        .await?;
                    return Err(Error::GateClosed);
                }
                let (lease, generated) = backend.generate(&job, &request, lease).await;
                let text = match generated {
                    Ok(value) => value,
                    Err(error) => {
                        let cause = match error {
                            MemoryWorkError::Blocked(cause) => cause,
                            MemoryWorkError::Infrastructure(_) => MemoryFailure::Interrupted,
                            MemoryWorkError::InputTooLarge => MemoryFailure::ConfigurationBlocked,
                        };
                        store.fail_memory_attempt(&lease, cause).await?;
                        let cause = if matches!(
                            cause,
                            MemoryFailure::BudgetWaiting | MemoryFailure::InputCountUnavailable
                        ) && store.memory_step(&step.id).await?.status
                            == "ResultMissing"
                        {
                            MemoryFailure::ResultMissing
                        } else {
                            cause
                        };
                        return match error {
                            MemoryWorkError::Blocked(_) => Ok(MemoryRunOutcome::Blocked(cause)),
                            MemoryWorkError::Infrastructure(error) => Err(error),
                            MemoryWorkError::InputTooLarge => Ok(MemoryRunOutcome::Blocked(cause)),
                        };
                    }
                };
                store.record_memory_candidate(&lease, &text).await?;
                (lease, text, before)
            } else {
                return blocked(store, &job, reason(failure.as_deref())).await;
            };
            if !backend.is_current() {
                store
                    .fail_memory_attempt(&lease, MemoryFailure::Interrupted)
                    .await?;
                return Err(Error::GateClosed);
            }
            let after = match backend.measure(&job, &text).await {
                Ok(value) => value,
                Err(error) => {
                    if let MemoryWorkError::Blocked(reason) = error {
                        store.fail_memory_attempt(&lease, reason).await?;
                        return Ok(MemoryRunOutcome::Blocked(reason));
                    }
                    return work_error(store, &job, error).await;
                }
            };
            if !backend.is_current() {
                store
                    .fail_memory_attempt(&lease, MemoryFailure::Interrupted)
                    .await?;
                return Err(Error::GateClosed);
            }
            match backend
                .accept_result(store,&lease, &text, before, after)
                .await
            {
                Ok(()) => {}
                Err(Error::MemoryCapacityExceeded) => {
                    store.fail_memory_attempt(&lease, MemoryFailure::LongCapacityExceeded).await?;
                    if job.is_h1() {
                        return Ok(MemoryRunOutcome::Blocked(MemoryFailure::LongCapacityExceeded));
                    }
                    if !backend.is_current() {
                        return Ok(MemoryRunOutcome::Blocked(MemoryFailure::LongCapacityExceeded));
                    }
                    match backend.begin_capacity_retry(store, &lease).await {
                        Ok(retry) => {
                            capacity_retry = Some(retry);
                            continue;
                        }
                        Err(Error::GateClosed | Error::BudgetInsufficient | Error::AccountingReviewRequired) => {
                            return Ok(MemoryRunOutcome::Blocked(MemoryFailure::LongCapacityExceeded));
                        }
                        Err(error) => return Err(error),
                    }
                }
                Err(Error::GateClosed | Error::InvalidInput) => {
                    if !backend.is_current() {
                        store
                            .fail_memory_attempt(&lease, MemoryFailure::Interrupted)
                            .await?;
                        return Err(Error::GateClosed);
                    }
                    store
                        .fail_memory_attempt(&lease, MemoryFailure::SummaryValidationFailed)
                        .await?;
                    return Ok(MemoryRunOutcome::Blocked(
                        MemoryFailure::SummaryValidationFailed,
                    ));
                }
                Err(error) => return Err(error),
            }
            continue;
        }
        if !matches!(
            status.as_str(),
            "Preparing" | "Running" | "BudgetWaiting" | "Ready"
        ) {
            return blocked(store, &job, reason(failure.as_deref())).await;
        }
        if matches!(status.as_str(), "BudgetWaiting" | "Ready") {
            sqlx::query("UPDATE memory_jobs SET status='Running',failure=NULL WHERE id=?")
                .bind(job_id)
                .execute(&store.pool)
                .await
                .map_err(storage)?;
        }
        let frontier = store.memory_frontier(job_id).await?;
        let nodes = state_nodes(&job, &frontier)?;
        if job.is_h1() && nodes.iter().any(|node| !node.ready) {
            if started != 0 || nodes.iter().any(|node| node.ready) {
                return blocked(store, &job, MemoryFailure::LimitReached).await;
            }
            let ranges: Vec<_> = frontier.nodes.iter().map(|node| node.range.clone()).collect();
            if ranges.len() > steps::MAX_PLAN_RANGES {
                return blocked(store, &job, MemoryFailure::SourceRangeLimit).await;
            }
            let output = job.options().output_limit;
            let request = match summary_request(
                &job, &ranges, &uuid::Uuid::new_v4().to_string(), output, None, false,
            ) {
                Ok(request) => request,
                Err(Error::InvalidInput) => return blocked(store, &job, MemoryFailure::ConfigurationBlocked).await,
                Err(error) => return Err(error),
            };
            match backend.fits(&job, &request).await {
                Ok(true) => (),
                Ok(false) => return blocked(store, &job, MemoryFailure::ConfigurationBlocked).await,
                Err(error) => return work_error(store, &job, error).await,
            }
            store.plan_frontier_step(&uuid::Uuid::new_v4().to_string(), job_id, job.generation,
                frontier.revision, 0, ranges.len(), output).await?;
            continue;
        }
        let window = match next_window(&nodes) {
            Ok(value) => value,
            Err(Error::GateClosed) => {
                return blocked(store, &job, MemoryFailure::LimitReached).await
            }
            Err(error) => return Err(error),
        };
        let Some(window) = window else {
            let Some(node) = frontier.nodes.first() else {
                return blocked(store, &job, MemoryFailure::ConfigurationBlocked).await;
            };
            let producer: String =
                sqlx::query_scalar("SELECT producer_step_id FROM memory_sources WHERE id=?")
                    .bind(&node.range.source_id)
                    .fetch_one(&store.pool)
                    .await
                    .map_err(storage)?;
            if !backend.is_current() {
                sqlx::query(
                    "UPDATE memory_jobs SET status='Ready',failure='MemoryInterrupted' WHERE id=?",
                )
                .bind(job_id)
                .execute(&store.pool)
                .await
                .map_err(storage)?;
                return Err(Error::GateClosed);
            }
            match backend.commit_head(store,&job,&producer).await {
                Err(Error::MemoryCapacityExceeded) => return blocked(store, &job, MemoryFailure::LongCapacityExceeded).await,
                Err(Error::GateClosed) if job.is_h1() && job.options().token_pressure =>
                    return blocked(store, &job, MemoryFailure::ConfigurationBlocked).await,
                other => other?,
            }
            return Ok(MemoryRunOutcome::Committed);
        };
        if started >= i64::from(job.options().max_steps) {
            return blocked(store, &job, MemoryFailure::LimitReached).await;
        }
        let mut length = window.length;
        loop {
            if !backend.is_current() {
                return Err(Error::GateClosed);
            }
            let ranges: Vec<_> = frontier.nodes[window.start..window.start + length]
                .iter()
                .map(|n| n.range.clone())
                .collect();
            let text = range_text(&job, &ranges)?;
            let before = if ranges.len() > 4096 || text.len() > 1024 * 1024 {
                None
            } else {
                match backend.measure(&job, &text).await {
                    Ok(value) => Some(value),
                    Err(MemoryWorkError::InputTooLarge) => None,
                    Err(error) => return work_error(store, &job, error).await,
                }
            };
            let mut fits = false;
            let mut output = 1u32;
            if let Some(before) = before {
                // The source-size estimate is a compression goal, not a
                // generation ceiling. Allow a complete result within the
                // model limit, reducing only to fit the full request context.
                output = job.options().output_limit;
                let probe = summary_request(
                    &job,
                    &ranges,
                    &uuid::Uuid::new_v4().to_string(),
                    output,
                    Some(before.tokens()),
                    false,
                );
                if let Ok(mut probe) = probe {
                    fits = match backend.fits(&job, &probe).await {
                        Ok(value) => value,
                        Err(MemoryWorkError::InputTooLarge) => false,
                        Err(error) => return work_error(store, &job, error).await,
                    };
                    if !fits && output > 1 {
                        probe.max_output = 1;
                        fits = match backend.fits(&job, &probe).await {
                            Ok(value) => value,
                            Err(error) => return work_error(store, &job, error).await,
                        };
                        if fits {
                            let (mut low, mut high) = (1, output);
                            while low < high {
                                let middle = low + (high - low).div_ceil(2);
                                probe.max_output = middle;
                                if match backend.fits(&job, &probe).await {
                                    Ok(value) => value,
                                    Err(error) => return work_error(store, &job, error).await,
                                } {
                                    low = middle;
                                } else {
                                    high = middle - 1;
                                }
                            }
                            output = low;
                        }
                    }
                }
            }
            if fits {
                match store
                    .plan_frontier_step(
                        &uuid::Uuid::new_v4().to_string(),
                        job_id,
                        job.generation,
                        frontier.revision,
                        window.start,
                        length,
                        output,
                    )
                    .await
                {
                    Ok(_) => {}
                    Err(Error::GateClosed) => {
                        return blocked(store, &job, MemoryFailure::LimitReached).await
                    }
                    Err(error) => return Err(error),
                }
                break;
            }
            match refine_window(&nodes, window.start, length)? {
                Some(next) => length = next,
                None => {
                    let node = &frontier.nodes[window.start];
                    let source = job
                        .sources
                        .iter()
                        .find(|s| s.id == node.range.source_id)
                        .ok_or(Error::Storage)?;
                    let preferred =
                        backend.preferred_cut(&source.text, node.range.start, node.range.end);
                    match store
                        .split_memory_node(
                            job_id,
                            job.generation,
                            frontier.revision,
                            window.start,
                            preferred,
                        )
                        .await
                    {
                        Ok(()) => {}
                        Err(Error::InvalidInput) => {
                            return blocked(store, &job, MemoryFailure::ConfigurationBlocked).await
                        }
                        Err(Error::GateClosed) => {
                            return blocked(store, &job, MemoryFailure::LimitReached).await
                        }
                        Err(error) => return Err(error),
                    }
                    break;
                }
            }
        }
    }
    let job = store.memory_job(job_id).await?;
    blocked(store, &job, MemoryFailure::LimitReached).await
}).await
}
