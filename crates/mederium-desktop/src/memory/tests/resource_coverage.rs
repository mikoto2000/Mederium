//! Unit tests for the provenance guard only. No payment or head-commit authority
//! is manufactured here; current G2 worker tests cover the outer commit gates.
use super::*;
use crate::generation2::Generation2Store;

fn job() -> MemoryJob {
    MemoryJob {
        id: "coverage-job".into(),
        agent_id: "33333333-3333-4333-8333-333333333333".into(),
        generation: 1,
        expected_head_revision: 0,
        source_turn_count: 2,
        compacted_through: 2,
        sources: ["庭の雨", "窓の灯"]
            .iter()
            .enumerate()
            .map(|(i, text)| MemorySource {
                id: format!("source-{i}"),
                kind: "Experience".into(),
                turn_number: (i + 1) as i64,
                text: (*text).into(),
                content_hash: hash(text),
            })
            .collect(),
        context: MemoryContext {
            capacity: Some(FrozenMemoryCapacity {
                short: 12000,
                long: 6000,
                meter: snapshot::CAPACITY_METER.into(),
                reason: MemorySelectionReason::Capacity,
            }),
            options: MemoryJobOptions {
                token_pressure: false,
                selection_reason: None,
                mode: "Native".into(),
                context_limit: 4096,
                target_tokens: 128,
                output_limit: 512,
                measurement_method: "OpenAIExactInputTokens".into(),
                max_depth: 16,
                max_steps: 128,
            },
            name: "住人".into(),
            soul: "本人の設定".into(),
            world: "世界".into(),
            place: "庭".into(),
            participants: vec!["住人".into()],
            agent_revision: 1,
            world_revision: 1,
            profile_id: Some("66666666-6666-4666-8666-666666666666".into()),
            profile_revision: Some(1),
            contract_revision: Some(1),
            prompt_revision: RESOURCE_SUMMARY_REVISION.into(),
        },
    }
}
fn whole(job: &MemoryJob, index: usize) -> MemoryRange {
    MemoryRange {
        source_id: job.sources[index].id.clone(),
        start: 0,
        end: job.sources[index].text.len(),
    }
}
fn root(job: &MemoryJob, ranges: Vec<MemoryRange>) -> MemoryStep {
    MemoryStep {
        job_generation: 1,
        ordinal: 1,
        id: "root".into(),
        job_id: job.id.clone(),
        generation: 1,
        depth: 2,
        status: "Accepted".into(),
        ranges,
        input: String::new(),
        output_source: Some("head-source".into()),
        output_limit: 128,
        source_tokens: Some(100),
    }
}

