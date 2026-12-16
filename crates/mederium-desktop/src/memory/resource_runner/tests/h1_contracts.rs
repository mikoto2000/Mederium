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
    let (store, signal, clock, _, agents, world) = fixture_mode(1, false).await;
    let agent = &agents[0];
    let check = async |world_bytes| {
        let mut world = store.catalog().await.unwrap().world.unwrap();
        world.markdown = "w".repeat(world_bytes);
        store.save_world(world).await.unwrap();
        let mut tx = store.resources().pool.begin().await.unwrap();
        crate::generation2::require_memory_pressure_target_in(&mut tx, agent).await
    };
    // Each four ASCII bytes in WORLD take one unit of the Decision estimate.
    // Find the last admissible size, then exercise the two adjacent units.
    let (mut fits, mut exceeds) = (0, 16_000);
    assert_eq!(check(fits).await, Ok(()));
    assert_eq!(
        check(exceeds).await,
        Err(Error::MemoryBackgroundExceedsContext)
    );
    while exceeds - fits > 1 {
        let middle = (fits + exceeds) / 2;
        match check(middle).await {
            Ok(()) => fits = middle,
            Err(Error::MemoryBackgroundExceedsContext) => exceeds = middle,
            other => panic!("unexpected context result: {other:?}"),
        }
    }
    assert_eq!(check(fits - 4).await, Ok(()));
    assert_eq!(
        check(fits + 4).await,
        Err(Error::MemoryBackgroundExceedsContext)
    );
    assert_eq!(check(fits).await, Ok(()));
    // A real retained memory block is larger than the minimum marker. Verify
    // that the admitted attempt still settles usage but rolls back that head.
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
    let balance = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!((balance.consumed, balance.held), (1237, 0));
    let commits: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_h1_commits WHERE job_id=?")
        .bind(&job.id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(commits, 0);
}

fn h1_fake_network(store: &Generation2Store, clock: ResourceClockSession) -> FakeNetwork<'_> {
    FakeNetwork {
        store,
        clock,
        generated: 0,
        metadata: 0,
        reserved_before_first: 0,
        oversize_responses: 0,
        omit_first_usage: false,
        interruption: None,
    }
}

#[tokio::test]
async fn h1_r4_counted_wave_dispatches_the_same_payload_and_commits_once() {
    Box::pin(run_counted_h1_wave(false)).await;
}

#[tokio::test]
async fn h1_r5_membership_change_after_send_keeps_settlement_and_rolls_back_pressure() {
    Box::pin(run_counted_h1_wave(true)).await;
}

