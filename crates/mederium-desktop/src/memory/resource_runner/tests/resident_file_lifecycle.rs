use super::*;
use crate::{
    catalog::{AgentDto, PlaceDto, WorldDto},
    resident_portability::{decode_remembered, encode_captured_remembered, files, Passphrase},
    resident_transfer::{DestinationGuard, PackageCopy, SourceGuard},
    resource_driver::{ResourceControl, ResourceDriver},
    resource_fake_wire_tests::{limits, response, FixedNetwork},
    resource_gateway::ResourceGateway,
    resource_management::ResourceChange,
    resource_turn_runner::{run_resource_turn, ResourceTurnOutcome},
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use mederium_engine::{Clock, RandomSource};
use serde_json::json;
use std::sync::Mutex;
use uuid::Uuid;

const OLD_HEAD: &str = "A-ONLY-RETAINED-H1 private reflection";
const OLD_RECENT: &str = "A-ONLY-RECENT private reflection";
const NEW_REFLECTION: &str = "B-NEW-OWN private reflection";
const OTHER_SOUL: &str = "B-OTHER-SOUL";
const OTHER_REFLECTION: &str = "B-OTHER-OWN private reflection";
const OTHER_UTTERANCE: &str = "庭の花が咲きました。";

fn contains_source_memory(input: &str) -> bool {
    input.contains(OLD_HEAD) || input.contains(OLD_RECENT)
}

fn id() -> String {
    Uuid::new_v4().to_string()
}

struct FixtureClock;
impl Clock for FixtureClock {
    fn monotonic_millis(&self) -> u64 {
        0
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1)
    }
}
struct FixtureRandom;
impl RandomSource for FixtureRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        Ok(u64::MAX)
    }
}

#[derive(Default)]
struct TurnWire {
    decisions: Mutex<Vec<String>>,
    utterances: Mutex<Vec<String>>,
}
impl RawWire for TurnWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        match endpoint {
            ModelEndpoint::ResponseInputTokens => Ok((
                200,
                br#"{"object":"response.input_tokens","input_tokens":37}"#.to_vec(),
            )),
            ModelEndpoint::Responses => {
                let body = String::from_utf8(body.to_vec()).unwrap();
                let value: serde_json::Value = serde_json::from_str(&body).unwrap();
                let context: serde_json::Value =
                    serde_json::from_str(value["input"][1]["content"].as_str().unwrap()).unwrap();
                if context["ownDecision"].is_object() {
                    self.utterances.lock().unwrap().push(body);
                    return Ok((200, response(OTHER_UTTERANCE, 37, 3)));
                }
                let other = body.contains(OTHER_SOUL);
                self.decisions.lock().unwrap().push(body);
                let decision = json!({
                    "wantsToSpeak": other,
                    "speakingDesire": if other { 70 } else { 0 },
                    "reason": if other { OTHER_REFLECTION } else { NEW_REFLECTION },
                    "currentActivity": null, "activityKind": null
                });
                Ok((200, response(&decision.to_string(), 37, 3)))
            }
            other => panic!("unexpected end-to-end fixture endpoint {other:?}"),
        }
    }
}

struct ObservedH1<'a, 'store> {
    network: &'a mut FakeNetwork<'store>,
    inputs: Vec<String>,
}
impl MemoryNetwork for ObservedH1<'_, '_> {
    fn clock(&self) -> &ResourceClockSession {
        self.network.clock()
    }
    fn utc(&self) -> i64 {
        self.network.utc()
    }
    async fn count(
        &mut self,
        draft: &NativeResourceDraft,
    ) -> Result<CountedResourceInput, MemoryWorkError> {
        self.network.count(draft).await
    }
    async fn generate(
        &mut self,
        attempt: &crate::memory::ResourceMemoryWaveAttempt,
    ) -> Result<String, MemoryWorkError> {
        self.inputs
            .push(String::from_utf8(attempt.draft.payload().generation_body().to_vec()).unwrap());
        self.network.generate(attempt).await
    }
}

