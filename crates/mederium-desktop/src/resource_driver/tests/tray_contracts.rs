use super::{super::tray::TrayStatus, *};
use crate::{
    catalog::{PlaceDto, WorldDto},
    resident_transfer::DestinationGuard,
};

#[tokio::test]
async fn tray_uses_latest_allocated_number_for_in_progress_failed_and_silent_turns() {
    let driver = fixture().await;
    let pool = &driver.store.resources().pool;
    let catalog = driver.store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let initial = driver.tray_projection().await.unwrap();
    assert_eq!(initial.turn, None);
    assert_eq!(initial.status, TrayStatus::Paused);
    for (number, outcome) in [(1, Some("silent")), (2, Some("failed")), (3, None)] {
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES (?,?,json_object('worldId',?,'placeId',?,'private','fixture'), '[]',?)")
            .bind(format!("fixture-{number}"))
            .bind(number)
            .bind(&world.id)
            .bind(&place.id)
            .bind(outcome)
            .execute(pool)
            .await
            .unwrap();
        let projection = driver.tray_projection().await.unwrap();
        assert_eq!(projection.world_name, initial.world_name);
        assert_eq!(projection.turn, Some(number));
    }
}

#[tokio::test]
async fn stale_tray_pause_cannot_pause_a_new_start_of_the_same_world() {
    let driver = fixture().await;
    let network = Arc::new(PermitSignal::new());
    network.activate();
    driver.start_fixture(network.permit()).await.unwrap();
    for action in [ResourceControl::Pause, ResourceControl::Stop] {
        let old = driver.tray_projection().await.unwrap().pause.unwrap();
        driver.control(action, false).await.unwrap();
        driver.start_fixture(network.permit()).await.unwrap();
        assert_eq!(driver.pause_from_tray(&old).await, Ok(false));
        assert!(driver.status().await.run_intent);
    }
    let current = driver.tray_projection().await.unwrap().pause.unwrap();
    assert_eq!(driver.pause_from_tray(&current).await, Ok(true));
    assert!(!driver.status().await.run_intent);
    assert_eq!(driver.pause_from_tray(&current).await, Ok(false));
}

#[tokio::test]
async fn processing_before_allocation_and_graceful_pause_share_the_driver() {
    let driver = fixture().await;
    let network = Arc::new(PermitSignal::new());
    network.activate();
    driver.start_fixture(network.permit()).await.unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Waiting
    );
    let backend = Blocking {
        entered: Notify::new(),
        release: Notify::new(),
        pause_is_graceful: true,
    };
    let operate = async {
        backend.entered.notified().await;
        let processing = driver.tray_projection().await.unwrap();
        assert_eq!(processing.status, TrayStatus::Processing);
        assert_eq!(processing.turn, None);
        assert!(driver.tray_projection_current(&processing));
        assert_eq!(
            driver.pause_from_tray(&processing.pause.unwrap()).await,
            Ok(true)
        );
        assert_eq!(
            driver.tray_projection().await.unwrap().status,
            TrayStatus::Pausing
        );
        backend.release.notify_one();
    };
    let (outcome, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(driver.tick(&backend), operate)
    })
    .await
    .expect("gated Fake cycle completed");
    assert!(outcome.unwrap().is_some());
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Paused
    );
    assert!(driver.tick(&backend).await.unwrap().is_none());
}

#[tokio::test]
async fn stopped_work_busy_is_not_an_observation_turn_and_clock_review_is_read_only() {
    let driver = fixture().await;
    let lease = driver.lease().unwrap();
    assert!(driver.status().await.busy);
    let paused = driver.tray_projection().await.unwrap();
    assert_eq!(paused.status, TrayStatus::Paused);
    assert!(paused.pause.is_none());
    drop(lease);
    sqlx::query("UPDATE resource_clock SET review='backward' WHERE singleton=1")
        .execute(&driver.store.resources().pool)
        .await
        .unwrap();
    let view = driver.tray_projection().await.unwrap();
    assert_eq!(view.status, TrayStatus::Recovery);
    assert!(view.pause.is_none());
    let review: Option<String> = sqlx::query_scalar("SELECT review FROM resource_clock")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    assert_eq!(review.as_deref(), Some("backward"));
}

