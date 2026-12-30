use super::*;
use crate::{
    catalog::{AgentDto, PlaceDto, WorldDto},
    storage::SqliteStore,
};
use mederium_domain::memory::{capacity_prefix, MemoryUnits};
use serde_json::Value;
use sqlx::{Row, Sqlite, Transaction};

pub(super) async fn head_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<MemoryHead, Error> {
    let row: Option<(i64, i64, Option<String>)> = sqlx::query_as("SELECT h.revision,h.compacted_through,COALESCE(s.text,json_extract(m.memory_snapshot,'$.canonical'))
         FROM memory_heads h LEFT JOIN memory_sources s ON s.id=h.summary_source_id
         LEFT JOIN resident_remembered_transfers m ON m.agent_id=h.agent_id AND h.summary_source_id IS NULL
         WHERE h.agent_id=?")
        .bind(agent).fetch_optional(&mut **tx).await.map_err(storage)?;
    let head = match row {
        Some((revision, compacted_through, summary)) => MemoryHead {
            revision,
            compacted_through,
            summary: summary.unwrap_or_default(),
        },
        None => MemoryHead {
            revision: 0,
            compacted_through: 0,
            summary: String::new(),
        },
    };
    if let Some(initial) =
        crate::generation2::initial_memory_storage::pending_placement_in(tx, agent).await?
    {
        let summary = match super::transfer_snapshot::remembered_in(tx, agent).await? {
            Some(memory)
                if memory.canonical == head.summary
                    && memory.compacted_through == head.compacted_through =>
            {
                initial.compose(&memory, MemoryUnits::new(u64::MAX))?.0
            }
            None if head.summary.is_empty() && initial.slot == 0 => initial.seed.body().to_owned(),
            _ => return Err(Error::Conflict),
        };
        return Ok(MemoryHead { summary, ..head });
    }
    Ok(head)
}
pub(super) async fn job_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<MemoryJob, Error> {
    load_job_in(tx, id, true).await
}
pub(super) async fn load_job_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    sources_required: bool,
) -> Result<MemoryJob, Error> {
    let row = sqlx::query("SELECT agent_id,generation,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash FROM memory_jobs WHERE id=?")
        .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    let context_json: String = row.try_get(5).map_err(storage)?;
    if context_json.len() > 128 * 1024 * 1024 {
        return Err(Error::GateClosed);
    }
    let mut context: MemoryContext =
        serde_json::from_str(&context_json).map_err(|_| Error::Storage)?;
    if sources_required && context.prompt_revision == super::h1::REVISION {
        // The immutable snapshot binds the projected H1 candidates, the exact
        // observed prefix and every original source, including provenance.
        let turns: Vec<(String, i64)> = sqlx::query_as(
            "SELECT turn_id,turn_number FROM memory_job_turns WHERE job_id=?1
             UNION ALL SELECT turn_id,turn_number FROM memory_transferred_job_turns WHERE job_id=?1
             ORDER BY turn_number",
        )
        .bind(id)
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?;
        let count: (i64,i64) = sqlx::query_as(
            "SELECT count(*),coalesce(sum(length(CAST(text AS BLOB))),0) FROM memory_sources WHERE job_id=?",
        ).bind(id).fetch_one(&mut **tx).await.map_err(storage)?;
        check_resource_size(count.0, count.1)?;
        let original: Vec<(String, Option<String>, i64, String)> = sqlx::query_as(
            "SELECT kind,event_id,turn_number,text FROM memory_sources WHERE job_id=? AND kind!='Staging' ORDER BY ordinal",
        ).bind(id).fetch_all(&mut **tx).await.map_err(storage)?;
        let actual = hash(
            &serde_json::to_string(&(&context_json, turns, original))
                .map_err(|_| Error::Storage)?,
        );
        if actual != row.get::<String, _>(6) {
            return Err(Error::Conflict);
        }
    }
    let cap: Option<i64> = sqlx::query_scalar(
        "SELECT max_steps FROM memory_generation_receipts WHERE job_id=? AND new_generation=?",
    )
    .bind(id)
    .bind(row.get::<i64, _>(1))
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some(cap) = cap {
        context.options.max_steps = u16::try_from(cap).map_err(|_| Error::Storage)?;
    }
    let sources = if sources_required {
        let (count, bytes): (i64,i64) = sqlx::query_as("SELECT count(*),COALESCE(sum(length(CAST(text AS BLOB))),0) FROM memory_sources WHERE job_id=?").bind(id).fetch_one(&mut **tx).await.map_err(storage)?;
        check_resource_size(count, bytes)?;
        sqlx::query("SELECT id,kind,turn_number,text,content_hash FROM memory_sources WHERE job_id=? ORDER BY ordinal")
        .bind(id).fetch_all(&mut **tx).await.map_err(storage)?.into_iter().map(|r| MemorySource {
            id: r.get(0), kind: r.get(1), turn_number: r.get(2), text: r.get(3), content_hash: r.get(4)
        }).collect()
    } else {
        vec![]
    };
    Ok(MemoryJob {
        id: id.into(),
        agent_id: row.get(0),
        generation: row.get(1),
        expected_head_revision: row.get(2),
        source_turn_count: row.get(3),
        compacted_through: row.get(4),
        sources,
        context,
    })
}
pub(crate) fn project(visibility: &str, kind: &str, payload: &str) -> Result<String, Error> {
    let value: Value = serde_json::from_str(payload).map_err(|_| Error::Storage)?;
    match (visibility, kind) {
        (
            "Place",
            "ThemeIntroduced" | "SceneIntroduced" | "AgentJoined" | "AgentLeft"
            | "UtterancePublished" | "SilenceRecorded" | "ActivityChanged",
        ) => {
            let text = value["text"].as_str().ok_or(Error::Storage)?;
            Ok(match value["speaker"].as_str() {
                Some(name) => format!("{name}: {text}"),
                None => text.into(),
            })
        }
        ("Self", "SpeakingIntentDeclared") => {
            let reason = value["reason"].as_str().ok_or(Error::Storage)?;
            let wants = value["wantsToSpeak"].as_bool().ok_or(Error::Storage)?;
            Ok(format!(
                "私は{}。{reason}",
                if wants {
                    "話したいと思った"
                } else {
                    "聞いていたいと思った"
                }
            ))
        }
        ("Self", "SpeakingRightGranted") => Ok("私は話す機会を得た。".into()),
        ("Self", "SpeakingRightDenied") => Ok("私は今回は聞き役になった。".into()),
        _ => Err(Error::Storage),
    }
}
const CAPACITY_METER: &str = "memory-utf8-v1";

