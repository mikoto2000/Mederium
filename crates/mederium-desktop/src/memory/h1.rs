//! Frozen H1 candidate contract and deterministic output materialization.
use super::*;
use mederium_domain::memory::{h1, MemoryUnits};
use serde_json::value::RawValue;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const REVISION: &str = "resource-memory-h1-v1";
pub(crate) const VERSION: &str = "memory-ratings-h1-v1";
pub(crate) const SYSTEM: &str = include_str!("h1_prompt.txt");
pub(crate) const SELECTION: &str = "h1-original-selection-v1";

// The public o200k_base vocabulary of this fixed official snapshot has at most
// three opening braces per token. No token contains all five bytes in {}[]".
pub(super) fn output_token_lower_bound(url: &str, model: &str, candidates: usize) -> Option<usize> {
    if url != "https://api.openai.com/v1" || model != "gpt-4.1-2025-04-14" || candidates == 0 {
        return None;
    }
    Some(candidates.saturating_add(1).div_ceil(3).max(2))
}

pub(crate) fn check_output_budget(
    model: &crate::resource_model::LoadedTokenModel,
    candidates: usize,
    output: u32,
) -> Result<(), Error> {
    if output_token_lower_bound(
        &model.connection().url,
        &model.profile().model_id,
        candidates,
    )
    .is_some_and(|minimum| (output as usize) < minimum)
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Origin {
    pub event: String,
    pub subject: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Candidate {
    pub turn: i64,
    pub parent: bool,
    pub text: String,
    pub origins: Vec<Origin>,
}

impl Candidate {
    pub(super) fn id(&self) -> String {
        format!("E{:03}", self.turn)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Entry {
    turn: i64,
    start: usize,
    end: usize,
    checksum: String,
    origins: Vec<Origin>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    #[serde(borrow)]
    items: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rating {
    id: String,
    importance: u8,
}

pub(super) fn ratings<'a>(
    body: &str,
    expected: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<u8>, Error> {
    let expected: Vec<_> = expected.into_iter().collect();
    if expected.is_empty() || !body.trim_start().starts_with('{') {
        return Err(Error::InvalidInput);
    }
    let parsed: Envelope<'_> = serde_json::from_str(body).map_err(|_| Error::InvalidInput)?;
    if parsed.items.len() != expected.len() {
        return Err(Error::InvalidInput);
    }
    let mut values = BTreeMap::new();
    for raw in parsed.items {
        if !raw.get().starts_with('{') {
            return Err(Error::InvalidInput);
        }
        let item: Rating = serde_json::from_str(raw.get()).map_err(|_| Error::InvalidInput)?;
        if !(1..=5).contains(&item.importance) || values.insert(item.id, item.importance).is_some()
        {
            return Err(Error::InvalidInput);
        }
    }
    expected
        .into_iter()
        .map(|id| values.remove(id).ok_or(Error::InvalidInput))
        .collect()
}

pub(super) fn input(candidates: &[Candidate]) -> Result<String, Error> {
    let rows: Vec<_> = candidates
        .iter()
        .map(|c| serde_json::json!({"id":c.id(),"text":c.text}))
        .collect();
    serde_json::to_string(&rows).map_err(|_| Error::Storage)
}

pub(super) fn materialize(
    candidates: &[Candidate],
    rating_body: &str,
    capacity: MemoryUnits,
) -> Result<(String, Vec<Entry>), Error> {
    let ids: Vec<_> = candidates.iter().map(Candidate::id).collect();
    let scores = ratings(rating_body, ids.iter().map(String::as_str))?;
    let by_id: BTreeMap<_, _> = ids.iter().map(String::as_str).zip(candidates).collect();
    let rated: Vec<_> = ids
        .iter()
        .zip(candidates)
        .zip(scores)
        .map(|((id, c), rank)| {
            (
                h1::Block {
                    id,
                    text: &c.text,
                    parent: c.parent,
                },
                rank,
            )
        })
        .collect();
    let chosen = h1::select(&rated, capacity)?;
    if chosen.is_empty() {
        return Err(Error::MemoryCapacityExceeded);
    }
    let body = h1::render(&chosen);
    if !MemoryUnits::from_text(&body).fits_within(capacity) {
        return Err(Error::MemoryCapacityExceeded);
    }
    let mut offset = 0;
    let mut entries = Vec::new();
    for block in chosen {
        let c = by_id.get(block.id).ok_or(Error::Conflict)?;
        let start = offset + block.id.len() + 3;
        let end = start + block.text.len();
        entries.push(Entry {
            turn: c.turn,
            start,
            end,
            checksum: hash(block.text),
            origins: c.origins.clone(),
        });
        offset = end + 1;
    }
    Ok((body, entries))
}

pub(super) struct Materialized {
    pub body: String,
    pub version: &'static str,
    pub entries: String,
}

pub(super) fn request_input(job: &MemoryJob) -> Result<String, Error> {
    #[cfg(test)]
    if let Some(seed) = &job.context.initial_memory {
        return initial_memory::input(seed, &job.context.h1_candidates, job.compacted_through);
    }
    input(&job.context.h1_candidates)
}

pub(super) fn rating_ids(job: &MemoryJob) -> Vec<String> {
    let candidates = job.context.h1_candidates.iter().map(Candidate::id);
    #[cfg(test)]
    if job.context.initial_memory.is_some() {
        return std::iter::once(h1::INITIAL_MEMORY_ID.to_owned())
            .chain(candidates)
            .collect();
    }
    candidates.collect()
}

pub(super) fn rating_count(job: &MemoryJob) -> usize {
    let count = job.context.h1_candidates.len();
    #[cfg(test)]
    let count = count + usize::from(job.context.initial_memory.is_some());
    count
}

pub(super) fn materialize_job(job: &MemoryJob, ratings: &str) -> Result<Materialized, Error> {
    #[cfg(test)]
    if let Some(seed) = &job.context.initial_memory {
        return match initial_memory::organize(
            seed,
            &job.context.h1_candidates,
            job.compacted_through,
            ratings,
            job.long_capacity()?,
        )? {
            initial_memory::FirstOrganization::Unchanged => Err(Error::Conflict),
            initial_memory::FirstOrganization::Legacy { body, entries } => {
                encoded(body, SELECTION, &entries)
            }
            initial_memory::FirstOrganization::Mixed(result) => encoded(
                result.body,
                initial_memory::MIXED_SELECTION,
                &result.entries,
            ),
        };
    }
    let (body, entries) = materialize(&job.context.h1_candidates, ratings, job.long_capacity()?)?;
    encoded(body, SELECTION, &entries)
}

fn encoded(
    body: String,
    version: &'static str,
    entries: &impl Serialize,
) -> Result<Materialized, Error> {
    Ok(Materialized {
        body,
        version,
        entries: serde_json::to_string(entries).map_err(|_| Error::Storage)?,
    })
}

pub(super) fn read(body: &str, entries: Vec<Entry>, through: i64) -> Result<Vec<Candidate>, Error> {
    let mut ids = BTreeSet::new();
    let mut cursor = 0;
    let mut output = Vec::new();
    let mut entries = entries.into_iter().peekable();
    while let Some(entry) = entries.next() {
        let prefix = format!("[E{:03}] ", entry.turn);
        if entry.turn < 1
            || entry.turn > through
            || !ids.insert(entry.turn)
            || entry.start != cursor + prefix.len()
            || entry.origins.is_empty()
            || body.get(cursor..entry.start) != Some(prefix.as_str())
        {
            return Err(Error::Storage);
        }
        let text = body.get(entry.start..entry.end).ok_or(Error::Storage)?;
        if text.trim().is_empty() || hash(text) != entry.checksum {
            return Err(Error::Storage);
        }
        cursor = entry.end;
        if entries.peek().is_some() {
            if body.as_bytes().get(cursor) != Some(&b'\n') {
                return Err(Error::Storage);
            }
            cursor += 1;
        }
        output.push(Candidate {
            turn: entry.turn,
            parent: true,
            text: text.to_owned(),
            origins: entry.origins,
        });
    }
    if output.is_empty() || cursor != body.len() {
        return Err(Error::Storage);
    }
    Ok(output)
}

/// Reuses the committed H1 byte/sidecar checks at the portable input boundary.
pub(crate) fn validate_transfer_head(
    body: &str,
    blocks: &[crate::resident_transfer::RetainedBlock],
    through: i64,
) -> Result<(), Error> {
    if blocks.is_empty() && body.is_empty() {
        return Ok(());
    }
    let entries = blocks
        .iter()
        .map(|block| Entry {
            turn: block.position,
            start: block.byte_range.start,
            end: block.byte_range.end,
            checksum: block
                .checksum
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            origins: block
                .events
                .iter()
                .map(|event| Origin {
                    event: event.event_id.to_string(),
                    subject: None,
                })
                .collect(),
        })
        .collect();
    read(body, entries, through)
        .map(|_| ())
        .map_err(|_| Error::InvalidInput)
}

pub(super) fn covers_all(job: &MemoryJob, ranges: &[MemoryRange]) -> bool {
    let sources = job
        .sources
        .iter()
        .filter(|s| s.kind != "Staging" && !s.text.is_empty());
    sources.count() == ranges.len()
        && job
            .sources
            .iter()
            .filter(|s| s.kind != "Staging" && !s.text.is_empty())
            .zip(ranges)
            .all(|(source, range)| {
                source.id == range.source_id
                    && range.start == 0
                    && range.end == source.text.len()
                    && super::hash(&source.text) == source.content_hash
            })
}

pub(super) async fn head_candidates(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    agent: &str,
    head: &MemoryHead,
) -> Result<Vec<Candidate>, Error> {
    match result_in(tx, agent, head).await? {
        Some(candidates) => Ok(candidates),
        None if head.summary.is_empty() => Ok(Vec::new()),
        None => {
            #[cfg(test)]
            if crate::generation2::world_set_storage::initial_memory::pending_in(tx, agent)
                .await?
                .is_some()
            {
                return Ok(Vec::new());
            }
            Err(Error::GateClosed)
        }
    }
}

pub(super) async fn result_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    agent: &str,
    head: &MemoryHead,
) -> Result<Option<Vec<Candidate>>, Error> {
    #[cfg(test)]
    if let Some(mixed) = initial_memory::retained_in(tx, agent, head).await? {
        return Ok(Some(mixed.experiences));
    }
    type HeadResultRow = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    );
    let row: Option<HeadResultRow> = sqlx::query_as(
        "SELECT j.context_json->>'prompt_revision', r.selection_version, r.entries, r.entries_sha256, s.content_hash
         FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id
         JOIN memory_jobs j ON j.id=s.job_id
         LEFT JOIN memory_h1_results r ON r.source_id=s.id
         WHERE h.agent_id=? AND j.agent_id=h.agent_id"
    ).bind(agent).fetch_optional(&mut **tx).await.map_err(storage)?;
    match row {
        Some((revision, Some(version), Some(entries), Some(sha), checksum))
            if revision == REVISION
                && version == SELECTION
                && hash(&entries) == sha
                && hash(&head.summary) == checksum =>
        {
            let entries = serde_json::from_str(&entries).map_err(|_| Error::Storage)?;
            Ok(Some(read(&head.summary, entries, head.compacted_through)?))
        }
        Some((revision, None, None, None, _)) if revision != REVISION => Ok(None),
        None if head.summary.is_empty() => Ok(None),
        None => {
            let portable = super::transfer_snapshot::remembered_in(tx, agent).await?;
            #[cfg(test)]
            let initial =
                crate::generation2::world_set_storage::initial_memory::pending_placement_in(
                    tx, agent,
                )
                .await?;
            #[cfg(test)]
            if portable.is_none() && initial.is_some() {
                return Ok(None);
            }
            let portable = portable.ok_or(Error::Storage)?;
            #[cfg(test)]
            let complete = initial
                .as_ref()
                .map(|placement| placement.compose(&portable, MemoryUnits::new(u64::MAX)))
                .transpose()?;
            #[cfg(test)]
            let expected = complete
                .as_ref()
                .map_or(portable.canonical.as_str(), |(body, _)| body);
            #[cfg(not(test))]
            let expected = portable.canonical.as_str();
            if expected != head.summary || portable.compacted_through != head.compacted_through {
                return Err(Error::Conflict);
            }
            #[cfg(test)]
            if initial.is_some() && portable.blocks.is_empty() && portable.canonical.is_empty() {
                return Ok(Some(Vec::new()));
            }
            let entries = portable
                .blocks
                .iter()
                .map(|block| Entry {
                    turn: block.position,
                    start: block.byte_range.start,
                    end: block.byte_range.end,
                    checksum: block
                        .checksum
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                    origins: block
                        .events
                        .iter()
                        .enumerate()
                        .map(|(ordinal, _)| Origin {
                            event: format!("portable:{agent}:{}:{ordinal}", block.position),
                            subject: None,
                        })
                        .collect(),
                })
                .collect();
            read(&portable.canonical, entries, head.compacted_through).map(Some)
        }
        _ => Err(Error::Storage),
    }
}

pub(super) async fn record_commit(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job: &MemoryJob,
    prior: &MemoryHead,
) -> Result<(), Error> {
    let head = super::snapshot::head_in(tx, &job.agent_id).await?;
    #[cfg(test)]
    let selection = if initial_memory::retained_in(tx, &job.agent_id, &head)
        .await?
        .is_some()
    {
        initial_memory::MIXED_SELECTION
    } else {
        SELECTION
    };
    #[cfg(not(test))]
    let selection = SELECTION;
    let retained = head_candidates(tx, &job.agent_id, &head).await?;
    let retained_ids: BTreeSet<_> = retained.iter().map(|candidate| candidate.turn).collect();
    let mut original = [0i64; 2];
    let mut kept = [0i64; 2];
    for candidate in &job.context.h1_candidates {
        let part = usize::from(!candidate.parent);
        original[part] += 1;
        if retained_ids.contains(&candidate.turn) {
            kept[part] += 1;
        }
    }
    let turns: Vec<(String, i64)> = sqlx::query_as(
        "SELECT r.turn_id,r.position FROM resident_memory_turns r
         WHERE r.agent_id=? AND r.position>? AND r.outcome IS NOT NULL ORDER BY r.position",
    )
    .bind(&job.agent_id)
    .bind(prior.compacted_through)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let latest = turns.last().map_or(head.compacted_through, |(_, n)| *n);
    let mut sizes = [0u64; 2];
    for (turn, number) in turns {
        let units = super::snapshot::measure_turn_in(tx, &job.agent_id, &turn)
            .await?
            .get();
        sizes[0] = sizes[0].checked_add(units).ok_or(Error::Overflow)?;
        if number > head.compacted_through {
            sizes[1] = sizes[1].checked_add(units).ok_or(Error::Overflow)?;
        }
    }
    let capacity = job.context.capacity.as_ref().ok_or(Error::GateClosed)?;
    if !job.options().token_pressure && sizes[1] > capacity.short / 2 {
        return Err(Error::GateClosed);
    }
    let mut ages: Vec<_> = retained
        .iter()
        .map(|candidate| latest - candidate.turn)
        .collect();
    ages.sort_unstable();
    let units = |size| i64::try_from(size).map_err(|_| Error::Overflow);
    sqlx::query("INSERT INTO memory_h1_commits VALUES(?,?,?,?,?,?,?,?,?,?,?)")
        .bind(&job.id)
        .bind(selection)
        .bind(units(sizes[0])?)
        .bind(units(sizes[1])?)
        .bind(units(MemoryUnits::from_text(&prior.summary).get())?)
        .bind(units(MemoryUnits::from_text(&head.summary).get())?)
        .bind(kept[0])
        .bind(original[0] - kept[0])
        .bind(kept[1])
        .bind(original[1] - kept[1])
        .bind(serde_json::to_string(&ages).map_err(|_| Error::Storage)?)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

#[cfg(test)]
#[path = "h1_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "h1_initial_memory_tests.rs"]
mod initial_memory_tests;

#[cfg(test)]
pub(super) mod initial_memory;
