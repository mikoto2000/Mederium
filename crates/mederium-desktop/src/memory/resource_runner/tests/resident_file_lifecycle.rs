use super::*;
use crate::{
    catalog::{AgentDto, PlaceDto, WorldDto},
    resident_portability::{decode_remembered, encode_captured_remembered, files},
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
async fn world_set_memory_h1_commits_reexports_and_fences_legacy_transfer() {
    use crate::{
        generation2::world_set_storage::{initial_memory_tests::accept_fixture, Scope},
        resident_portability::initial_memory as portable_memory,
        resident_transfer::LocalTransferKind,
        world_set::{native::WorldSetFiles, v3},
    };

    for retain_initial in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let (store, signal, clock) = crate::resource_binding::tests::assessed_fixture_on(
            Generation2Store::open(root.path()).await.unwrap(),
        )
        .await;
        let store = Arc::new(store);
        let driver = ResourceDriver::new(store.clone(), FixtureClock, FixtureRandom)
            .await
            .unwrap();
        driver.control(ResourceControl::Stop, false).await.unwrap();
        allow_fixture_route(&store).await;
        let fixture = store.catalog().await.unwrap();
        let model = fixture.agents[0].model_profile_id.clone();
        let old_scope = scope(&fixture.world.unwrap(), &fixture.place.unwrap());
        let to_scope = |scope: &DestinationGuard| Scope {
            world_id: scope.world_id.clone(),
            world_revision: scope.world_revision,
            place_id: scope.place_id.clone(),
            place_revision: scope.place_revision,
        };
        let seed = format!("[E001] 合成の初期本文 ✳\r\n{}", "合成の記録".repeat(90));
        let (receipt, imported) = accept_fixture(&store, Some(&to_scope(&old_scope)), &seed).await;
        let resident = imported.origin().resident_id();
        let destination = DestinationGuard {
            world_id: receipt.world_id,
            world_revision: 1,
            place_id: receipt.place_id,
            place_revision: 1,
        };
        driver
            .select_observation_scope(&destination, &driver.operation_context())
            .await
            .unwrap();
        store
            .resources()
            .configure(
                &id(),
                &destination.world_id,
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
        let mut owner = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|agent| agent.id == resident)
            .unwrap();
        owner.model_profile_id = model;
        driver
            .accept_change(&id(), ResourceChange::Agent(owner), 1, 1)
            .await
            .unwrap();
        crate::resource_binding::tests::assess_registered_fixture(
            &store, resident, &signal, &clock,
        )
        .await;
        let owner_guard = SourceGuard {
            scope: destination.clone(),
            resident_id: resident.into(),
            resident_revision: store
                .catalog()
                .await
                .unwrap()
                .agents
                .into_iter()
                .find(|agent| agent.id == resident)
                .unwrap()
                .revision,
        };
        let mut before_h1 = driver
            .capture_resident_with_initial(&owner_guard, &driver.operation_context())
            .await
            .unwrap();
        let bytes = portable_memory::encode(Uuid::new_v4(), &before_h1).unwrap();
        let decoded = portable_memory::decode(&bytes).unwrap();
        assert_eq!(decoded.body().unwrap(), seed);
        assert_eq!(decoded.base().resident.memory.high_water, 0);
        assert!(decoded.base().resident.memory.blocks.is_empty());
        // A seed can be the only retained block after H1 compacts real turns.
        before_h1.base.resident.memory.compacted_through = 2;
        before_h1.base.resident.memory.high_water = 2;
        let seed_only = portable_memory::encode(Uuid::new_v4(), &before_h1).unwrap();
        let seed_only = portable_memory::decode(&seed_only).unwrap();
        let experience = &seed_only.base().resident.memory;
        assert_eq!(experience.compacted_through, 2);
        assert!(experience.blocks.is_empty());
        assert!(experience.recent.is_empty());
        assert_eq!(seed_only.body().unwrap(), seed);
        let assessed_capacity: (i64, i64) = sqlx::query_as(
            "SELECT short_capacity,long_capacity FROM resident_memory_traits WHERE agent_id=?",
        )
        .bind(resident)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        invite(&driver, resident).await;
        driver.start_fixture(signal.permit()).await.unwrap();
        assert!(matches!(
            driver
                .capture_resident_with_initial(&owner_guard, &driver.operation_context())
                .await,
            Err(Error::GateClosed)
        ));
        fixture_experience(&store, &destination, resident, 1001, NEW_REFLECTION).await;
        assert!(matches!(
            store
                .begin_legacy_memory_job_fixture("legacy-seed-fence", resident, false)
                .await,
            Err(Error::GateClosed)
        ));
        crate::resource_binding::tests::set_test_short_capacity(&store, resident, 1).await;
        if !retain_initial {
            sqlx::query("UPDATE resident_memory_traits SET long_capacity=60 WHERE agent_id=?")
                .bind(resident)
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        let mut inner = memory_network(&store, fresh_clock(&store).await);
        let mut network = ObservedH1 {
            network: &mut inner,
            inputs: Vec::new(),
        };
        let before = store.native_catalog().memory_head(resident).await.unwrap();
        assert_eq!(before.summary, seed);
        commit_h1(&store, &mut network, &signal, resident, None).await;
        assert_eq!(network.inputs.len(), 1);
        assert!(network.inputs[0].contains("合成の初期本文"));
        let first = store.native_catalog().memory_head(resident).await.unwrap();
        assert_eq!(first.revision, before.revision + 1);
        assert!(first.summary.contains(NEW_REFLECTION));
        assert_eq!(first.summary.contains(&seed), retain_initial);
        let (completed_job, output_step): (String, String) = sqlx::query_as(
            "SELECT j.id,s.id FROM memory_jobs j JOIN memory_steps s ON s.job_id=j.id
             WHERE j.agent_id=? AND j.status='Committed' AND s.status='Accepted'",
        )
        .bind(resident)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert!(store
            .native_catalog()
            .commit_memory_head(&completed_job, 1, &output_step)
            .await
            .is_err());
        assert_eq!(
            store
                .native_catalog()
                .memory_head(resident)
                .await
                .unwrap()
                .summary,
            first.summary
        );

        fixture_experience(&store, &destination, resident, 1002, "固有の新しい合成経験").await;
        commit_h1(&store, &mut network, &signal, resident, None).await;
        assert_eq!(network.inputs.len(), 2);
        assert_eq!(network.inputs[1].contains("合成の初期本文"), retain_initial);
        let committed = store.native_catalog().memory_head(resident).await.unwrap();
        assert_eq!(committed.revision, before.revision + 2);
        assert_eq!(committed.summary.contains(&seed), retain_initial);

        driver.control(ResourceControl::Stop, false).await.unwrap();
        // The forced H1 pressure used smaller fixture capacities. Exercise the
        // legacy wire and transfer contracts with the original assessed values.
        sqlx::query(
            "UPDATE resident_memory_traits SET short_capacity=?,long_capacity=? WHERE agent_id=?",
        )
        .bind(assessed_capacity.0)
        .bind(assessed_capacity.1)
        .bind(resident)
        .execute(&store.resources().pool)
        .await
        .unwrap();
        drop(network);
        drop(inner);
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
        let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
        let persisted = store.native_catalog().memory_head(resident).await.unwrap();
        assert_eq!(
            (persisted.revision, persisted.compacted_through),
            (committed.revision, committed.compacted_through)
        );
        assert_eq!(persisted.summary, committed.summary);
        assert_eq!(
            store
                .native_catalog()
                .active_memory(resident)
                .await
                .unwrap()
                .summary
                .contains(&seed),
            retain_initial
        );
        let driver = ResourceDriver::new(store.clone(), FixtureClock, FixtureRandom)
            .await
            .unwrap();
        let catalog = store.catalog().await.unwrap();
        let current = scope(
            catalog.world.as_ref().unwrap(),
            catalog.place.as_ref().unwrap(),
        );
        let native = WorldSetFiles::new(driver.clone());
        let roster = native
            .preview_export(driver.operation_context())
            .await
            .unwrap();
        let roster_json = serde_json::to_value(&roster).unwrap();
        let target = roster_json["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["kind"] == "resident" && item["hasMemory"] == true)
            .unwrap()["key"]
            .as_str()
            .unwrap()
            .to_owned();
        let selection = v3::Selection {
            definitions: [target.clone()].into(),
            memory: [target].into(),
        };
        let review = native
            .review(roster.id, selection.clone(), false, true)
            .await
            .unwrap();
        assert!(!serde_json::to_value(&review)
            .unwrap()
            .to_string()
            .contains(NEW_REFLECTION));
        let path = root.path().join("confirmed-current.zip");
        assert!(native
            .export(review.id, async { Ok(Some(path.clone())) })
            .await
            .unwrap());
        let roundtrip = v3::decode(&std::fs::read(&path).unwrap()).unwrap();
        let memory = roundtrip.package.residents[0].2.as_ref().unwrap();
        let body = if let Some(initial) = &memory.initial {
            initial
                .compose(
                    &memory.experience,
                    roundtrip.package.residents[0]
                        .0
                        .profile
                        .long_capacity()
                        .unwrap(),
                )
                .unwrap()
                .0
        } else {
            memory.experience.canonical.clone()
        };
        assert_eq!(body, committed.summary);
        assert_eq!(body.contains(&seed), retain_initial);
        assert_eq!(
            memory.experience.compacted_through,
            committed.compacted_through
        );
        assert!(!memory.experience.blocks.is_empty() || retain_initial);

        let preview = native
            .preview_import(driver.operation_context(), async { Ok(Some(path)) })
            .await
            .unwrap()
            .unwrap();
        let review = native
            .review(preview.id, selection, false, false)
            .await
            .unwrap();
        let receipt = native.accept(review.id).await.unwrap();
        let imported_id = &receipt.items[0].id;
        let head = store
            .native_catalog()
            .memory_head(imported_id)
            .await
            .unwrap();
        assert_eq!(head.summary, committed.summary);
        assert_eq!(head.compacted_through, committed.compacted_through);
        let cursor: i64 =
            sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
                .bind(imported_id)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        assert_eq!(cursor, memory.experience.high_water);

        use crate::generation2::MembershipChange;
        let context = driver.operation_context();
        driver
            .change_resident_membership(
                Uuid::new_v4(),
                imported_id,
                1,
                &MembershipChange::World {
                    world_id: current.world_id.clone(),
                    world_revision: current.world_revision,
                },
                &context,
            )
            .await
            .unwrap();
        driver
            .change_resident_membership(
                Uuid::new_v4(),
                imported_id,
                2,
                &MembershipChange::Place {
                    destination: current.clone(),
                },
                &context,
            )
            .await
            .unwrap();
        let mut new_owner = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|agent| &agent.id == imported_id)
            .unwrap();
        let new_revision = new_owner.revision;
        new_owner.model_profile_id = catalog
            .agents
            .iter()
            .find(|agent| agent.id == resident)
            .unwrap()
            .model_profile_id
            .clone();
        driver
            .accept_change(
                &id(),
                ResourceChange::Agent(new_owner),
                new_revision,
                new_revision,
            )
            .await
            .unwrap();
        // Placement is the participation intent: the placed resident is
        // present without a separate invitation.
        let placed: (bool, i64) = sqlx::query_as(
            "SELECT present,revision FROM memberships WHERE agent_id=?",
        )
        .bind(imported_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert!(placed.0);
        driver.start_fixture(signal.permit()).await.unwrap();
        let next_event =
            fixture_experience(&store, &current, imported_id, 1300, "v3 受入後の合成経験").await;
        let position: i64 = sqlx::query_scalar(
            "SELECT p.position FROM resident_memory_positions p JOIN simulation_events e ON e.turn_id=p.turn_id
             WHERE p.agent_id=? AND e.id=?",
        ).bind(imported_id).bind(next_event.to_string()).fetch_one(&store.resources().pool).await.unwrap();
        assert_eq!(position, cursor + 1);
        crate::resource_binding::tests::set_test_short_capacity(&store, imported_id, 1).await;
        let mut inner = memory_network(&store, fresh_clock(&store).await);
        let mut observed = ObservedH1 {
            network: &mut inner,
            inputs: Vec::new(),
        };
        let compacted = commit_h1(&store, &mut observed, &signal, imported_id, None).await;
        assert_eq!(compacted, position);
        assert_eq!(observed.inputs.len(), 1);
        assert!(observed.inputs[0].contains("v3 受入後の合成経験"));
        let continued = store
            .native_catalog()
            .memory_head(imported_id)
            .await
            .unwrap();
        assert!(continued.summary.contains("v3 受入後の合成経験"));
        assert_eq!(continued.summary.contains(&seed), retain_initial);
        driver.control(ResourceControl::Stop, false).await.unwrap();

        let guard = SourceGuard {
            scope: current,
            resident_id: resident.into(),
            resident_revision: catalog
                .agents
                .iter()
                .find(|agent| agent.id == resident)
                .unwrap()
                .revision,
        };
        let captured = driver
            .capture_remembered(&guard, &driver.operation_context())
            .await;
        if retain_initial {
            assert!(matches!(captured, Err(Error::GateClosed)));
            let effects: (i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM local_resident_transfers), (SELECT count(*) FROM resident_retirements)")
                .fetch_one(&store.resources().pool).await.unwrap();
            assert_eq!(effects, (0, 0));
            assert_eq!(
                store
                    .native_catalog()
                    .memory_head(resident)
                    .await
                    .unwrap()
                    .summary,
                committed.summary
            );
            let place = PlaceDto {
                id: id(),
                world_id: guard.scope.world_id.clone(),
                name: "合成の移動先".into(),
                markdown: "合成 PLACE".into(),
                revision: 0,
            };
            store.save_place(place.clone()).await.unwrap();
            let same_world = DestinationGuard {
                place_id: place.id,
                place_revision: 1,
                ..guard.scope.clone()
            };
            let relocated = driver
                .transfer_local_resident(
                    Uuid::new_v4(),
                    &guard,
                    &same_world,
                    LocalTransferKind::Relocate,
                    &driver.operation_context(),
                )
                .await
                .unwrap();
            assert_eq!(relocated.resident_id, resident);
            assert_eq!(
                store
                    .native_catalog()
                    .memory_head(resident)
                    .await
                    .unwrap()
                    .summary,
                committed.summary
            );
            driver
                .select_observation_scope(&same_world, &driver.operation_context())
                .await
                .unwrap();
            let relocated_guard = SourceGuard {
                scope: same_world,
                resident_revision: guard.resident_revision + 1,
                ..guard
            };
            check_v3_transfers(
                &driver,
                &store,
                &relocated_guard,
                &old_scope,
                &committed.summary,
                &imported,
            )
            .await;
        } else {
            let captured = captured.unwrap();
            let v2 = encode_captured_remembered(Uuid::new_v4(), &captured).unwrap();
            let remembered = decode_remembered(&v2).unwrap();
            assert_eq!(
                remembered.package.resident.memory.canonical,
                committed.summary
            );
            for kind in [LocalTransferKind::Copy, LocalTransferKind::Move] {
                let transferred = driver
                    .transfer_local_resident(
                        Uuid::new_v4(),
                        &guard,
                        &old_scope,
                        kind,
                        &driver.operation_context(),
                    )
                    .await
                    .unwrap();
                assert_eq!(
                    transferred.resident_id == resident,
                    kind == LocalTransferKind::Move
                );
                let head = store
                    .native_catalog()
                    .memory_head(&transferred.resident_id)
                    .await
                    .unwrap();
                assert_eq!(head.summary, committed.summary);
                assert!(!head.summary.contains(&seed));
            }
        }
    }
}

async fn check_v3_transfers(
    driver: &ResourceDriver<FixtureClock, FixtureRandom>,
    store: &Generation2Store,
    guard: &SourceGuard,
    old_scope: &DestinationGuard,
    committed: &str,
    imported: &crate::generation2::initial_memory_storage::InitialMemory,
) {
    use crate::{
        resident_portability::{decode_resident_file, initial_memory as portable, ResidentFile},
        resident_transfer::LocalTransferKind,
    };
    let captured = driver
        .capture_resident_with_initial(guard, &driver.operation_context())
        .await
        .unwrap();
    let bytes = portable::encode(Uuid::new_v4(), &captured).unwrap();
    let ResidentFile::RememberedWithProvenance(decoded) = decode_resident_file(&bytes).unwrap()
    else {
        panic!("the resident dispatcher must retain the v3 provenance");
    };
    portable::assert_rejects_invalid_metadata(&bytes);
    assert_eq!(decoded.body().unwrap().as_bytes(), committed.as_bytes());
    assert_eq!(decoded.initial().unwrap().seed.origin(), imported.origin());
    assert_eq!(decoded.base().resident.memory.blocks.len(), 2);

    let receiving_root = tempfile::tempdir().unwrap();
    let (receiver, signal, _) = crate::resource_binding::tests::assessed_fixture_on(
        Generation2Store::open(receiving_root.path()).await.unwrap(),
    )
    .await;
    let receiver = Arc::new(receiver);
    let receiver_driver = ResourceDriver::new(receiver.clone(), FixtureClock, FixtureRandom)
        .await
        .unwrap();
    receiver_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let catalog = receiver.catalog().await.unwrap();
    let target = scope(&catalog.world.unwrap(), &catalog.place.unwrap());
    let operation = Uuid::new_v4();
    let context = receiver_driver.operation_context();
    let before = transfer_side_effects(&receiver).await;
    sqlx::raw_sql("CREATE TRIGGER fixture_fail_initial_install BEFORE INSERT ON resident_transfer_initial_memory
                    BEGIN SELECT RAISE(ABORT,'InjectedFixtureFailure'); END;")
        .execute(&receiver.resources().pool).await.unwrap();
    assert!(matches!(
        receiver_driver
            .accept_resident_with_initial(
                operation,
                &decoded,
                &target,
                PackageCopy::Existing,
                &context
            )
            .await,
        Err(Error::Storage)
    ));
    assert_eq!(
        receiver.catalog().await.unwrap().agents.len(),
        catalog.agents.len()
    );
    sqlx::raw_sql("DROP TRIGGER fixture_fail_initial_install")
        .execute(&receiver.resources().pool)
        .await
        .unwrap();
    assert!(matches!(
        receiver
            .accept_resident_with_initial(
                operation,
                &decoded,
                &target,
                PackageCopy::Existing,
                || Err(Error::GateClosed)
            )
            .await,
        Err(Error::GateClosed)
    ));
    let accepted = receiver_driver
        .accept_resident_with_initial(
            operation,
            &decoded,
            &target,
            PackageCopy::Existing,
            &context,
        )
        .await
        .unwrap();
    assert_eq!(transfer_side_effects(&receiver).await, before);
    assert_eq!(
        receiver_driver
            .accept_resident_with_initial(
                operation,
                &decoded,
                &target,
                PackageCopy::Existing,
                &context
            )
            .await
            .unwrap(),
        accepted
    );
    // A different valid archive carrying the same package ID still conflicts.
    let mut changed = captured;
    changed.base.resident.definition.name.push('改');
    let changed = portable::encode(decoded.base().package_id, &changed).unwrap();
    let changed = portable::decode(&changed).unwrap();
    assert!(matches!(
        receiver_driver
            .accept_resident_with_initial(
                Uuid::new_v4(),
                &changed,
                &target,
                PackageCopy::Existing,
                &context
            )
            .await,
        Err(Error::Conflict)
    ));
    assert_ne!(accepted.resident_id, guard.resident_id);
    assert_eq!(
        receiver
            .native_catalog()
            .memory_head(&accepted.resident_id)
            .await
            .unwrap()
            .summary,
        committed
    );
    assert!(receiver
        .native_catalog()
        .active_memory(&accepted.resident_id)
        .await
        .unwrap()
        .summary
        .contains(imported.body()));
    assert!(!receiver
        .native_catalog()
        .active_memory(&catalog.agents[0].id)
        .await
        .unwrap()
        .summary
        .contains(imported.body()));
    assert!(receiver
        .read_initial_world_memory(&guard.scope.world_id, &accepted.resident_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        receiver
            .read_initial_world_memory(&target.world_id, &accepted.resident_id)
            .await
            .unwrap()
            .unwrap()
            .origin(),
        imported.origin()
    );
    let receiver_catalog = receiver.catalog().await.unwrap();
    let owner = receiver_catalog
        .agents
        .iter()
        .find(|agent| agent.id == accepted.resident_id)
        .unwrap();
    assert!(owner.model_profile_id.is_none());
    let reexport_guard = SourceGuard {
        scope: target.clone(),
        resident_id: owner.id.clone(),
        resident_revision: owner.revision,
    };
    let reexport = receiver_driver
        .capture_resident_with_initial(&reexport_guard, &context)
        .await
        .unwrap();
    assert_eq!(
        reexport.initial.as_ref().unwrap().seed.origin(),
        imported.origin()
    );
    assert_eq!(
        &reexport.base.resident.memory.blocks[0].origin.turn_id,
        &decoded.base().resident.memory.blocks[0].origin.turn_id
    );
    let reexport = portable::encode(Uuid::new_v4(), &reexport).unwrap();
    assert_eq!(
        portable::decode(&reexport).unwrap().body().unwrap(),
        committed
    );

    drop(receiver_driver);
    Arc::try_unwrap(receiver).ok().unwrap().close().await;
    let receiver = Arc::new(Generation2Store::open(receiving_root.path()).await.unwrap());
    assert_eq!(
        receiver
            .native_catalog()
            .memory_head(&accepted.resident_id)
            .await
            .unwrap()
            .summary,
        committed,
    );
    let receiver_driver = ResourceDriver::new(receiver.clone(), FixtureClock, FixtureRandom)
        .await
        .unwrap();
    allow_fixture_route(&receiver).await;
    let mut owner = owner.clone();
    owner.model_profile_id = catalog.agents[0].model_profile_id.clone();
    receiver_driver
        .accept_change(&id(), ResourceChange::Agent(owner), 1, 1)
        .await
        .unwrap();
    invite(&receiver_driver, &accepted.resident_id).await;
    receiver_driver
        .start_fixture(signal.permit())
        .await
        .unwrap();
    fixture_experience(
        &receiver,
        &target,
        &accepted.resident_id,
        1003,
        "移送後の合成経験",
    )
    .await;
    crate::resource_binding::tests::set_test_short_capacity(&receiver, &accepted.resident_id, 1)
        .await;
    let mut inner = memory_network(&receiver, fresh_clock(&receiver).await);
    let mut observed = ObservedH1 {
        network: &mut inner,
        inputs: Vec::new(),
    };
    commit_h1(
        &receiver,
        &mut observed,
        &signal,
        &accepted.resident_id,
        None,
    )
    .await;
    assert_eq!(observed.inputs.len(), 1);
    assert!(observed.inputs[0].contains("合成の初期本文"));
    assert!(receiver
        .native_catalog()
        .memory_head(&accepted.resident_id)
        .await
        .unwrap()
        .summary
        .contains(imported.body()));

    for kind in [LocalTransferKind::Copy, LocalTransferKind::Move] {
        let operation = Uuid::new_v4();
        let context = driver.operation_context();
        let moved = driver
            .transfer_local_resident(operation, guard, old_scope, kind, &context)
            .await
            .unwrap();
        assert_eq!(
            driver
                .transfer_local_resident(operation, guard, old_scope, kind, &context)
                .await
                .unwrap(),
            moved
        );
        assert!(!moved.source_retired);
        assert_eq!(
            moved.resident_id == guard.resident_id,
            kind == LocalTransferKind::Move
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&moved.resident_id)
                .await
                .unwrap()
                .summary,
            committed
        );
        assert_eq!(
            store
                .read_initial_world_memory(&old_scope.world_id, &moved.resident_id)
                .await
                .unwrap()
                .unwrap()
                .origin(),
            imported.origin()
        );
        assert_eq!(
            store
                .read_initial_world_memory(&guard.scope.world_id, &guard.resident_id)
                .await
                .unwrap()
                .is_none(),
            kind == LocalTransferKind::Move
        );
    }
}

async fn transfer_side_effects(store: &Generation2Store) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM resource_required_accounts),
                (SELECT count(*) FROM resource_account_versions)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap()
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
    let path = tempfile::tempdir().unwrap();
    let file = path.path().join("copy.mederium-resident.zip");
    let bytes = encode_captured_remembered(Uuid::new_v4(), &a_capture).unwrap();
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

    let wire_file =
        decode_remembered(&files::read_selected(&file, files::FileKind::Memory).unwrap()).unwrap();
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
