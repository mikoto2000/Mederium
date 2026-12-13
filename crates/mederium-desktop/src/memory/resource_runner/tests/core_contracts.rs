//! Current G2 persistence fixtures; these are not normal-turn or real-API counts.
use super::*;

#[tokio::test]
async fn head_write_failure_keeps_paid_candidate_and_restart_commits_without_regeneration() {
    let directory = std::env::temp_dir().join(format!("mederium-g2-head-{}", uuid::Uuid::new_v4()));
    let product = Generation2Store::open(&directory).await.unwrap();
    let (store, signal, clock, _, agents, world) = fixture_mode_on(product, 1, false).await;
    let job = store
        .begin_legacy_memory_job_fixture(&uuid::Uuid::new_v4().to_string(), &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    let jobs = vec![job.id.clone()];
    let before = store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap()
        .consumed;
    let before_energy = store
        .resources()
        .resource_resident(&agents[0])
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER core_head_failure BEFORE UPDATE ON memory_heads BEGIN SELECT RAISE(ABORT,'owned core head fixture'); END;")
        .execute(&store.resources().pool).await.unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_keep, receive) = watch::channel(false);
    let mut network = FakeNetwork {
        store: &store,
        clock,
        generated: 0,
        metadata: 0,
        reserved_before_first: 0,
        oversize_responses: 0,
        omit_first_usage: false,
        interruption: None,
    };
    let result = run_with_network(
        &store,
        &mut network,
        &jobs,
        signal.permit(),
        &flight.permit(),
        receive,
    )
    .await;
    assert!(matches!(result, Err(Error::Storage)));
    assert_eq!(network.generated, 1);
    let budget_counts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_executions e
         JOIN resource_metadata_counts c ON c.generation_id=e.id
         WHERE e.purpose='Summary'",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(budget_counts, 0);
    let head = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    assert_eq!(
        (head.revision, head.compacted_through, head.summary.as_str()),
        (0, 0, "")
    );
    let paid = store.resources().world(&world).await.unwrap().unwrap();
    assert!(paid.consumed > before);
    assert_eq!(paid.held, 0);
    let paid_energy = store
        .resources()
        .resource_resident(&agents[0])
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!(paid_energy.raw(), before_energy.raw());
    assert_eq!(paid_energy.held(), 0);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_candidates")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM memory_steps WHERE job_id=? AND status='Accepted'"
        )
        .bind(&job.id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        1
    );
    let source_texts: Vec<String> =
        sqlx::query_scalar("SELECT text FROM memory_sources WHERE job_id=? ORDER BY ordinal")
            .bind(&job.id)
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
    assert!(source_texts
        .iter()
        .any(|s| s.contains("私は庭を眺めていた。")));
    drop(network);
    drop(signal);
    drop(flight);
    match Arc::try_unwrap(store) {
        Ok(store) => store.close().await,
        Err(_) => panic!("worker datastore ownership leaked"),
    }

    let store = Arc::new(Generation2Store::open(&directory).await.unwrap());
    assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap()
            .revision,
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_candidates")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    let reopened_sources: Vec<String> =
        sqlx::query_scalar("SELECT text FROM memory_sources WHERE job_id=? ORDER BY ordinal")
            .bind(&job.id)
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(reopened_sources, source_texts);
    sqlx::raw_sql("DROP TRIGGER core_head_failure;")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    // Explicit fixture resume. Reopening itself must never start generation.
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let signal = Arc::new(PermitSignal::new());
    signal.activate();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let mut clock = store.resources().clock_session().await.unwrap();
    store
        .resources()
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    let (_keep, receive) = watch::channel(false);
    let mut network = FakeNetwork {
        store: &store,
        clock,
        generated: 0,
        metadata: 0,
        reserved_before_first: 0,
        oversize_responses: 0,
        omit_first_usage: false,
        interruption: None,
    };
    let outcome = run_with_network(
        &store,
        &mut network,
        &jobs,
        signal.permit(),
        &flight.permit(),
        receive,
    )
    .await
    .unwrap();
    assert!(matches!(outcome, ResourceMemoryBatchOutcome::Committed));
    assert_eq!(network.generated, 0);
    assert_eq!(network.metadata, 0);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_executions WHERE purpose='Summary'"
        )
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        1
    );
    let after = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (paid.consumed, 0));
    let after_energy = store
        .resources()
        .resource_resident(&agents[0])
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!(after_energy.raw(), paid_energy.raw());
    assert_eq!(after_energy.held(), 0);
    let head = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    assert_eq!(
        (head.revision, head.compacted_through, head.summary.as_str()),
        (1, 1, "私は庭で静かに過ごした。")
    );
    let active = store
        .native_catalog()
        .active_memory(&agents[0])
        .await
        .unwrap();
    assert_eq!(active.summary, head.summary);
    assert!(active.experiences.is_empty());
    assert_eq!(active.retained_turns, 0);
    drop(network);
    match Arc::try_unwrap(store) {
        Ok(store) => store.close().await,
        Err(_) => panic!("reopened worker datastore ownership leaked"),
    }
    assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
    std::fs::remove_dir_all(directory).unwrap();
}