pub(super) async fn resident_capacity_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<FrozenMemoryCapacity, Error> {
    let (revision, short, long): (i64, i64, i64) = sqlx::query_as(
        "SELECT revision,short_capacity,long_capacity FROM resident_memory_traits WHERE agent_id=?",
    )
    .bind(agent)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(Error::GateClosed)?;
    Ok(FrozenMemoryCapacity {
        revision,
        short: u64::try_from(short).map_err(|_| Error::Storage)?,
        long: u64::try_from(long).map_err(|_| Error::Storage)?,
        meter: CAPACITY_METER.into(),
    })
}

/// Experience events are immutable after a normal commit. The resident and
/// committed turn identify the source and the meter identifies the projection.
pub(crate) async fn measure_turn_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    turn: &str,
) -> Result<MemoryUnits, Error> {
    if turn.starts_with("portable:") {
        let bytes: i64 = sqlx::query_scalar(
            "SELECT COALESCE(sum(length(CAST(projected AS BLOB))),0)
             FROM resident_memory_events WHERE agent_id=? AND turn_id=?",
        )
        .bind(agent)
        .bind(turn)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        return Ok(MemoryUnits::from_bytes(
            u64::try_from(bytes).map_err(|_| Error::Storage)?,
        ));
    }
    let cached: Option<i64> = sqlx::query_scalar(
        "SELECT units FROM memory_turn_capacity WHERE agent_id=? AND turn_id=? AND meter=?",
    )
    .bind(agent)
    .bind(turn)
    .bind(CAPACITY_METER)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some(units) = cached {
        return Ok(MemoryUnits::new(
            u64::try_from(units).map_err(|_| Error::Storage)?,
        ));
    }
    let events: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT e.visibility,e.kind,e.payload FROM agent_experiences x
         JOIN simulation_events e ON e.id=x.event_id
         WHERE x.agent_id=? AND e.turn_id=? AND
         ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','SceneIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged'))
          OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied')))
         ORDER BY e.sequence",
    )
    .bind(agent).bind(turn).bind(agent).fetch_all(&mut **tx).await.map_err(storage)?;
    let bytes = events
        .iter()
        .try_fold(0u64, |bytes, (visibility, kind, payload)| {
            let projected = project(visibility, kind, payload)?;
            bytes
                .checked_add(projected.len() as u64)
                .ok_or(Error::Overflow)
        })?;
    let units = MemoryUnits::from_bytes(bytes);
    sqlx::query(
        "INSERT INTO memory_turn_capacity VALUES(?,?,?,?)
        ON CONFLICT(agent_id,turn_id) DO UPDATE SET meter=excluded.meter,units=excluded.units",
    )
    .bind(agent)
    .bind(turn)
    .bind(CAPACITY_METER)
    .bind(i64::try_from(units.get()).map_err(|_| Error::Overflow)?)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(units)
}

