//! Independent digest of the frozen job inputs and the archive's adopted output.
use super::artifacts::{digest_bytes, Session};
use mederium_domain::Error;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, Transaction};

fn encoded(value: &impl Serialize) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(value).map_err(|_| Error::Storage)
}

pub(super) async fn publish(
    tx: &mut Transaction<'_, Sqlite>,
    session: Session,
    recorded: &str,
    elapsed: i64,
) -> Result<(), Error> {
    let enabled: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='experiment_capture_policy')",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    if !enabled {
        return Ok(());
    }
    let missing: Vec<String> = sqlx::query_scalar(
        "SELECT job_id FROM experiment_committed_memory c
        WHERE EXISTS (SELECT 1 FROM experiment_capture_policy WHERE memory=1)
        AND NOT EXISTS (SELECT 1 FROM experiment_events WHERE source='memory-manifest:'||c.job_id)
        ORDER BY c.agent_id,c.revision",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    for job in missing {
        let manifest = committed(tx, &job).await?;
        sqlx::query("INSERT INTO experiment_events(source,experiment_id,trial_id,session_id,recorded_at,elapsed_ms,kind,payload)
                     VALUES(?,?,?,?,?,?,'mederium.memorySourceManifest',?)")
            .bind(format!("memory-manifest:{job}")).bind(session.experiment_id.to_string()).bind(session.trial_id.to_string())
            .bind(session.session_id.to_string()).bind(recorded).bind(elapsed).bind(manifest.to_string())
            .execute(&mut **tx).await.map_err(|_| Error::Storage)?;
    }
    Ok(())
}

async fn committed(tx: &mut Transaction<'_, Sqlite>, job: &str) -> Result<Value, Error> {
    let row = sqlx::query("SELECT j.context_json,j.snapshot_hash,c.revision,c.through_turn,c.source_id,s.text,s.content_hash
        FROM memory_jobs j JOIN experiment_committed_memory c ON c.job_id=j.id LEFT JOIN memory_sources s ON s.id=c.source_id
        WHERE j.id=? AND j.status='Committed' AND c.agent_id=j.agent_id AND c.revision=j.expected_head_revision+1")
        .bind(job).fetch_one(&mut **tx).await.map_err(|_| Error::Storage)?;
    let turns: Vec<(String, i64)> = sqlx::query_as(
        "SELECT turn_id,turn_number FROM memory_job_turns WHERE job_id=? ORDER BY turn_number",
    )
    .bind(job)
    .fetch_all(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    let (count, bytes): (i64, i64) = sqlx::query_as(
        "SELECT count(*),coalesce(sum(length(CAST(text AS BLOB))),0) FROM memory_sources
        WHERE job_id=? AND kind IN ('Experience','PreviousSummary')",
    )
    .bind(job)
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    if count > 65536 || bytes > 64 * 1024 * 1024 {
        return Err(Error::GateClosed);
    }
    let mut snapshot = Sha256::new();
    snapshot.update(b"[");
    snapshot.update(encoded(&row.get::<String, _>(0))?);
    snapshot.update(b",");
    snapshot.update(encoded(&turns)?);
    snapshot.update(b",[");
    let mut sources = Sha256::new();
    let inputs = sqlx::query(
        "SELECT id,kind,ordinal,event_id,turn_number,text,content_hash FROM memory_sources
        WHERE job_id=? AND kind IN ('PreviousSummary','Experience') ORDER BY ordinal,id",
    )
    .bind(job)
    .fetch_all(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    for (index, source) in inputs.iter().enumerate() {
        let key: &str = source.get(0);
        let kind: &str = source.get(1);
        let ordinal: i64 = source.get(2);
        let event: Option<&str> = source.get(3);
        let turn: i64 = source.get(4);
        let body: &str = source.get(5);
        let sha = digest_bytes(body.as_bytes());
        if source.get::<&str, _>(6) != sha || ordinal != index as i64 {
            return Err(Error::InvariantViolation);
        }
        if index > 0 {
            snapshot.update(b",");
        }
        snapshot.update(encoded(&(kind, event, turn, body))?);
        sources.update(encoded(&(key, kind, ordinal, event, turn, sha))?);
        sources.update(b"\n");
    }
    snapshot.update(b"]]");
    let original: String = row.get(1);
    if format!("{:x}", snapshot.finalize()) != original {
        return Err(Error::InvariantViolation);
    }
    let adopted: Option<&str> = row.get(4);
    let body: Option<&str> = row.get(5);
    let sha = digest_bytes(body.unwrap_or("").as_bytes());
    if adopted.is_some() && (body.is_none() || row.get::<Option<&str>, _>(6) != Some(&sha)) {
        return Err(Error::InvariantViolation);
    }
    sources.update(encoded(&(
        format!("{job}:after"),
        "AfterSummary",
        i32::MAX,
        Option::<String>::None,
        row.get::<i64, _>(3),
        sha,
    ))?);
    sources.update(b"\n");
    Ok(
        json!({"memoryJobId":job,"snapshotDigest":original,"revision":row.get::<i64,_>(2),"adoptedSourceId":adopted,
              "sourceCount":count+1,"sourceDigest":format!("{:x}",sources.finalize())}),
    )
}
