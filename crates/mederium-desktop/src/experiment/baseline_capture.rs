use super::artifacts::digest_bytes;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Policy {
    boundary: i64,
    from: i64,
    approval_ref: Uuid,
    public: bool,
    memory: bool,
}

pub(super) async fn install(
    tx: &mut Transaction<'_, Sqlite>,
    policies: &[Policy],
) -> Result<(), Error> {
    if policies.len() > 128 {
        return Err(Error::InvalidInput);
    }
    sqlx::query("CREATE TABLE experiment_capture_policy(boundary INTEGER PRIMARY KEY,prior INTEGER NOT NULL,
        approval TEXT NOT NULL,public INTEGER NOT NULL,memory INTEGER NOT NULL) STRICT")
        .execute(&mut **tx).await.map_err(|_| Error::Storage)?;
    for p in policies {
        if p.from < 0 || p.from >= p.boundary || p.approval_ref.is_nil() || !(p.public || p.memory)
        {
            return Err(Error::InvalidInput);
        }
        sqlx::query("INSERT INTO experiment_capture_policy VALUES(?,?,?,?,?)")
            .bind(p.boundary)
            .bind(p.from)
            .bind(p.approval_ref.to_string())
            .bind(p.public)
            .bind(p.memory)
            .execute(&mut **tx)
            .await
            .map_err(|_| Error::Storage)?;
    }
    Ok(())
}

pub(super) async fn authorize(
    pool: &SqlitePool,
    approval: Uuid,
    boundary: Option<i64>,
    from: Option<i64>,
    target: Option<i64>,
    job: Option<Uuid>,
) -> Result<bool, Error> {
    let managed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='experiment_capture_policy' AND type='table')")
        .fetch_one(pool).await.map_err(|_| Error::Storage)?;
    if !managed && boundary.is_none() && from.is_none() {
        return Ok(false);
    }
    if !managed || boundary.is_none() {
        return Err(Error::GateClosed);
    }
    let policy: Option<(i64, bool, bool)> = sqlx::query_as(
        "SELECT prior,public,memory FROM experiment_capture_policy WHERE boundary=? AND approval=?",
    )
    .bind(boundary)
    .bind(approval.to_string())
    .fetch_optional(pool)
    .await
    .map_err(|_| Error::Storage)?;
    let (prior, public, memory) = policy.ok_or(Error::GateClosed)?;
    if !((public && target.is_some() && from == Some(prior) && job.is_none())
        || (memory && target.is_none() && from.is_none() && job.is_some()))
    {
        return Err(Error::GateClosed);
    }
    // Collection occurs at a stopped phase. Later boundaries read earlier verified pages from the journal.
    let current: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')",
    )
    .fetch_one(pool)
    .await
    .map_err(|_| Error::Storage)?;
    if current < prior || Some(current) > boundary || target.is_some_and(|end| end != current) {
        return Err(Error::GateClosed);
    }
    Ok(true)
}

