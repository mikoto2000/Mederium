use super::*;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[tokio::test]
async fn imported_memory_cursor_keeps_first_local_experience_after_an_older_worlds_head() {
    let directory =
        std::env::temp_dir().join(format!("mederium-memory-position-{}", Uuid::new_v4()));
    let (store, _signal, _clock) = crate::resource_binding::tests::assessed_fixture_on(
        Generation2Store::open(&directory).await.unwrap(),
    )
    .await;
    let mut resident = store.catalog().await.unwrap().agents.remove(0);
    let agent_id = resident.id.clone();
    resident.id = Uuid::new_v4().to_string();
    resident.revision = 0;
    let other_copy_id = resident.id.clone();
    store.save_agent(resident).await.unwrap();
    // Simulate two accepted heads from A. There are no A turns in this store.
    // The stand-in job/source is fixture data for the existing recorded H1 sidecar.
    let prior = "Aで確定した記憶";
    let body = format!("[E1501] {prior}");
    let checksum = |text: &str| format!("{:x}", Sha256::digest(text.as_bytes()));
    let original_event = Uuid::new_v4().to_string();
    let entries = serde_json::json!([{
        "turn":1501, "start":"[E1501] ".len(), "end":body.len(), "checksum":checksum(prior),
        "origins":[{"event":original_event,"subject":null}]
    }])
    .to_string();
    for id in [&agent_id, &other_copy_id] {
        let job = format!("fixture-h1:{id}");
        let source = format!("fixture-source:{id}");
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status) VALUES(?,?,0,0,1501,?,'fixture','Committed')")
            .bind(&job).bind(id)
            .bind(serde_json::json!({"prompt_revision":crate::memory::h1::REVISION}).to_string())
            .execute(&store.resources().pool).await.unwrap();
        sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash) VALUES(?,?,0,'PreviousSummary',0,?,?)")
            .bind(&source).bind(&job).bind(&body).bind(checksum(&body))
            .execute(&store.resources().pool).await.unwrap();
        sqlx::query("INSERT INTO memory_h1_results VALUES(?,?,?,?)")
            .bind(&source)
            .bind(crate::memory::h1::SELECTION)
            .bind(&entries)
            .bind(checksum(&entries))
            .execute(&store.resources().pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memory_heads(agent_id,revision,summary_source_id,compacted_through) VALUES(?,1,?,1501) ON CONFLICT(agent_id) DO UPDATE SET revision=1,summary_source_id=excluded.summary_source_id,compacted_through=1501")
            .bind(id).bind(&source).execute(&store.resources().pool).await.unwrap();
        sqlx::query("INSERT INTO resident_memory_cursors(agent_id,high_water) VALUES(?,1501)")
            .bind(id)
            .execute(&store.resources().pool)
            .await
            .unwrap();
    }
    let world_b = store.catalog().await.unwrap().world.unwrap();
    let place_b = store.catalog().await.unwrap().place.unwrap();
    let archive = serde_json::json!({"worldId":world_b.id,"placeId":place_b.id}).to_string();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('b-previous',1,?,'[]','silent'),('b-first',2,?,'[]','spoken'),('b-rollback',3,?,'[]','silent')")
        .bind(&archive).bind(&archive).bind(&archive).execute(&store.resources().pool).await.unwrap();
    let mut tx = store.resources().pool.begin().await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,'b-first')")
        .bind(&agent_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES('b-first-event','b-first','Place','UtterancePublished','{\"text\":\"Bでの初回の経験\"}')")
        .execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,'b-first-event')")
        .bind(&agent_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO experienced_turns VALUES(?,'b-first')")
        .bind(&agent_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let mut tx = store.resources().pool.begin().await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,'b-rollback')")
        .bind(&agent_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    store.close().await;

    let store = Generation2Store::open(&directory).await.unwrap();
    let after = store
        .native_catalog()
        .active_memory(&agent_id)
        .await
        .unwrap();
    assert_eq!(after.summary, prior);
    assert_eq!(after.experience_turn_ends, [(1502, 1)]);
    assert_eq!(after.retained_turns, 1);
    let other = store
        .native_catalog()
        .active_memory(&other_copy_id)
        .await
        .unwrap();
    assert_eq!(other.summary, prior);
    assert!(other.experiences.is_empty());
    let high_water: i64 =
        sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
            .bind(&agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(high_water, 1502);

    let timeline = store.player_snapshot().await.unwrap().timeline;
    assert_eq!(timeline.len(), 1);
    assert_eq!(timeline[0].turn_number, 2);
    assert_eq!(timeline[0].text, "Bでの初回の経験");
    let job = store
        .begin_memory_job_with_compaction(&Uuid::new_v4().to_string(), &agent_id, true, Some(1502))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.compacted_through, 1502);
    let experiences: Vec<_> = job
        .sources
        .into_iter()
        .filter(|s| s.kind == "Experience")
        .collect();
    assert_eq!(experiences.len(), 1);
    assert_eq!(experiences[0].turn_number, 1502);
    assert_eq!(experiences[0].text, "Bでの初回の経験");

    store.close().await;
    let files = directory.join("generation-2");
    std::fs::remove_file(files.join("mederium.db")).unwrap();
    std::fs::remove_file(files.join("mederium.lock")).unwrap();
    std::fs::remove_dir(files).unwrap();
    std::fs::remove_dir(directory).unwrap();
}