pub(super) async fn measure_summary_in(
    tx: &mut Transaction<'_, Sqlite>,
    text: &str,
) -> Result<MemoryUnits, Error> {
    let content_hash = hash(text);
    let cached: Option<i64> = sqlx::query_scalar(
        "SELECT units FROM memory_summary_capacity WHERE content_hash=? AND meter=?",
    )
    .bind(&content_hash)
    .bind(CAPACITY_METER)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some(units) = cached {
        return Ok(MemoryUnits::new(
            u64::try_from(units).map_err(|_| Error::Storage)?,
        ));
    }
    let units = MemoryUnits::from_text(text);
    sqlx::query("INSERT INTO memory_summary_capacity VALUES(?,?,?)")
        .bind(content_hash)
        .bind(CAPACITY_METER)
        .bind(i64::try_from(units.get()).map_err(|_| Error::Overflow)?)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(units)
}

impl SqliteStore {
    pub async fn memory_head(&self, agent: &str) -> Result<MemoryHead, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let result = head_in(&mut tx, agent).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    pub async fn memory_job(&self, id: &str) -> Result<MemoryJob, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let result = job_in(&mut tx, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    pub(crate) async fn begin_resource_memory_job(
        &self,
        id: &str,
        agent: &str,
        options: &MemoryJobOptions,
        context_compact_through: Option<i64>,
        h1: bool,
    ) -> Result<Option<MemoryJob>, Error> {
        options.validate()?;
        if options.mode != "Native" {
            return Err(Error::GateClosed);
        }
        if id.is_empty() || id.len() > 128 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let agent_json: String = sqlx::query_scalar("SELECT data FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let owner: AgentDto = serde_json::from_str(&agent_json).map_err(|_| Error::Storage)?;
        crate::resource_ledger::ResourceLedger::postpaid_guard_in(&mut tx, &owner.world_id).await?;
        let assessed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=? AND world_id=? AND state='Assessed')").bind(agent).bind(&owner.world_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if !assessed {
            return Err(Error::GateClosed);
        }
        let result = capture_job_in(
            &mut tx,
            id,
            agent,
            options,
            context_compact_through,
            h1,
            false,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    pub async fn memory_statuses(&self) -> Result<Vec<MemoryStatus>, Error> {
        let rows = sqlx::query("SELECT a.id,COALESCE(h.revision,0),COALESCE(h.compacted_through,0),j.id,COALESCE(j.status,'Ready'),COALESCE(j.started_steps,0),j.failure,(SELECT count(*) FROM resident_memory_turns r WHERE r.agent_id=a.id AND r.position>COALESCE(h.compacted_through,0) AND r.outcome IS NOT NULL) FROM agents a LEFT JOIN memory_heads h ON h.agent_id=a.id LEFT JOIN memory_jobs j ON j.agent_id=a.id AND j.status NOT IN ('Committed','Superseded') ORDER BY a.id")
            .fetch_all(&self.pool).await.map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|r| MemoryStatus {
                agent_id: r.get(0),
                head_revision: r.get(1),
                compacted_through: r.get(2),
                job_id: r.get(3),
                status: r.get(4),
                started_steps: r.get(5),
                failure: r.get(6),
                retained_turns: r.get(7),
            })
            .collect())
    }
}