async fn run_counted_h1_wave(remove_after_send: bool) {
    let (store, signal, clock, _, agents, world) = fixture_mode(1, false).await;
    let agent = &agents[0];
    crate::resource_binding::tests::set_test_short_capacity(&store, agent, 1).await;
    let job = store
        .begin_resource_memory_job("r4-h1", agent, remove_after_send)
        .await
        .unwrap()
        .unwrap();
    let catalog = store.native_catalog();
    let frontier = catalog.memory_frontier(&job.id).await.unwrap();
    let step = catalog
        .plan_frontier_step(
            "r4-plan",
            &job.id,
            job.generation,
            frontier.revision,
            0,
            frontier.nodes.len(),
            512,
        )
        .await
        .unwrap();
    let execution = uuid::Uuid::new_v4().to_string();
    catalog
        .start_memory_attempt("r4-attempt", &step.id, step.generation, &execution, None)
        .await
        .unwrap();
    let draft = store
        .prepare_resource_summary_draft(&job.id, &execution, signal.permit())
        .await
        .unwrap();
    let sha = draft.identity().facts().payload_sha256.clone();
    let mut network = h1_fake_network(&store, clock);
    let counted = network.count(&draft).await.ok().unwrap();
    let count_sha: String = sqlx::query_scalar(
        "SELECT generation_sha256 FROM resource_metadata_counts WHERE generation_id=?",
    )
    .bind(draft.generation_id())
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(count_sha, sha);
    let wave = store
        .reserve_resource_memory_wave(vec![(draft, counted)], &network.clock, network.utc())
        .await
        .unwrap();
    assert_eq!(wave.attempts.len(), 1);
    assert_eq!(
        wave.attempts[0].draft.identity().facts().payload_sha256,
        sha
    );
    let attempt = &wave.attempts[0];
    if remove_after_send {
        let ledger = store.resources();
        let utc = network.utc();
        ledger
            .record_send_intent(&attempt.reservation, &network.clock, utc)
            .await
            .unwrap();
        let claim = ledger
            .claim_dispatch(
                &attempt.reservation,
                attempt.draft.identity(),
                &network.clock,
                utc,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE memberships SET present=0 WHERE agent_id=?")
            .bind(agent)
            .execute(&ledger.pool)
            .await
            .unwrap();
        ledger.record_headers(&claim, 200).await.unwrap();
        let input = i64::try_from(attempt.draft.payload().generation_body().len()).unwrap();
        let report = Report::Valid(
            ReportedUsage::new(Some(input), Some(3), None, None, Some(input + 3)).unwrap(),
        );
        ledger
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: ResultFact::Valid,
                    usage: ResourceUsage::Normalized(
                        NormalizedUsage::resolve(report, None, None).unwrap(),
                    ),
                },
            )
            .await
            .unwrap();
        attempt
            .draft
            .record_summary_candidate(&store, r#"{"items":[{"id":"E001","importance":3}]}"#)
            .await
            .unwrap();
        ledger.settle_world(&execution).await.unwrap();
        ledger.settle_energy(&execution).await.unwrap();
    } else {
        network.generate(attempt).await.ok().unwrap();
    }
    let after = store.resources().world(&world).await.unwrap().unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let result = run_with_network(
        &store,
        &mut network,
        &[job.id],
        signal.permit(),
        &flight.permit(),
        receive,
    )
    .await
    .unwrap();
    if remove_after_send {
        assert!(matches!(
            result,
            ResourceMemoryBatchOutcome::Blocked(MemoryFailure::ConfigurationBlocked)
        ));
        let head = catalog.memory_head(agent).await.unwrap();
        assert_eq!((head.compacted_through, head.revision), (0, 0));
        assert_eq!(
            catalog.active_memory(agent).await.unwrap().retained_turns,
            1
        );
    } else {
        assert!(matches!(result, ResourceMemoryBatchOutcome::Committed));
        assert_eq!(
            catalog.memory_head(agent).await.unwrap().compacted_through,
            1
        );
    }
    assert_eq!(network.generated, usize::from(!remove_after_send));
    let dispatched: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?")
            .bind(execution)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(dispatched, 1);
    assert_eq!(
        store
            .resources()
            .world(&world)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        after.consumed
    );
    assert_eq!(after.held, 0);
}

