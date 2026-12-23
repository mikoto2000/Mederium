//! Finite, authorized exports of immutable source ranges.
use super::artifacts::{digest_bytes, enforce_capacity, looks_sensitive, write_new};
use super::isolation::{open_artifact, Trial};
use crate::generation2::Generation2Store;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::Read};
use uuid::Uuid;

const MAX_ROWS: i64 = 128;
const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_PAGE_BYTES: usize = 512 * 1024;
const MAX_PAGES: usize = 256;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Capture {
    approval_ref: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) baseline_boundary: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from_completed_turns: Option<i64>,
    completed_turns: Option<i64>,
    memory_job_id: Option<Uuid>,
    after: i64,
    limit: i64,
}

type SourceRow = (i64, String, String, Vec<u8>, i64);

pub(super) async fn page(
    trial: &Trial,
    store: &Generation2Store,
    operation: Uuid,
    request: Capture,
) -> Result<Value, Error> {
    if request.approval_ref.is_nil()
        || request.after < 0
        || !(1..=MAX_ROWS).contains(&request.limit)
    {
        return Err(Error::InvalidInput);
    }
    let mut scope = match (request.completed_turns, request.memory_job_id) {
        (Some(turn), None) if turn > 0 => json!({"kind":"public","completedTurns":turn}),
        (None, Some(job)) if !job.is_nil() => json!({"kind":"memory","jobId":job}),
        _ => return Err(Error::InvalidInput),
    };
    if let Some(frozen) = &trial.frozen {
        let completed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')",
        )
        .fetch_one(&store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
        if !frozen.permits_capture(
            completed,
            request.approval_ref,
            request.baseline_boundary,
            request.completed_turns,
            request.memory_job_id.is_some(),
        ) {
            return Err(Error::GateClosed);
        }
    }
    let baseline = super::baseline_capture::authorize(
        &store.resources().pool,
        request.approval_ref,
        request.baseline_boundary,
        request.from_completed_turns,
        request.completed_turns,
        request.memory_job_id,
    )
    .await?;
    if baseline {
        scope["formatVersion"] = json!(2);
        if let Some(from) = request.from_completed_turns {
            scope["fromCompletedTurns"] = json!(from);
        }
    }
    let fingerprint = digest_bytes(&serde_json::to_vec(&request).map_err(|_| Error::Storage)?);
    let (root, _pin) = trial.artifact_root("captures", true)?;
    let output = root.join(format!("{operation}.json"));
    if output.try_exists().map_err(|_| Error::Storage)? {
        let mut bytes = Vec::new();
        open_artifact(&output)?
            .take(MAX_PAGE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Storage)?;
        if bytes.len() > MAX_PAGE_BYTES {
            return Err(Error::Storage);
        }
        let page: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Storage)?;
        if page["requestDigest"] != fingerprint {
            return Err(Error::Conflict);
        }
        return Ok(receipt(&page, &bytes));
    }
    let pool = &store.resources().pool;
    let mut tx = pool.begin().await.map_err(|_| Error::Storage)?;
    let page = if baseline {
        super::baseline_capture::page(
            &mut tx,
            operation,
            scope,
            &fingerprint,
            request.completed_turns,
            request.from_completed_turns,
            request.memory_job_id,
            request.after,
            request.limit,
        )
        .await?
    } else {
        let (source_complete, source_count, rows): (bool, i64, Vec<SourceRow>) = if let Some(
            completed,
        ) =
            request.completed_turns
        {
            let turn: i64 = sqlx::query_scalar(
            "SELECT number FROM simulation_turns WHERE outcome IN ('spoken','silent') ORDER BY number LIMIT 1 OFFSET ?",
        ).bind(completed - 1).fetch_optional(&mut *tx).await.map_err(|_| Error::Storage)?
            .ok_or(Error::GateClosed)?;
            let source_count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
             WHERE e.visibility='Place' AND t.number<=? AND t.outcome IN ('spoken','silent')",
            )
            .bind(turn)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
            let rows = sqlx::query_as(
                "SELECT cursor,id,kind,body,source_sequence FROM (
                SELECT row_number() OVER (ORDER BY e.sequence) AS cursor,e.id,e.kind,
                    substr(CAST(e.payload AS BLOB),1,65537) AS body,e.sequence AS source_sequence
                FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
                WHERE e.visibility='Place' AND t.number<=? AND t.outcome IN ('spoken','silent')
             ) WHERE cursor>? ORDER BY cursor LIMIT ?",
            )
            .bind(turn)
            .bind(request.after)
            .bind(request.limit + 1)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
            (true, source_count, rows)
        } else {
            let job = request
                .memory_job_id
                .ok_or(Error::InvalidInput)?
                .to_string();
            let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
                .bind(&job)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| Error::Storage)?
                .ok_or(Error::InvalidInput)?;
            if status != "Committed" && status != "Superseded" {
                return Err(Error::GateClosed);
            }
            const AFTER_SUMMARY: &str = "SELECT coalesce(
            (SELECT substr(CAST(s.text AS BLOB),1,65537) FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id
             WHERE s.job_id=j.id),
            (SELECT substr(CAST(s.text AS BLOB),1,65537) FROM memory_jobs later JOIN memory_sources s ON s.job_id=later.id
             WHERE later.agent_id=j.agent_id AND later.expected_head_revision=j.expected_head_revision+1
             AND s.kind='PreviousSummary' ORDER BY later.id,s.ordinal LIMIT 1)
        ) FROM memory_jobs j WHERE j.id=?";
            let after_summary: Option<Vec<u8>> = sqlx::query_scalar(AFTER_SUMMARY)
                .bind(&job)
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| Error::Storage)?;
            let source_complete = status != "Committed" || after_summary.is_some();
            let source_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_sources WHERE job_id=? AND kind IN ('PreviousSummary','Experience')",
        ).bind(&job).fetch_one(&mut *tx).await.map_err(|_| Error::Storage)?;
            let source_count = source_count + i64::from(after_summary.is_some());
            let rows = sqlx::query_as(
                "SELECT cursor,id,kind,body,ordinal FROM (
                 SELECT row_number() OVER (ORDER BY ordinal,id) AS cursor,id,kind,body,ordinal
                 FROM (
                    SELECT id,kind,substr(CAST(text AS BLOB),1,65537) AS body,ordinal
                    FROM memory_sources WHERE job_id=? AND kind IN ('PreviousSummary','Experience')
                    UNION ALL
                    SELECT ? || ':after','AfterSummary',substr(CAST(? AS BLOB),1,65537),2147483647
                    WHERE ? IS NOT NULL
                 )
             ) WHERE cursor>? ORDER BY cursor LIMIT ?",
            )
            .bind(&job)
            .bind(&job)
            .bind(&after_summary)
            .bind(&after_summary)
            .bind(request.after)
            .bind(request.limit + 1)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
            (source_complete, source_count, rows)
        };
        if request.after > source_count {
            return Err(Error::InvalidInput);
        }
        let row_limit = rows.len() as i64 > request.limit;
        let mut entries = Vec::new();
        let mut cursor = request.after;
        let mut bytes_budget = MAX_PAGE_BYTES - 2048;
        let mut omitted = 0;
        let mut byte_limit = false;
        for (sequence, id, kind, body, source_sequence) in
            rows.into_iter().take(request.limit as usize)
        {
            if cursor.checked_add(1) != Some(sequence) {
                return Err(Error::InvariantViolation);
            }
            let (text, omission) = if body.len() > MAX_BODY_BYTES {
                (None, Some("ByteLimit"))
            } else {
                let text = std::str::from_utf8(&body).map_err(|_| Error::Storage)?;
                if looks_sensitive(text) {
                    (None, Some("PossibleCredential"))
                } else {
                    (Some(text), None)
                }
            };
            let row = json!({"cursor":sequence,"sourceSequence":source_sequence,"id":id,"kind":kind,
            "text":text,"omitted":omission,"digest":text.map(|body| digest_bytes(body.as_bytes()))});
            let n = serde_json::to_vec(&row).map_err(|_| Error::Storage)?.len() + 1;
            if n > bytes_budget {
                byte_limit = true;
                break;
            }
            bytes_budget -= n;
            cursor = sequence;
            omitted += usize::from(omission.is_some());
            entries.push(row);
        }
        let more = row_limit || byte_limit;
        json!({
            "kind":"capturePage","artifactId":operation,"scope":scope,"requestDigest":fingerprint,
            "after":request.after,"nextCursor":cursor,"hasMore":more,
            "sourceComplete":source_complete,"sourceCount":source_count,"omittedRows":omitted,
            "complete":source_complete && omitted==0 && !more,"entries":entries
        })
    };
    tx.commit().await.map_err(|_| Error::Storage)?;
    let bytes = serde_json::to_vec(&page).map_err(|_| Error::Storage)?;
    if bytes.len() > MAX_PAGE_BYTES {
        return Err(Error::Overflow);
    }
    let stage = root.join(format!("{operation}.staging"));
    if baseline && stage.try_exists().map_err(|_| Error::Storage)? {
        // The worker owns the isolated directory. Replay only a prefix of the identical page.
        let mut prefix = Vec::new();
        open_artifact(&stage)?
            .take(MAX_PAGE_BYTES as u64 + 1)
            .read_to_end(&mut prefix)
            .map_err(|_| Error::Storage)?;
        if !bytes.starts_with(&prefix) {
            return Err(Error::Conflict);
        }
        fs::remove_file(&stage).map_err(|_| Error::Storage)?;
    }
    enforce_capacity(&root, if baseline { 512 } else { MAX_PAGES })?;
    write_new(&stage, &bytes)?;
    fs::rename(stage, output).map_err(|_| Error::Storage)?;
    Ok(receipt(&page, &bytes))
}

