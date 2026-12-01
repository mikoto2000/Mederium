use super::*;
use crate::{
    catalog::{AgentDto, PlaceDto, ProfileDto, WorldDto},
    storage::SqliteStore,
};
use mederium_domain::memory::compression_turn_count;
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
    pub async fn begin_memory_job(
        &self,
        id: &str,
        agent: &str,
        options: &MemoryJobOptions,
    ) -> Result<Option<MemoryJob>, Error> {
        self.begin_memory_job_with_contract(id, agent, options, false)
            .await
    }
    pub(crate) async fn begin_resource_memory_job(
        &self,
        id: &str,
        agent: &str,
        options: &MemoryJobOptions,
    ) -> Result<Option<MemoryJob>, Error> {
        self.begin_memory_job_with_contract(id, agent, options, true)
            .await
    }
    async fn begin_memory_job_with_contract(
        &self,
        id: &str,
        agent: &str,
        options: &MemoryJobOptions,
        resource: bool,
    ) -> Result<Option<MemoryJob>, Error> {
        options.validate()?;
        if resource && options.mode != "Native" {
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
        if !resource {
            Self::check_guard(&mut tx).await?;
        }
        let agent_json: String = sqlx::query_scalar("SELECT data FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let owner: AgentDto = serde_json::from_str(&agent_json).map_err(|_| Error::Storage)?;
        if resource {
            crate::resource_ledger::ResourceLedger::normal_commit_guard_in(
                &mut tx,
                &owner.world_id,
            )
            .await?;
            let assessed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=? AND world_id=? AND state='Assessed')").bind(agent).bind(&owner.world_id).fetch_one(&mut *tx).await.map_err(storage)?;
            if !assessed {
                return Err(Error::GateClosed);
            }
        }
        let result = capture_job_in(&mut tx, id, agent, options, resource).await?;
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
    resource: bool,
) -> Result<Option<MemoryJob>, Error> {
    options.validate()?;
    if id.is_empty() || id.len() > 128 || (resource && options.mode != "Native") {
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
    let turns: Vec<(String,i64)> = sqlx::query_as("SELECT t.id,t.number FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=? AND t.number>? AND t.outcome IS NOT NULL ORDER BY t.number")
            .bind(agent).bind(head.compacted_through).fetch_all(&mut **tx).await.map_err(storage)?;
    let count = compression_turn_count(
        turns.len() as u64,
        world.memory_turns,
        world.compression_percent,
        options.token_pressure,
    )? as usize;
    if count == 0 && !options.token_pressure {
        return Ok(None);
    }
    let selected = &turns[..count];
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
    let (profile_id, profile_revision, contract_revision, contract_semantics) = if resource {
        let profile = owner
            .model_profile_id
            .as_deref()
            .ok_or(Error::ModelContractMissing)?;
        let model = crate::resource_model::load_in(tx, profile).await?;
        if options.context_limit > model.profile().context_limit
            || options.output_limit > model.profile().max_output
            || options.measurement_method != "OpenAIExactInputTokens"
        {
            return Err(Error::GateClosed);
        }
        (
            Some(profile.into()),
            Some(model.profile().revision),
            Some(model.contract().revision()),
            None,
        )
    } else if options.mode == "Native" {
        let profile_id = owner.model_profile_id.clone().ok_or(Error::GateClosed)?;
        let (data, revision): (String, i64) =
            sqlx::query_as("SELECT data,revision FROM model_profiles WHERE id=?")
                .bind(&profile_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        let profile: ProfileDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
        if options.context_limit > profile.context_limit
            || options.output_limit > profile.max_output
        {
            return Err(Error::GateClosed);
        }
        let (revision_contract, bound_profile, spec, bound_connection): (i64,i64,String,i64) = sqlx::query_as(
                "SELECT revision,profile_revision,spec_json,connection_revision FROM model_contract_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1",
            )
            .bind(&profile_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?.ok_or(Error::GateClosed)?;
        let spec: crate::model_contract::ModelContractDto =
            serde_json::from_str(&spec).map_err(|_| Error::Storage)?;
        let connection_revision: i64 =
            sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
                .bind(&profile.connection_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        if bound_profile != revision
            || options.measurement_method != spec.estimation.policy
            || connection_revision != bound_connection
        {
            return Err(Error::GateClosed);
        }
        (
            Some(profile_id),
            Some(revision),
            Some(revision_contract),
            Some(super::contract_semantics(&spec, bound_connection)?),
        )
    } else {
        (None, None, None, None)
    };
    let context = MemoryContext {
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
        contract_semantics,
        prompt_revision: if resource {
            RESOURCE_SUMMARY_REVISION
        } else {
            SUMMARY_REVISION
        }
        .into(),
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
