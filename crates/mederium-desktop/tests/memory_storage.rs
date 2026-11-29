use mederium_desktop::{memory::MemoryJobOptions, storage::SqliteStore};
use mederium_domain::turn::Lifecycle;
use mederium_engine::turn::{AgentInput, TurnMachine, TurnSnapshot};

async fn history(count: usize) -> (SqliteStore, String) {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let agent = &catalog.agents[0];
    store.set_member("join", &agent.id, true, 0).await.unwrap();
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    for n in 0..count {
        let snapshot = TurnSnapshot {
            world: "庭".into(),
            place: "花壇".into(),
            agents: vec![AgentInput {
                id: agent.id.clone(),
                name: agent.name.clone(),
                soul: "私だけの人格".into(),
                energy: 0,
                can_decide: false,
                can_speak: false,
                experiences: vec![],
            }],
        };
        let id = format!("turn-{n}");
        store.begin_simulation_turn(&id, &snapshot).await.unwrap();
        let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
        turn.arbitrate(0).unwrap();
        store.commit_simulation_turn(&id, &turn).await.unwrap();
    }
    store
        .save_lifecycle(Lifecycle::Stopped, false)
        .await
        .unwrap();
    (store, agent.id.clone())
}

#[tokio::test]
async fn hundred_turn_snapshot_selects_twenty_without_deleting_or_leaking() {
    let (store, agent) = history(100).await;
    let timeline = store.simulation_timeline(1000).await.unwrap().len();
    let job = store
        .begin_memory_job("job-1", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.source_turn_count, 20);
    assert_eq!(job.compacted_through, 20);
    assert_eq!(job.expected_head_revision, 0);
    assert!(job.sources.iter().all(|s| s.turn_number <= 20));
    assert!(job.sources.iter().any(|s| s.text.contains("静か")));
    assert_eq!(
        store.simulation_timeline(1000).await.unwrap().len(),
        timeline
    );
    let head = store.memory_head(&agent).await.unwrap();
    assert_eq!(head.revision, 0);
    assert_eq!(head.compacted_through, 0);
    assert!(head.summary.is_empty());
    let normal = serde_json::to_string(&store.memory_statuses().await.unwrap()).unwrap();
    assert!(!normal.contains("静か"));
    assert!(!normal.contains("sourceHash"));
    assert!(store
        .begin_memory_job("duplicate", &agent, &MemoryJobOptions::mock(false))
        .await
        .is_err());
}

#[tokio::test]
async fn below_threshold_needs_no_job_but_token_pressure_can_select_early() {
    let (store, agent) = history(99).await;
    assert!(store
        .begin_memory_job("nothing", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .is_none());
    let job = store
        .begin_memory_job("early", &agent, &MemoryJobOptions::mock(true))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.source_turn_count, 19);
    assert_eq!(job.compacted_through, 19);
}