#[tokio::test]
async fn h1_r5_normal_reevaluation_runs_when_the_resident_is_absent() {
    let (store, signal, clock, _, agents, world) = fixture_mode(1, false).await;
    let agent = &agents[0];
    crate::resource_binding::tests::set_test_short_capacity(&store, agent, 1).await;
    let job = store
        .begin_resource_memory_job("r5-normal", agent, false)
        .await
        .unwrap()
        .unwrap();
    store
        .native_catalog()
        .mark_memory_job_failure(&job.id, job.generation, MemoryFailure::ProviderFailed)
        .await
        .unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("UPDATE memberships SET present=0 WHERE agent_id=?")
        .bind(agent)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = clock.observed_reading().unwrap();
    let review = store
        .prepare_resource_memory_recovery(
            &job.id,
            crate::memory::MemoryRecoveryChoice::Reevaluate,
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    let receipt = store
        .approve_resource_memory_recovery(&uuid::Uuid::new_v4().to_string(), &review, &clock, now)
        .await
        .unwrap();
    let resumed = store
        .native_catalog()
        .memory_job(&receipt.receipt.job_id)
        .await
        .unwrap();
    assert!(!resumed.options().token_pressure);
    let active = receipt
        .grant
        .unwrap()
        .activate(&store, &clock, now)
        .await
        .unwrap();
    let before = store.resources().world(&world).await.unwrap().unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let mut network = h1_fake_network(&store, clock);
    let outcome =
        run_recovery_with_network(&store, &mut network, active, &flight.permit(), receive)
            .await
            .unwrap();
    assert!(matches!(
        outcome,
        crate::memory::MemoryRunOutcome::Committed
    ));
    assert_eq!(
        store
            .native_catalog()
            .memory_head(agent)
            .await
            .unwrap()
            .compacted_through,
        1
    );
    let after = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!(network.generated, 1);
    assert!(after.consumed > before.consumed);
    assert_eq!(after.held, 0);
}

#[tokio::test]
async fn h1_r5_cannot_start_context_pressure_for_a_nonparticipant() {
    let (store, signal, clock, _, agents, _) = fixture_mode(1, false).await;
    let agent = &agents[0];
    let job = store
        .begin_memory_job_with_compaction("r5-pressure", agent, true, Some(1))
        .await
        .unwrap()
        .unwrap();
    store
        .native_catalog()
        .mark_memory_job_failure(&job.id, job.generation, MemoryFailure::ProviderFailed)
        .await
        .unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = clock.observed_reading().unwrap();
    let review = store
        .prepare_resource_memory_recovery(
            &job.id,
            crate::memory::MemoryRecoveryChoice::Reevaluate,
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    sqlx::query("UPDATE memberships SET present=0 WHERE agent_id=?")
        .bind(agent)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert!(matches!(
        store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &review,
                &clock,
                now,
            )
            .await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        store
            .prepare_resource_memory_recovery(
                &job.id,
                crate::memory::MemoryRecoveryChoice::Reevaluate,
                signal.permit(),
                &clock,
                now,
            )
            .await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        store
            .begin_memory_job_with_compaction("r5-absent", agent, true, Some(1))
            .await,
        Err(Error::GateClosed)
    ));
    let summaries: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resource_executions WHERE purpose='Summary'")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(summaries, 0);
}

#[tokio::test]
async fn h1_r8_rejects_too_many_events_before_official_count() {
    Box::pin(check_h1_range_boundary(4097)).await;
}

#[tokio::test]
async fn h1_r8_exact_limit_is_eligible_for_official_count() {
    Box::pin(check_h1_range_boundary(4096)).await;
}

async fn check_h1_range_boundary(events: usize) {
    let (store, signal, clock, _, agents, _) = fixture_mode(1, false).await;
    let agent = &agents[0];
    sqlx::query("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?) INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) SELECT 'r8-'||n,'past',?,'Self','SpeakingIntentDeclared','{\"reason\":\"a\",\"wantsToSpeak\":false}' FROM seq")
        .bind(i64::try_from(events-1).unwrap()).bind(agent).execute(&store.resources().pool).await.unwrap();
    sqlx::query(
        "INSERT INTO agent_experiences SELECT ?,id FROM simulation_events WHERE id LIKE 'r8-%'",
    )
    .bind(agent)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    crate::resource_binding::tests::set_test_short_capacity(&store, agent, 1).await;
    let job = store
        .begin_resource_memory_job("r8-job", agent, false)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.sources.len(), events);
    assert_eq!(job.context.h1_candidates.len(), 1);
    assert_eq!(job.options().measurement_method, "OpenAIExactInputTokens");
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let mut network = h1_fake_network(&store, clock);
    let result = run_with_network(
        &store,
        &mut network,
        &[job.id],
        signal.permit(),
        &flight.permit(),
        receive,
    )
    .await;
    if events == 4096 {
        // The fake's byte-as-token count deliberately exceeds its context size.
        assert_eq!(network.metadata, 1);
        assert!(matches!(
            result,
            Ok(ResourceMemoryBatchOutcome::Blocked(
                MemoryFailure::ConfigurationBlocked
            ))
        ));
    } else {
        assert_eq!(network.metadata, 0);
        assert!(matches!(
            result,
            Ok(ResourceMemoryBatchOutcome::Blocked(
                MemoryFailure::SourceRangeLimit
            ))
        ));
        let notices = store.player_snapshot().await.unwrap().memory_notices;
        assert!(notices
            .iter()
            .any(|notice| notice.failure == Some("MemorySourceRangeLimit")));
    }
    assert_eq!(network.generated, 0);
    let summaries: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resource_executions WHERE purpose='Summary'")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(summaries, 0);
    let head = store.native_catalog().memory_head(agent).await.unwrap();
    assert_eq!((head.revision, head.compacted_through), (0, 0));
    assert_eq!(
        store
            .native_catalog()
            .active_memory(agent)
            .await
            .unwrap()
            .retained_turns,
        1
    );
}

