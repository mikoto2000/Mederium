use super::*;
use crate::storage::SqliteStore;
use mederium_domain::memory::{split_range, Fragment};
use sqlx::{Sqlite, Transaction};

fn position(nodes: &[MemoryNode], ranges: &[MemoryRange]) -> Option<usize> {
    if ranges.is_empty() || ranges.len() > nodes.len() {
        return None;
    }
    nodes.windows(ranges.len()).position(|window| {
        window
            .iter()
            .zip(ranges)
            .all(|(node, range)| node.range == *range)
    })
}
fn align_legacy(nodes: &mut Vec<MemoryNode>, range: &MemoryRange) {
    let Some(index) = nodes.iter().position(|n| {
        n.range.source_id == range.source_id
            && n.range.start <= range.start
            && n.range.end >= range.end
    }) else {
        return;
    };
    let node = nodes[index].clone();
    let mut replacement = vec![];
    for (start, end) in [
        (node.range.start, range.start),
        (range.start, range.end),
        (range.end, node.range.end),
    ] {
        if start < end {
            let mut part = node.clone();
            part.range.start = start;
            part.range.end = end;
            replacement.push(part);
        }
    }
    nodes.splice(index..=index, replacement);
}
pub(super) async fn read_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
) -> Result<MemoryFrontier, Error> {
    let prior: Option<(i64, String)> =
        sqlx::query_as("SELECT revision,nodes_json FROM memory_frontiers WHERE job_id=?")
            .bind(&job.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if let Some((revision, json)) = prior {
        if json.len() > 16 * 1024 * 1024 {
            return Err(Error::GateClosed);
        }
        let nodes: Vec<MemoryNode> = serde_json::from_str(&json).map_err(|_| Error::Storage)?;
        if nodes.len() > 65536 {
            return Err(Error::GateClosed);
        }
        return Ok(MemoryFrontier { revision, nodes });
    }
    let mut nodes: Vec<_> = job
        .sources
        .iter()
        .filter(|s| s.kind != "Staging" && !s.text.is_empty())
        .map(|s| MemoryNode {
            range: MemoryRange {
                source_id: s.id.clone(),
                start: 0,
                end: s.text.len(),
            },
            depth: 0,
            ready: false,
        })
        .collect();
    // Compatible staging from an earlier schema remains reusable. Invalid
    // orphan branches are retained in the audit DAG, not silently made active.
    let completed: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM memory_steps WHERE job_id=? AND status='Accepted' ORDER BY ordinal",
    )
    .bind(&job.id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    for id in completed {
        let step = steps::step_in(tx, &id).await?;
        for range in &step.ranges {
            align_legacy(&mut nodes, range);
        }
        if let Some(index) = position(&nodes, &step.ranges) {
            let output = job
                .sources
                .iter()
                .find(|s| Some(&s.id) == step.output_source.as_ref())
                .ok_or(Error::Storage)?;
            nodes.splice(
                index..index + step.ranges.len(),
                [MemoryNode {
                    range: MemoryRange {
                        source_id: output.id.clone(),
                        start: 0,
                        end: output.text.len(),
                    },
                    depth: step.depth,
                    ready: true,
                }],
            );
        }
    }
    if nodes.len() > 65536 {
        return Err(Error::GateClosed);
    }
    sqlx::query("INSERT INTO memory_frontiers VALUES(?,0,?)")
        .bind(&job.id)
        .bind(serde_json::to_string(&nodes).map_err(|_| Error::Storage)?)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(MemoryFrontier { revision: 0, nodes })
}
pub(super) async fn write_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &str,
    old: i64,
    nodes: &[MemoryNode],
) -> Result<(), Error> {
    if nodes.len() > 65536 {
        return Err(Error::GateClosed);
    }
    let json = serde_json::to_string(nodes).map_err(|_| Error::Storage)?;
    if json.len() > 16 * 1024 * 1024 {
        return Err(Error::GateClosed);
    }
    let changed=sqlx::query("UPDATE memory_frontiers SET revision=revision+1,nodes_json=? WHERE job_id=? AND revision=?").bind(json).bind(job).bind(old).execute(&mut **tx).await.map_err(storage)?.rows_affected();
    if changed != 1 {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub(super) async fn validate_step_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    step: &MemoryStep,
) -> Result<(), Error> {
    let binding: (Option<i64>, Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT frontier_revision,frontier_start,frontier_count FROM memory_steps WHERE id=?",
    )
    .bind(&step.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if let (Some(revision), Some(start), Some(count)) = binding {
        let frontier = read_in(tx, job).await?;
        let start = usize::try_from(start).map_err(|_| Error::Storage)?;
        let count = usize::try_from(count).map_err(|_| Error::Storage)?;
        let end = start.checked_add(count).ok_or(Error::Overflow)?;
        let window = frontier.nodes.get(start..end).ok_or(Error::Conflict)?;
        if revision != frontier.revision || !window.iter().map(|n| &n.range).eq(step.ranges.iter())
        {
            return Err(Error::Conflict);
        }
    } else if binding.0.is_some() || binding.1.is_some() || binding.2.is_some() {
        return Err(Error::Storage);
    }
    Ok(())
}
pub(super) async fn adopt_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    step: &MemoryStep,
    source_id: &str,
    length: usize,
) -> Result<(), Error> {
    validate_step_in(tx, job, step).await?;
    let mut frontier = read_in(tx, job).await?;
    if let Some(index) = position(&frontier.nodes, &step.ranges) {
        frontier.nodes.splice(
            index..index + step.ranges.len(),
            [MemoryNode {
                range: MemoryRange {
                    source_id: source_id.into(),
                    start: 0,
                    end: length,
                },
                depth: if step.job_generation < job.generation {
                    0
                } else {
                    step.depth
                },
                ready: true,
            }],
        );
        write_in(tx, &job.id, frontier.revision, &frontier.nodes).await?;
    }
    Ok(())
}
impl SqliteStore {
    pub async fn memory_frontier(&self, job_id: &str) -> Result<MemoryFrontier, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let job = snapshot::job_in(&mut tx, job_id).await?;
        let frontier = read_in(&mut tx, &job).await?;
        tx.commit().await.map_err(storage)?;
        Ok(frontier)
    }
    pub async fn split_memory_node(
        &self,
        job_id: &str,
        generation: i64,
        revision: i64,
        index: usize,
        preferred: Option<usize>,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let job = snapshot::job_in(&mut tx, job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        let state: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(job_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_steps WHERE job_id=? AND status='Prepared'",
        )
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if generation != job.generation
            || active != 0
            || !matches!(state.as_str(), "Preparing" | "Running")
        {
            return Err(Error::Conflict);
        }
        let mut frontier = read_in(&mut tx, &job).await?;
        if frontier.revision != revision {
            return Err(Error::Conflict);
        }
        let node = frontier.nodes.get(index).ok_or(Error::InvalidInput)?;
        let source = job
            .sources
            .iter()
            .find(|s| s.id == node.range.source_id)
            .ok_or(Error::Storage)?;
        let depth = node.depth.checked_add(1).ok_or(Error::Overflow)?;
        if depth >= job.options().max_depth {
            return Err(Error::GateClosed);
        }
        let halves = split_range(
            &source.text,
            Fragment {
                start: node.range.start,
                end: node.range.end,
            },
            preferred,
        )?;
        let replacement = halves.map(|part| MemoryNode {
            range: MemoryRange {
                source_id: source.id.clone(),
                start: part.start,
                end: part.end,
            },
            depth,
            ready: false,
        });
        frontier.nodes.splice(index..=index, replacement);
        write_in(&mut tx, job_id, revision, &frontier.nodes).await?;
        tx.commit().await.map_err(storage)
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn plan_frontier_step(
        &self,
        id: &str,
        job_id: &str,
        generation: i64,
        revision: i64,
        start: usize,
        count: usize,
        output_limit: u32,
    ) -> Result<MemoryStep, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let job = snapshot::job_in(&mut tx, job_id).await?;
        let frontier = read_in(&mut tx, &job).await?;
        let end = start.checked_add(count).ok_or(Error::Overflow)?;
        let window = frontier.nodes.get(start..end).ok_or(Error::InvalidInput)?;
        if count == 0
            || revision != frontier.revision
            || output_limit == 0
            || output_limit > job.options().target_tokens
        {
            return Err(Error::Conflict);
        }
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_steps WHERE job_id=? AND status='Prepared'",
        )
        .bind(job_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if active != 0 {
            return Err(Error::Conflict);
        }
        let depth = window
            .iter()
            .map(|n| n.depth)
            .max()
            .ok_or(Error::InvalidInput)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        let ranges: Vec<_> = window.iter().map(|n| n.range.clone()).collect();
        Self::plan_memory_step_in(&mut tx, id, job_id, generation, &ranges, depth).await?;
        sqlx::query("UPDATE memory_steps SET frontier_revision=?,frontier_start=?,frontier_count=?,output_limit=? WHERE id=?")
            .bind(revision).bind(start as i64).bind(count as i64).bind(i64::from(output_limit)).bind(id).execute(&mut *tx).await.map_err(storage)?;
        let step = steps::step_in(&mut tx, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(step)
    }
}