/// Snapshot bookkeeping only. Callers retain their own admission checks and
/// transaction; this function grants no count, reservation or network access.
pub(super) async fn capture_job_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    agent: &str,
    options: &MemoryJobOptions,
    context_compact_through: Option<i64>,
    h1: bool,
    reevaluation: bool,
) -> Result<Option<MemoryJob>, Error> {
    options.validate()?;
    if id.is_empty() || id.len() > 128 || options.mode != "Native" {
        return Err(Error::InvalidInput);
    }
    if h1 && options.token_pressure {
        crate::generation2::require_memory_pressure_target_in(tx, agent).await?;
    }
    let prior: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_jobs WHERE id=? OR (agent_id=? AND status NOT IN ('Committed','Superseded'))")
            .bind(id).bind(agent).fetch_one(&mut **tx).await.map_err(storage)?;
    if prior != 0 {
        return Err(Error::Conflict);
    }
    let agent_json: String = sqlx::query_scalar("SELECT data FROM agents WHERE id=?")
        .bind(agent)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let owner: AgentDto = serde_json::from_str(&agent_json).map_err(|_| Error::Storage)?;
    if h1
        && sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM memory_h1_reset_required WHERE world_id=?)",
        )
        .bind(&owner.world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?
    {
        return Err(Error::GateClosed);
    }
    let world_json: String = sqlx::query_scalar("SELECT data FROM worlds WHERE id=?")
        .bind(&owner.world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let world: WorldDto = serde_json::from_str(&world_json).map_err(|_| Error::Storage)?;
    let place_json: String = sqlx::query_scalar("SELECT p.data FROM places p JOIN resident_placements r ON r.place_id=p.id WHERE r.agent_id=?")
        .bind(agent)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let place: PlaceDto = serde_json::from_str(&place_json).map_err(|_| Error::Storage)?;
    let head = head_in(tx, agent).await?;
    let initial_memory = super::h1::initial_memory::for_job_in(tx, agent, &head).await?;
    if initial_memory.is_some() && !h1 {
        return Err(Error::GateClosed);
    }
    let mut h1_candidates = if h1 {
        super::h1::head_candidates(tx, agent, &head).await?
    } else {
        Vec::new()
    };
    let turn_count:i64=sqlx::query_scalar("SELECT count(*) FROM resident_memory_turns r WHERE r.agent_id=? AND r.position>? AND r.outcome IS NOT NULL").bind(agent).bind(head.compacted_through).fetch_one(&mut **tx).await.map_err(storage)?;
    check_resource_size(turn_count, 0)?;
    let turns: Vec<(String,i64)> = sqlx::query_as("SELECT r.turn_id,r.position FROM resident_memory_turns r WHERE r.agent_id=? AND r.position>? AND r.outcome IS NOT NULL ORDER BY r.position")
            .bind(agent).bind(head.compacted_through).fetch_all(&mut **tx).await.map_err(storage)?;
    let capacity = resident_capacity_in(tx, agent).await?;
    let count = if let Some(through) = context_compact_through {
        if !options.token_pressure {
            return Err(Error::InvalidInput);
        }
        turns.partition_point(|(_, number)| *number <= through)
    } else {
        let mut usage = Vec::with_capacity(turns.len());
        for (turn, _) in &turns {
            usage.push(measure_turn_in(tx, agent, turn).await?);
        }
        capacity_prefix(
            &usage,
            MemoryUnits::new(capacity.short),
            options.token_pressure || reevaluation,
        )?
    };
    if count == 0
        && (!options.token_pressure
            || head.summary.is_empty()
            || (initial_memory.is_some() && h1_candidates.is_empty()))
    {
        return Ok(None);
    }
    let selected = &turns[..count];
    let through = selected
        .last()
        .map(|t| t.1)
        .unwrap_or(head.compacted_through);
    let participants_json: Vec<String> = sqlx::query_scalar("SELECT a.data FROM agents a JOIN memberships m ON m.agent_id=a.id JOIN resident_placements r ON r.agent_id=a.id WHERE m.present=1 AND r.place_id=? ORDER BY a.id").bind(&place.id).fetch_all(&mut **tx).await.map_err(storage)?;
    let participants = participants_json
        .iter()
        .map(|s| {
            serde_json::from_str::<AgentDto>(s)
                .map(|a| a.name)
                .map_err(|_| Error::Storage)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let profile = owner
        .model_profile_id
        .as_deref()
        .ok_or(Error::ModelContractMissing)?;
    let model = crate::resource_model::load_in(tx, profile).await?;
    if options.context_limit > model.profile().context_limit
        || options.output_limit > model.profile().max_output
        || options.measurement_method != model.memory_measurement_method()
    {
        return Err(Error::GateClosed);
    }
    let (profile_id, profile_revision, contract_revision) = (
        Some(profile.into()),
        Some(model.profile().revision),
        Some(model.contract().revision()),
    );
    let mut context = MemoryContext {
        capacity: Some(capacity),
        options: options.clone(),
        name: owner.name,
        soul: owner.markdown,
        world: world.markdown,
        place: place.markdown,
        participants,
        agent_revision: owner.revision,
        world_revision: world.revision,
        profile_id,
        profile_revision,
        contract_revision,
        prompt_revision: if h1 {
            super::h1::REVISION
        } else {
            RESOURCE_SUMMARY_REVISION
        }
        .into(),
        h1_candidates: Vec::new(),
        initial_memory,
    };
    let mut sources: Vec<(String, Option<String>, i64, String)> = vec![];
    if !head.summary.is_empty() {
        sources.push(("PreviousSummary".into(), None, 0, head.summary));
    }
    check_experience_size(tx, agent, head.compacted_through, through).await?;
    let rows=sqlx::query("SELECT e.id,e.position,e.visibility,e.kind,e.payload,e.subject_agent_id,e.projected FROM resident_memory_events e WHERE e.agent_id=? AND e.position>? AND e.position<=? AND e.outcome IS NOT NULL AND (e.projected IS NOT NULL OR (e.visibility='Place' AND e.kind IN ('ThemeIntroduced','SceneIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied'))) ORDER BY e.position,e.sequence")
            .bind(agent).bind(head.compacted_through).bind(through).bind(agent).fetch_all(&mut **tx).await.map_err(storage)?;
    let mut experiences = std::collections::BTreeMap::<i64, super::h1::Candidate>::new();
    for r in rows {
        let archived: Option<String> = r.get(6);
        let local_event = archived.is_none().then(|| r.get(0));
        let text = match archived {
            Some(value) => value,
            None => project(r.get(2), r.get(3), r.get(4))?,
        };
        if h1 {
            let turn = r.get(1);
            let candidate = experiences
                .entry(turn)
                .or_insert_with(|| super::h1::Candidate {
                    turn,
                    parent: false,
                    text: String::new(),
                    origins: Vec::new(),
                });
            if !candidate.origins.is_empty() {
                candidate.text.push('\n');
            }
            candidate.text.push_str(&text);
            candidate.origins.push(super::h1::Origin {
                event: r.get(0),
                subject: r.get(5),
            });
        }
        sources.push(("Experience".into(), local_event, r.get(1), text));
    }
    h1_candidates.extend(experiences.into_values());
    context.h1_candidates = h1_candidates;
    let context_json = serde_json::to_string(&context).map_err(|_| Error::Storage)?;
    let snapshot_hash = hash(
        &serde_json::to_string(&(&context_json, selected, &sources)).map_err(|_| Error::Storage)?,
    );
    sqlx::query("INSERT OR IGNORE INTO memory_heads(agent_id) VALUES(?)")
        .bind(agent)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash) VALUES(?,?,?,?,?,?,?)")
            .bind(id).bind(agent).bind(head.revision).bind(count as i64).bind(through).bind(context_json).bind(snapshot_hash).execute(&mut **tx).await.map_err(storage)?;
    for (turn, number) in selected {
        let insert = if turn.starts_with("portable:") {
            "INSERT INTO memory_transferred_job_turns VALUES(?,?,?)"
        } else {
            "INSERT INTO memory_job_turns VALUES(?,?,?)"
        };
        sqlx::query(insert)
            .bind(id)
            .bind(turn)
            .bind(number)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    for (ordinal, (kind, event, turn, text)) in sources.into_iter().enumerate() {
        sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,event_id,turn_number,text,content_hash) VALUES(?,?,?,?,?,?,?,?)")
                .bind(format!("{id}:source:{ordinal}")).bind(id).bind(ordinal as i64).bind(kind).bind(event).bind(turn).bind(&text).bind(hash(&text)).execute(&mut **tx).await.map_err(storage)?;
    }
    let job = job_in(tx, id).await?;
    Ok(Some(job))
}

// Operational allocation limits, never token/fee evidence. Refuse, never truncate.
pub(crate) fn check_resource_size(count: i64, bytes: i64) -> Result<(), Error> {
    if count > 65536 || bytes > 64 * 1024 * 1024 {
        Err(Error::GateClosed)
    } else {
        Ok(())
    }
}
pub(super) async fn check_experience_size(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    after: i64,
    through: i64,
) -> Result<(), Error> {
    let (count,bytes):(i64,i64)=sqlx::query_as("SELECT count(*),COALESCE(sum(length(CAST(COALESCE(e.projected,e.payload) AS BLOB))),0) FROM resident_memory_events e WHERE e.agent_id=? AND e.position>? AND e.position<=? AND (e.projected IS NOT NULL OR (e.visibility='Place' AND e.kind IN ('ThemeIntroduced','SceneIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied')))").bind(agent).bind(after).bind(through).bind(agent).fetch_one(&mut **tx).await.map_err(storage)?;
    check_resource_size(count, bytes)
}

#[cfg(test)]
mod capacity_meter_tests {
    use super::*;

    #[tokio::test]
    async fn cached_turn_usage_counts_only_visible_projected_experience() {
        let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
        let agent = store.catalog().await.unwrap().agents.remove(0).id;
        let pool = &store.resources().pool;
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('measured-turn',1,'{}','[]','silent')")
            .execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,'measured-turn')")
            .bind(&agent)
            .execute(&mut *tx)
            .await
            .unwrap();

        for (id, owner, visibility, kind, payload) in [
            (
                "public",
                None,
                "Place",
                "UtterancePublished",
                r#"{"text":"あ🙂\n"}"#,
            ),
            (
                "scene",
                None,
                "Place",
                "SceneIntroduced",
                r#"{"text":"庭に霧が出た。"}"#,
            ),
            (
                "own",
                Some(agent.as_str()),
                "Self",
                "SpeakingRightGranted",
                "{}",
            ),
            (
                "other",
                None,
                "Self",
                "SpeakingIntentDeclared",
                "not included",
            ),
        ] {
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,'measured-turn',?,?,?,?)")
                .bind(id).bind(owner).bind(visibility).bind(kind).bind(payload).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(&agent)
                .bind(id)
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        let expected = MemoryUnits::from_text("あ🙂\n庭に霧が出た。私は話す機会を得た。");
        assert_eq!(
            measure_turn_in(&mut tx, &agent, "measured-turn")
                .await
                .unwrap(),
            expected
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT units FROM memory_turn_capacity WHERE agent_id=? AND turn_id='measured-turn'")
                .bind(&agent).fetch_one(&mut *tx).await.unwrap(),
            expected.get() as i64
        );
    }
}
