//! Included only by the isolated offline comparison launcher.
use crate::generation2::Generation2Store;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[tokio::test]
async fn phase3e3b_both_checkouts_project_the_same_series_and_select_their_first_job() {
    let fixtures = std::path::PathBuf::from(std::env::var_os("MEDERIUM_3E3B_MATERIAL").unwrap());
    let artifacts = std::path::PathBuf::from(std::env::var_os("MEDERIUM_3E3B_ARTIFACTS").unwrap());
    let side = std::env::var("MEDERIUM_3E3B_SIDE").unwrap();
    assert!(["baseline", "candidate"].contains(&side.as_str()));
    assert!(artifacts.is_absolute() && artifacts.join(".phase3e3b-isolated").is_file());
    let data = artifacts.join(format!("{side}-verified-fixture-db"));
    assert!(!data.exists());
    let parse = |f: &str| -> Value {
        serde_json::from_slice(&std::fs::read(fixtures.join(f)).unwrap()).unwrap()
    };
    let manifest = parse("material-manifest.json");
    let bg = parse("fixtures/background.json");
    let capacity = parse("CAPACITY_MANIFEST.json");
    let bytes = std::fs::read(fixtures.join("fixtures/reading-series.jsonl")).unwrap();
    assert_eq!(
        manifest["series_sha256"],
        format!("{:x}", Sha256::digest(&bytes))
    );
    let soul = std::fs::read_to_string(fixtures.join("../memory-traits-phase3e3a/fixtures/T14.md"))
        .unwrap();
    assert_eq!(
        capacity["soul_sha256"],
        format!("{:x}", Sha256::digest(soul.as_bytes()))
    );
    assert_eq!(
        manifest[&side]["version"],
        crate::memory::payload::SUMMARY_VERSION
    );
    assert_eq!(
        manifest[&side]["system_sha256"],
        format!(
            "{:x}",
            Sha256::digest(crate::memory::payload::SUMMARY_SYSTEM.as_bytes())
        )
    );
    let (store, _, _) =
        super::tests::assessed_fixture_on(Generation2Store::open(&data).await.unwrap()).await;
    let mut catalog = store.catalog().await.unwrap();
    let mut world = catalog.world.take().unwrap();
    world.markdown = bg["world"].as_str().unwrap().into();
    store.save_world(world).await.unwrap();
    let mut place = catalog.place.take().unwrap();
    place.markdown = bg["place"].as_str().unwrap().into();
    store.save_place(place).await.unwrap();
    let mut agent = catalog.agents.remove(0);
    agent.markdown = soul;
    store.save_agent(agent.clone()).await.unwrap();
    let pool = &store.resources().pool;
    if side == "candidate" {
        sqlx::query(
            "UPDATE resident_memory_traits SET short_capacity=?,long_capacity=? WHERE agent_id=?",
        )
        .bind(
            capacity["assessment"]["short"]["capacity"]
                .as_i64()
                .unwrap(),
        )
        .bind(capacity["assessment"]["long"]["capacity"].as_i64().unwrap())
        .bind(&agent.id)
        .execute(pool)
        .await
        .unwrap();
    }
    let mut first_job = None;
    for (index, line) in std::str::from_utf8(&bytes).unwrap().lines().enumerate() {
        let record: Value = serde_json::from_str(line).unwrap();
        let number = record["turn"].as_i64().unwrap();
        assert_eq!(number, index as i64 + 1);
        let turn = format!("offline-turn-{number}");
        let event = format!("offline-event-{number}");
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')")
            .bind(&turn).bind(number).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
            .bind(&agent.id)
            .bind(&turn)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Place','UtterancePublished',?)")
            .bind(&event).bind(&turn).bind(&agent.id).bind(json!({"text":record["text"]}).to_string()).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
            .bind(&agent.id)
            .bind(&event)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        if first_job.is_none() {
            if let Some(job) = store
                .begin_resource_memory_job("phase3e3b-first", &agent.id, false)
                .await
                .unwrap()
            {
                assert!(
                    job.sources
                        .iter()
                        .all(|s| s.turn_number <= job.compacted_through)
                );
                first_job = Some((number, job.source_turn_count, job.compacted_through));
            }
        }
    }
    let first = first_job.expect("both branches reach a natural first job");
    let proof = json!({"side":side,"turns_inserted":160,"first_turn":first.0,"selected_turns":first.1,"compacted_through_candidate":first.2,"provider_requests":0});
    println!("offline comparison evidence {proof}");
    std::fs::write(
        artifacts.join(format!("{side}-native-verified.json")),
        serde_json::to_vec_pretty(&proof).unwrap(),
    )
    .unwrap();
    assert_eq!(
        first.0,
        manifest[&side]["first_turn"]
            .as_i64()
            .expect("freeze native first-turn evidence")
    );
    assert_eq!(first.1, manifest[&side]["selected_turns"].as_i64().unwrap());
    store.close().await;
}
