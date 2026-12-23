//! Trial-local artifacts and projection of durable G2 facts.
use super::isolation::{artifact_directory, open_artifact, Trial};
use crate::{generation2::Generation2Store, resource_ledger::SCHEMAS};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};
use uuid::Uuid;

pub(super) const BUILD: &str = env!("MEDERIUM_EXPERIMENT_BUILD");
const MAX_CHECKPOINT_BYTES: u64 = 512 * 1024 * 1024;
const MAX_OBSERVATION_BYTES: usize = 512 * 1024;
const MAX_CAPTURE_ROWS: i64 = 128;
const MAX_OBSERVATIONS: usize = 128;
const MAX_CHECKPOINTS: usize = 16;

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Copy)]
pub(super) struct Session {
    pub experiment_id: Uuid,
    pub trial_id: Uuid,
    pub session_id: Uuid,
    pub started: std::time::Instant,
}

impl Session {
    fn elapsed(self) -> i64 {
        i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX)
    }
}

pub(super) async fn observation_schema(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
    sqlx::raw_sql(include_str!("archive.sql"))
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS experiment_probe_operations (
        id TEXT PRIMARY KEY, trial TEXT NOT NULL, approval TEXT NOT NULL, version INTEGER NOT NULL,
        status TEXT NOT NULL CHECK(status IN ('Pending','Completed','Blocked'))
    ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS experiment_observation_schedule (
        completed_turns INTEGER PRIMARY KEY,
        request TEXT NOT NULL,
        receipt TEXT
    ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query("CREATE TABLE IF NOT EXISTS experiment_https_models (
        profile TEXT PRIMARY KEY, connection TEXT NOT NULL UNIQUE, body TEXT NOT NULL CHECK(json_valid(body))
    ) STRICT").execute(&mut **tx).await.map_err(storage)?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS experiment_fake_grants (
        approval TEXT NOT NULL, version INTEGER NOT NULL, trial TEXT NOT NULL,
        PRIMARY KEY(approval,version)
    ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

pub(super) async fn schema(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
    sqlx::query(
        "CREATE TABLE experiment_initialization (
                singleton INTEGER PRIMARY KEY CHECK (singleton=1),
                operation_id TEXT NOT NULL,
                digest TEXT NOT NULL CHECK(length(digest)=64),
                receipt TEXT NOT NULL,
                complete INTEGER NOT NULL CHECK(complete IN (0,1))
            ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE experiment_advances (
                operation_id TEXT PRIMARY KEY NOT NULL,
                fingerprint TEXT NOT NULL,
                revision INTEGER NOT NULL,
                target INTEGER NOT NULL,
                result TEXT
            ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE experiment_controls (
                operation_id TEXT PRIMARY KEY NOT NULL,
                method TEXT NOT NULL CHECK(method IN ('pause','stop')),
                fingerprint TEXT NOT NULL,
                revision INTEGER NOT NULL,
                advance_id TEXT,
                result TEXT
            ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE experiment_switches (
                operation_id TEXT PRIMARY KEY NOT NULL,
                fingerprint TEXT NOT NULL,
                revision INTEGER NOT NULL,
                result TEXT NOT NULL
            ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE experiment_events (
            seq INTEGER PRIMARY KEY,
            source TEXT UNIQUE NOT NULL,
            experiment_id TEXT NOT NULL,
            trial_id TEXT NOT NULL,
            session_id TEXT NOT NULL,
            recorded_at TEXT NOT NULL,
            elapsed_ms INTEGER NOT NULL,
            kind TEXT NOT NULL,
            payload TEXT NOT NULL CHECK(json_valid(payload))
        ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE experiment_checkpoints (
            operation_id TEXT PRIMARY KEY NOT NULL,
            revision INTEGER NOT NULL,
            completed_turns INTEGER NOT NULL,
            receipt TEXT NOT NULL CHECK(json_valid(receipt))
        ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "CREATE TABLE experiment_restore (
            operation_id TEXT PRIMARY KEY NOT NULL,
            source_trial_id TEXT NOT NULL,
            checkpoint_id TEXT NOT NULL,
            revision INTEGER NOT NULL,
            fingerprint TEXT NOT NULL,
            receipt TEXT NOT NULL CHECK(json_valid(receipt))
        ) STRICT",
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    observation_schema(tx).await
}

pub(super) async fn sync_events(pool: &SqlitePool, session: Session) -> Result<i64, Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(storage)?;
    let experiment = session.experiment_id.to_string();
    let trial = session.trial_id.to_string();
    let owner = session.session_id.to_string();
    let recorded = jiff::Timestamp::now().to_string();
    let elapsed = session.elapsed();
    macro_rules! projection {
        ($select:literal) => {
            concat!("INSERT OR IGNORE INTO experiment_events
                (source,experiment_id,trial_id,session_id,recorded_at,elapsed_ms,kind,payload) ", $select)
        };
    }
    for statement in [

        projection!("SELECT 'turn-start:'||id, ?1, ?2, ?3, ?4, ?5, 'mederium.turnStarted',
            json_object('turnId',id,'turnNumber',number)
         FROM simulation_turns ORDER BY number"),
        projection!("SELECT 'turn:'||id, ?1, ?2, ?3, ?4, ?5,
            CASE WHEN outcome IN ('spoken','silent') THEN 'mederium.turnCommitted' ELSE 'mederium.turnTerminated' END,
            json_object('turnId',id,'turnNumber',number,'outcome',outcome,
              'completedTurns',(SELECT count(*) FROM simulation_turns s WHERE s.number<=t.number AND s.outcome IN ('spoken','silent')))
         FROM simulation_turns t WHERE outcome IS NOT NULL ORDER BY number"),
        projection!("SELECT 'memory-start:'||id, ?1, ?2, ?3, ?4, ?5, 'mederium.memoryStarted',
            json_object('memoryJobId',id,'agentId',agent_id,'sourceTurnCount',source_turn_count,
                'sourceRevision',expected_head_revision)
         FROM memory_jobs ORDER BY compacted_through,id"),
        projection!("SELECT 'memory:'||id||':'||status, ?1, ?2, ?3, ?4, ?5, 'mederium.memoryStatus',
            json_object('memoryJobId',id,'agentId',agent_id,'status',status,
                'targetThroughTurn',compacted_through,'sourceTurnCount',source_turn_count,
                'sourceRevision',expected_head_revision,'generation',generation,'failure',failure,
                'promptRevision',json_extract(context_json,'$.prompt_revision'),'snapshotDigest',snapshot_hash,
                'tokenPressure',json_extract(context_json,'$.options.tokenPressure'))
         FROM memory_jobs ORDER BY compacted_through,id"),
        projection!("SELECT 'memory-failure:'||seq, ?1, ?2, ?3, ?4, ?5, 'mederium.memoryFailure',
            json_object('memoryJobId',job_id,'generation',generation,'status',status,'failure',reason)
            FROM experiment_memory_failures ORDER BY seq"),
        projection!("SELECT 'publication:'||v.id, ?1, ?2, ?3, ?4, ?5, 'mederium.timelineEvent',
            json_object('eventId',v.id,'turnId',v.turn_id,'turnNumber',t.number,
                'sequence',v.sequence,'visibility',v.visibility,'eventKind',v.kind,
                'actorId',v.subject_agent_id,
                'wantsToSpeak',CASE WHEN v.kind='SpeakingIntentDeclared' THEN
                    json_extract(v.payload,'$.wantsToSpeak') END)
         FROM simulation_events v JOIN simulation_turns t ON t.id=v.turn_id
         WHERE t.outcome IS NOT NULL ORDER BY t.number,v.sequence"),
        projection!("SELECT 'dispatch:'||d.execution_id, ?1, ?2, ?3, ?4, ?5, 'mederium.executionDispatched',
            json_object('executionId',d.execution_id,'turnId',e.turn_id,'purpose',e.purpose,
                'memoryJobId',m.job_id,'claimUtcMs',d.claimed_ms,'connectionRevision',json_extract(e.identity,'$.connectionRevision'))
         FROM resource_dispatch_claims d JOIN resource_executions e ON e.id=d.execution_id
         LEFT JOIN memory_attempts a ON a.execution_id=e.id LEFT JOIN memory_steps m ON m.id=a.step_id
         ORDER BY d.claimed_ms,d.execution_id"),
        projection!("SELECT 'usage:'||e.id||':'||coalesce(u.revision,0), ?1, ?2, ?3, ?4, ?5, 'mederium.executionUsage',
            json_object('executionId',e.id,'turnId',e.turn_id,'purpose',e.purpose,'memoryJobId',m.job_id,
                 'usageRevision',u.revision,'totalTokens',u.total,'usageStatus',u.status,
                'stepId',m.id,'stepOrdinal',m.ordinal,'generation',a.job_generation,'replaces',a.replaces_execution_id,
                'inputTokens',json_extract(u.evidence,'$.input.tokens'),
                'inputSource',json_extract(u.evidence,'$.input.source'),
                'outputTokens',json_extract(u.evidence,'$.output.tokens'),
                'outputSource',json_extract(u.evidence,'$.output.source'),
                'communication',c.status,'profileId',json_extract(e.identity,'$.profileId'),
                'contractRevision',json_extract(e.identity,'$.contractRevision'),
                'reasoningSetting',CASE WHEN tok.revision IS NULL THEN NULL WHEN e.purpose IN ('Summary','Decision','Utterance') THEN coalesce(json_extract(tok.data,'$.reasoning.'||lower(e.purpose)),'default') ELSE 'default' END,
                'profileRevision',json_extract(e.identity,'$.profileRevision'),
                'modelName',json_extract(e.identity,'$.modelId'),'elapsedMs',timing.elapsed_ms)
         FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
           LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
           LEFT JOIN memory_attempts a ON a.execution_id=e.id LEFT JOIN memory_steps m ON m.id=a.step_id
           LEFT JOIN resource_token_model_versions tok ON tok.profile_id=json_extract(e.identity,'$.profileId') AND tok.revision=json_extract(e.identity,'$.contractRevision')
           LEFT JOIN resource_generation_timings timing ON timing.execution_id=e.id
         ORDER BY e.created_ms,e.id"),
        projection!("SELECT 'energy:'||v.execution_id||':'||v.usage_revision, ?1, ?2, ?3, ?4, ?5, 'mederium.energySettled',
            json_object('executionId',v.execution_id,'turnId',e.turn_id,'usageRevision',v.usage_revision,
                'delta',v.delta,'released',v.released,'overrun',v.overrun)
         FROM resource_account_versions v JOIN resource_executions e ON e.id=v.execution_id
         WHERE v.account='Energy' ORDER BY e.created_ms,e.id,v.usage_revision"),
        projection!("SELECT 'control:'||operation_id, ?1, ?2, ?3, ?4, ?5, 'mederium.controlFinished',
            json_object('operationId',operation_id,'stateRevision',revision,'method',method,
                'advanceId',advance_id,'stopReason',json_extract(result,'$.stopReason'))
         FROM experiment_controls WHERE result IS NOT NULL ORDER BY revision"),
        projection!("SELECT 'advance:'||operation_id, ?1, ?2, ?3, ?4, ?5, 'mederium.advanceFinished',
            json_object('operationId',operation_id,'stateRevision',revision,'target',target,
                'stopReason',json_extract(result,'$.stopReason'),'anomalyClass',json_extract(result,'$.anomalyClass'))
         FROM experiment_advances WHERE result IS NOT NULL ORDER BY revision"),
        projection!("SELECT 'switch:'||operation_id, ?1, ?2, ?3, ?4, ?5, 'mederium.modelChanged',
            json_object('operationId',operation_id,'stateRevision',revision,
                'changes',json_extract(result,'$.change.changes'))
         FROM experiment_switches ORDER BY revision"),
        projection!("SELECT 'checkpoint:'||operation_id, ?1, ?2, ?3, ?4, ?5, 'mederium.checkpointPublished',
             json_object('operationId',operation_id,'checkpointId',operation_id,'stateRevision',revision,
                 'completedTurns',completed_turns,'eventWatermark',json_extract(receipt,'$.eventWatermark'))
             FROM experiment_checkpoints WHERE receipt!='null' AND json_extract(receipt,'$.kind')='checkpoint'
             AND json_extract(receipt,'$.eventWatermark')<= (SELECT coalesce(max(seq),0) FROM experiment_events)
             AND EXISTS(SELECT 1 FROM experiment_initialization
                 WHERE json_extract(experiment_initialization.receipt,'$.trialId')=?2)
             AND NOT EXISTS(SELECT 1 FROM experiment_restore r WHERE r.revision>experiment_checkpoints.revision)
             ORDER BY revision,operation_id"),
        projection!("SELECT 'restore:'||operation_id, ?1, ?2, ?3, ?4, ?5, 'mederium.trialRestored',
             json_object('operationId',operation_id,'checkpointId',checkpoint_id,
                  'sourceTrialId',source_trial_id,'stateRevision',revision)
             FROM experiment_restore WHERE json_extract(receipt,'$.trialId')=?2
             ORDER BY revision"),
    ] {
        sqlx::query(statement).bind(&experiment).bind(&trial).bind(&owner).bind(&recorded).bind(elapsed)
            .execute(&mut *tx).await.map_err(storage)?;
    }
    super::source_manifest::publish(&mut tx, session, &recorded, elapsed).await?;
    let watermark: i64 = sqlx::query_scalar("SELECT coalesce(max(seq),0) FROM experiment_events")
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
    tx.commit().await.map_err(storage)?;
    Ok(watermark)
}

type EventRow = (i64, String, String, String, String, i64, String, String);

pub(super) async fn events(
    pool: &SqlitePool,
    session: Session,
    after: i64,
    limit: i64,
) -> Result<Value, Error> {
    if after < 0 || !(1..=128).contains(&limit) {
        return Err(Error::InvalidInput);
    }
    let watermark = sync_events(pool, session).await?;
    let present: i64 = sqlx::query_scalar("SELECT count(*) FROM experiment_events WHERE seq<=?")
        .bind(watermark)
        .fetch_one(pool)
        .await
        .map_err(storage)?;
    if present != watermark {
        return Err(Error::InvariantViolation);
    }
    if after > watermark {
        return Err(Error::Conflict);
    }
    let rows: Vec<EventRow> = sqlx::query_as(
        "SELECT seq,experiment_id,trial_id,session_id,recorded_at,elapsed_ms,kind,payload
        FROM experiment_events WHERE seq>? AND seq<=? ORDER BY seq LIMIT ?",
    )
    .bind(after)
    .bind(watermark)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(storage)?;
    if rows.len() as i64 != limit.min(watermark - after) {
        return Err(Error::InvariantViolation);
    }
    let mut output = Vec::new();
    let mut cursor = after;
    for (seq, experiment, trial, owner, time, elapsed, kind, payload) in rows {
        if seq != cursor + 1 {
            return Err(Error::InvariantViolation);
        }
        let payload: Value = serde_json::from_str(&payload).map_err(|_| Error::Storage)?;
        let mut event = json!({
            "schemaVersion":1,"eventId":format!("{trial}:{seq}"),"seq":seq,
            "experimentId":experiment,"trialId":trial,"sessionId":owner,
            "recordedAt":time,"sessionElapsedMs":elapsed,"product":"mederium","kind":kind,
            "payloadVersion":1,
            "occurredUtcMs": payload["claimUtcMs"],
            "sourceOrder":{"physicalTurn":payload["turnNumber"],"timelineSequence":payload["sequence"],
                           "stateRevision":payload["stateRevision"],"usageRevision":payload["usageRevision"]},
            "refs":{"turnId":payload["turnId"],"memoryJobId":payload["memoryJobId"],
                    "executionId":payload["executionId"],"operationId":payload["operationId"],
                    "checkpointId":payload["checkpointId"],"sourceTrialId":payload["sourceTrialId"],
                    "progress": payload["completedTurns"].as_i64().map(|index|json!({"unit":"completed_turn","index":index}))},
            "payload":payload,
        });
        event["digest"] = json!(digest_bytes(
            &serde_json::to_vec(&event).map_err(|_| Error::Storage)?
        ));
        output.push(event);
        cursor = seq;
    }
    Ok(
        json!({"events":output,"nextCursor":cursor,"watermark":watermark,"complete":cursor==watermark}),
    )
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Observe {
    pub completed_turns: i64,
    #[serde(default)]
    pub public_transcript: bool,
    #[serde(default)]
    pub memory_diffs: bool,
    pub approval_ref: Option<Uuid>,
}

impl Observe {
    pub(super) fn validate(&self) -> Result<(), Error> {
        if self.completed_turns < 0
            || ((self.public_transcript || self.memory_diffs)
                && self.approval_ref.is_none_or(|id| id.is_nil()))
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

pub(super) async fn observation(
    trial: &Trial,
    store: &Generation2Store,
    session: Session,
    request: Observe,
) -> Result<Value, Error> {
    request.validate()?;
    let encoded = serde_json::to_string(&request).map_err(|_| Error::InvalidInput)?;
    let scheduled: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT request,receipt FROM experiment_observation_schedule WHERE completed_turns=?",
    )
    .bind(request.completed_turns)
    .fetch_optional(&store.resources().pool)
    .await
    .map_err(storage)?;
    if let Some((saved, receipt)) = scheduled {
        if saved == encoded {
            let receipt: Value = serde_json::from_str(receipt.as_deref().ok_or(Error::Conflict)?)
                .map_err(|_| Error::Storage)?;
            let id = receipt["artifactId"]
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or(Error::Storage)?;
            let (root, _pin) = trial.artifact_root("observations", false)?;
            let mut bytes = Vec::new();
            open_artifact(&root.join(format!("{id}.json")))?
                .take((MAX_OBSERVATION_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|_| Error::Storage)?;
            if bytes.len() > MAX_OBSERVATION_BYTES || receipt["digest"] != digest_bytes(&bytes) {
                return Err(Error::Storage);
            }
            return Ok(receipt);
        }
    }
    let (root, _pin) = trial.artifact_root("observations", true)?;
    observation_in(&root, store, session, request).await
}

pub(super) async fn capture_scheduled_at(
    root: &Path,
    store: &Generation2Store,
    session: Session,
    completed: i64,
) -> Result<Option<Value>, Error> {
    let pool = &store.resources().pool;
    let due: Option<(i64, String)> = sqlx::query_as(
        "SELECT completed_turns,request FROM experiment_observation_schedule
         WHERE completed_turns<=? AND receipt IS NULL ORDER BY completed_turns LIMIT 1",
    )
    .bind(completed)
    .fetch_optional(pool)
    .await
    .map_err(storage)?;
    let Some((turn, request)) = due else {
        return Ok(None);
    };
    if turn != completed {
        return Err(Error::Conflict);
    }
    let request: Observe = serde_json::from_str(&request).map_err(|_| Error::Storage)?;
    if request.completed_turns != turn {
        return Err(Error::Conflict);
    }
    let start = std::time::Instant::now();
    let mut receipt = observation_in(root, store, session, request).await?;
    receipt["captureElapsedMs"] = json!(start.elapsed().as_millis() as u64);
    let changed = sqlx::query(
        "UPDATE experiment_observation_schedule SET receipt=? WHERE completed_turns=? AND receipt IS NULL",
    ).bind(receipt.to_string()).bind(turn).execute(pool).await.map_err(storage)?.rows_affected();
    if changed != 1 {
        return Err(Error::Conflict);
    }
    Ok(Some(receipt))
}

pub(super) async fn observe_current(
    trial: &Trial,
    store: &Generation2Store,
    session: Session,
    request: Observe,
    operation: Uuid,
    expected: u64,
    current: u64,
    ready: bool,
) -> Result<Value, &'static str> {
    if request.validate().is_err() || request.public_transcript || request.memory_diffs {
        return Err("InvalidInput");
    }
    let fingerprint = digest_bytes(
        &serde_json::to_vec(&json!({"revision":expected,"request":request}))
            .map_err(|_| "InvalidInput")?,
    );
    let (root, _pin) = trial
        .artifact_root("observations", true)
        .map_err(|_| "ArtifactIncomplete")?;
    let published = root.join(format!("{operation}.json"));
    if published.try_exists().map_err(|_| "ArtifactIncomplete")? {
        let mut bytes = Vec::new();
        open_artifact(&published)
            .map_err(|_| "ArtifactIncomplete")?
            .take((MAX_OBSERVATION_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "ArtifactIncomplete")?;
        if bytes.len() > MAX_OBSERVATION_BYTES {
            return Err("ArtifactIncomplete");
        }
        let body: Value = serde_json::from_slice(&bytes).map_err(|_| "ArtifactIncomplete")?;
        if body["operationFingerprint"] != fingerprint {
            return Err("IdConflict");
        }
        if body["kind"] != "observation"
            || body["artifactId"] != operation.to_string()
            || body["completedTurns"] != request.completed_turns
            || body["stateRevision"] != expected
            || body["eventWatermark"].as_i64().is_none()
        {
            return Err("ArtifactIncomplete");
        }
        return Ok(
            json!({"kind":"observation","artifactId":operation,"digest":digest_bytes(&bytes),
            "completedTurns":body["completedTurns"],"eventWatermark":body["eventWatermark"],
            "stateRevision":expected}),
        );
    }
    if expected != current {
        return Err("StaleRevision");
    }
    if !ready {
        return Err("QuiescenceRequired");
    }
    publish_observation(
        &root,
        store,
        session,
        request,
        operation,
        Some((expected, fingerprint)),
    )
    .await
    .map_err(|_| "ArtifactIncomplete")
}

pub(super) async fn observation_in(
    root: &Path,
    store: &Generation2Store,
    session: Session,
    request: Observe,
) -> Result<Value, Error> {
    publish_observation(root, store, session, request, Uuid::new_v4(), None).await
}

async fn publish_observation(
    root: &Path,
    store: &Generation2Store,
    session: Session,
    request: Observe,
    id: Uuid,
    operation: Option<(u64, String)>,
) -> Result<Value, Error> {
    request.validate()?;
    sync_events(&store.resources().pool, session).await?;
    let mut tx = store.resources().pool.begin().await.map_err(storage)?;
    let (mark, stable): (i64, bool) = sqlx::query_as(
        "SELECT (SELECT coalesce(max(seq),0) FROM experiment_events),
            NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
            AND NOT EXISTS(SELECT 1 FROM memory_jobs WHERE status='Running')
            AND NOT EXISTS(SELECT 1 FROM resource_residents WHERE state='Evaluating')
            AND NOT EXISTS(
                SELECT 1 FROM simulation_turns t WHERE t.outcome IS NOT NULL
                AND NOT EXISTS(SELECT 1 FROM experiment_events e WHERE e.source='turn:'||t.id)
            )",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    if !stable {
        return Err(Error::Conflict);
    }
    let (completed, last): (i64, Option<i64>) = sqlx::query_as(
        "SELECT count(CASE WHEN outcome IN ('spoken','silent') THEN 1 END), max(number)
        FROM simulation_turns WHERE outcome IS NOT NULL",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    if completed != request.completed_turns {
        return Err(Error::Conflict);
    }
    let residents: Vec<(String, Option<String>, Option<i64>, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT a.id,a.model_profile_id,e.raw,e.capacity,h.compacted_through
         FROM agents a LEFT JOIN resident_energy e ON e.agent_id=a.id LEFT JOIN memory_heads h ON h.agent_id=a.id
         ORDER BY a.id",
    ).fetch_all(&mut *tx).await.map_err(storage)?;
    let started = std::time::Instant::now();
    let mut resident_memory = Vec::with_capacity(residents.len());
    for (agent, profile, energy, capacity, _) in &residents {
        resident_memory.push(
            super::memory_observation::measure(
                &mut tx,
                agent,
                profile.as_deref(),
                *energy,
                *capacity,
                completed,
                last,
            )
            .await?,
        );
    }
    let measurement_us = started.elapsed().as_micros() as u64;
    let memories: Vec<(String, String, i64, Option<i64>)> = sqlx::query_as(
        "SELECT j.id,j.status,j.source_turn_count,
         (SELECT sum(length(s.text)) FROM memory_sources s WHERE s.job_id=j.id)
         FROM memory_jobs j ORDER BY j.compacted_through DESC,j.id LIMIT 128",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;
    let transcript = if request.public_transcript {
        extract(
            &mut tx,
            "SELECT e.id,e.kind,substr(e.payload,1,8193)
            FROM simulation_events e JOIN simulation_turns t ON e.turn_id=t.id
            WHERE e.visibility='Place' AND t.outcome IN ('spoken','silent')
            ORDER BY e.sequence DESC LIMIT 129",
        )
        .await?
    } else {
        None
    };
    let actions = if request.public_transcript {
        extract(
            &mut tx,
            "SELECT a.agent_id,k.kind,substr(a.text,1,8193)
            FROM current_activities a JOIN current_activity_kinds k USING(agent_id)
            ORDER BY a.agent_id LIMIT 129",
        )
        .await?
    } else {
        None
    };
    let memory = if request.memory_diffs {
        extract(
            &mut tx,
            "SELECT job_id,kind,substr(text,1,8193) FROM (
                SELECT j.id AS job_id,s.kind,s.text,j.compacted_through,s.ordinal,s.id
                FROM memory_sources s JOIN memory_jobs j ON j.id=s.job_id
                WHERE s.kind IN ('PreviousSummary','Experience')
                UNION ALL
                SELECT j.id,'AfterSummary',s.text,j.compacted_through,2147483647,s.id
                FROM memory_sources s JOIN memory_jobs j ON j.id=s.job_id
                JOIN memory_heads h ON h.summary_source_id=s.id
                UNION ALL
                SELECT j.id,'AfterSummary',s.text,j.compacted_through,2147483647,s.id
                FROM memory_jobs j JOIN memory_jobs later
                  ON later.agent_id=j.agent_id AND later.expected_head_revision=j.expected_head_revision+1
                JOIN memory_sources s ON s.job_id=later.id AND s.kind='PreviousSummary'
                WHERE j.status='Committed'
                  AND NOT EXISTS (SELECT 1 FROM memory_heads h WHERE h.agent_id=j.agent_id
                      AND h.revision=j.expected_head_revision+1)
                  AND later.id=(SELECT min(candidate.id) FROM memory_jobs candidate
                      WHERE candidate.agent_id=j.agent_id AND candidate.expected_head_revision=j.expected_head_revision+1)
             ) ORDER BY compacted_through DESC,ordinal,id LIMIT 129",
        )
        .await?
    } else {
        None
    };
    tx.commit().await.map_err(storage)?;

    let mut artifact = json!({
        "kind":"observation","artifactId":id,"completedTurns":completed,"lastTurnNumber":last,
        "eventWatermark":mark,"recordedAt":jiff::Timestamp::now().to_string(),
        "residents":residents,"memoryJobs":memories,"residentMemory":resident_memory,"residentMeasurementUs":measurement_us,
        "publicTranscript":transcript,"publicActions":actions,"memoryDiffs":memory,
    });
    if let Some((revision, fingerprint)) = &operation {
        artifact["stateRevision"] = json!(revision);
        artifact["operationFingerprint"] = json!(fingerprint);
    }
    let data = serde_json::to_vec(&artifact).map_err(|_| Error::Storage)?;
    if data.len() > MAX_OBSERVATION_BYTES {
        return Err(Error::Overflow);
    }
    enforce_capacity(root, MAX_OBSERVATIONS)?;
    let staged = root.join(format!("{id}.staging"));
    let output = root.join(format!("{id}.json"));
    write_new(&staged, &data)?;
    fs::rename(staged, output).map_err(|_| Error::Storage)?;
    let mut receipt = json!({"kind":"observation","artifactId":id,"digest":digest_bytes(&data),
        "eventWatermark":mark,"completedTurns":completed});
    if let Some((revision, _)) = operation {
        receipt["stateRevision"] = json!(revision);
    }
    Ok(receipt)
}

async fn extract(
    tx: &mut Transaction<'_, Sqlite>,
    sql: &'static str,
) -> Result<Option<Value>, Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(sql)
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?;
    let truncated = rows.len() as i64 > MAX_CAPTURE_ROWS;
    let entries: Vec<_> = rows.into_iter().take(MAX_CAPTURE_ROWS as usize).map(|(id, kind, text)| {
        let skipped = if text.len() > 8192 { Some("ByteLimit") }
            else if looks_sensitive(&text) { Some("PossibleCredential") }
            else { None };
        json!({"id":id,"kind":kind,"text":if skipped.is_none(){Some(text)} else {None},"omitted":skipped})
    }).collect();
    Ok(Some(json!({"truncated":truncated,"entries":entries})))
}

pub(super) fn looks_sensitive(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "sk-",
        "bearer ",
        "api_key",
        "apikey",
        "access_token",
        "authorization:",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    kind: String,
    version: u32,
    artifact_id: Uuid,
    origin_trial_id: Uuid,
    experiment_id: Uuid,
    generation: u32,
    schema: usize,
    product_version: String,
    compatible_build: String,
    plan_digest: String,
    configuration_revision: u64,
    completed_turns: i64,
    last_turn_number: Option<i64>,
    event_watermark: i64,
    journal_watermark: u64,
    used_tokens: i64,
    files: [FileRecord; 1],
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileRecord {
    name: String,
    bytes: u64,
    digest: String,
}

pub(super) async fn reconcile_checkpoint(
    trial: &Trial,
    session: Session,
    id: Uuid,
    revision: u64,
    completed: i64,
) -> Result<Option<Value>, Error> {
    let (root, _pin) = trial.artifact_root("checkpoints", true)?;
    if !root
        .join(id.to_string())
        .try_exists()
        .map_err(|_| Error::Storage)?
    {
        return Ok(None);
    }
    let artifact = verified_checkpoint(&root, session.experiment_id, session.trial_id, id).await?;
    if artifact.manifest.journal_watermark != revision
        || artifact.manifest.completed_turns != completed
    {
        return Err(Error::Conflict);
    }
    Ok(Some(artifact.receipt()))
}

// Only the private staging copy is changed. Restore must never inherit a usable vault binding.
async fn detach_checkpoint_credentials(path: &Path) -> Result<(), Error> {
    use sqlx::{
        sqlite::{SqliteConnectOptions, SqliteConnection},
        Connection,
    };
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(false);
    let mut db = SqliteConnection::connect_with(&options)
        .await
        .map_err(storage)?;
    let present:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM credential_states) OR EXISTS(SELECT 1 FROM credential_operations)").fetch_one(&mut db).await.map_err(storage)?;
    if present {
        let unsafe_state:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM credential_operations o WHERE o.state IN ('Prepared','CleanupPending')
                OR NOT EXISTS(SELECT 1 FROM experiment_https_models m WHERE m.connection=o.connection_id))
            OR EXISTS(SELECT 1 FROM credential_states s WHERE s.state='Indeterminate' OR NOT EXISTS(SELECT 1 FROM experiment_https_models m WHERE m.connection=s.connection_id))").fetch_one(&mut db).await.map_err(storage)?;
        if unsafe_state {
            return Err(Error::GateClosed);
        }
        sqlx::query("PRAGMA secure_delete=ON")
            .execute(&mut db)
            .await
            .map_err(storage)?;
        let mut tx = db.begin().await.map_err(storage)?;
        sqlx::raw_sql("CREATE TABLE IF NOT EXISTS experiment_checkpoint_credential_versions(
            connection TEXT PRIMARY KEY, config_revision INTEGER NOT NULL, revision INTEGER NOT NULL) STRICT;
            DELETE FROM experiment_checkpoint_credential_versions;
            INSERT INTO experiment_checkpoint_credential_versions SELECT connection_id,config_revision,revision FROM credential_states WHERE state='Stored';
            DELETE FROM credential_operations; DELETE FROM credential_states;").execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
    }
    db.close().await.map_err(storage)
}

pub(super) async fn checkpoint(
    trial: &Trial,
    store: &Generation2Store,
    session: Session,
    revision: u64,
    completed: i64,
    last: Option<i64>,
    id: Uuid,
) -> Result<Value, Error> {
    let event_watermark = sync_events(&store.resources().pool, session).await?;
    let (plan_digest, used_tokens, configuration): (String, i64, i64) = sqlx::query_as(
        "SELECT digest,(SELECT coalesce(sum(consumed),0) FROM world_token_periods),
            (SELECT coalesce(max(revision),1) FROM experiment_switches)
         FROM experiment_initialization WHERE singleton=1 AND complete=1",
    )
    .fetch_one(&store.resources().pool)
    .await
    .map_err(storage)?;
    let (root, _pin) = trial.artifact_root("checkpoints", true)?;
    let final_path = root.join(id.to_string());
    if final_path.try_exists().map_err(|_| Error::Storage)? {
        let published =
            verified_checkpoint(&root, session.experiment_id, session.trial_id, id).await?;
        if published.manifest.journal_watermark != revision
            || published.manifest.completed_turns != completed
        {
            return Err(Error::Conflict);
        }
        return Ok(published.receipt());
    }
    enforce_capacity(&root, MAX_CHECKPOINTS)?;
    let staging = root.join(format!("{id}.staging"));
    let staged_directory = artifact_directory(&staging, true)?;
    let database = staging.join("state.sqlite");
    let path = database.to_str().ok_or(Error::InvalidInput)?;
    sqlx::query("VACUUM INTO ?")
        .bind(path)
        .execute(&store.resources().pool)
        .await
        .map_err(storage)?;
    detach_checkpoint_credentials(&database).await?;
    OpenOptions::new()
        .write(true)
        .open(&database)
        .map_err(|_| Error::Storage)?
        .sync_all()
        .map_err(|_| Error::Storage)?;
    let file = file_record(&database)?;
    let manifest = Manifest {
        kind: "checkpoint".into(),
        version: 1,
        artifact_id: id,
        origin_trial_id: session.trial_id,
        experiment_id: session.experiment_id,
        generation: 2,
        schema: SCHEMAS.len(),
        product_version: env!("CARGO_PKG_VERSION").into(),
        compatible_build: BUILD.into(),
        plan_digest,
        configuration_revision: u64::try_from(configuration).map_err(|_| Error::Storage)?,
        completed_turns: completed,
        last_turn_number: last,
        event_watermark,
        journal_watermark: revision,
        used_tokens,
        files: [file],
    };
    verify_database(&database, &manifest).await?;
    let body = serde_json::to_vec(&manifest).map_err(|_| Error::Storage)?;
    publish_checkpoint(&staging, &final_path, staged_directory, |manifest| {
        write_new(manifest, &body)
    })?;
    Ok(
        json!({"kind":"checkpoint","artifactId":id,"digest":digest_bytes(&body),
        "eventWatermark":event_watermark,"journalWatermark":revision,"completedTurns":completed}),
    )
}

pub(super) struct RestoreSource {
    _trial: Trial,
    _root: File,
    _source_pins: Vec<File>,
    checkpoint: VerifiedCheckpoint,
}

struct VerifiedCheckpoint {
    _directory: File,
    database: File,
    manifest: Manifest,
    digest: String,
}

impl VerifiedCheckpoint {
    fn receipt(&self) -> Value {
        json!({"kind":"checkpoint","artifactId":self.manifest.artifact_id,"digest":self.digest,
            "eventWatermark":self.manifest.event_watermark,"journalWatermark":self.manifest.journal_watermark,
            "completedTurns":self.manifest.completed_turns})
    }
}

pub(super) async fn restore_source(
    experiment: Uuid,
    source: Uuid,
    artifact: Uuid,
    digest: Option<&str>,
    scoped: Option<super::fork_contract::ScopedFork<'_>>,
) -> Result<RestoreSource, Error> {
    let (mut trial, mut source_pins) = match &scoped {
        Some(fork) => fork.scope.claim_source(experiment, fork).await?,
        None => (Trial::claim(experiment, source, true)?, Vec::new()),
    };
    let (root, root_pin) = trial.artifact_root("checkpoints", false)?;
    let checkpoint = verified_checkpoint(&root, experiment, source, artifact).await?;
    if let Some(fork) = scoped {
        let binding = trial.binding.clone().ok_or(Error::GateClosed)?;
        let origin = trial.existing_database()?.join("generation-2/mederium.db");
        source_pins.push(open_artifact(&origin)?);
        super::storage_root::require_settled(&origin)?;
        let _origin_pin = binding.verify(&origin).await?;
        fork.verify_origin(
            &origin,
            checkpoint.receipt(),
            &checkpoint.manifest.plan_digest,
        )
        .await?;
        let snapshot = root.join(artifact.to_string()).join("state.sqlite");
        let _snapshot_pin = binding.verify(&snapshot).await?;
        use sqlx::sqlite::SqliteConnectOptions;
        let pool = sqlx::SqlitePool::connect_with(
            SqliteConnectOptions::new()
                .filename(snapshot)
                .read_only(true)
                .immutable(true),
        )
        .await
        .map_err(storage)?;
        let proof = fork.verify_snapshot(&pool).await;
        pool.close().await;
        proof?;
    }
    if digest.is_some_and(|expected| expected != checkpoint.digest) {
        return Err(Error::Conflict);
    }
    Ok(RestoreSource {
        _trial: trial,
        _root: root_pin,
        _source_pins: source_pins,
        checkpoint,
    })
}

async fn verified_checkpoint(
    root: &Path,
    experiment: Uuid,
    source: Uuid,
    artifact: Uuid,
) -> Result<VerifiedCheckpoint, Error> {
    let path = root.join(artifact.to_string());
    let directory = artifact_directory(&path, false)?;
    let names: Vec<_> = fs::read_dir(&path)
        .map_err(|_| Error::Storage)?
        .take(3)
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<_>>()
        .map_err(|_| Error::Storage)?;
    if names.len() != 2
        || !names.iter().any(|name| name == "state.sqlite")
        || !names.iter().any(|name| name == "manifest.json")
    {
        return Err(Error::InvariantViolation);
    }
    let manifest_file = open_artifact(&path.join("manifest.json"))?;
    let mut body = Vec::new();
    manifest_file
        .take(32769)
        .read_to_end(&mut body)
        .map_err(|_| Error::Storage)?;
    if body.len() > 32768 {
        return Err(Error::Overflow);
    }
    let manifest: Manifest = serde_json::from_slice(&body).map_err(|_| Error::InvalidInput)?;
    if manifest.kind != "checkpoint"
        || manifest.version != 1
        || manifest.artifact_id != artifact
        || manifest.origin_trial_id != source
        || manifest.experiment_id != experiment
        || manifest.generation != 2
        || manifest.schema != SCHEMAS.len()
        || manifest.product_version != env!("CARGO_PKG_VERSION")
        || manifest.compatible_build != BUILD
    {
        return Err(Error::Conflict);
    }
    let database_path = path.join("state.sqlite");
    let database = open_artifact(&database_path)?;
    let actual = file_record(&database_path)?;
    if manifest.files[0].name != actual.name
        || manifest.files[0].digest != actual.digest
        || manifest.files[0].bytes != actual.bytes
    {
        return Err(Error::InvariantViolation);
    }
    verify_database(&database_path, &manifest).await?;
    Ok(VerifiedCheckpoint {
        _directory: directory,
        database,
        manifest,
        digest: digest_bytes(&body),
    })
}

async fn verify_database(path: &Path, manifest: &Manifest) -> Result<(), Error> {
    use sqlx::{
        sqlite::{SqliteConnectOptions, SqliteConnection},
        Connection,
    };
    let opts = SqliteConnectOptions::new().filename(path).read_only(true);
    let mut database = SqliteConnection::connect_with(&opts)
        .await
        .map_err(storage)?;
    let health: String = sqlx::query_scalar("PRAGMA quick_check")
        .fetch_one(&mut database)
        .await
        .map_err(storage)?;
    let history: Vec<(i64, i64, String)> =
        sqlx::query_as("SELECT generation,version,source FROM resource_schema ORDER BY version")
            .fetch_all(&mut database)
            .await
            .map_err(storage)?;
    if history.len() != SCHEMAS.len()
        || history.iter().zip(SCHEMAS).enumerate().any(
            |(index, ((generation, version, source), expected))| {
                *generation != 2 || *version != index as i64 + 1 || source != expected
            },
        )
    {
        return Err(Error::Conflict);
    }
    let authenticated: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM connections WHERE json_extract(data,'$.authMode')!='none')",
    )
    .fetch_one(&mut database)
    .await
    .map_err(storage)?;
    if authenticated {
        let unregistered:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM connections c WHERE json_extract(c.data,'$.authMode')!='none' AND
             NOT EXISTS(SELECT 1 FROM experiment_https_models m WHERE m.connection=c.id
               AND json_extract(c.data,'$.authMode')='bearer' AND json_extract(m.body,'$.authMode')='bearer'
               AND json_extract(c.data,'$.url')=json_extract(m.body,'$.route')))").fetch_one(&mut database).await.map_err(storage)?;
        if unregistered {
            return Err(Error::GateClosed);
        }
    }
    let sensitive: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM credential_operations)
         OR EXISTS(SELECT 1 FROM credential_states)
         OR EXISTS(
             SELECT 1 FROM (
                SELECT json_extract(data,'$.markdown') AS text FROM worlds
                UNION ALL SELECT json_extract(data,'$.markdown') FROM places
                UNION ALL SELECT json_extract(data,'$.markdown') FROM agents
                UNION ALL SELECT text FROM memory_sources
                UNION ALL SELECT payload FROM simulation_events
             ) WHERE instr(lower(text),'sk-')>0 OR instr(lower(text),'bearer ')>0
                    OR instr(lower(text),'api_key')>0 OR instr(lower(text),'apikey')>0
                    OR instr(lower(text),'access_token')>0 OR instr(lower(text),'authorization:')>0
         )",
    )
    .fetch_one(&mut database)
    .await
    .map_err(storage)?;
    if sensitive {
        return Err(Error::GateClosed);
    }
    let (generation, version): (i64, i64) = sqlx::query_as(
        "SELECT generation,logical_version FROM product_generation WHERE singleton=1",
    )
    .fetch_one(&mut database)
    .await
    .map_err(storage)?;
    let actual: (i64, Option<i64>, bool, i64, i64, String, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')),
           (SELECT max(number) FROM simulation_turns),
           run_intent=0 AND lifecycle IN ('Paused','Stopped')
             AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
             AND NOT EXISTS(SELECT 1 FROM world_token_periods WHERE held>0)
             AND NOT EXISTS(SELECT 1 FROM resource_probe_holds WHERE held>0)
             AND NOT EXISTS(SELECT 1 FROM resident_energy WHERE held>0)

             AND NOT EXISTS(SELECT 1 FROM experiment_advances WHERE result IS NULL)
             AND NOT EXISTS(SELECT 1 FROM experiment_controls WHERE result IS NULL)
             AND NOT EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted')
             AND NOT EXISTS(SELECT 1 FROM memory_jobs WHERE status NOT IN ('Committed','Superseded'))
             AND NOT EXISTS(SELECT 1 FROM resource_memory_recovery_runs WHERE state='Active')
             AND NOT EXISTS(SELECT 1 FROM resource_metadata_claims m
                 WHERE NOT EXISTS(SELECT 1 FROM resource_metadata_completions f WHERE f.count_id=m.count_id))
             AND NOT EXISTS(
                 SELECT 1 FROM resource_executions e
                 LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
                 WHERE NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
                 AND (
                     u.total IS NULL
                     OR NOT EXISTS(SELECT 1 FROM resource_communication_facts c
                         WHERE c.execution_id=e.id AND c.status='Response')
                     OR NOT EXISTS(SELECT 1 FROM resource_result_facts f WHERE f.execution_id=e.id)
                     OR EXISTS(SELECT 1 FROM resource_required_accounts a
                         WHERE a.execution_id=e.id AND NOT EXISTS(
                             SELECT 1 FROM resource_account_versions v
                             WHERE v.execution_id=a.execution_id AND v.account=a.account
                               AND v.usage_revision=u.revision
                         ))
                 )
             )
             AND (SELECT count(*) FROM experiment_events)=(SELECT coalesce(max(seq),0) FROM experiment_events),
           (SELECT coalesce(max(seq),0) FROM experiment_events),
           (SELECT coalesce(max(revision),1) FROM (
               SELECT revision FROM experiment_advances UNION ALL
               SELECT revision FROM experiment_switches UNION ALL
               SELECT revision FROM experiment_controls UNION ALL
               SELECT revision FROM experiment_restore
           )),
           (SELECT digest FROM experiment_initialization WHERE singleton=1 AND complete=1),
           (SELECT coalesce(sum(consumed),0) FROM world_token_periods),
           (SELECT coalesce(max(revision),1) FROM experiment_switches)
         FROM checkpoint WHERE singleton=1",
    )
    .fetch_one(&mut database)
    .await
    .map_err(storage)?;
    database.close().await.map_err(storage)?;
    if health != "ok"
        || generation != 2
        || version != 1
        || !actual.2
        || actual.0 != manifest.completed_turns
        || actual.1 != manifest.last_turn_number
        || actual.3 != manifest.event_watermark
        || u64::try_from(actual.4).ok() != Some(manifest.journal_watermark)
        || u64::try_from(actual.7).ok() != Some(manifest.configuration_revision)
        || actual.5 != manifest.plan_digest
        || actual.6 != manifest.used_tokens
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

pub(super) fn copy_to_new(mut source: RestoreSource, root: &Path) -> Result<(), Error> {
    let path = root.join("generation-2").join("mederium.db");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| Error::Storage)?;
    io::copy(&mut source.checkpoint.database, &mut file).map_err(|_| Error::Storage)?;
    file.sync_all().map_err(|_| Error::Storage)
}

fn file_record(path: &Path) -> Result<FileRecord, Error> {
    let mut file = open_artifact(path)?;
    let bytes = file.metadata().map_err(|_| Error::Storage)?.len();
    if bytes == 0 || bytes > MAX_CHECKPOINT_BYTES {
        return Err(Error::Overflow);
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).map_err(|_| Error::Storage)?;
    Ok(FileRecord {
        name: "state.sqlite".into(),
        bytes,
        digest: format!("{:x}", hash.finalize()),
    })
}

pub(super) fn digest_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn publish_checkpoint(
    staging: &Path,
    destination: &Path,
    pin: File,
    write_manifest: impl FnOnce(&Path) -> Result<(), Error>,
) -> Result<(), Error> {
    write_manifest(&staging.join("manifest.json"))?;
    drop(pin);
    fs::rename(staging, destination).map_err(|_| Error::Storage)
}

pub(super) fn enforce_capacity(path: &Path, max: usize) -> Result<(), Error> {
    let mut entries = fs::read_dir(path).map_err(|_| Error::Storage)?;
    for _ in 0..max {
        match entries.next() {
            None => return Ok(()),
            Some(Ok(_)) => {}
            Some(Err(_)) => return Err(Error::Storage),
        }
    }
    Err(Error::Overflow)
}

fn persist_bytes(mut writer: impl Write, bytes: &[u8]) -> Result<(), Error> {
    writer.write_all(bytes).map_err(|_| Error::Storage)
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| Error::Storage)?;
    persist_bytes(&mut file, bytes)?;
    file.sync_all().map_err(|_| Error::Storage)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoSpace;
    impl Write for NoSpace {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            // Win32 ERROR_DISK_FULL, without consuming space on the real host.
            Err(io::Error::from_raw_os_error(112))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_manifest_write_failure_does_not_publish_a_checkpoint() {
        let trial = Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
        let (root, _pin) = trial.artifact_root("checkpoints", true).unwrap();
        let staging = root.join("fixture.staging");
        let published = root.join("fixture");
        let pin = artifact_directory(&staging, true).unwrap();
        let failed = publish_checkpoint(&staging, &published, pin, |_| {
            persist_bytes(NoSpace, b"fixture")
        });
        assert_eq!(failed, Err(Error::Storage));
        assert!(staging.is_dir());
        assert!(!published.exists());
    }

    #[tokio::test]
    async fn experiment_event_cursor_rejects_an_earlier_gap() {
        let store = Generation2Store::memory().await.unwrap();
        let pool = &store.resources().pool;
        let mut tx = pool.begin().await.unwrap();
        schema(&mut tx).await.unwrap();
        sqlx::query(
            "INSERT INTO experiment_events VALUES
            (1,'fixture-1','experiment','trial','session','projected',0,'fixture','{}'),
            (3,'fixture-3','experiment','trial','session','projected',0,'fixture','{}')",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let session = Session {
            experiment_id: Uuid::new_v4(),
            trial_id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            started: std::time::Instant::now(),
        };
        assert_eq!(
            events(pool, session, 2, 128).await,
            Err(Error::InvariantViolation)
        );
    }
}