#[tokio::test]
async fn retired_world_projection_is_rejected_and_same_name_world_has_no_turns() {
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::NoWorld
    );
    let world = WorldDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "同じ名前".into(),
        markdown: "非公開マーカー".into(),
        revision: 0,
        interval_seconds: 180,
    };
    store.save_world(world.clone()).await.unwrap();
    let current = store.catalog().await.unwrap().world.unwrap();
    let place = PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: world.id.clone(),
        name: "旧場".into(),
        markdown: "private".into(),
        revision: 0,
    };
    store.save_place(place.clone()).await.unwrap();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
        VALUES ('old',12,json_object('worldId',?,'placeId',?,'private','fixture'),'[]','silent')",
    )
    .bind(&world.id)
    .bind(&place.id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let published = driver.tray_projection().await.unwrap();
    assert_eq!(published.turn, Some(1));
    driver
        .delete_world_scoped(
            &world.id,
            current.revision,
            &world.name,
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert!(!driver.tray_projection_current(&published));
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::NoWorld
    );
    store
        .save_world(WorldDto {
            id: uuid::Uuid::new_v4().to_string(),
            ..world
        })
        .await
        .unwrap();
    let next = driver.tray_projection().await.unwrap();
    assert_eq!(next.world_name, published.world_name);
    assert_eq!(next.turn, None);
}

#[tokio::test]
async fn dormant_intent_can_be_cancelled_and_shutdown_rejects_the_tray_action() {
    let driver = fixture().await;
    let network = Arc::new(PermitSignal::new());
    network.activate();
    driver.start_fixture(network.permit()).await.unwrap();
    {
        let mut state = driver.state.lock().await;
        state.run.dormant();
    }
    let dormant = driver.tray_projection().await.unwrap();
    assert_eq!(dormant.status, TrayStatus::Dormant);
    assert_eq!(
        driver.pause_from_tray(&dormant.pause.unwrap()).await,
        Ok(true)
    );
    assert!(!driver.status().await.run_intent);
    driver.start_fixture(network.permit()).await.unwrap();
    let current = driver.tray_projection().await.unwrap();
    assert!(driver.request_shutdown());
    assert!(!driver.request_shutdown());
    assert!(driver.shutdown_started());
    assert!(!driver.tray_projection_current(&current));
    assert_eq!(
        driver.pause_from_tray(&current.pause.unwrap()).await,
        Ok(false)
    );
    let shutdown = driver.tray_projection().await.unwrap();
    assert_eq!(shutdown.status, TrayStatus::Closing);
    assert!(shutdown.world_name.is_none() && shutdown.turn.is_none() && shutdown.pause.is_none());
}

#[tokio::test]
async fn tray_distinguishes_waiting_for_memory_budget_from_required_recovery() {
    let driver = fixture().await;
    let pool = &driver.store.resources().pool;
    sqlx::query(
        "INSERT INTO memory_jobs (
             id,agent_id,expected_head_revision,source_turn_count,compacted_through,
             context_json,snapshot_hash,status,failure
         )
         SELECT 'tray-memory', a.id,0,0,0,json_object(
             'prompt_revision', ?,
             'agent_revision', a.revision,
             'world_revision', w.revision,
             'place', l.data->>'markdown',
             'profile_id', a.model_profile_id,
             'profile_revision', p.revision,
             'contract_revision', (
                SELECT max(v.revision) FROM resource_token_model_versions v
                WHERE v.profile_id=a.model_profile_id
             ),
             'options', json_object('mode', (SELECT mode FROM inference_mode WHERE singleton=1))
         ), 'fixture', 'BudgetWaiting', 'MemoryBudgetWaiting'
         FROM agents a JOIN worlds w ON w.id=a.world_id
         JOIN places l ON l.world_id=w.id JOIN model_profiles p ON p.id=a.model_profile_id
         JOIN memberships m ON m.agent_id=a.id AND m.present=1 LIMIT 1",
    )
    .bind(crate::memory::h1::REVISION)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Paused
    );

    sqlx::query("UPDATE memory_jobs SET status='ResultMissing',failure='MemoryResultMissing' WHERE id='tray-memory'")
        .execute(pool).await.unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Recovery
    );

    sqlx::query("UPDATE memory_jobs SET status='BudgetWaiting',failure='MemoryBudgetWaiting',context_json=json_set(context_json,'$.agent_revision',-1) WHERE id='tray-memory'")
        .execute(pool).await.unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Recovery
    );
}