fn scope(world: &WorldDto, place: &PlaceDto) -> DestinationGuard {
    DestinationGuard {
        world_id: world.id.clone(),
        world_revision: world.revision,
        place_id: place.id.clone(),
        place_revision: place.revision,
    }
}

async fn fixture_experience(
    store: &Generation2Store,
    scope: &DestinationGuard,
    resident: &str,
    position: i64,
    text: &str,
) -> Uuid {
    let turn = Uuid::new_v4();
    let event = Uuid::new_v4();
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,?,'[]','silent')")
        .bind(turn.to_string()).bind(position)
        .bind(json!({"worldId": scope.world_id, "placeId": scope.place_id}).to_string())
        .execute(pool).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(resident)
        .bind(turn.to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Self','SpeakingIntentDeclared',?)")
        .bind(event.to_string()).bind(turn.to_string()).bind(resident)
        .bind(json!({"wantsToSpeak":false,"reason":text}).to_string()).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(resident)
        .bind(event.to_string())
        .execute(pool)
        .await
        .unwrap();
    event
}

async fn commit_h1(
    store: &Arc<Generation2Store>,
    network: &mut impl MemoryNetwork,
    signal: &Arc<PermitSignal>,
    resident: &str,
    compact_through: Option<i64>,
) -> i64 {
    let job = store
        .begin_memory_job_with_compaction(
            &id(),
            resident,
            compact_through.is_some(),
            compact_through,
        )
        .await
        .unwrap()
        .expect("the resident must have work eligible for H1");
    assert!(job.is_h1());
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_sender, cancel) = tokio::sync::watch::channel(false);
    let outcome = run_with_network(
        store,
        network,
        &[job.id],
        signal.permit(),
        &flight.permit(),
        cancel,
    )
    .await
    .unwrap();
    assert!(
        matches!(outcome, ResourceMemoryBatchOutcome::Committed),
        "{outcome:?}"
    );
    store
        .native_catalog()
        .memory_head(resident)
        .await
        .unwrap()
        .compacted_through
}

fn memory_network(store: &Generation2Store, clock: ResourceClockSession) -> FakeNetwork<'_> {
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

async fn fresh_clock(store: &Generation2Store) -> ResourceClockSession {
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
    clock
}

async fn observed_turn(
    store: &Generation2Store,
    clock: &mut ResourceClockSession,
    signal: &Arc<PermitSignal>,
    wire: Arc<TurnWire>,
) {
    let observed = || {
        Ok(ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        })
    };
    let mut gateway =
        ResourceGateway::new(store, &FixedNetwork, &FixedNetwork, &observed, limits());
    gateway.test_wire = Some(wire);
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_sender, cancel) = tokio::sync::watch::channel(false);
    let outcome = run_resource_turn(
        store,
        &gateway,
        signal.permit(),
        &flight.permit(),
        clock,
        &mut FixtureRandom,
        cancel,
    )
    .await
    .unwrap();
    assert!(
        matches!(&outcome, ResourceTurnOutcome::Completed { receipt, failure: None } if receipt.outcome == "spoken"),
        "{outcome:?}"
    );
}

async fn allow_fixture_route(store: &Generation2Store) {
    let connection = store.catalog().await.unwrap().connections.remove(0);
    let route = RouteSnapshot::new(
        &connection.url,
        &["8.8.8.8:443".parse().unwrap()],
        "offline-network",
        Some(7),
    )
    .unwrap();
    let service = RouteConsentService::new();
    let review = service
        .review(
            store.native_catalog(),
            &connection.id,
            connection.revision,
            &route,
            2,
        )
        .await
        .unwrap();
    service
        .approve_generation2(
            store,
            &id(),
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            3,
        )
        .await
        .unwrap();
}

