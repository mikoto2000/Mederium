use super::*;
use crate::storage::SqliteStore;
use mederium_engine::turn::Experience;
use sqlx::{Row, Sqlite, Transaction};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
#[path = "tests/resource_coverage.rs"]
mod resource_coverage_tests;

/// Expand the durable provenance DAG once per produced source. Each consumed
/// source must have contiguous full coverage; no absent/overlapping byte range
/// can be laundered through an intermediate summary.
async fn coverage(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    root: &MemoryStep,
) -> Result<(), Error> {
    let originals: BTreeSet<String> = job
        .sources
        .iter()
        .filter(|s| s.kind != "Staging")
        .map(|s| s.id.clone())
        .collect();
    let mut consumed = BTreeMap::<String, Vec<(usize, usize)>>::new();
    let mut expanded = BTreeSet::new();
    let mut original_order = vec![];
    let mut pending = root
        .ranges
        .iter()
        .rev()
        .cloned()
        .map(|range| (range, root.job_generation, root.depth, root.ordinal))
        .collect::<Vec<_>>();
    let mut visits = 0usize;
    while let Some((range, parent_generation, parent_depth, parent_ordinal)) = pending.pop() {
        visits += 1;
        if visits > 128 * 4096 {
            return Err(Error::GateClosed);
        }
        let source = job
            .sources
            .iter()
            .find(|s| s.id == range.source_id)
            .ok_or(Error::Conflict)?;
        if hash(&source.text) != source.content_hash
            || range.start >= range.end
            || source.text.get(range.start..range.end).is_none()
        {
            return Err(Error::Conflict);
        }
        if originals.contains(&source.id) && !consumed.contains_key(&source.id) {
            original_order.push(source.id.clone());
        }
        consumed
            .entry(source.id.clone())
            .or_default()
            .push((range.start, range.end));
        if source.kind == "Staging" && expanded.insert(source.id.clone()) {
            let producer: String =
                sqlx::query_scalar("SELECT producer_step_id FROM memory_sources WHERE id=?")
                    .bind(&source.id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
            let step = steps::step_in(tx, &producer).await?;
            if step.job_id != job.id
                || step.status != "Accepted"
                || step.job_generation > parent_generation
                || step.ordinal >= parent_ordinal
                || (step.job_generation == parent_generation && step.depth >= parent_depth)
            {
                return Err(Error::Conflict);
            }
            pending.extend(
                step.ranges
                    .into_iter()
                    .rev()
                    .map(|range| (range, step.job_generation, step.depth, step.ordinal)),
            );
        }
    }
    if originals.iter().any(|id| !consumed.contains_key(id)) {
        return Err(Error::Conflict);
    }
    let expected_order: Vec<_> = job
        .sources
        .iter()
        .filter(|s| s.kind != "Staging")
        .map(|s| s.id.clone())
        .collect();
    if original_order != expected_order {
        return Err(Error::Conflict);
    }
    for (id, ranges) in consumed {
        let source = job
            .sources
            .iter()
            .find(|s| s.id == id)
            .ok_or(Error::Conflict)?;
        let mut cursor = 0;
        for (start, end) in ranges {
            if start != cursor {
                return Err(Error::Conflict);
            }
            cursor = end;
        }
        if cursor != source.text.len() {
            return Err(Error::Conflict);
        }
    }
    Ok(())
}
impl SqliteStore {
    /// No model work is needed for completed turns which added no experience.
    /// Preserve the previous summary's immutable source, with the same head CAS.
    pub(super) async fn commit_empty_memory_job(
        &self,
        job_id: &str,
        generation: i64,
        current: impl FnOnce() -> bool,
    ) -> Result<(), Error> {
        self.commit_empty_memory_job_with_workflow(job_id, generation, current, None)
            .await
    }
    pub(super) async fn commit_empty_memory_job_with_workflow(
        &self,
        job_id: &str,
        generation: i64,
        current: impl FnOnce() -> bool,
        workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if !current() {
            return Err(Error::GateClosed);
        }
        let job = snapshot::job_in(&mut tx, job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        match workflow {
            Some(permit) => permit.validate_in(&mut tx, &job).await?,
            None => resource::guard_in(&mut tx, &job).await?,
        };
        let head = snapshot::head_in(&mut tx, &job.agent_id).await?;
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(job_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if generation != job.generation
            || job.source_turn_count <= 0
            || !matches!(
                status.as_str(),
                "Preparing" | "Running" | "Ready" | "BudgetWaiting"
            )
            || head.revision != job.expected_head_revision
            || job.compacted_through <= head.compacted_through
            || job.sources.iter().any(|s| s.kind != "PreviousSummary")
            || job.sources.len() != usize::from(!head.summary.is_empty())
            || job
                .sources
                .first()
                .is_some_and(|s| s.text != head.summary || hash(&s.text) != s.content_hash)
        {
            return Err(Error::Conflict);
        }
        #[cfg(test)]
        h1::initial_memory::verify_frozen_in(&mut tx, &job, &head).await?;
        let changed = sqlx::query("UPDATE memory_heads SET revision=revision+1,compacted_through=? WHERE agent_id=? AND revision=?")
            .bind(job.compacted_through).bind(&job.agent_id).bind(head.revision).execute(&mut *tx).await.map_err(storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        sqlx::query(
            "UPDATE memory_jobs SET status='Committed',failure=NULL WHERE id=? AND generation=?",
        )
        .bind(job_id)
        .bind(generation)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn commit_memory_head(
        &self,
        job_id: &str,
        generation: i64,
        step_id: &str,
    ) -> Result<(), Error> {
        self.commit_memory_head_checked(job_id, generation, step_id, || true)
            .await
    }
    pub(super) async fn commit_memory_head_checked(
        &self,
        job_id: &str,
        generation: i64,
        step_id: &str,
        current: impl FnOnce() -> bool,
    ) -> Result<(), Error> {
        self.commit_memory_head_checked_with_workflow(job_id, generation, step_id, current, None)
            .await
    }
    pub(super) async fn commit_memory_head_checked_with_workflow(
        &self,
        job_id: &str,
        generation: i64,
        step_id: &str,
        current: impl FnOnce() -> bool,
        workflow: Option<&super::resource_recovery::MemoryWorkflowPermit<'_>>,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if !current() {
            return Err(Error::GateClosed);
        }
        let job = snapshot::job_in(&mut tx, job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        let executions:Vec<String>=sqlx::query_scalar("SELECT a.execution_id FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id WHERE s.job_id=? AND a.state='Accepted'").bind(&job.id).fetch_all(&mut *tx).await.map_err(storage)?;
        if executions.is_empty() {
            match workflow {
                Some(permit) => permit.validate_in(&mut tx, &job).await?,
                None => resource::guard_in(&mut tx, &job).await?,
            };
        }
        for execution in executions {
            resource::accounted_with_workflow_in(&mut tx, &job, &execution, workflow).await?;
        }
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(job_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let root = steps::step_in(&mut tx, step_id).await?;
        let head = snapshot::head_in(&mut tx, &job.agent_id).await?;
        if generation != job.generation
            || status != "Running"
            || head.revision != job.expected_head_revision
            || root.job_id != job.id
            || root.status != "Accepted"
        {
            return Err(Error::Conflict);
        }
        coverage(&mut tx, &job, &root).await?;
        let output_source = root.output_source.as_ref().ok_or(Error::Conflict)?;
        let (text, content_hash): (String, String) =
            sqlx::query_as("SELECT text,content_hash FROM memory_sources WHERE id=? AND job_id=?")
                .bind(output_source)
                .bind(&job.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if hash(&text) != content_hash {
            return Err(Error::Conflict);
        }
        let units = snapshot::measure_summary_in(&mut tx, &text).await?;
        if !units.fits_within(job.long_capacity()?) {
            return Err(Error::MemoryCapacityExceeded);
        }
        #[cfg(test)]
        h1::initial_memory::verify_frozen_in(&mut tx, &job, &head).await?;
        let changed=sqlx::query("UPDATE memory_heads SET revision=revision+1,summary_source_id=?,compacted_through=? WHERE agent_id=? AND revision=? AND compacted_through<=?")
            .bind(root.output_source.ok_or(Error::Conflict)?).bind(job.compacted_through).bind(&job.agent_id).bind(head.revision).bind(job.compacted_through).execute(&mut *tx).await.map_err(storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        if job.is_h1() {
            super::h1::record_commit(&mut tx, &job, &head).await?;
            if job.options().token_pressure {
                crate::generation2::validate_memory_pressure_in(&mut tx, &job.agent_id).await?;
            }
        }
        sqlx::query(
            "UPDATE memory_jobs SET status='Committed',failure=NULL WHERE id=? AND generation=?",
        )
        .bind(job_id)
        .bind(generation)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn active_memory(&self, agent: &str) -> Result<ActiveMemory, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let memory = Self::active_memory_in(&mut tx, agent).await?;
        tx.commit().await.map_err(storage)?;
        Ok(memory)
    }
    pub(crate) async fn active_memory_in(
        tx: &mut Transaction<'_, Sqlite>,
        agent: &str,
    ) -> Result<ActiveMemory, Error> {
        let head = snapshot::head_in(tx, agent).await?;
        let retained_turns:i64=sqlx::query_scalar("SELECT count(*) FROM resident_memory_turns r WHERE r.agent_id=? AND r.position>? AND r.outcome IS NOT NULL")
            .bind(agent).bind(head.compacted_through).fetch_one(&mut **tx).await.map_err(storage)?;
        snapshot::check_experience_size(tx, agent, head.compacted_through, i64::MAX).await?;
        let rows=sqlx::query("SELECT e.visibility,e.kind,e.payload,e.position,e.projected FROM resident_memory_events e WHERE e.agent_id=? AND e.position>? AND (e.projected IS NOT NULL OR (e.visibility='Place' AND e.kind IN ('ThemeIntroduced','SceneIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied'))) ORDER BY e.position,e.sequence")
            .bind(agent).bind(head.compacted_through).bind(agent).fetch_all(&mut **tx).await.map_err(storage)?;
        let mut experiences = Vec::with_capacity(rows.len());
        let mut experience_turn_ends: Vec<(i64, usize)> = Vec::new();
        for row in rows {
            let visibility: String = row.get(0);
            let text = match row.get::<Option<String>, _>(4) {
                Some(projected) => projected,
                None => snapshot::project(&visibility, row.get(1), row.get(2))?,
            };
            experiences.push(if visibility == "Place" {
                Experience::Public(text)
            } else {
                Experience::OwnReflection(text)
            });
            let number: i64 = row.get(3);
            match experience_turn_ends.last_mut() {
                Some((previous, end)) if *previous == number => *end = experiences.len(),
                _ => experience_turn_ends.push((number, experiences.len())),
            }
        }
        #[cfg(test)]
        if let Some(mixed) = h1::initial_memory::retained_in(tx, agent, &head).await? {
            return Ok(ActiveMemory {
                experience_turn_ends,
                summary: mixed.summary,
                experiences,
                retained_turns,
            });
        }
        let summary = match super::h1::result_in(tx, agent, &head).await? {
            Some(candidates) => {
                let parts = candidates
                    .into_iter()
                    .map(|candidate| candidate.text)
                    .collect::<Vec<_>>();
                #[cfg(test)]
                let parts = if let Some(initial) =
                    crate::generation2::world_set_storage::initial_memory::pending_placement_in(
                        tx, agent,
                    )
                    .await?
                {
                    if initial.slot > parts.len() {
                        return Err(Error::Conflict);
                    }
                    let mut parts = parts;
                    parts.insert(initial.slot, initial.seed.body().to_owned());
                    parts
                } else {
                    parts
                };
                parts.join("\n")
            }
            None => head.summary,
        };
        Ok(ActiveMemory {
            experience_turn_ends,
            summary,
            experiences,
            retained_turns,
        })
    }
}
