//! Isolated first H1 organization for a validated world-set memory record.
//! Results can be checked against the frozen inputs without making a model
//! request or publishing a memory head.
use super::*;
use crate::generation2::world_set_storage::initial_memory::{
    self as seed_storage, InitialMemory, InitialMemoryOrigin,
};
use crate::resident_transfer::initial_memory::Placement;
use sqlx::{Sqlite, Transaction};

pub(super) const MIXED_SELECTION: &str = "h1-selection-with-initial-memory-v1";

pub(super) enum FirstOrganization {
    Unchanged,
    Legacy { body: String, entries: Vec<Entry> },
    Mixed(MixedResult),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MixedResult {
    pub body: String,
    pub entries: Vec<MixedEntry>,
    pub selection: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MixedEntry {
    start: usize,
    end: usize,
    checksum: String,
    source: Source,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Source {
    InitialMemory { origin: InitialMemoryOrigin },
    Experience { turn: i64, origins: Vec<Origin> },
}

pub(in crate::memory) struct Retained {
    pub seed: InitialMemory,
    pub slot: usize,
    pub experiences: Vec<Candidate>,
    pub summary: String,
}

pub(in crate::memory) async fn for_job_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    head: &MemoryHead,
) -> Result<Option<InitialMemory>, Error> {
    Ok(placement_in(tx, agent, head)
        .await?
        .map(|placement| placement.seed))
}

pub(in crate::memory) async fn placement_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    head: &MemoryHead,
) -> Result<Option<Placement>, Error> {
    if let Some(mixed) = retained_in(tx, agent, head).await? {
        return Ok(Some(Placement {
            seed: mixed.seed,
            slot: mixed.slot,
        }));
    }
    seed_storage::pending_placement_in(tx, agent).await
}

pub(in crate::memory) async fn verify_frozen_in(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    head: &MemoryHead,
) -> Result<(), Error> {
    if let Some(expected) = &job.context.initial_memory {
        if for_job_in(tx, &job.agent_id, head).await?.as_ref() != Some(expected) {
            return Err(Error::Conflict);
        }
    }
    Ok(())
}

pub(in crate::memory) async fn retained_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    head: &MemoryHead,
) -> Result<Option<Retained>, Error> {
    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT s.job_id,r.entries,r.entries_sha256,s.content_hash
         FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id
         JOIN memory_h1_results r ON r.source_id=s.id
         WHERE h.agent_id=? AND r.selection_version=?",
    )
    .bind(agent)
    .bind(MIXED_SELECTION)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let Some((job_id, entries, entries_hash, body_hash)) = row else {
        return Ok(None);
    };
    if hash(&entries) != entries_hash || hash(&head.summary) != body_hash {
        return Err(Error::Conflict);
    }
    let job = crate::memory::snapshot::job_in(tx, &job_id).await?;
    if !job.is_h1() || job.agent_id != agent || job.compacted_through > head.compacted_through {
        return Err(Error::Conflict);
    }
    let frozen = job.context.initial_memory.as_ref().ok_or(Error::Conflict)?;
    let seed = seed_storage::owned_in(tx, agent)
        .await?
        .filter(|seed| seed == frozen)
        .ok_or(Error::Conflict)?;
    let mixed = MixedResult {
        body: head.summary.clone(),
        entries: serde_json::from_str(&entries).map_err(|_| Error::Storage)?,
        selection: MIXED_SELECTION.into(),
    };
    validate_mixed(
        &mixed,
        &seed,
        &job.context.h1_candidates,
        job.compacted_through,
        job.long_capacity()?,
    )?;
    let mut experiences = Vec::new();
    let mut parts = Vec::with_capacity(mixed.entries.len());
    let mut slot = None;
    for (index, entry) in mixed.entries.into_iter().enumerate() {
        let text = mixed
            .body
            .get(entry.start..entry.end)
            .ok_or(Error::Conflict)?;
        parts.push(text);
        match entry.source {
            Source::Experience { turn, origins } => experiences.push(Candidate {
                turn,
                parent: true,
                text: text.to_owned(),
                origins,
            }),
            Source::InitialMemory { .. } => slot = Some(index),
        }
    }
    Ok(Some(Retained {
        seed,
        slot: slot.ok_or(Error::Conflict)?,
        experiences,
        summary: parts.join("\n"),
    }))
}

