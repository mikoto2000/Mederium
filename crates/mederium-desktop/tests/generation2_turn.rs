//! Native persistence fixtures only: no transport or real provider is invoked.
use mederium_desktop::{
    catalog::{AgentDto, PlaceDto, WorldDto},
    generation2::{Generation2Store, TurnStart},
    resource_decision_contract::{DECISION_VERSION, UTTERANCE_VERSION},
    resource_ledger::{
        CommunicationFact, NativeOutcome, NativeRequestFacts, PreparedResourceRequest,
        RequestIdentity, ResourceClockSession, ResourceUsage, ResultFact, StaminaPreparation,
        TokenPurpose, WorldConfiguration,
    },
    resource_management::ResourceChange,
    resource_player::{ObservationHistoryDestination, ObservationSearchCriteria},
};
use mederium_domain::Error;
use mederium_domain::{
    budget::ClockReading,
    resources::{
        activity::{Activity, ActivityKind, ActivityUpdate},
        usage::{BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound},
        world::{Cycle, Policy},
    },
};
use mederium_engine::{
    resource_turn::{Decision, Outcome},
    turn::Experience,
};
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const PLACE: &str = "22222222-2222-4222-8222-222222222222";
const SCENE: &str = "A silver mist curled through the garden.";
const AGENTS: [&str; 2] = [
    "33333333-3333-4333-8333-333333333331",
    "33333333-3333-4333-8333-333333333332",
];
const TURN: &str = "44444444-4444-4444-8444-444444444444";
const DECISIONS: [&str; 2] = [
    "77777777-7777-4777-8777-777777777771",
    "77777777-7777-4777-8777-777777777772",
];
fn identity(stamina: bool) -> RequestIdentity {
    identity_prompt(
        if stamina {
            "stamina-v1"
        } else {
            DECISION_VERSION
        },
        stamina,
    )
}
fn identity_prompt(prompt: &str, stamina: bool) -> RequestIdentity {
    RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: "55555555-5555-4555-8555-555555555555".into(),
        connection_name: "offline fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "offline fixture".into(),
        model_name: "offline fixture model".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision: Some(1),
        memory_revision: if stamina { None } else { Some(0) },
        prompt_version: prompt.into(),
        payload_sha256: "a".repeat(64),
        safety_sha256: "b".repeat(64),
    })
    .unwrap()
}
fn usage(tokens: i64) -> ResourceUsage {
    ResourceUsage::Normalized(
        NormalizedUsage::resolve(
            Report::Valid(
                ReportedUsage::new(Some(0), Some(tokens), None, None, Some(tokens)).unwrap(),
            ),
            None,
            None,
        )
        .unwrap(),
    )
}
fn decision_requests() -> Vec<PreparedResourceRequest> {
    decision_requests_for(TURN, DECISIONS)
}
fn decision_requests_for(turn: &str, decisions: [&str; 2]) -> Vec<PreparedResourceRequest> {
    AGENTS
        .iter()
        .zip(decisions)
        .map(|(agent, id)| {
            PreparedResourceRequest::from_native_snapshot(
                id,
                Some(agent),
                Some(turn),
                TokenPurpose::Decision,
                ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
                identity(false),
            )
            .unwrap()
        })
        .collect()
}
fn scene_change(place_id: &str, text: &str) -> ResourceChange {
    ResourceChange::Scene {
        world_id: WORLD.into(),
        place_id: place_id.into(),
        text: text.into(),
    }
}
async fn fixture(
    cap: i64,
    raw: i64,
) -> (
    Generation2Store,
    ResourceClockSession,
    sqlx::SqlitePool,
    std::path::PathBuf,
) {
    let dir = std::env::temp_dir().join(format!("mederium-g2-turn-{}", uuid::Uuid::new_v4()));
    let product = Generation2Store::open(&dir).await.unwrap();
    product
        .save_world(WorldDto {
            id: WORLD.into(),
            name: "world".into(),
            markdown: "world".into(),
            revision: 0,
            interval_seconds: 180,
        })
        .await
        .unwrap();
    product
        .save_place(PlaceDto {
            id: PLACE.into(),
            world_id: WORLD.into(),
            name: "place".into(),
            markdown: "place".into(),
            revision: 0,
        })
        .await
        .unwrap();
    product
        .resources()
        .configure(
            "88888888-8888-4888-8888-888888888888",
            WORLD,
            0,
            WorldConfiguration {
                policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let mut clock = product.resources().clock_session().await.unwrap();
    product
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
    for (i, agent) in AGENTS.iter().enumerate() {
        product
            .save_agent(AgentDto {
                id: (*agent).into(),
                world_id: WORLD.into(),
                name: format!("resident-{i}"),
                markdown: "soul".into(),
                revision: 0,
                model_profile_id: None,
                icon_data_url: None,
            })
            .await
            .unwrap();
        let id = format!("99999999-9999-4999-8999-99999999999{}", i + 1);
        let request = PreparedResourceRequest::from_native_snapshot(
            &id,
            Some(agent),
            None,
            TokenPurpose::Stamina,
            ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            identity(true),
        )
        .unwrap();
        let r = product
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(WORLD, 1, 1, "soul", request).unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        product
            .resources()
            .record_send_intent(&r, &clock, 1000)
            .await
            .unwrap();
        let c = product
            .resources()
            .claim_dispatch(&r, &identity(true), &clock, 1000)
            .await
            .unwrap();
        product.resources().record_headers(&c, 200).await.unwrap();
        product
            .resources()
            .record_stamina_observation(
                &c,
                CommunicationFact::Response,
                usage(0),
                Some(r#"{"staminaLevel":3,"reason":"標準"}"#),
                &[],
            )
            .await
            .unwrap();
        product.resources().finish_stamina(&id).await.unwrap();
        product.resources().settle_world(&id).await.unwrap();
    }
    if cap != 1000 {
        product
            .resources()
            .configure(
                "88888888-8888-4888-8888-888888888889",
                WORLD,
                1,
                WorldConfiguration {
                    policy: Policy::capped(cap, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
    }
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(dir.join("generation-2/mederium.db"))
                .foreign_keys(true),
        )
        .await
        .unwrap();
    // This fixture begins with both residents explicitly present; registration
    // itself no longer chooses automatic participation.
    sqlx::query("UPDATE memberships SET present=1")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=?")
        .bind(raw)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO management_receipts VALUES('theme','fixture')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO publication_pending(command_id,kind,text) VALUES('theme','ThemeIntroduced','keep theme')").execute(&pool).await.unwrap();
    (product, clock, pool, dir)
}
async fn close(product: Generation2Store, pool: sqlx::SqlitePool, dir: std::path::PathBuf) {
    pool.close().await;
    product.close().await;
    std::fs::remove_file(dir.join("generation-2/mederium.db")).unwrap();
    std::fs::remove_file(dir.join("generation-2/mederium.lock")).unwrap();
    std::fs::remove_dir(dir.join("generation-2")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
async fn decide(
    product: &Generation2Store,
    clock: &ResourceClockSession,
    turn: &mut mederium_desktop::generation2::ActiveTurn,
) {
    decide_with(product, clock, turn, [7, 7]).await;
}
async fn decide_with(
    product: &Generation2Store,
    clock: &ResourceClockSession,
    turn: &mut mederium_desktop::generation2::ActiveTurn,
    costs: [i64; 2],
) {
    decide_votes(product, clock, turn, costs, false).await;
}
async fn decide_votes(
    product: &Generation2Store,
    clock: &ResourceClockSession,
    turn: &mut mederium_desktop::generation2::ActiveTurn,
    costs: [i64; 2],
    wants: bool,
) {
    decide_results(product, clock, turn, costs, wants, false).await;
}
async fn decide_results(
    product: &Generation2Store,
    clock: &ResourceClockSession,
    turn: &mut mederium_desktop::generation2::ActiveTurn,
    costs: [i64; 2],
    wants: bool,
    last_failed: bool,
) {
    for i in 0..2 {
        let reserved = &turn.requests()[i];
        product
            .resources()
            .record_send_intent(reserved, clock, 1000)
            .await
            .unwrap();
        let c = product
            .resources()
            .claim_dispatch(reserved, &identity(false), clock, 1000)
            .await
            .unwrap();
        product.resources().record_headers(&c, 200).await.unwrap();
        product
            .resources()
            .record_outcome(
                &c,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: if last_failed && i == 1 {
                        ResultFact::Invalid
                    } else {
                        ResultFact::Valid
                    },
                    usage: usage(costs[i]),
                },
            )
            .await
            .unwrap();
        product
            .resources()
            .settle_world(reserved.execution_id())
            .await
            .unwrap();
        product
            .resources()
            .settle_energy(reserved.execution_id())
            .await
            .unwrap();
        let energy = product
            .resources()
            .resource_resident(AGENTS[i])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        let kind = if i == 0 {
            ActivityKind::Rest
        } else {
            ActivityKind::Maintenance
        };
        let decision = Decision::new(
            wants,
            if wants { 50 } else { 0 },
            "validated fixture".into(),
            ActivityUpdate::Set(Activity::new(format!("new-{i}"), kind).unwrap()),
        )
        .unwrap();
        turn.machine_mut()
            .record_decision(
                AGENTS[i],
                if last_failed && i == 1 {
                    Err(mederium_domain::Error::InvalidInput)
                } else {
                    Ok(decision)
                },
                energy,
                true,
            )
            .unwrap();
    }
    turn.machine_mut().arbitrate(0).unwrap();
    assert_eq!(
        turn.machine().outcome(),
        if last_failed {
            Some(Outcome::Failed)
        } else if wants && turn.machine().total_weight().unwrap() > 0 {
            None
        } else {
            Some(Outcome::Silent)
        }
    );
}

#[tokio::test]
async fn normal_turn_commits_actions_kinds_experiences_and_exclusive_recovery_once() {
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    let prepared = product.prepare_turn(TURN).await.unwrap();
    assert_eq!(prepared.contexts().len(), 2);
    let TurnStart::Active(mut turn) = product
        .begin_turn(prepared, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("cohort should fit")
    };
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .held,
        0
    );
    decide(&product, &clock, &mut turn).await;
    let receipt = product
        .commit_turn_checked(&mut turn, || true)
        .await
        .unwrap();
    assert_eq!(receipt.outcome, "silent");
    for (agent, raw) in AGENTS.iter().zip([60000, 50000]) {
        assert_eq!(
            product
                .resources()
                .resource_resident(agent)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            raw
        );
    }
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        14
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM turn_recovery_receipts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
    let experienced: i64 = sqlx::query_scalar("SELECT count(*) FROM experienced_turns")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(experienced, 2);
    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM current_activity_kinds ORDER BY agent_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(kinds, vec!["REST", "MAINTENANCE"]);
    let activity = product
        .search_observation_history(
            WORLD,
            PLACE,
            Some(ObservationSearchCriteria {
                keyword: Some("resident-0".into()),
                agent_id: Some(AGENTS[0].into()),
                first_turn: None,
                last_turn: None,
            }),
            None,
        )
        .await
        .unwrap();
    assert_eq!(activity.events.len(), 1);
    let activity = &activity.events[0];
    assert_eq!(activity.kind, "ActivityChanged");
    assert_eq!(activity.text, "resident-0: new-0");
    let context = product
        .observation_context(ObservationHistoryDestination {
            world_id: WORLD.into(),
            place_id: PLACE.into(),
            sequence_key: activity.sequence_key.clone(),
        })
        .await
        .unwrap();
    assert!(context
        .events
        .iter()
        .any(|event| event.sequence_key == activity.sequence_key && event.text == activity.text));
    assert_eq!(
        product
            .commit_turn_checked(&mut turn, || false)
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        product
            .resources()
            .resource_resident(AGENTS[0])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        60000
    );
    close(product, pool, dir).await;
}

#[tokio::test]
async fn failed_terminal_recovery_write_rolls_back_all_publication_but_keeps_spent_usage() {
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    let definitions = product.catalog().await.unwrap();
    let absent = "33333333-3333-4333-8333-333333333333";
    product
        .save_agent(AgentDto {
            id: absent.into(),
            name: "absent".into(),
            revision: 0,
            ..definitions.agents[0].clone()
        })
        .await
        .unwrap();
    let scene = |text: &str| scene_change(PLACE, text);
    assert_eq!(
        product
            .accept_resource_change("scene-blank", scene(" \n "), 0, 0)
            .await,
        Err(Error::InvalidInput)
    );
    assert_eq!(
        product
            .accept_resource_change("scene-long", scene(&"字".repeat(4001)), 0, 0)
            .await,
        Err(Error::InvalidInput)
    );
    let text = format!("  {SCENE}\n");
    for _ in 0..2 {
        product
            .accept_resource_change("scene", scene(&text), 0, 0)
            .await
            .unwrap();
    }
    assert_eq!(
        product
            .accept_resource_change("scene", scene("Different scene"), 0, 0)
            .await,
        Err(Error::Conflict)
    );
    product.apply_resource_management_boundary().await.unwrap();
    let preview = product.player_snapshot().await.unwrap();
    assert!(preview.timeline.is_empty());
    assert_eq!(preview.themes.len(), 1);
    assert!(preview.pending.is_empty());
    assert!(!preview
        .targets
        .iter()
        .any(|target| target.target == "scene:scene"));
    let scene_search = |agent_id: Option<String>| ObservationSearchCriteria {
        keyword: Some("silver mist".into()),
        agent_id,
        first_turn: Some("1".into()),
        last_turn: Some("1".into()),
    };
    assert!(product
        .search_observation_history(WORLD, PLACE, Some(scene_search(None)), None)
        .await
        .unwrap()
        .events
        .is_empty());

    let prepared = product.prepare_turn(TURN).await.unwrap();
    assert_eq!(prepared.contexts().len(), 2);
    for context in prepared.contexts() {
        assert_eq!(
            context
                .experiences
                .iter()
                .filter(|entry| matches!(entry, Experience::Public(text) if text == SCENE))
                .count(),
            1,
        );
    }
    let TurnStart::Active(mut turn) = product
        .begin_turn(prepared, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("cohort should fit")
    };
    decide(&product, &clock, &mut turn).await;
    sqlx::raw_sql("CREATE TRIGGER fail_last_recovery BEFORE INSERT ON turn_recovery_receipts WHEN NEW.agent_id='33333333-3333-4333-8333-333333333332' BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&pool).await.unwrap();
    assert!(product
        .commit_turn_checked(&mut turn, || true)
        .await
        .is_err());
    for query in [
        "SELECT count(*) FROM simulation_events",
        "SELECT count(*) FROM current_activities",
        "SELECT count(*) FROM current_activity_kinds",
        "SELECT count(*) FROM experienced_turns",
        "SELECT count(*) FROM turn_recovery_receipts",
    ] {
        let count: i64 = sqlx::query_scalar(query).fetch_one(&pool).await.unwrap();
        assert_eq!(count, 0);
    }
    let terminal: Option<String> =
        sqlx::query_scalar("SELECT outcome FROM simulation_turns WHERE id=?")
            .bind(TURN)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(terminal.is_none());
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM publication_pending")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(pending, 2);
    assert!(product
        .search_observation_history(WORLD, PLACE, Some(scene_search(None)), None)
        .await
        .unwrap()
        .events
        .is_empty());
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        14
    );
    for agent in AGENTS {
        assert_eq!(
            product
                .resources()
                .resource_resident(agent)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            40000
        );
    }
    sqlx::raw_sql("DROP TRIGGER fail_last_recovery;")
        .execute(&pool)
        .await
        .unwrap();
    product
        .commit_turn_checked(&mut turn, || true)
        .await
        .unwrap();
    product
        .accept_resource_change("scene", scene(&text), 0, 0)
        .await
        .unwrap();
    product.apply_resource_management_boundary().await.unwrap();
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM publication_pending")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(pending, 0);
    let view = product.player_snapshot().await.unwrap();
    let scenes: Vec<_> = view
        .timeline
        .iter()
        .filter(|row| row.kind == "SceneIntroduced")
        .collect();
    assert_eq!(scenes.len(), 1);
    let row = scenes[0];
    assert_eq!(
        (row.text.as_str(), &row.speaker, &row.speaker_id),
        (SCENE, &None, &None)
    );
    let found = product
        .search_observation_history(WORLD, PLACE, Some(scene_search(None)), None)
        .await
        .unwrap();
    assert_eq!(found.events.len(), 1);
    assert_eq!(found.events[0].sequence_key, row.sequence_key);
    assert!(product
        .search_observation_history(
            WORLD,
            PLACE,
            Some(scene_search(Some(AGENTS[0].into()))),
            None
        )
        .await
        .unwrap()
        .events
        .is_empty());
    let context = product
        .observation_context(ObservationHistoryDestination {
            world_id: WORLD.into(),
            place_id: PLACE.into(),
            sequence_key: found.events[0].sequence_key.clone(),
        })
        .await
        .unwrap();
    assert_eq!(
        context
            .events
            .iter()
            .filter(|event| event.kind == "SceneIntroduced")
            .map(|event| (event.sequence_key.as_str(), event.text.as_str()))
            .collect::<Vec<_>>(),
        [(row.sequence_key.as_str(), SCENE)]
    );
    let before = (row.sequence + 1).to_string();
    let history = product
        .observation_history(WORLD, PLACE, &before)
        .await
        .unwrap();
    assert_eq!(
        history
            .events
            .iter()
            .filter(|row| row.kind == "SceneIntroduced")
            .count(),
        1
    );
    let experienced: Vec<String> = sqlx::query_scalar(
        "SELECT x.agent_id FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id
         WHERE e.kind='SceneIntroduced' ORDER BY x.agent_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(experienced, AGENTS.map(str::to_owned));
    let companion: Vec<String> =
        sqlx::query_scalar("SELECT text FROM companion_public_events WHERE kind='SceneIntroduced'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(companion, [SCENE.to_owned()]);
    let current = product.catalog().await.unwrap();
    for (before, after) in [
        (
            definitions.world.map(|d| (d.markdown, d.revision)),
            current.world.map(|d| (d.markdown, d.revision)),
        ),
        (
            definitions.place.map(|d| (d.markdown, d.revision)),
            current.place.map(|d| (d.markdown, d.revision)),
        ),
    ] {
        assert_eq!(before, after);
    }
    close(product, pool, dir).await;
}

#[tokio::test]
async fn world_cap_blocks_all_participants_and_zero_energy_needs_an_open_world() {
    for (cap, raw, can_run) in [(60, 40000, false), (20, 0, false), (1000, 0, true)] {
        let (product, clock, pool, dir) = fixture(cap, raw).await;
        if !can_run {
            sqlx::query("UPDATE world_token_periods SET consumed=capacity WHERE world_id=?")
                .bind(WORLD)
                .execute(&pool)
                .await
                .unwrap();
        }
        let prepared = product.prepare_turn(TURN).await.unwrap();
        let started = product
            .begin_turn(prepared, decision_requests(), &clock, 1000)
            .await
            .unwrap();
        if can_run {
            let TurnStart::Active(mut turn) = started else {
                panic!("witness should fit")
            };
            assert_eq!(turn.requests().len(), 2);
            decide_votes(&product, &clock, &mut turn, [7, 7], true).await;
            assert_eq!(turn.machine().total_weight().unwrap(), 0);
            assert!(turn.machine_mut().take_utterance().unwrap().is_none());
            product
                .commit_turn_checked(&mut turn, || true)
                .await
                .unwrap();
            for (agent, recovered) in AGENTS.into_iter().zip([20000, 10000]) {
                assert_eq!(
                    product
                        .resources()
                        .resource_resident(agent)
                        .await
                        .unwrap()
                        .unwrap()
                        .energy
                        .unwrap()
                        .raw(),
                    recovered
                );
            }
        } else {
            assert!(matches!(started, TurnStart::Dormant));
            assert_eq!(product.lifecycle().await.unwrap(), "Dormant");
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, 0);
            for agent in AGENTS {
                let e = product
                    .resources()
                    .resource_resident(agent)
                    .await
                    .unwrap()
                    .unwrap()
                    .energy
                    .unwrap();
                assert_eq!((e.raw(), e.held()), (raw, 0));
            }
        }
        for id in DECISIONS {
            assert_eq!(
                product.resources().execution(id).await.unwrap().is_some(),
                can_run
            );
        }
        let world = product.resources().world(WORLD).await.unwrap().unwrap();
        assert_eq!(
            (world.consumed, world.held),
            (if can_run { 14 } else { cap }, 0)
        );
        close(product, pool, dir).await;
    }
}

#[tokio::test]
async fn historical_bound_overrun_does_not_block_a_fully_settled_turn() {
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    let prepared = product.prepare_turn(TURN).await.unwrap();
    let TurnStart::Active(mut turn) = product
        .begin_turn(prepared, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("cohort should fit")
    };
    decide_with(&product, &clock, &mut turn, [7, 51]).await;
    let receipt = product
        .commit_turn_checked(&mut turn, || true)
        .await
        .unwrap();
    assert_eq!(receipt.outcome, "silent");
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        58
    );
    close(product, pool, dir).await;
}

#[tokio::test]
async fn cancellation_at_final_fence_rolls_back_normal_changes_and_is_idempotent() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    product
        .accept_resource_change("before-turn", scene_change(PLACE, SCENE), 0, 0)
        .await
        .unwrap();
    product.apply_resource_management_boundary().await.unwrap();
    let prepared = product.prepare_turn(TURN).await.unwrap();
    let TurnStart::Active(mut turn) = product
        .begin_turn(prepared, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("cohort should fit")
    };
    let late_scene = "A lantern lit up mid-turn.";
    product
        .accept_resource_change("during-turn", scene_change(PLACE, late_scene), 0, 0)
        .await
        .unwrap();
    assert_eq!(
        product.apply_resource_management_boundary().await,
        Err(Error::Conflict)
    );
    decide(&product, &clock, &mut turn).await;
    let calls = AtomicUsize::new(0);
    let receipt = product
        .commit_turn_checked(&mut turn, || calls.fetch_add(1, Ordering::SeqCst) == 0)
        .await
        .unwrap();
    assert_eq!(receipt.outcome, "interrupted");
    assert_eq!(
        product
            .commit_turn_checked(&mut turn, || false)
            .await
            .unwrap(),
        receipt
    );
    for query in [
        "SELECT count(*) FROM simulation_events",
        "SELECT count(*) FROM turn_recovery_receipts",
        "SELECT count(*) FROM experienced_turns",
        "SELECT count(*) FROM current_activities",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM publication_pending")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        14
    );
    for agent in AGENTS {
        assert_eq!(
            product
                .resources()
                .resource_resident(agent)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            40000
        );
    }
    product.apply_resource_management_boundary().await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(&pool)
        .await
        .unwrap();
    let next = "44444444-4444-4444-8444-444444444445";
    let prepared = product.prepare_turn(next).await.unwrap();
    assert!(prepared.contexts().iter().all(|context| {
        [SCENE, late_scene].into_iter().all(|scene| {
            context
                .experiences
                .iter()
                .any(|entry| matches!(entry, Experience::Public(text) if text == scene))
        })
    }));
    let requests = decision_requests_for(
        next,
        [
            "77777777-7777-4777-8777-777777777773",
            "77777777-7777-4777-8777-777777777774",
        ],
    );
    let TurnStart::Active(mut resumed) = product
        .begin_turn(prepared, requests, &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("resumed cohort should fit");
    };
    decide(&product, &clock, &mut resumed).await;
    let resumed_receipt = product
        .commit_turn_checked(&mut resumed, || true)
        .await
        .unwrap();
    assert_eq!(resumed_receipt.outcome, "silent");
    let published: Vec<(String, String)> = sqlx::query_as(
        "SELECT turn_id,json_extract(payload,'$.text') FROM simulation_events
         WHERE kind='SceneIntroduced' ORDER BY sequence",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        published,
        [
            (next.to_owned(), SCENE.to_owned()),
            (next.to_owned(), late_scene.to_owned())
        ]
    );
    close(product, pool, dir).await;
}

#[tokio::test]
async fn only_the_selected_speaker_gets_one_atomic_utterance_reservation() {
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    let other_place = "22222222-2222-4222-8222-222222222223";
    product
        .save_place(PlaceDto {
            id: other_place.into(),
            name: "Other garden".into(),
            revision: 0,
            ..product.catalog().await.unwrap().place.unwrap()
        })
        .await
        .unwrap();
    let elsewhere = "Seen only in the other garden.";
    product
        .accept_resource_change("nearby", scene_change(PLACE, SCENE), 0, 0)
        .await
        .unwrap();
    product
        .accept_resource_change("elsewhere", scene_change(other_place, elsewhere), 0, 0)
        .await
        .unwrap();
    product.apply_resource_management_boundary().await.unwrap();
    let prepared = product.prepare_turn(TURN).await.unwrap();
    let TurnStart::Active(mut turn) = product
        .begin_turn(prepared, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("cohort should fit")
    };
    decide_votes(&product, &clock, &mut turn, [7, 7], true).await;
    let context = turn.machine_mut().take_utterance().unwrap().unwrap();
    assert_eq!(context.agent_id, AGENTS[0]);
    assert!(context
        .experiences
        .iter()
        .any(|entry| matches!(entry, Experience::Public(text) if text == SCENE)));
    assert!(!context
        .experiences
        .iter()
        .any(|entry| matches!(entry, Experience::Public(text) if text == elsewhere)));
    let prepare = |id: &str, agent: &str| {
        PreparedResourceRequest::from_native_snapshot(
            id,
            Some(agent),
            Some(TURN),
            TokenPurpose::Utterance,
            ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            identity_prompt(UTTERANCE_VERSION, false),
        )
        .unwrap()
    };
    let speech = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    assert!(product
        .reserve_turn_utterance(&turn, prepare(speech, AGENTS[1]), &clock, 1000)
        .await
        .is_err());
    assert!(product
        .resources()
        .execution(speech)
        .await
        .unwrap()
        .is_none());
    let request = product
        .reserve_turn_utterance(&turn, prepare(speech, AGENTS[0]), &clock, 1000)
        .await
        .unwrap();
    assert!(product
        .reserve_turn_utterance(
            &turn,
            prepare("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab", AGENTS[0]),
            &clock,
            1000
        )
        .await
        .is_err());
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .held,
        0
    );
    product
        .resources()
        .record_send_intent(&request, &clock, 1000)
        .await
        .unwrap();
    let claim = product
        .resources()
        .claim_dispatch(
            &request,
            &identity_prompt(UTTERANCE_VERSION, false),
            &clock,
            1000,
        )
        .await
        .unwrap();
    product
        .resources()
        .record_headers(&claim, 200)
        .await
        .unwrap();
    product
        .resources()
        .record_outcome(
            &claim,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: usage(11),
            },
        )
        .await
        .unwrap();
    product.resources().settle_world(speech).await.unwrap();
    product.resources().settle_energy(speech).await.unwrap();
    turn.machine_mut()
        .finish_utterance(Ok("声".into()))
        .unwrap();
    // A late recovery write must roll back both the publication and its debit.
    sqlx::query("CREATE TRIGGER interrupt_publication BEFORE INSERT ON turn_recovery_receipts BEGIN SELECT RAISE(ABORT,'fixture'); END")
        .execute(&pool).await.unwrap();
    assert!(product
        .commit_turn_checked(&mut turn, || true)
        .await
        .is_err());
    let pending: (i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM speech_energy_debits),(SELECT count(*) FROM simulation_events WHERE kind='UtterancePublished')")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(pending, (0, 0));
    sqlx::query("DROP TRIGGER interrupt_publication")
        .execute(&pool)
        .await
        .unwrap();
    let receipt = product
        .commit_turn_checked(&mut turn, || true)
        .await
        .unwrap();
    assert_eq!(receipt.outcome, "spoken");
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        25
    );
    // Speaker has no own REST recovery, but the other maintainer benefits it.
    let before = mederium_domain::resources::energy::Energy::restore(
        mederium_domain::resources::energy::StaminaLevel::new(3).unwrap(),
        40000,
        0,
    )
    .unwrap();
    let after_publication =
        mederium_domain::resources::energy::DEFAULT_BALANCE.spend_for_speech(before, "声");
    assert_eq!(
        product
            .commit_turn_checked(&mut turn, || true)
            .await
            .unwrap(),
        receipt
    );
    let debit: (String, i64, i64, i64) = sqlx::query_as(
        "SELECT agent_id,estimated_tokens,before_raw,after_raw FROM speech_energy_debits WHERE turn_id=?",
    )
    .bind(TURN)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        debit,
        (
            AGENTS[0].to_string(),
            1,
            before.raw(),
            after_publication.raw()
        )
    );
    for (agent, raw) in AGENTS.iter().zip([after_publication.raw() + 5000, 50000]) {
        assert_eq!(
            product
                .resources()
                .resource_resident(agent)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            raw
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM simulation_events WHERE kind='UtterancePublished'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    let witnesses: Vec<String> = sqlx::query_scalar(
        "SELECT x.agent_id FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id
         WHERE e.kind='SceneIntroduced' ORDER BY x.agent_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(witnesses, AGENTS.map(str::to_owned));
    let next = product
        .prepare_turn("44444444-4444-4444-8444-444444444445")
        .await
        .unwrap();
    assert!(next.contexts().iter().all(|context| {
        context
            .experiences
            .iter()
            .filter(|entry| matches!(entry, Experience::Public(text) if text == SCENE))
            .count()
            == 1
            && !context
                .experiences
                .iter()
                .any(|entry| matches!(entry, Experience::Public(text) if text == elsewhere))
    }));
    let remaining: Vec<(String, String)> = sqlx::query_as(
        "SELECT p.place_id,q.text FROM publication_pending q JOIN publication_places p USING(sequence)"
    ).fetch_all(&pool).await.unwrap();
    assert_eq!(remaining, [(other_place.to_owned(), elsewhere.to_owned())]);
    close(product, pool, dir).await;
}

#[tokio::test]
async fn one_invalid_required_decision_fails_everyone_without_recovery_or_publication() {
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    product
        .accept_resource_change("scene", scene_change(PLACE, SCENE), 0, 0)
        .await
        .unwrap();
    product.apply_resource_management_boundary().await.unwrap();
    let preparation = product.prepare_turn(TURN).await.unwrap();
    let TurnStart::Active(mut turn) = product
        .begin_turn(preparation, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("fits")
    };
    decide_results(&product, &clock, &mut turn, [7, 7], true, true).await;
    assert_eq!(turn.machine().total_weight().unwrap(), 0);
    assert!(turn.machine_mut().take_utterance().unwrap().is_none());
    let receipt = product
        .commit_turn_checked(&mut turn, || true)
        .await
        .unwrap();
    assert_eq!(receipt.outcome, "failed");
    for query in [
        "SELECT count(*) FROM simulation_events",
        "SELECT count(*) FROM turn_recovery_receipts",
        "SELECT count(*) FROM experienced_turns",
        "SELECT count(*) FROM current_activities",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM publication_pending")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        14
    );
    for agent in AGENTS {
        assert_eq!(
            product
                .resources()
                .resource_resident(agent)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            40000
        );
    }
    close(product, pool, dir).await;
}

#[tokio::test]
async fn cancellation_while_waiting_for_the_sqlite_writer_never_publishes_the_proposal() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (product, clock, pool, dir) = fixture(1000, 40000).await;
    let prepared = product.prepare_turn(TURN).await.unwrap();
    let TurnStart::Active(mut turn) = product
        .begin_turn(prepared, decision_requests(), &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("cohort should fit")
    };
    decide(&product, &clock, &mut turn).await;
    let blocker = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let live = AtomicBool::new(true);
    let mut commit =
        Box::pin(product.commit_turn_checked(&mut turn, || live.load(Ordering::Acquire)));
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(50), &mut commit)
            .await
            .is_err()
    );
    live.store(false, Ordering::Release);
    blocker.rollback().await.unwrap();
    let receipt = commit.await.unwrap();
    assert_eq!(receipt.outcome, "interrupted");
    for query in [
        "SELECT count(*) FROM simulation_events",
        "SELECT count(*) FROM experienced_turns",
        "SELECT count(*) FROM current_activities",
        "SELECT count(*) FROM turn_recovery_receipts",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM publication_pending")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        product
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        14
    );
    for agent in AGENTS {
        assert_eq!(
            product
                .resources()
                .resource_resident(agent)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            40000
        );
    }
    assert_eq!(
        product
            .commit_turn_checked(&mut turn, || false)
            .await
            .unwrap(),
        receipt
    );
    close(product, pool, dir).await;
}