#[tokio::test]
async fn h1_r7_known_impossible_output_never_starts_an_official_count() {
    let (store, signal, clock, _, agents, _) = fixture_mode(1, false).await;
    let pool = &store.resources().pool;
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(pool)
        .await
        .unwrap();
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.model_id = "gpt-4.1-2025-04-14".into();
    profile.max_output = 1;
    store.save_profile(profile.clone()).await.unwrap();
    store
        .save_token_model(
            &uuid::Uuid::new_v4().to_string(),
            crate::resource_model::TokenModelSetting {
                profile_id: profile.id.clone(),
                profile_revision: 2,
                connection_revision: 1,
                revision: 1,
                model_name: "Official fixture".into(),
                adapter: "OpenAIResponses".into(),
                input_method: "OpenAIExactInputTokens".into(),
                total_output_confirmed: true,
                evidence_source: "offline test".into(),
                reasoning: Default::default(),
            },
        )
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let model = crate::resource_model::load_in(&mut tx, &profile.id)
        .await
        .unwrap();
    assert_eq!(
        crate::memory::h1::check_output_budget(&model, 29, 10),
        Ok(())
    );
    assert_eq!(
        crate::memory::h1::check_output_budget(&model, 30, 10),
        Err(Error::InvalidInput)
    );
    tx.commit().await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(pool)
        .await
        .unwrap();
    crate::resource_binding::tests::set_test_short_capacity(&store, &agents[0], 1).await;
    let job = store
        .begin_resource_memory_job("r7-job", &agents[0], false)
        .await
        .unwrap()
        .unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let mut network = h1_fake_network(&store, clock);
    let result = run_with_network(
        &store,
        &mut network,
        &[job.id],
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
    assert_eq!((network.metadata, network.generated), (0, 0));
}

#[tokio::test]
async fn h1_r5_fixed_background_that_exceeds_native_context_cannot_start_pressure() {
    let (store, _, _, _, agents, _) = fixture_mode(1, false).await;
    let mut world = store.catalog().await.unwrap().world.unwrap();
    world.markdown = "w".repeat(20_000);
    store.save_world(world).await.unwrap();
    assert!(matches!(
        store
            .begin_memory_job_with_compaction("r5-fixed-background", &agents[0], true, Some(1))
            .await,
        Err(Error::MemoryBackgroundExceedsContext)
    ));
}

#[tokio::test]
async fn h1_r5_rejects_the_irreducible_decision_wire_before_approval() {
    for (background, theme_length, after_approval) in [
        (String::new(), 4_000, false),
        (String::new(), 4_000, true),
        ("\"".repeat(8_000), 0, false),
        ("w".repeat(8_000), 1_800, false),
    ] {
        let (store, signal, clock, _, agents, world_id) = fixture_mode(1, false).await;
        let agent = &agents[0];
        let job = store
            .begin_memory_job_with_compaction("r5-wire-pressure", agent, true, Some(1))
            .await
            .unwrap()
            .unwrap();
        store
            .native_catalog()
            .mark_memory_job_failure(&job.id, job.generation, MemoryFailure::ProviderFailed)
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = clock.observed_reading().unwrap();
        let activity = async || {
            sqlx::query_as::<_, (i64, i64, i64)>(
                "SELECT (SELECT count(*) FROM resource_metadata_counts),
                        (SELECT count(*) FROM resource_executions),
                        (SELECT count(*) FROM resource_dispatch_claims)",
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap()
        };
        let activity_before = activity().await;
        let choice = || crate::memory::MemoryRecoveryChoice::Reevaluate;
        let review = store
            .prepare_resource_memory_recovery(&job.id, choice(), signal.permit(), &clock, now)
            .await
            .unwrap();
        let grant = if after_approval {
            store
                .approve_resource_memory_recovery(
                    &uuid::Uuid::new_v4().to_string(),
                    &review,
                    &clock,
                    now,
                )
                .await
                .unwrap()
                .grant
        } else {
            None
        };
        assert_eq!(grant.is_some(), after_approval);
        let balance_before = store.resources().world(&world_id).await.unwrap().unwrap();
        let mut world = store.catalog().await.unwrap().world.unwrap();
        world.markdown = background;
        store.save_world(world).await.unwrap();
        if theme_length != 0 {
            let mut tx = store.resources().pool.begin().await.unwrap();
            crate::scene_storage::apply_theme(
                &mut tx,
                &uuid::Uuid::new_v4().to_string(),
                &char::from_u32(0x1f642)
                    .unwrap()
                    .to_string()
                    .repeat(theme_length),
            )
            .await
            .unwrap();
            tx.commit().await.unwrap();
        }
        if let Some(grant) = grant {
            assert!(matches!(
                grant.validate_approval(&store, &clock, now).await,
                Err(Error::MemoryBackgroundExceedsContext)
            ));
            assert!(matches!(
                grant.activate(&store, &clock, now).await,
                Err(Error::MemoryBackgroundExceedsContext)
            ));
        } else {
            assert!(matches!(
                store
                    .approve_resource_memory_recovery(
                        &uuid::Uuid::new_v4().to_string(),
                        &review,
                        &clock,
                        now,
                    )
                    .await,
                Err(Error::MemoryBackgroundExceedsContext)
            ));
            assert!(matches!(
                store
                    .prepare_resource_memory_recovery(
                        &job.id,
                        choice(),
                        signal.permit(),
                        &clock,
                        now
                    )
                    .await,
                Err(Error::MemoryBackgroundExceedsContext)
            ));
        }
        let balance_after = store.resources().world(&world_id).await.unwrap().unwrap();
        assert_eq!(
            (balance_after.consumed, balance_after.held),
            (balance_before.consumed, balance_before.held)
        );
        assert_eq!(activity().await, activity_before);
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
    }
}
