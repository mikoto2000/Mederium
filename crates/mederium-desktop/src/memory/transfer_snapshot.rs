//! Materializes a private portable snapshot using the same projection and H1 head as the engine.
use super::*;
use crate::resident_transfer::{
    EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot, ProjectedEvent, Projection,
    ResidentOrigin, RetainedBlock, H1_REVISION, H1_SELECTION,
};
#[cfg(test)]
use mederium_domain::memory::MemoryUnits;
use sqlx::{Row, Sqlite, Transaction};
use uuid::Uuid;

#[cfg(test)]
pub(crate) async fn committed_body_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<(i64, String), Error> {
    let head = snapshot::head_in(tx, agent).await?;
    h1::result_in(tx, agent, &head).await?;
    let saved: Option<(String, String)> = sqlx::query_as(
        "SELECT s.content_hash,j.agent_id FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id
         JOIN memory_jobs j ON j.id=s.job_id
         WHERE h.agent_id=?",
    ).bind(agent).fetch_optional(&mut **tx).await.map_err(storage)?;
    if saved
        .is_some_and(|(checksum, owner)| owner != agent || checksum != super::hash(&head.summary))
    {
        return Err(Error::Conflict);
    }
    Ok((head.revision, head.summary))
}

pub(super) async fn remembered_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<Option<H1Snapshot>, Error> {
    let snapshot: Option<String> = sqlx::query_scalar(
        "SELECT memory_snapshot FROM resident_remembered_transfers WHERE agent_id=?",
    )
    .bind(agent)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    snapshot
        .map(|value| serde_json::from_str(&value).map_err(|_| Error::Storage))
        .transpose()
}

pub(crate) async fn capture_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    origin: &ResidentOrigin,
    #[cfg(test)] allow_initial: bool,
) -> Result<TransferHead, Error> {
    let head = snapshot::head_in(tx, agent).await?;
    #[cfg(test)]
    let initial = h1::initial_memory::placement_in(tx, agent, &head).await?;
    #[cfg(test)]
    if initial.is_some() && !allow_initial {
        return Err(Error::GateClosed);
    }
    let imported = remembered_in(tx, agent).await?;
    let candidates = h1::head_candidates(tx, agent, &head).await?;
    #[cfg(test)]
    let mut experience_body = String::new();
    let mut blocks = Vec::with_capacity(candidates.len());
    let mut offset = 0;
    for candidate in candidates {
        let id = candidate.id();
        #[cfg(test)]
        if initial.is_some() {
            if !experience_body.is_empty() {
                experience_body.push('\n');
            }
            experience_body.push_str(&format!("[{id}] {}", candidate.text));
        }
        let start = offset + id.len() + 3;
        let end = start + candidate.text.len();
        let mut turn = None;
        let mut events = Vec::with_capacity(candidate.origins.len());
        for original in candidate.origins {
            let (event_source, event_origin) = if original.event.starts_with("portable:") {
                let prefix = format!("portable:{agent}:{}:", candidate.turn);
                let ordinal: usize = original
                    .event
                    .strip_prefix(&prefix)
                    .and_then(|value| value.parse().ok())
                    .ok_or(Error::Conflict)?;
                imported_origin(
                    imported.as_ref().ok_or(Error::Conflict)?,
                    candidate.turn,
                    ordinal,
                )?
            } else {
                let (position, source, event) =
                    event_in(tx, agent, &original.event, origin).await?;
                if position != candidate.turn {
                    return Err(Error::Conflict);
                }
                (source, event.origin)
            };
            if turn.as_ref().is_some_and(|prior| prior != &event_source) {
                return Err(Error::Conflict);
            }
            turn = Some(event_source);
            events.push(event_origin);
        }
        blocks.push(RetainedBlock {
            position: candidate.turn,
            id,
            byte_range: start..end,
            checksum: Sha256::digest(candidate.text.as_bytes()).into(),
            origin: turn.ok_or(Error::Conflict)?,
            events,
        });
        offset = end + 1;
    }

    snapshot::check_experience_size(tx, agent, head.compacted_through, i64::MAX).await?;
    let turns = sqlx::query(
        "SELECT r.turn_id,r.position,
                o.world_id,o.place_id
         FROM resident_memory_turns r LEFT JOIN observation_turn_origins o ON o.turn_id=r.turn_id
         WHERE r.agent_id=? AND r.position>? AND r.outcome IS NOT NULL
         ORDER BY r.position LIMIT 65537",
    )
    .bind(agent)
    .bind(head.compacted_through)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    snapshot::check_resource_size(turns.len() as i64, 0)?;
    let mut recent = Vec::with_capacity(turns.len());
    for row in turns {
        let turn_id: String = row.get("turn_id");
        let position: i64 = row.get("position");
        if turn_id.starts_with("portable:") {
            let original = imported
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .recent
                        .iter()
                        .find(|turn| turn.position == position)
                })
                .ok_or(Error::Conflict)?;
            recent.push(original.clone());
            continue;
        }
        let turn_origin = turn_origin(origin, &turn_id, row.get("world_id"), row.get("place_id"))?;
        let events = sqlx::query(
            "SELECT id,sequence,visibility,kind,payload FROM resident_memory_events e
             WHERE e.agent_id=?1 AND e.turn_id=?2
             AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','SceneIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged'))
                  OR (e.visibility='Self' AND e.subject_agent_id=?1 AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied')))
             ORDER BY sequence",
        ).bind(agent).bind(&turn_id).fetch_all(&mut **tx).await.map_err(storage)?;
        recent.push(ExperienceTurn {
            position,
            origin: turn_origin,
            events: events
                .into_iter()
                .map(project_event)
                .collect::<Result<_, _>>()?,
        });
    }
    let high_water = recent
        .last()
        .map_or(head.compacted_through, |turn| turn.position);
    let memory = H1Snapshot {
        revision: H1_REVISION.into(),
        selection: H1_SELECTION.into(),
        canonical: head.summary,
        blocks,
        compacted_through: head.compacted_through,
        high_water,
        recent,
    };
    #[cfg(test)]
    let memory = if let Some(placement) = &initial {
        let canonical = memory.canonical;
        let experience = H1Snapshot {
            canonical: experience_body,
            ..memory
        };
        if placement
            .compose(&experience, MemoryUnits::new(u64::MAX))?
            .0
            != canonical
        {
            return Err(Error::Conflict);
        }
        experience
    } else {
        memory
    };
    Ok(TransferHead {
        revision: head.revision,
        memory,
        #[cfg(test)]
        initial,
    })
}

