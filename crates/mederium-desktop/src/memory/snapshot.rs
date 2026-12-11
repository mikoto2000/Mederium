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
    let row: Option<(i64, i64, Option<String>)> = sqlx::query_as("SELECT h.revision,h.compacted_through,s.text FROM memory_heads h LEFT JOIN memory_sources s ON s.id=h.summary_source_id WHERE h.agent_id=?")
        .bind(agent).fetch_optional(&mut **tx).await.map_err(storage)?;
    Ok(match row {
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
    })
}
pub(super) async fn job_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<MemoryJob, Error> {
    load_job_in(tx, id, true).await
}
pub(super) async fn load_job_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    sources_required: bool,
) -> Result<MemoryJob, Error> {
    let row = sqlx::query("SELECT agent_id,generation,expected_head_revision,source_turn_count,compacted_through,context_json FROM memory_jobs WHERE id=?")
        .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    let mut context: MemoryContext =
        serde_json::from_str(&row.get::<String, _>(5)).map_err(|_| Error::Storage)?;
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
pub(super) fn project(visibility: &str, kind: &str, payload: &str) -> Result<String, Error> {
    let value: Value = serde_json::from_str(payload).map_err(|_| Error::Storage)?;
    match (visibility, kind) {
        (
            "Place",
            "ThemeIntroduced" | "AgentJoined" | "AgentLeft" | "UtterancePublished"
            | "SilenceRecorded" | "ActivityChanged",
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
// v1 counts the UTF-8 projection without wire envelopes or per-event rounding.
pub(super) const CAPACITY_METER: &str = "memory-utf8-v1";

fn projected_turn_units<'a>(
    texts: impl IntoIterator<Item = &'a str>,
) -> Result<mederium_domain::memory::MemoryUnits, Error> {
    let bytes = texts.into_iter().try_fold(0u64, |total, text| {
        total.checked_add(text.len() as u64).ok_or(Error::Overflow)
    })?;
    Ok(mederium_domain::memory::MemoryUnits::from_bytes(bytes))
}

pub(super) async fn measured_turns(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    after: i64,
) -> Result<Vec<(String, i64, mederium_domain::memory::MemoryUnits)>, Error> {
    use mederium_domain::memory::MemoryUnits;
    let turns: Vec<(String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT t.id,t.number,c.units FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
         LEFT JOIN memory_turn_capacity c ON c.agent_id=x.agent_id AND c.turn_id=t.id AND c.meter=?
         WHERE x.agent_id=? AND t.number>? AND t.outcome IS NOT NULL ORDER BY t.number",
    ).bind(CAPACITY_METER).bind(agent).bind(after).fetch_all(&mut **tx).await.map_err(storage)?;
    check_resource_size(i64::try_from(turns.len()).map_err(|_| Error::Overflow)?, 0)?;
    let mut measured = Vec::with_capacity(turns.len());
    for (id, number, cached) in turns {
        let units = match cached {
            Some(units) => MemoryUnits::new(u64::try_from(units).map_err(|_| Error::Storage)?),
            None => {
                check_experience_size(tx, agent, number - 1, number).await?;
                let events: Vec<(String, String, String)> = sqlx::query_as(
                    "SELECT e.visibility,e.kind,e.payload FROM agent_experiences x
                     JOIN simulation_events e ON e.id=x.event_id WHERE x.agent_id=? AND e.turn_id=?
                     AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged'))
                       OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied')))
                     ORDER BY e.sequence",
                ).bind(agent).bind(&id).bind(agent).fetch_all(&mut **tx).await.map_err(storage)?;
                let text = events
                    .iter()
                    .map(|(v, k, p)| project(v, k, p))
                    .collect::<Result<Vec<_>, _>>()?;
                let units = projected_turn_units(text.iter().map(String::as_str))?;
                sqlx::query("INSERT INTO memory_turn_capacity(agent_id,turn_id,meter,units) VALUES(?,?,?,?)
                    ON CONFLICT(agent_id,turn_id) DO UPDATE SET meter=excluded.meter,units=excluded.units")
                    .bind(agent).bind(&id).bind(CAPACITY_METER).bind(i64::try_from(units.get()).map_err(|_| Error::Overflow)?)
                    .execute(&mut **tx).await.map_err(storage)?;
                units
            }
        };
        measured.push((id, number, units));
    }
    Ok(measured)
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
        let result = capture_job_in(&mut tx, id, agent, options).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    pub async fn memory_statuses(&self) -> Result<Vec<MemoryStatus>, Error> {
        let rows = sqlx::query("SELECT a.id,COALESCE(h.revision,0),COALESCE(h.compacted_through,0),j.id,COALESCE(j.status,'Ready'),COALESCE(j.started_steps,0),j.failure,(SELECT count(*) FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=a.id AND t.number>COALESCE(h.compacted_through,0) AND t.outcome IS NOT NULL) FROM agents a LEFT JOIN memory_heads h ON h.agent_id=a.id LEFT JOIN memory_jobs j ON j.agent_id=a.id AND j.status NOT IN ('Committed','Superseded') ORDER BY a.id")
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
) -> Result<Option<MemoryJob>, Error> {
    options.validate()?;
    if id.is_empty() || id.len() > 128 || options.mode != "Native" {
        return Err(Error::InvalidInput);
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
    let world_json: String = sqlx::query_scalar("SELECT data FROM worlds WHERE id=?")
        .bind(&owner.world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let world: WorldDto = serde_json::from_str(&world_json).map_err(|_| Error::Storage)?;
    let place_json: String = sqlx::query_scalar("SELECT data FROM places WHERE world_id=?")
        .bind(&owner.world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let place: PlaceDto = serde_json::from_str(&place_json).map_err(|_| Error::Storage)?;
    let head = head_in(tx, agent).await?;
    let turn_count:i64=sqlx::query_scalar("SELECT count(*) FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=? AND t.number>? AND t.outcome IS NOT NULL").bind(agent).bind(head.compacted_through).fetch_one(&mut **tx).await.map_err(storage)?;
    check_resource_size(turn_count, 0)?;
    let turns = measured_turns(tx, agent, head.compacted_through).await?;
    let units: Vec<_> = turns.iter().map(|(_, _, units)| *units).collect();
    let count = capacity_prefix(
        &units,
        MemoryUnits::new(u64::from(world.short_memory_capacity)),
        options.token_pressure,
    )?;
    if count == 0 && !options.token_pressure {
        return Ok(None);
    }
    let selected: Vec<_> = turns[..count]
        .iter()
        .map(|(id, number, _)| (id, *number))
        .collect();
    let through = selected
        .last()
        .map(|t| t.1)
        .unwrap_or(head.compacted_through);
    let participants_json: Vec<String> = sqlx::query_scalar("SELECT a.data FROM agents a JOIN memberships m ON m.agent_id=a.id WHERE m.present=1 ORDER BY a.id").fetch_all(&mut **tx).await.map_err(storage)?;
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
    let context = MemoryContext {
        capacity: Some(FrozenMemoryCapacity {
            short: world.short_memory_capacity,
            long: world.long_memory_capacity,
            meter: CAPACITY_METER.into(),
            reason: options
                .selection_reason
                .unwrap_or(if options.token_pressure {
                    MemorySelectionReason::ContextPressure
                } else {
                    MemorySelectionReason::Capacity
                }),
        }),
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
        prompt_revision: RESOURCE_SUMMARY_REVISION.into(),
    };
    let mut sources: Vec<(String, Option<String>, i64, String)> = vec![];
    if !head.summary.is_empty() {
        sources.push(("PreviousSummary".into(), None, 0, head.summary));
    }
    check_experience_size(tx, agent, head.compacted_through, through).await?;
    let rows=sqlx::query("SELECT e.id,t.number,e.visibility,e.kind,e.payload FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id JOIN simulation_turns t ON t.id=e.turn_id WHERE x.agent_id=? AND t.number>? AND t.number<=? AND t.outcome IS NOT NULL AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied'))) ORDER BY e.sequence")
            .bind(agent).bind(head.compacted_through).bind(through).bind(agent).fetch_all(&mut **tx).await.map_err(storage)?;
    for r in rows {
        sources.push((
            "Experience".into(),
            Some(r.get(0)),
            r.get(1),
            project(
                &r.get::<String, _>(2),
                &r.get::<String, _>(3),
                &r.get::<String, _>(4),
            )?,
        ));
    }
    let context_json = serde_json::to_string(&context).map_err(|_| Error::Storage)?;
    let snapshot_hash = hash(
        &serde_json::to_string(&(&context_json, &selected, &sources))
            .map_err(|_| Error::Storage)?,
    );
    sqlx::query("INSERT OR IGNORE INTO memory_heads(agent_id) VALUES(?)")
        .bind(agent)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash) VALUES(?,?,?,?,?,?,?)")
            .bind(id).bind(agent).bind(head.revision).bind(count as i64).bind(through).bind(context_json).bind(snapshot_hash).execute(&mut **tx).await.map_err(storage)?;
    for (turn, number) in selected {
        sqlx::query("INSERT INTO memory_job_turns VALUES(?,?,?)")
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
pub(super) fn check_resource_size(count: i64, bytes: i64) -> Result<(), Error> {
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
    let (count,bytes):(i64,i64)=sqlx::query_as("SELECT count(*),COALESCE(sum(length(CAST(e.payload AS BLOB))),0) FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id JOIN simulation_turns t ON t.id=e.turn_id WHERE x.agent_id=? AND t.number>? AND t.number<=? AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied')))").bind(agent).bind(after).bind(through).bind(agent).fetch_one(&mut **tx).await.map_err(storage)?;
    check_resource_size(count, bytes)
}

#[cfg(test)]
mod capacity_tests {
    use super::*;

    #[test]
    fn projected_turn_capacity_rounds_once_and_preserves_utf8() {
        assert_eq!(projected_turn_units(["a", "花"]).unwrap().get(), 1);
        assert_eq!(projected_turn_units(["🌷", "\n"]).unwrap().get(), 2);
        assert_eq!(projected_turn_units([""]).unwrap().get(), 0);
    }
}
