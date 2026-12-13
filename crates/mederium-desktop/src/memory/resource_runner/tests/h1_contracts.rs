//! Native transport-seam fixture with the real reservation, precision and head transactions.
use super::*;

#[tokio::test]
async fn h1_selects_twice_keeps_owned_origins_and_does_not_revive_dropped_text() {
    let dir = std::env::temp_dir().join(format!("mederium-h1-reopen-{}", uuid::Uuid::new_v4()));
    let (store, signal, clock, _, agents, world) =
        fixture_mode_on(Generation2Store::open(&dir).await.unwrap(), 1, false).await;
    let agent = &agents[0];
    crate::resource_binding::tests::set_test_short_capacity(&store, agent, 1).await;
    sqlx::query("UPDATE resident_memory_traits SET long_capacity=30 WHERE agent_id=?")
        .bind(agent)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = tokio::sync::watch::channel(false);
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
    for number in [1, 2, 3] {
        if number > 1 {
            let turn = format!("h1-turn-{number}");
            sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')")
                .bind(&turn).bind(number).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
                .bind(agent)
                .bind(&turn)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Place','UtterancePublished',?)")
                .bind(&turn).bind(&turn).bind(agent).bind(serde_json::json!({"text":"旧い記憶と競合する長い新規観察でした。","speaker":"住人"}).to_string()).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(agent)
                .bind(&turn)
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        let job = store
            .begin_resource_memory_job(&uuid::Uuid::new_v4().to_string(), agent, false)
            .await
            .unwrap()
            .unwrap();
        assert!(job.is_h1());
        let result = run_with_network(
            &store,
            &mut network,
            &[job.id],
            signal.permit(),
            &flight.permit(),
            receive.clone(),
        )
        .await
        .unwrap();
        assert!(matches!(result, ResourceMemoryBatchOutcome::Committed));
        let head = store.native_catalog().memory_head(agent).await.unwrap();
        assert_eq!((head.revision, head.compacted_through), (number, number));
        assert!(head
            .summary
            .contains(if number == 1 { "[E001]" } else { "[E002]" }));
        if number > 1 {
            assert!(!head.summary.contains("[E001]"));
        }
        let memory = store.native_catalog().active_memory(agent).await.unwrap();
        assert!(!memory.summary.contains("[E00"));
        assert!(memory.experiences.is_empty());
    }
    assert_eq!(network.generated, 3);
    let balance = store.resources().world(&world).await.unwrap().unwrap();
    assert!(balance.consumed > 0);
    assert_eq!(balance.held, 0);
    let commit_count: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_h1_commits")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(commit_count, 3);
    drop(network);
    Arc::try_unwrap(store).ok().unwrap().close().await;
    let reopened = Generation2Store::open(&dir).await.unwrap();
    let head = reopened.native_catalog().memory_head(agent).await.unwrap();
    assert_eq!((head.revision, head.compacted_through), (3, 3));
    assert!(!head.summary.contains("[E001]"));
    assert!(reopened
        .native_catalog()
        .active_memory(agent)
        .await
        .unwrap()
        .summary
        .contains("住人"));
    reopened.close().await;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn reset_pending_world_rejects_h1_without_touching_old_experience() {
    let (store, _, _, _, agents, world) = fixture_mode(1, false).await;
    sqlx::query("INSERT INTO memory_h1_reset_required VALUES(?)")
        .bind(world)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let result = store
        .begin_resource_memory_job("blocked-h1", &agents[0], false)
        .await;
    assert!(matches!(result, Err(Error::GateClosed)));
    let memory = store
        .native_catalog()
        .active_memory(&agents[0])
        .await
        .unwrap();
    assert_eq!(memory.experiences.len(), 1);
}

#[tokio::test]
async fn h1_pressure_that_cannot_fit_rolls_back_the_prospective_head() {
    let (store, signal, clock, _, agents, _) = fixture_mode(1, false).await;
    let agent = &agents[0];
    let mut world = store.catalog().await.unwrap().world.unwrap();
    world.markdown = "w".repeat(20_000);
    store.save_world(world).await.unwrap();
    let job = store
        .begin_memory_job_with_compaction("h1-pressure", agent, true, Some(1))
        .await
        .unwrap()
        .unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = tokio::sync::watch::channel(false);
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
        std::slice::from_ref(&job.id),
        signal.permit(),
        &flight.permit(),
        receive,
    )
    .await
    .unwrap();
    assert!(matches!(
        result,
        ResourceMemoryBatchOutcome::Blocked(MemoryFailure::ConfigurationBlocked)
    ));
    assert_eq!(network.generated, 1);
    let head = store.native_catalog().memory_head(agent).await.unwrap();
    assert_eq!(
        (head.revision, head.compacted_through, head.summary.as_str()),
        (0, 0, "")
    );
    assert_eq!(
        store
            .native_catalog()
            .active_memory(agent)
            .await
            .unwrap()
            .experiences
            .len(),
        1
    );
    let commits: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_h1_commits WHERE job_id=?")
        .bind(&job.id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(commits, 0);
}