fn receipt(page: &Value, bytes: &[u8]) -> Value {
    json!({"kind":page["kind"],"artifactId":page["artifactId"],"scope":page["scope"],"digest":digest_bytes(bytes),
        "after":page["after"],"nextCursor":page["nextCursor"],"hasMore":page["hasMore"],
        "sourceComplete":page["sourceComplete"],"sourceCount":page["sourceCount"],"omittedRows":page["omittedRows"],"complete":page["complete"]})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::sample_draft;

    fn capture(through: Option<i64>, job: Option<Uuid>, after: i64, limit: i64) -> Capture {
        Capture {
            approval_ref: Uuid::new_v4(),
            baseline_boundary: None,
            from_completed_turns: None,
            completed_turns: through,
            memory_job_id: job,
            after,
            limit,
        }
    }

    fn contents(trial: &Trial, receipt: &Value) -> Value {
        let (root, _pin) = trial.artifact_root("captures", false).unwrap();
        let path = root.join(format!("{}.json", receipt["artifactId"].as_str().unwrap()));
        let bytes = fs::read(path).unwrap();
        assert_eq!(receipt["digest"], digest_bytes(&bytes));
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn baseline_archive_401_pages_with_bounded_chunks_and_frozen_consent() {
        let trial = Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
        let store = Generation2Store::memory().await.unwrap();
        let mut tx = store.resources().pool.begin().await.unwrap();
        super::super::artifacts::observation_schema(&mut tx)
            .await
            .unwrap();
        let approval = Uuid::new_v4();
        let policy = serde_json::from_value(
            json!({"boundary":1,"from":0,"approvalRef":approval,"public":true,"memory":false}),
        )
        .unwrap();
        super::super::baseline_capture::install(&mut tx, &[policy])
            .await
            .unwrap();
        sqlx::raw_sql(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
            VALUES('a',1,'{}','[]','spoken');
            WITH RECURSIVE x(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM x WHERE n<400)
            INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
            SELECT 'e'||n,'a','Place','ActivityChanged',json_object('text',hex(zeroblob(18000))) FROM x;",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let large = "日本😀A".repeat(7000);
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES('large','a','Place','UtterancePublished',?)")
            .bind(&large).execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        let mut after = 0;
        let mut recovered = String::new();
        let mut body_bytes = 0;
        loop {
            let mut request = capture(Some(1), None, after, 1);
            request.baseline_boundary = Some(1);
            request.from_completed_turns = Some(0);
            assert!(page(&trial, &store, Uuid::new_v4(), request).await.is_err());
            let mut request = capture(Some(1), None, after, 1);
            request.approval_ref = approval;
            request.baseline_boundary = Some(1);
            request.from_completed_turns = Some(0);
            let receipt = page(&trial, &store, Uuid::new_v4(), request).await.unwrap();
            let value = contents(&trial, &receipt);
            let entry = &value["entries"][0];
            body_bytes += entry["text"].as_str().unwrap().len();
            if entry["sourceId"] == "large" {
                recovered.push_str(entry["text"].as_str().unwrap());
            }
            after = receipt["nextCursor"].as_i64().unwrap();
            if receipt["hasMore"] == false {
                break;
            }
        }
        assert!(after > 401 && after <= 512);
        assert_eq!(recovered, large);
        assert!(body_bytes >= 14_400_000);
    }

    #[tokio::test]
    async fn experiment_public_capture_reassembles_600_turns_of_speech_and_actions() {
        let trial = Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
        let store = Generation2Store::memory().await.unwrap();
        let mut tx = store.resources().pool.begin().await.unwrap();
        sqlx::raw_sql(
            "WITH RECURSIVE fixture(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM fixture WHERE n<600)
             INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
             SELECT 'turn-'||n,n,'{}','[]','spoken' FROM fixture;
             INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
             SELECT 'public-'||number,id,'Place','UtterancePublished',json_object('text','話'||number)
             FROM simulation_turns ORDER BY number;
             INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
             SELECT 'action-'||number,id,'Place','ActivityChanged',json_object('text','行動'||number)
             FROM simulation_turns ORDER BY number;
             INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
             VALUES('private','turn-1','Self','Hidden','PRIVATE-FIXTURE');",
        ).execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        let mut after = 0;
        let mut count = 0;
        loop {
            let receipt = page(
                &trial,
                &store,
                Uuid::new_v4(),
                capture(Some(600), None, after, 128),
            )
            .await
            .unwrap();
            assert_eq!(receipt["sourceCount"], 1200);
            assert_eq!(receipt["omittedRows"], 0);
            let page = contents(&trial, &receipt);
            for entry in page["entries"].as_array().unwrap() {
                count += 1;
                assert_eq!(entry["cursor"], count);
                let (kind, text) = if count <= 600 {
                    ("UtterancePublished", format!("話{count}"))
                } else {
                    ("ActivityChanged", format!("行動{}", count - 600))
                };
                assert_eq!(entry["kind"], kind);
                let original = json!({"text":text}).to_string();
                assert_eq!(entry["text"], original);
                assert_eq!(entry["digest"], digest_bytes(original.as_bytes()));
            }
            after = receipt["nextCursor"].as_i64().unwrap();
            assert_eq!(after, count);
            if receipt["complete"] == true {
                break;
            }
        }
        assert_eq!(count, 1200);
        assert_eq!(
            page(
                &trial,
                &store,
                Uuid::new_v4(),
                capture(Some(600), None, 1201, 128)
            )
            .await,
            Err(Error::InvalidInput)
        );
    }

    #[tokio::test]
    async fn experiment_memory_capture_keeps_multibyte_bodies_and_reports_exclusions() {
        let trial = Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
        let store = Generation2Store::memory().await.unwrap();
        store.register_samples(sample_draft()).await.unwrap();
        let agent = store.catalog().await.unwrap().agents.remove(0).id;
        let job = Uuid::new_v4();
        let exact = |n: usize| "記".repeat(n / 3) + &"a".repeat(n % 3);
        let texts = [
            exact(8191),
            exact(8192),
            exact(8193),
            exact(11160),
            "Bearer synthetic-test-only".into(),
            exact(MAX_BODY_BYTES + 3),
            exact(12003),
        ];
        let mut tx = store.resources().pool.begin().await.unwrap();
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,
            compacted_through,context_json,snapshot_hash,status) VALUES(?,?,0,5,1,'{}','fixture','Committed')")
            .bind(job.to_string()).bind(&agent).execute(&mut *tx).await.unwrap();
        for (ordinal, text) in texts.iter().enumerate() {
            let kind = if ordinal == 6 {
                "Staging"
            } else if ordinal == 3 {
                "PreviousSummary"
            } else {
                "Experience"
            };
            sqlx::query(
                "INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash)
                VALUES(?,?,?,?,0,?,'fixture')",
            )
            .bind(format!("source-{ordinal}"))
            .bind(job.to_string())
            .bind(ordinal as i64)
            .bind(kind)
            .bind(text)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO memory_heads(agent_id,revision,summary_source_id,compacted_through)
            VALUES(?,1,'source-6',1) ON CONFLICT(agent_id) DO UPDATE
            SET revision=1,summary_source_id='source-6',compacted_through=1",
        )
        .bind(&agent)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();

        let mut denied = capture(None, Some(job), 0, 3);
        denied.approval_ref = Uuid::nil();
        assert_eq!(
            page(&trial, &store, Uuid::new_v4(), denied).await,
            Err(Error::InvalidInput)
        );
        let mut cursor = 0;
        let mut collected = Vec::new();
        let mut omitted = 0;
        loop {
            let receipt = page(
                &trial,
                &store,
                Uuid::new_v4(),
                capture(None, Some(job), cursor, 3),
            )
            .await
            .unwrap();
            omitted += receipt["omittedRows"].as_i64().unwrap();
            let private = contents(&trial, &receipt);
            assert!(!private.to_string().contains("synthetic-test-only"));
            collected.extend(private["entries"].as_array().unwrap().clone());
            cursor = receipt["nextCursor"].as_i64().unwrap();
            if receipt["hasMore"] == false {
                break;
            }
        }
        assert_eq!(cursor, 7);
        assert_eq!(omitted, 2);
        for i in [0, 1, 2, 3, 6] {
            assert_eq!(collected[i]["text"], texts[i]);
            assert_eq!(collected[i]["digest"], digest_bytes(texts[i].as_bytes()));
        }
        assert_eq!(collected[3]["kind"], "PreviousSummary");
        assert_eq!(collected[6]["kind"], "AfterSummary");
        assert_eq!(collected[4]["omitted"], "PossibleCredential");
        assert_eq!(collected[5]["omitted"], "ByteLimit");

        let (root, _pin) = trial.artifact_root("captures", false).unwrap();
        let interrupted = Uuid::new_v4();
        fs::write(root.join(format!("{interrupted}.staging")), b"unfinished").unwrap();
        assert_eq!(
            page(&trial, &store, interrupted, capture(None, Some(job), 0, 3)).await,
            Err(Error::Storage)
        );
        assert!(!root.join(format!("{interrupted}.json")).exists());
        for i in 0..MAX_PAGES {
            fs::write(root.join(format!("limit-{i}")), b"").unwrap();
        }
        assert_eq!(
            page(
                &trial,
                &store,
                Uuid::new_v4(),
                capture(None, Some(job), 0, 3)
            )
            .await,
            Err(Error::Overflow)
        );
    }
}