async fn physical(tx: &mut Transaction<'_, Sqlite>, boundary: Option<i64>) -> Result<i64, Error> {
    match boundary {None|Some(0)=>Ok(0),Some(target)=>sqlx::query_scalar("SELECT number FROM simulation_turns WHERE outcome IN ('spoken','silent') ORDER BY number LIMIT 1 OFFSET ?")
        .bind(target-1).fetch_optional(&mut **tx).await.map_err(|_| Error::Storage)?.ok_or(Error::GateClosed)}
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn page(
    tx: &mut Transaction<'_, Sqlite>,
    operation: Uuid,
    scope: Value,
    fingerprint: &str,
    target: Option<i64>,
    from: Option<i64>,
    job: Option<Uuid>,
    after: i64,
    limit: i64,
) -> Result<Value, Error> {
    let prior = physical(tx, from).await?;
    let end = physical(tx, target).await?;
    let job = job.map(|j| j.to_string());
    let mut complete = true;
    let mut facts = Value::Null;
    if let Some(id) = &job {
        let row=sqlx::query("SELECT j.agent_id,j.status,j.generation,j.expected_head_revision,c.revision,j.compacted_through,
            j.snapshot_hash,j.source_turn_count,j.failure,json_extract(j.context_json,'$.prompt_revision'),
            (SELECT min(turn_number) FROM memory_job_turns WHERE job_id=j.id),
            (SELECT max(turn_number) FROM memory_job_turns WHERE job_id=j.id),
            json_extract(j.context_json,'$.options.tokenPressure'),c.source_id
            FROM memory_jobs j LEFT JOIN experiment_committed_memory c ON c.job_id=j.id WHERE j.id=?")
            .bind(id).fetch_optional(&mut **tx).await.map_err(|_| Error::Storage)?.ok_or(Error::InvalidInput)?;
        let status: String = row.get(1);
        if status == "Running" || status == "Preparing" {
            return Err(Error::GateClosed);
        }
        let revision: Option<i64> = row.get(4);
        complete = status != "Committed" || revision == Some(row.get::<i64, _>(3) + 1);
        facts = json!({"agentId":row.get::<String,_>(0),"status":status,"generation":row.get::<i64,_>(2),
            "priorRevision":row.get::<i64,_>(3),"revision":revision,"through":row.get::<i64,_>(5),
            "snapshotDigest":row.get::<String,_>(6),"sourceTurns":row.get::<i64,_>(7),"failure":row.get::<Option<String>,_>(8),
            "prompt":row.get::<Option<String>,_>(9),"firstTurn":row.get::<Option<i64>,_>(10),"lastTurn":row.get::<Option<i64>,_>(11),
            "tokenPressure":row.get::<Option<bool>,_>(12),"adoptedSourceId":row.get::<Option<String>,_>(13)});
    }
    const SQL: &str = include_str!("baseline_rows.sql");
    let query = |cursor, count| {
        sqlx::query(SQL)
            .bind(job.clone())
            .bind(prior)
            .bind(end)
            .bind(cursor)
            .bind(count)
    };
    let rows = query(after, limit)
        .fetch_all(&mut **tx)
        .await
        .map_err(|_| Error::Storage)?;
    let count = if let Some(row) = rows.first() {
        row.get::<i64, _>("total")
    } else if after == 0 {
        0
    } else {
        query(0, 1)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|_| Error::Storage)?
            .map_or(0, |r| r.get("total"))
    };
    if after > count {
        return Err(Error::InvalidInput);
    }
    let mut entries = Vec::new();
    let mut remaining = 512 * 1024 - 4096;
    let mut omitted = 0;
    let mut cursor = after;
    for row in rows {
        let n: i64 = row.get(0);
        let key: String = row.get(1);
        let piece: Option<String> = row
            .get::<Option<String>, _>(7)
            .filter(|s| !s.contains('\0') && !super::artifacts::looks_sensitive(s));
        let part: i64 = row.get(8);
        let parts: i64 = row.get(9);
        let stable_id = if parts == 1 {
            key.clone()
        } else {
            format!("{key}:part:{part}")
        };
        let item = json!({"cursor":n,"id":stable_id,"sourceId":key,"kind":row.get::<String,_>(2),"sourceSequence":row.get::<i64,_>(3),
            "eventId":row.get::<Option<String>,_>(4),"turn":row.get::<Option<i64>,_>(5),"sourceDigest":row.get::<Option<String>,_>(6),
            "part":part,"parts":parts,"digest":piece.as_ref().map(|s|digest_bytes(s.as_bytes())),
            "omitted":piece.is_none().then_some("PossibleCredential"),"text":piece});
        let size = serde_json::to_vec(&item).map_err(|_| Error::Storage)?.len() + 1;
        if size > remaining {
            break;
        }
        remaining -= size;
        omitted += i64::from(piece.is_none());
        cursor = n;
        entries.push(item);
    }
    if after == cursor && cursor < count {
        return Err(Error::Overflow);
    }
    Ok(
        json!({"kind":"capturePage","artifactId":operation,"scope":scope,"requestDigest":fingerprint,"jobFacts":facts,
        "after":after,"nextCursor":cursor,"hasMore":cursor<count,"sourceCount":count,"sourceComplete":complete,
        "omittedRows":omitted,"complete":complete && omitted==0 && cursor==count,"entries":entries}),
    )
}