fn check_experiences(experiences: &[Candidate], through: i64) -> Result<(), Error> {
    let mut positions = BTreeSet::new();
    if through < 0
        || experiences.iter().any(|candidate| {
            !(1..=through).contains(&candidate.turn)
                || candidate.origins.is_empty()
                || candidate.text.trim().is_empty()
                || !positions.insert(candidate.turn)
        })
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

pub(super) fn input(
    seed: &InitialMemory,
    experiences: &[Candidate],
    through: i64,
) -> Result<String, Error> {
    check_experiences(experiences, through)?;
    let initial = serde_json::json!({"id":h1::INITIAL_MEMORY_ID,"text":seed.body()});
    let rows: Vec<_> = std::iter::once(initial)
        .chain(
            experiences
                .iter()
                .map(|experience| serde_json::json!({"id":experience.id(),"text":experience.text})),
        )
        .collect();
    serde_json::to_string(&rows).map_err(|_| Error::Storage)
}

pub(super) fn organize(
    seed: &InitialMemory,
    experiences: &[Candidate],
    through: i64,
    rating_body: &str,
    capacity: MemoryUnits,
) -> Result<FirstOrganization, Error> {
    check_experiences(experiences, through)?;
    if experiences.is_empty() {
        return if MemoryUnits::from_text(seed.body()).fits_within(capacity) {
            Ok(FirstOrganization::Unchanged)
        } else {
            Err(Error::MemoryCapacityExceeded)
        };
    }

    let ids: Vec<_> = experiences.iter().map(Candidate::id).collect();
    let scores = ratings(
        rating_body,
        std::iter::once(h1::INITIAL_MEMORY_ID).chain(ids.iter().map(String::as_str)),
    )?;
    let by_id: BTreeMap<_, _> = ids.iter().map(String::as_str).zip(experiences).collect();
    let rated: Vec<_> = ids
        .iter()
        .zip(experiences)
        .zip(scores.iter().copied().skip(1))
        .map(|((id, experience), rank)| {
            (
                h1::Block {
                    id,
                    text: &experience.text,
                    parent: experience.parent,
                },
                rank,
            )
        })
        .collect();
    let chosen = h1::select_with_initial_memory(&rated, (seed.body(), scores[0]), capacity)?;
    if chosen.is_empty() {
        return Err(Error::MemoryCapacityExceeded);
    }

    let mut body = String::new();
    let mut entries = Vec::with_capacity(chosen.len());
    let mut kept_initial = false;
    for block in chosen {
        if !entries.is_empty() {
            body.push('\n');
        }
        let source = if block.id == h1::INITIAL_MEMORY_ID {
            kept_initial = true;
            Source::InitialMemory {
                origin: seed.origin().clone(),
            }
        } else {
            let experience = by_id.get(block.id).ok_or(Error::InvariantViolation)?;
            body.push_str(&format!("[{}] ", block.id));
            Source::Experience {
                turn: experience.turn,
                origins: experience.origins.clone(),
            }
        };
        let start = body.len();
        body.push_str(block.text);
        entries.push(MixedEntry {
            start,
            end: body.len(),
            checksum: hash(block.text),
            source,
        });
    }
    if !MemoryUnits::from_text(&body).fits_within(capacity) {
        return Err(Error::MemoryCapacityExceeded);
    }
    if kept_initial {
        let result = MixedResult {
            body,
            entries,
            selection: MIXED_SELECTION.into(),
        };
        validate_mixed(&result, seed, experiences, through, capacity)?;
        return Ok(FirstOrganization::Mixed(result));
    }

    let entries = entries
        .into_iter()
        .map(|entry| match entry.source {
            Source::Experience { turn, origins } => Ok(Entry {
                turn,
                origins,
                start: entry.start,
                end: entry.end,
                checksum: entry.checksum,
            }),
            Source::InitialMemory { .. } => Err(Error::InvariantViolation),
        })
        .collect::<Result<Vec<_>, _>>()?;
    read(&body, entries.clone(), through)?;
    Ok(FirstOrganization::Legacy { body, entries })
}

pub(super) fn validate_mixed(
    result: &MixedResult,
    seed: &InitialMemory,
    experiences: &[Candidate],
    through: i64,
    capacity: MemoryUnits,
) -> Result<(), Error> {
    check_experiences(experiences, through)?;
    if result.selection != MIXED_SELECTION {
        return Err(Error::Conflict);
    }
    if !MemoryUnits::from_text(&result.body).fits_within(capacity) {
        return Err(Error::MemoryCapacityExceeded);
    }

    let by_turn: BTreeMap<_, _> = experiences
        .iter()
        .map(|value| (value.turn, value))
        .collect();
    let mut retained = BTreeSet::new();
    let mut body = String::new();
    let mut seen_initial = false;
    for (index, entry) in result.entries.iter().enumerate() {
        if index > 0 {
            body.push('\n');
        }
        let text = match &entry.source {
            Source::InitialMemory { origin } if !seen_initial && origin == seed.origin() => {
                seen_initial = true;
                seed.body()
            }
            Source::Experience { turn, origins } if retained.insert(*turn) => {
                let candidate = by_turn.get(turn).ok_or(Error::Conflict)?;
                if *origins != candidate.origins {
                    return Err(Error::Conflict);
                }
                body.push_str(&format!("[{}] ", candidate.id()));
                candidate.text.as_str()
            }
            _ => return Err(Error::Conflict),
        };
        if entry.start != body.len() || hash(text) != entry.checksum {
            return Err(Error::Conflict);
        }
        body.push_str(text);
        if entry.end != body.len() {
            return Err(Error::Conflict);
        }
    }
    if !seen_initial || body != result.body {
        return Err(Error::Conflict);
    }
    Ok(())
}