async fn select_receiving_world(
    driver: &ResourceDriver<FixtureClock, FixtureRandom>,
) -> DestinationGuard {
    let store = driver.store();
    let mut world = store.catalog().await.unwrap().world.unwrap();
    world.id = id();
    world.name = "受入先 B".into();
    world.revision = 0;
    let place = PlaceDto {
        id: id(),
        world_id: world.id.clone(),
        name: "B の庭".into(),
        markdown: "B の公開定義".into(),
        revision: 0,
    };
    driver
        .create_observation_world(world.clone(), place.clone(), &driver.operation_context())
        .await
        .unwrap();
    driver
        .select_observation_scope(
            &DestinationGuard {
                world_id: world.id.clone(),
                world_revision: 1,
                place_id: place.id,
                place_revision: 1,
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    store
        .resources()
        .configure(
            &id(),
            &world.id,
            0,
            WorldConfiguration {
                policy: Policy::capped(100_000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let selected = store.catalog().await.unwrap();
    scope(&selected.world.unwrap(), &selected.place.unwrap())
}

async fn invite(driver: &ResourceDriver<FixtureClock, FixtureRandom>, resident: &str) {
    driver
        .accept_change(
            &id(),
            ResourceChange::Member {
                agent_id: resident.into(),
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
}

async fn balance(store: &Generation2Store, world: &str) -> i64 {
    store
        .resources()
        .world(world)
        .await
        .unwrap()
        .unwrap()
        .consumed
}

#[tokio::test]
async fn protected_copy_lives_through_turns_both_h1_paths_restart_and_source_deletion() {
    let (source, a_signal, _) = crate::resource_binding::tests::assessed_fixture().await;
    let source = Arc::new(source);
    let source_driver = ResourceDriver::new(source.clone(), FixtureClock, FixtureRandom)
        .await
        .unwrap();
    let a_catalog = source.catalog().await.unwrap();
    let original = a_catalog.agents[0].clone();
    let a_world = a_catalog.world.unwrap();
    let a_target = scope(&a_world, &a_catalog.place.unwrap());
    invite(&source_driver, &original.id).await;
    source_driver
        .start_fixture(a_signal.permit())
        .await
        .unwrap();
    let original_event = fixture_experience(&source, &a_target, &original.id, 1001, OLD_HEAD).await;
    let mut a_network = memory_network(&source, fresh_clock(&source).await);
    assert_eq!(
        commit_h1(&source, &mut a_network, &a_signal, &original.id, Some(1001)).await,
        1001
    );
    let recent_event = fixture_experience(&source, &a_target, &original.id, 1002, OLD_RECENT).await;
    source_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let a_capture = source_driver
        .capture_remembered(
            &SourceGuard {
                scope: a_target.clone(),
                resident_id: original.id.clone(),
                resident_revision: original.revision,
            },
            &source_driver.operation_context(),
        )
        .await
        .unwrap();
    assert!(a_capture.resident.memory.canonical.contains(OLD_HEAD));
    assert_eq!(
        a_capture.resident.memory.blocks[0].events[0].event_id,
        original_event
    );
    let passphrase = || {
        Passphrase::new(zeroize::Zeroizing::new(
            "連結合成試験でだけ使う合言葉です".into(),
        ))
        .unwrap()
    };
    let path = tempfile::tempdir().unwrap();
    let file = path.path().join("copy.mederium-resident.age");
    let bytes = encode_captured_remembered(Uuid::new_v4(), &a_capture, passphrase()).unwrap();
    assert!(files::publish(Some(&file), &bytes).unwrap());

    // Hold a real admitted A execution between dispatch and its simulated response.
    let pending = AgentDto {
        id: id(),
        name: "A の評価待ち".into(),
        revision: 0,
        ..original
    };
    source.save_agent(pending.clone()).await.unwrap();
    let draft = source
        .prepare_initial_stamina_draft(&pending.id, a_signal.permit())
        .await
        .unwrap();
    let world_revision = source
        .resources()
        .world(&a_world.id)
        .await
        .unwrap()
        .unwrap()
        .revision;
    let reservation = source
        .resources()
        .begin_stamina(
            draft.postpaid_stamina_preparation(world_revision).unwrap(),
            &a_network.clock,
            1000,
        )
        .await
        .unwrap();
    source
        .resources()
        .record_send_intent(&reservation, &a_network.clock, 1000)
        .await
        .unwrap();
    let claim = source
        .resources()
        .claim_dispatch(&reservation, draft.identity(), &a_network.clock, 1000)
        .await
        .unwrap();
    let a_before = balance(&source, &a_world.id).await;

    let b_root = tempfile::tempdir().unwrap();
    let (receiving, b_signal, b_clock) = crate::resource_binding::tests::assessed_fixture_on(
        Generation2Store::open(b_root.path()).await.unwrap(),
    )
    .await;
    let receiving = Arc::new(receiving);
    let driver = ResourceDriver::new(receiving.clone(), FixtureClock, FixtureRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    allow_fixture_route(&receiving).await;
    let original_b = receiving.catalog().await.unwrap().agents[0].clone();
    let b_target = select_receiving_world(&driver).await;
    assert_ne!(b_target.world_id, a_target.world_id);
    let other = AgentDto {
        id: id(),
        world_id: b_target.world_id.clone(),
        name: "B の別住人".into(),
        markdown: OTHER_SOUL.into(),
        revision: 0,
        ..original_b.clone()
    };
    receiving.save_agent(other.clone()).await.unwrap();
    crate::resource_binding::tests::assess_registered_fixture(
        &receiving, &other.id, &b_signal, &b_clock,
    )
    .await;

    let wire_file = decode_remembered(
        &files::read_selected(&file, files::FileKind::Memory).unwrap(),
        passphrase(),
    )
    .unwrap();
    let b_before = balance(&receiving, &b_target.world_id).await;
    let receipt = driver
        .accept_remembered_package(
            Uuid::new_v4(),
            &wire_file.package,
            &b_target,
            PackageCopy::Existing,
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert_eq!(balance(&receiving, &b_target.world_id).await, b_before);
    let resident = &receipt.resident_id;
    let mut copied = receiving
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|item| item.id == *resident)
        .unwrap();
    assert!(copied.model_profile_id.is_none());
    copied.model_profile_id = original_b.model_profile_id;
    driver
        .accept_change(&id(), ResourceChange::Agent(copied), 1, 1)
        .await
        .unwrap();
    invite(&driver, resident).await;
    invite(&driver, &other.id).await;
    driver.start_fixture(b_signal.permit()).await.unwrap();

    let mut b_network = memory_network(&receiving, fresh_clock(&receiving).await);
    let wire = Arc::new(TurnWire::default());
    observed_turn(&receiving, &mut b_network.clock, &b_signal, wire.clone()).await;
    {
        let calls = wire.decisions.lock().unwrap();
        assert_eq!(calls.len(), 2);
        let unrelated = calls
            .iter()
            .find(|input| input.contains(OTHER_SOUL))
            .unwrap();
        assert!(!contains_source_memory(unrelated));
        let own = calls
            .iter()
            .find(|input| !input.contains(OTHER_SOUL))
            .unwrap();
        assert!(own.contains(OLD_RECENT) && own.contains(OLD_HEAD));
        let utterances = wire.utterances.lock().unwrap();
        assert_eq!(utterances.len(), 1);
        assert!(utterances[0].contains(OTHER_SOUL));
        assert!(!contains_source_memory(&utterances[0]));
    }
    let memory = receiving
        .native_catalog()
        .active_memory(resident)
        .await
        .unwrap();
    assert_eq!(
        memory
            .experience_turn_ends
            .iter()
            .map(|entry| entry.0)
            .collect::<Vec<_>>(),
        [1002, 1003]
    );
    let public_view = serde_json::to_string(&receiving.player_snapshot().await.unwrap()).unwrap();
    assert!(public_view.contains(OTHER_UTTERANCE));
    assert!(!contains_source_memory(&public_view));
    crate::resource_binding::tests::set_test_short_capacity(&receiving, resident, 1).await;
    assert_eq!(
        commit_h1(&receiving, &mut b_network, &b_signal, resident, None).await,
        1003
    );
    crate::resource_binding::tests::set_test_short_capacity(&receiving, resident, 12_000).await;
    observed_turn(&receiving, &mut b_network.clock, &b_signal, wire).await;
    assert_eq!(
        commit_h1(&receiving, &mut b_network, &b_signal, resident, Some(1004)).await,
        1004
    );
    assert_eq!(b_network.generated, 2);
    crate::resource_binding::tests::set_test_short_capacity(&receiving, &other.id, 1).await;
    let mut other_h1 = ObservedH1 {
        network: &mut b_network,
        inputs: Vec::new(),
    };
    assert_eq!(
        commit_h1(&receiving, &mut other_h1, &b_signal, &other.id, None).await,
        2
    );
    assert_eq!(other_h1.inputs.len(), 1);
    assert!(other_h1.inputs[0].contains(OTHER_REFLECTION));
    assert!(!contains_source_memory(&other_h1.inputs[0]));
    let b_after = balance(&receiving, &b_target.world_id).await;
    assert!(b_after > b_before);
    assert_eq!(balance(&source, &a_world.id).await, a_before);
    assert!(receiving
        .resources()
        .world(&a_world.id)
        .await
        .unwrap()
        .is_some());
    assert_eq!(balance(&receiving, &a_world.id).await, 0);

    source
        .resources()
        .record_headers(&claim, 200)
        .await
        .unwrap();
    let usage = NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(37), Some(3), None, None, Some(40)).unwrap()),
        None,
        None,
    )
    .unwrap();
    source
        .resources()
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            ResourceUsage::Normalized(usage),
            Some(r#"{"staminaLevel":3,"reason":"遅延した合成評価"}"#),
            &[],
        )
        .await
        .unwrap();
    source
        .resources()
        .finish_stamina(draft.generation_id())
        .await
        .unwrap();
    for _ in 0..2 {
        source
            .resources()
            .settle_world(draft.generation_id())
            .await
            .unwrap();
    }
    assert_eq!(balance(&source, &a_world.id).await, a_before + 40);
    assert_eq!(balance(&receiving, &b_target.world_id).await, b_after);

    driver.control(ResourceControl::Stop, false).await.unwrap();
    drop(b_network);
    drop(driver);
    Arc::try_unwrap(receiving).ok().unwrap().close().await;
    source_driver
        .delete_world_scoped(
            &a_world.id,
            a_world.revision,
            &a_world.name,
            &source_driver.operation_context(),
        )
        .await
        .unwrap();
    assert!(source.catalog().await.unwrap().agents.is_empty());
    let reopened = Arc::new(Generation2Store::open(b_root.path()).await.unwrap());
    let driver = ResourceDriver::new(reopened.clone(), FixtureClock, FixtureRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let agent = reopened
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|item| item.id == *resident)
        .unwrap();
    let recopy = driver
        .capture_remembered(
            &SourceGuard {
                scope: b_target.clone(),
                resident_id: resident.clone(),
                resident_revision: agent.revision,
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert_eq!(recopy.resident.memory.compacted_through, 1004);
    assert_eq!(
        recopy
            .resident
            .memory
            .blocks
            .iter()
            .map(|item| item.position)
            .collect::<Vec<_>>(),
        [1001, 1002, 1003, 1004]
    );
    assert_eq!(
        recopy.resident.memory.blocks[0].events[0].event_id,
        original_event
    );
    assert_eq!(
        recopy.resident.memory.blocks[1].events[0].event_id,
        recent_event
    );
    for block in &recopy.resident.memory.blocks[..2] {
        assert_eq!(block.origin.store_id, a_capture.origin.store_id);
    }
    assert_eq!(
        recopy.resident.memory.blocks[2].origin.world_id.to_string(),
        b_target.world_id
    );
    assert!(recopy.resident.memory.canonical.contains(OLD_HEAD));
    assert!(recopy.resident.memory.canonical.contains(NEW_REFLECTION));
    assert_eq!(balance(&reopened, &b_target.world_id).await, b_after);
    drop(driver);
    Arc::try_unwrap(reopened).ok().unwrap().close().await;
}