#[tokio::test]
async fn original_coverage_requires_all_sources_in_order_once_with_contiguous_valid_bytes() {
    let store = Generation2Store::memory().await.unwrap();
    let mut job = job();
    let first = whole(&job, 0);
    let second = whole(&job, 1);
    let mut tx = store.resources().pool.begin().await.unwrap();
    let before: i64 = sqlx::query_scalar("SELECT total_changes()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    coverage(
        &mut tx,
        &job,
        &root(&job, vec![first.clone(), second.clone()]),
    )
    .await
    .unwrap();
    let mut partial = first.clone();
    partial.end = "庭".len();
    let mut invalid_utf8 = first.clone();
    invalid_utf8.end = 1;
    let mut unknown = first.clone();
    unknown.source_id = "another-source".into();
    for ranges in [
        vec![],
        vec![first.clone()],
        vec![second.clone(), first.clone()],
        vec![first.clone(), first.clone(), second.clone()],
        vec![partial, second.clone()],
        vec![invalid_utf8, second.clone()],
        vec![unknown, second.clone()],
    ] {
        assert_eq!(
            coverage(&mut tx, &job, &root(&job, ranges)).await,
            Err(Error::Conflict)
        );
    }
    job.sources[0].content_hash = "mismatched source hash".into();
    assert_eq!(
        coverage(&mut tx, &job, &root(&job, vec![first, second])).await,
        Err(Error::Conflict)
    );
    let after: i64 = sqlx::query_scalar("SELECT total_changes()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(before, after);
    tx.rollback().await.unwrap();
    store.close().await;
}

#[tokio::test]
async fn staging_dag_cannot_launder_reordering_future_generations_or_cycles_into_a_head() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let mut job = job();
    let ranges = vec![whole(&job, 0), whole(&job, 1)];
    let input = job
        .sources
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let mut tx = store.resources().pool.begin().await.unwrap();
    sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash) VALUES(?,?,0,2,2,?,'unit coverage only')")
        .bind(&job.id).bind(&job.agent_id).bind(serde_json::to_string(&job.context).unwrap()).execute(&mut *tx).await.unwrap();
    for (i, source) in job.sources.iter().enumerate() {
        sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash) VALUES(?,?,?,'Experience',?,?,?)")
            .bind(&source.id).bind(&job.id).bind(i as i64).bind(source.turn_number).bind(&source.text).bind(&source.content_hash).execute(&mut *tx).await.unwrap();
    }
    sqlx::query("INSERT INTO memory_steps(id,job_id,ordinal,generation,depth,ranges_json,input_hash,status,output_limit,job_generation) VALUES('producer',?,0,1,1,?,?,'Planned',128,1)")
        .bind(&job.id).bind(serde_json::to_string(&ranges).unwrap()).bind(hash(&input)).execute(&mut *tx).await.unwrap();
    let staging = MemorySource {
        id: "staging-source".into(),
        kind: "Staging".into(),
        turn_number: 0,
        text: "私は雨と灯を覚えている。".into(),
        content_hash: hash("私は雨と灯を覚えている。"),
    };
    sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash,producer_step_id) VALUES(?,?,2,'Staging',0,?,?,'producer')")
        .bind(&staging.id).bind(&job.id).bind(&staging.text).bind(&staging.content_hash).execute(&mut *tx).await.unwrap();
    sqlx::query("UPDATE memory_steps SET status='Accepted',output_source_id=? WHERE id='producer'")
        .bind(&staging.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    job.sources.push(staging);
    let proposed = root(&job, vec![whole(&job, 2)]);
    coverage(&mut tx, &job, &proposed).await.unwrap();

    for (query, invalid, valid) in [
        (
            "UPDATE memory_steps SET ordinal=? WHERE id='producer'",
            1_i64,
            0_i64,
        ),
        ("UPDATE memory_steps SET depth=? WHERE id='producer'", 2, 1),
        (
            "UPDATE memory_steps SET job_generation=? WHERE id='producer'",
            2,
            1,
        ),
    ] {
        sqlx::query(query)
            .bind(invalid)
            .execute(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            coverage(&mut tx, &job, &proposed).await,
            Err(Error::Conflict)
        );
        sqlx::query(query)
            .bind(valid)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    let reversed = vec![whole(&job, 1), whole(&job, 0)];
    let reversed_input = format!("{}\n{}", job.sources[1].text, job.sources[0].text);
    sqlx::query("UPDATE memory_steps SET ranges_json=?,input_hash=? WHERE id='producer'")
        .bind(serde_json::to_string(&reversed).unwrap())
        .bind(hash(&reversed_input))
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        coverage(&mut tx, &job, &proposed).await,
        Err(Error::Conflict)
    );
    sqlx::query("UPDATE memory_steps SET ranges_json=?,input_hash=? WHERE id='producer'")
        .bind(serde_json::to_string(&[whole(&job, 2)]).unwrap())
        .bind(hash(&job.sources[2].text))
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        coverage(&mut tx, &job, &proposed).await,
        Err(Error::Conflict)
    );
    tx.rollback().await.unwrap();
    store.close().await;
}

#[test]
fn capacity_wire_keeps_working_with_both_adapters() {
    use crate::resource_payload::FrozenResourcePayload;
    let mut job = job();
    job.sources[0].kind = "PreviousSummary".into();
    job.sources.push(MemorySource {
        id: "staging".into(),
        kind: "Staging".into(),
        turn_number: 2,
        text: "約束".into(),
        content_hash: hash("約束"),
    });
    let ranges = [
        whole(&job, 0),
        MemoryRange {
            source_id: job.sources[1].id.clone(),
            start: "窓".len(),
            end: "窓の".len(),
        },
        whole(&job, 2),
    ];

    let request =
        payload::summary_request(&job, &ranges, "fixture", 512, Some(4759), false).unwrap();
    let payload =
        FrozenResourcePayload::for_summary("fixture-model", request.max_output, &request.input)
            .unwrap();
    assert_eq!(payload.version(), "summary-capacity-v1");

    let inner: serde_json::Value = serde_json::from_str(&request.input).unwrap();
    let text_bytes: usize = inner["data"]["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["text"].as_str().unwrap().len())
        .sum();
    assert_eq!(inner["sizeGoal"]["targetUnits"], text_bytes.div_ceil(4));
    let count: serde_json::Value = serde_json::from_slice(payload.count_body()).unwrap();
    let response: serde_json::Value = serde_json::from_slice(payload.generation_body()).unwrap();
    assert_eq!(count["input"], response["input"]);
    assert_eq!(response["max_output_tokens"], 512);
    let chat = payload.for_chat_completions().unwrap();
    let chat: serde_json::Value = serde_json::from_slice(chat.generation_body()).unwrap();
    assert_eq!(chat["messages"], response["input"]);
    assert_eq!(chat["max_tokens"], 512);
}