pub(crate) struct TransferHead {
    pub revision: i64,
    pub memory: H1Snapshot,
    #[cfg(test)]
    pub initial: Option<crate::resident_transfer::initial_memory::Placement>,
}

fn imported_origin(
    snapshot: &H1Snapshot,
    position: i64,
    ordinal: usize,
) -> Result<(ExperienceOrigin, EventOrigin), Error> {
    if let Some(block) = snapshot
        .blocks
        .iter()
        .find(|block| block.position == position)
    {
        let event = block.events.get(ordinal).ok_or(Error::Conflict)?;
        return Ok((block.origin.clone(), event.clone()));
    }
    let turn = snapshot
        .recent
        .iter()
        .find(|turn| turn.position == position)
        .ok_or(Error::Conflict)?;
    let event = turn.events.get(ordinal).ok_or(Error::Conflict)?;
    Ok((turn.origin.clone(), event.origin.clone()))
}

async fn event_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    event: &str,
    origin: &ResidentOrigin,
) -> Result<(i64, ExperienceOrigin, ProjectedEvent), Error> {
    let row = sqlx::query(
        "SELECT e.id,e.sequence,e.visibility,e.kind,e.payload,e.position,e.turn_id,
                o.world_id,o.place_id
         FROM resident_memory_events e JOIN observation_turn_origins o ON o.turn_id=e.turn_id
         WHERE e.agent_id=? AND e.id=? AND e.outcome IS NOT NULL
           AND (e.visibility='Place' OR (e.visibility='Self' AND e.subject_agent_id=e.agent_id))",
    )
    .bind(agent)
    .bind(event)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(Error::Conflict)?;
    let source = turn_origin(
        origin,
        row.get("turn_id"),
        row.get("world_id"),
        row.get("place_id"),
    )?;
    let position = row.get("position");
    Ok((position, source, project_event(row)?))
}

fn turn_origin(
    origin: &ResidentOrigin,
    turn: &str,
    world: Option<&str>,
    place: Option<&str>,
) -> Result<ExperienceOrigin, Error> {
    let world_id = world
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|_| Error::Storage)?
        .ok_or(Error::Conflict)?;
    let place_id = place
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|_| Error::Storage)?
        .ok_or(Error::Conflict)?;
    if world_id != origin.world_id {
        return Err(Error::Conflict);
    }
    Ok(ExperienceOrigin {
        store_id: origin.store_id,
        world_id,
        place_id,
        resident_id: origin.resident_id,
        turn_id: Uuid::parse_str(turn).map_err(|_| Error::Storage)?,
    })
}

fn project_event(row: sqlx::sqlite::SqliteRow) -> Result<ProjectedEvent, Error> {
    let visibility: &str = row.get("visibility");
    let payload: &str = row.get("payload");
    let text = snapshot::project(visibility, row.get("kind"), payload)?;
    let value: serde_json::Value = serde_json::from_str(payload).map_err(|_| Error::Storage)?;
    Ok(ProjectedEvent {
        origin: EventOrigin {
            event_id: Uuid::parse_str(row.get("id")).map_err(|_| Error::Storage)?,
            sequence: row.get("sequence"),
            speaker: value["speaker"].as_str().map(str::to_owned),
        },
        visibility: if visibility == "Place" {
            Projection::ExperiencedPublic
        } else {
            Projection::SelfOnly
        },
        text,
    })
}