const SILENT: &str = r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":"sitting","activityKind":"NORMAL"}"#;
const LEGACY_INVALID: &str = r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":"sitting","activityKind":"REST"}"#;

struct DecisionReplies {
    replies: &'static [Option<&'static str>],
    calls: std::sync::atomic::AtomicUsize,
}

impl crate::transport::RawWire for DecisionReplies {
    fn respond(
        &self,
        endpoint: crate::transport::ModelEndpoint,
        _: &[u8],
    ) -> Result<(u16, Vec<u8>), crate::transport::TransportFailure> {
        assert_eq!(endpoint, crate::transport::ModelEndpoint::Responses);
        let index = self.calls.fetch_add(1, Ordering::AcqRel);
        self.replies[index]
            .map(|text| (200, crate::resource_fake_wire_tests::response(text, 37, 3)))
            .ok_or(crate::transport::TransportFailure::TotalTimeout)
    }
}

struct TrayDecisionCycle<'a> {
    store: &'a Arc<Generation2Store>,
    wire: Arc<DecisionReplies>,
    policy: crate::resource_turn_runner::TurnRetryPolicy,
}

impl ResourceCycleBackend for TrayDecisionCycle<'_> {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        use crate::resource_fake_wire_tests::{limits, FixedNetwork};
        let reading = clock.observed_reading().ok_or(Error::GateClosed)?;
        let now = || Ok(reading);
        let mut gateway = crate::resource_gateway::ResourceGateway::new_product(
            self.store,
            &FixedNetwork,
            &FixedNetwork,
            &now,
            limits(),
        );
        gateway.test_wire = Some(self.wire.clone());
        Box::pin(run_cycle_with_gateway(
            self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
            self.policy,
        ))
        .await
    }
}

async fn observe_fake_decisions(
    replies: &'static [Option<&'static str>],
    policy: crate::resource_turn_runner::TurnRetryPolicy,
    turns: u64,
    last_outcome: &str,
) -> Arc<ResourceDriver<Time, Random>> {
    let (store, network, _) = crate::resource_binding::tests::assessed_fixture_with_interface(
        Generation2Store::memory().await.unwrap(),
        Some(7),
    )
    .await;
    let store = Arc::new(store);
    let world = store.catalog().await.unwrap().world.unwrap();
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let wire = Arc::new(DecisionReplies {
        replies,
        calls: std::sync::atomic::AtomicUsize::new(0),
    });
    let cycle = TrayDecisionCycle {
        store: &store,
        wire: wire.clone(),
        policy,
    };
    driver.start_fixture(network.permit()).await.unwrap();
    for turn in 0..turns {
        driver.time.0.store(
            turn * u64::from(world.interval_seconds) * 1000,
            Ordering::Release,
        );
        let outcome = Box::pin(driver.tick(&cycle)).await.unwrap();
        let expected = if turn + 1 == turns {
            last_outcome
        } else {
            "silent"
        };
        assert!(
            matches!(outcome, Some(ResourceTurnOutcome::Completed { ref receipt, .. }) if receipt.outcome == expected),
            "{outcome:?}"
        );
    }
    assert_eq!(wire.calls.load(Ordering::Acquire), replies.len());
    driver.control(ResourceControl::Stop, false).await.unwrap();
    assert!(!driver.status().await.run_intent);
    driver
}

