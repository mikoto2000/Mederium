use mederium_domain::Error;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};

pub(super) const VERSION: u32 = 3;

#[cfg(test)]
#[path = "memory_observation_tests.rs"]
mod tests;

// Run every query inside the caller's pinned observation transaction.
pub(super) async fn measure(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    profile: Option<&str>,
    energy: Option<i64>,
    capacity: Option<i64>,
    completed: i64,
    last: Option<i64>,
) -> Result<Value, Error> {
    let head: Option<(i64, i64, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT h.revision,h.compacted_through,h.summary_source_id,s.text FROM memory_heads h
         LEFT JOIN memory_sources s ON s.id=h.summary_source_id WHERE h.agent_id=?",
    )
    .bind(agent)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    let (revision, through, source, summary) = head.unwrap_or((0, 0, None, None));
    if source.is_some() && summary.is_none() {
        return Err(Error::Storage);
    }
    let summary = summary.unwrap_or_default();
    let (total, retained, normal): (i64,i64,i64) = sqlx::query_as(
        "SELECT count(*), count(CASE WHEN t.number>? THEN 1 END),count(CASE WHEN t.outcome IN ('spoken','silent') THEN 1 END) FROM experienced_turns x
         JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=? AND t.outcome IS NOT NULL"
    ).bind(through).bind(agent).fetch_one(&mut **tx).await.map_err(|_| Error::Storage)?;
    let (committed, interrupted): (i64,i64) = sqlx::query_as(
        "SELECT count(CASE WHEN status='Committed' THEN 1 END),
         count(CASE WHEN EXISTS(SELECT 1 FROM experiment_memory_failures f WHERE f.job_id=memory_jobs.id) OR status IN ('BudgetWaiting','ResultMissing','NoProgress','LimitReached','ConfigurationBlocked','Superseded') OR failure IS NOT NULL THEN 1 END)
         FROM memory_jobs WHERE agent_id=?"
    ).bind(agent).fetch_one(&mut **tx).await.map_err(|_| Error::Storage)?;
    let versions: Option<(i64, i64, i64)> = sqlx::query_as(
        "SELECT profile_revision,connection_revision,revision FROM resource_token_model_versions
         WHERE profile_id=? ORDER BY revision DESC LIMIT 1",
    )
    .bind(profile)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    let mut digest = Sha256::new();
    let (mut cursor, mut turn, mut per_turn, mut bytes, mut units) =
        (0_i64, None, 0_usize, 0_usize, 0_usize);
    loop {
        let rows: Vec<(i64,i64,String,String,String)> = sqlx::query_as(
            "SELECT e.sequence,t.number,e.visibility,e.kind,e.payload FROM agent_experiences x
             JOIN simulation_events e ON e.id=x.event_id JOIN simulation_turns t ON t.id=e.turn_id
             JOIN experienced_turns v ON v.turn_id=t.id AND v.agent_id=x.agent_id
             WHERE x.agent_id=? AND e.sequence>? AND t.number>? AND t.outcome IS NOT NULL
             AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged'))
             OR (e.visibility='Self' AND e.subject_agent_id=x.agent_id AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied')))
             ORDER BY e.sequence LIMIT 128"
        ).bind(agent).bind(cursor).bind(through).fetch_all(&mut **tx).await.map_err(|_| Error::Storage)?;
        if rows.is_empty() {
            break;
        }
        for (seq, number, visibility, kind, payload) in rows {
            if turn != Some(number) {
                units += per_turn.div_ceil(4);
                per_turn = 0;
                digest.update([0]);
                turn = Some(number);
            }
            let projected = crate::memory::experiment_projection(&visibility, &kind, &payload)?;
            digest.update([1]);
            digest.update((projected.len() as u64).to_be_bytes());
            digest.update(projected.as_bytes());
            bytes += projected.len();
            per_turn += projected.len();
            cursor = seq;
        }
    }
    units += per_turn.div_ceil(4);
    let traits: Option<(i64,i64,i64,String,String,Option<String>)> = sqlx::query_as(
        "SELECT short_capacity,long_capacity,revision,origin,table_version,evaluation_version FROM resident_memory_traits WHERE agent_id=?"
    ).bind(agent).fetch_optional(&mut **tx).await.map_err(|_| Error::Storage)?;
    let memory_capacity = traits.map(|(short,long,revision,origin,table,evaluation)| json!({
        "short": short, "long": long, "revision": revision, "origin": origin, "tableVersion": table, "evaluationVersion": evaluation,
    }));
    let mut missing = Vec::new();
    if memory_capacity.is_none() {
        missing.push(json!({"field":"capacity","reason":"NoMemoryTraitRecordAtBoundary","recoverableFromLaterState":false}));
    }
    if energy.is_none() || capacity.is_none() {
        missing.push(json!({"field":"energy","reason":"NoEnergyRecordAtBoundary","recoverableFromLaterState":false}));
    }
    if profile.is_none() || versions.is_none() {
        missing.push(json!({"field":"modelRevisions","reason":"NoProfileContractAtBoundary","recoverableFromLaterState":false}));
    }
    Ok(
        json!({"observationVersion":VERSION,"capacity":memory_capacity,"method":"visible-turn-utf8-ceil4-v1","agentId":agent,"completedTurns":completed,
        "lastTurnNumber":last,"experienceTurns":total,"normalExperienceTurns":normal,"nonNormalExperienceTurns":total-normal,"shortTurns":retained,"shortBytes":bytes,"shortUnits":units,
        "longBytes":summary.len(),"longUnits":summary.len().div_ceil(4),"memoryRevision":revision,
        "compactedThrough":through,"committedJobs":committed,"interruptedJobs":interrupted,
        "profileId":profile,"modelRevisions":versions,"energy":energy,"energyCapacity":capacity,
        "missing":missing,"shortDigest":format!("{:x}",digest.finalize()),"longDigest":format!("{:x}",Sha256::digest(summary.as_bytes()))}),
    )
}