#[tokio::test]
async fn tray_requires_recovery_when_only_the_observation_retry_has_unknown_usage() {
    use crate::resource_turn_runner::TurnRetryPolicy::Observation;

    let driver = observe_fake_decisions(&[Some("{}"), None], Observation, 1, "failed").await;
    let (original, retry): (String, String) =
        sqlx::query_as("SELECT root_execution_id,execution_id FROM observation_generation_retries")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
    let accounting = driver
        .store
        .player_snapshot()
        .await
        .unwrap()
        .accounting_executions;
    let original = accounting
        .iter()
        .find(|row| row.execution_id == original)
        .unwrap();
    let retry = accounting
        .iter()
        .find(|row| row.execution_id == retry)
        .unwrap();
    assert_eq!(
        (original.status, original.total.as_deref()),
        ("Known", Some("40"))
    );
    assert_eq!((retry.status, retry.total.as_deref()), ("Unknown", None));
    let tray = driver.tray_projection().await.unwrap();
    assert_eq!(tray.turn, Some(1));
    assert_eq!(tray.status, TrayStatus::Recovery);
    assert!(tray.pause.is_none());

    let catalog = driver.store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let mut place = catalog.place.unwrap();
    let original_scope = DestinationGuard {
        world_id: world.id.clone(),
        world_revision: world.revision,
        place_id: place.id.clone(),
        place_revision: place.revision,
    };
    let another = PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: world.id.clone(),
        name: "他の場".into(),
        markdown: "他の場".into(),
        revision: 0,
    };
    driver.store.save_place(another.clone()).await.unwrap();
    driver
        .select_observation_scope(
            &DestinationGuard {
                place_id: another.id,
                place_revision: 1,
                ..original_scope.clone()
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert!(!driver.tray_projection_current(&tray));
    let other = driver.tray_projection().await.unwrap();
    assert_eq!(other.place_name.as_deref(), Some("他の場"));
    assert_eq!((other.turn, other.status), (None, TrayStatus::Stopped));
    driver
        .select_observation_scope(&original_scope, &driver.operation_context())
        .await
        .unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Recovery
    );

    place.markdown = "同じ世界の場の改訂".into();
    driver.store.save_place(place.clone()).await.unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Recovery
    );
    assert_eq!(
        driver
            .delete_world_scoped(
                &world.id,
                world.revision,
                &world.name,
                &driver.operation_context()
            )
            .await,
        Err(Error::AccountingReviewRequired)
    );

    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
         VALUES ('later-fixture-turn',2,json_object('worldId',?,'placeId',?),'[]','silent')",
    )
    .bind(&world.id)
    .bind(&place.id)
    .execute(&driver.store.resources().pool)
    .await
    .unwrap();
    let latest = driver.tray_projection().await.unwrap();
    assert_eq!((latest.turn, latest.status), (Some(2), TrayStatus::Stopped));
    let later_accounting = driver
        .store
        .player_snapshot()
        .await
        .unwrap()
        .accounting_executions;
    let retry_after_reads = later_accounting
        .iter()
        .find(|row| row.execution_id == retry.execution_id)
        .unwrap();
    assert_eq!(
        (retry_after_reads.status, retry_after_reads.usage_revision),
        ("Unknown", retry.usage_revision)
    );
}

#[tokio::test]
async fn tray_preserves_recovery_for_initial_and_legacy_correction_unknown_usage() {
    use crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections;

    let initial = observe_fake_decisions(&[None], LimitedDecisionCorrections, 1, "failed").await;
    assert_eq!(
        initial.tray_projection().await.unwrap().status,
        TrayStatus::Recovery
    );

    let corrected = observe_fake_decisions(
        &[Some(SILENT), Some(LEGACY_INVALID), None],
        LimitedDecisionCorrections,
        2,
        "failed",
    )
    .await;
    let correction: String =
        sqlx::query_scalar("SELECT execution_id FROM resource_decision_corrections")
            .fetch_one(&corrected.store.resources().pool)
            .await
            .unwrap();
    let accounting = corrected
        .store
        .player_snapshot()
        .await
        .unwrap()
        .accounting_executions;
    assert!(accounting
        .iter()
        .any(|row| row.execution_id == correction && row.status == "Unknown"));
    assert_eq!(
        corrected.tray_projection().await.unwrap().status,
        TrayStatus::Recovery
    );
}

#[tokio::test]
async fn tray_stays_stopped_after_a_normal_successful_retry() {
    use crate::resource_turn_runner::TurnRetryPolicy::Observation;

    let driver =
        observe_fake_decisions(&[Some("{}"), Some(SILENT)], Observation, 1, "silent").await;
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Stopped
    );
}
