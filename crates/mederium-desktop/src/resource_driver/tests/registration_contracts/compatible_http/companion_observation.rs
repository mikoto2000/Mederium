use super::*;
use crate::observation_companion::{Request, Search, Target};
use serde_json::{json, Value};
use std::sync::atomic::AtomicUsize;
use tokio::sync::Notify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    Control,
    Exhausted,
    Unknown,
    Cancelled,
}

struct CompanionWire {
    case: Case,
    claimed: Notify,
    calls: AtomicUsize,
}

impl RawWire for CompanionWire {
    fn before_send(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if self.case == Case::Cancelled {
                self.claimed.notify_one();
                std::future::pending::<()>().await;
            }
        })
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(self.case, Case::Unknown);
        assert_eq!(endpoint, ModelEndpoint::ChatCompletions);
        self.calls.fetch_add(1, Ordering::Relaxed);
        let body: Value = serde_json::from_slice(body).unwrap();
        let input: Value =
            serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(body["model"], "mock-local");
        assert_eq!(input["mode"], "Chat");
        assert!(!input["publicEvents"].as_array().unwrap().is_empty());
        let answer = json!({
            "claims":[{"kind":"Inferred","text":"庭を楽しんでいるようです。","sources":[]}],
            "coverage":[]
        });
        // A complete response lacking normalized quantity must not quarantine
        // the shared connection or charge the observation account.
        Ok((200, serde_json::to_vec(&json!({
            "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":answer.to_string()}}]
        })).unwrap()))
    }
}

async fn run(case: Case) -> Value {
    let CompatibleFixture {
        store,
        signal,
        wire,
        stop_server,
        server,
    } = compatible_fixture("OpenAIChatCompletions", false).await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    let profile = &catalog.profiles[0].id;
    let connection = &catalog.connections[0].id;
    let store = Arc::new(store);
    let ledger = store.resources();
    let budget = ledger.world(&world).await.unwrap().unwrap();
    ledger
        .configure(
            &uuid::Uuid::new_v4().to_string(),
            &world,
            budget.revision,
            WorldConfiguration {
                policy: Policy::capped(100, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let place = "ce48b344-0faf-45d3-a226-4e70be9ceb31";
    store
        .save_place(PlaceDto {
            id: place.into(),
            world_id: world.clone(),
            name: "庭".into(),
            markdown: "合成の庭".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let draws = Arc::new(AtomicUsize::new(0));
    let notices = Arc::new(AtomicUsize::new(0));
    let emitted = notices.clone();
    let driver = ResourceDriver::with_stop_notifications(
        store.clone(),
        Time(AtomicU64::new(0)),
        CountedLottery(draws.clone()),
        Some(Box::new(move |_| {
            emitted.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })),
    )
    .await
    .unwrap();
    let residents = [
        ("ce48b344-0faf-45d3-a226-4e70be9ceb32", "庭番A"),
        ("ce48b344-0faf-45d3-a226-4e70be9ceb33", "庭番B"),
    ];
    for (id, name) in residents {
        wire.state.lock().unwrap().script =
            [r#"{"staminaLevel":3,"reason":"synthetic"}"#; 4].into_iter();
        driver
            .register_resident_fixture(
                &uuid::Uuid::new_v4().to_string(),
                AgentDto {
                    id: id.into(),
                    world_id: world.clone(),
                    name: name.into(),
                    markdown: "合成の庭番".into(),
                    revision: 0,
                    icon_data_url: None,
                    model_profile_id: Some(profile.clone()),
                },
                true,
                true,
                Assessment(id.into(), wire.clone()),
                ResourceNetworkSession::fixture(signal.permit()),
            )
            .await
            .unwrap();
        store
            .accept_resource_change(
                &uuid::Uuid::new_v4().to_string(),
                crate::resource_management::ResourceChange::Member {
                    agent_id: id.into(),
                    present: true,
                    revision: 1,
                },
                1,
                1,
            )
            .await
            .unwrap();
    }
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(ledger.world(&world).await.unwrap().unwrap().consumed, 24);
    let backend = CycleBackend(&store, &wire, TurnRetryPolicy::Observation);
    const DECISION: &str = r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"庭を楽しむ","currentActivity":null,"activityKind":null}"#;
    let script = || [DECISION, DECISION, "庭を観察しています。", DECISION].into_iter();
    driver.start_fixture(signal.permit()).await.unwrap();
    wire.state.lock().unwrap().script = script();
    let first = Box::pin(driver.tick(&backend)).await.unwrap();
    assert!(
        matches!(first, Some(ResourceTurnOutcome::Completed {ref receipt,failure:None}) if receipt.outcome=="spoken" && receipt.number==1),
        "{first:?}"
    );
    assert_eq!(draws.load(Ordering::Relaxed), 1);
    assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);

    let companion_wire = Arc::new(CompanionWire {
        case,
        claimed: Notify::new(),
        calls: AtomicUsize::new(0),
    });
    let now = || driver.reading();
    let mut gateway = ResourceGateway::new(&store, &Loopback, &Loopback, &now, native::limits());
    gateway.test_wire = Some(companion_wire.clone());
    let status = driver.status().await;
    assert!(status.run_intent);
    let target = Target {
        world_id: world.clone(),
        place_id: Some(place.into()),
    };
    let request = Request::Chat {
        question: "庭について".into(),
        search: Search::default(),
        source: None,
    };
    if case != Case::Control {
        driver
            .set_companion_period(
                &world,
                None,
                if case == Case::Exhausted { 0 } else { 100_000 },
            )
            .await
            .unwrap();
        let candidate = driver
            .review_companion(target, request, profile, true)
            .await;
        match case {
            Case::Exhausted => assert_eq!(candidate.err(), Some(Error::BudgetInsufficient)),
            Case::Unknown => {
                let request = candidate.unwrap();
                let result = driver
                    .run_companion_fixture(&request.id, signal.permit(), &gateway)
                    .await;
                assert_eq!(result.err(), Some(Error::AccountingReviewRequired));
                let usage = store.companion_usage(&world).await.unwrap();
                assert_eq!(
                    (usage[0].communication.as_str(), usage[0].known),
                    ("Response", None)
                );
            }
            Case::Cancelled => {
                let request = candidate.unwrap();
                let send = driver.run_companion_fixture(&request.id, signal.permit(), &gateway);
                let stop = async {
                    companion_wire.claimed.notified().await;
                    assert_eq!(
                        store.companion_usage(&world).await.unwrap()[0].communication,
                        "Claimed"
                    );
                    driver.cancel_companion(&request.id).await.unwrap();
                };
                let (result, ()) = tokio::time::timeout(Duration::from_secs(5), async {
                    tokio::join!(send, stop)
                })
                .await
                .expect("stop at the claimed pre-wire boundary");
                assert_eq!(result.err(), Some(Error::GateClosed));
                let usage = store.companion_usage(&world).await.unwrap();
                assert_eq!(
                    (usage[0].communication.as_str(), usage[0].known),
                    ("NotDispatched", Some(0))
                );
            }
            Case::Control => unreachable!(),
        }
    }
    assert_eq!(
        companion_wire.calls.load(Ordering::Relaxed),
        usize::from(case == Case::Unknown)
    );
    assert!(ledger
        .resource_connection_hold(connection)
        .await
        .unwrap()
        .is_none());
    let continued = driver.status().await;
    assert_eq!(
        (
            continued.run_intent,
            continued.lifecycle,
            continued.observation_generation
        ),
        (
            status.run_intent,
            status.lifecycle,
            status.observation_generation
        )
    );
    assert_eq!(ledger.world(&world).await.unwrap().unwrap().consumed, 60);
    assert_eq!(notices.load(Ordering::Relaxed), 0);

    wire.state.lock().unwrap().script = script();
    driver.time.0.store(180_000, Ordering::Release);
    let second = Box::pin(driver.tick(&backend)).await.unwrap();
    assert!(
        matches!(second,Some(ResourceTurnOutcome::Completed {ref receipt,failure:None}) if receipt.outcome=="spoken" && receipt.number==2),
        "{case:?}: {second:?}"
    );
    assert_eq!(draws.load(Ordering::Relaxed), 2);
    assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 1);
    let alerts = ledger.budget_alerts().await.unwrap();
    assert_eq!(alerts[0].available, "4");
    assert_eq!(notices.load(Ordering::Relaxed), 0);

    let timeline = store
        .player_snapshot()
        .await
        .unwrap()
        .timeline
        .into_iter()
        .map(|event| (event.turn_number, event.speaker_id, event.text))
        .collect::<Vec<_>>();
    let memory: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT x.agent_id,e.visibility,e.kind,e.payload->>'text'
         FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id
         ORDER BY x.agent_id,e.sequence",
    )
    .fetch_all(&ledger.pool)
    .await
    .unwrap();
    assert!(!memory.is_empty());
    let mut energy = Vec::new();
    for (id, _) in residents {
        energy.push(
            ledger
                .resource_resident(id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
        );
    }
    assert!(
        energy[0] != energy[1],
        "the selected speaker must spend energy"
    );
    let budget = ledger.world(&world).await.unwrap().unwrap();
    assert_eq!((budget.consumed, budget.held), (96, 0));
    let status = driver.status().await;
    let result = json!({
        "timeline":timeline,"memory":memory,"energy":energy,
        "budget":[budget.consumed,budget.held],"draws":draws.load(Ordering::Relaxed),
        "alert":[alerts[0].threshold.to_string(),alerts[0].available.clone()],
        "stopNotices":notices.load(Ordering::Relaxed),
        "observation":[json!(status.lifecycle),json!(status.run_intent),json!(status.observation_generation)],
        "observationWireCalls":wire.state.lock().unwrap().requests
    });
    stop_server.send(()).unwrap();
    server.await.unwrap();
    result
}

#[tokio::test]
async fn companion_account_only_failures_preserve_the_next_live_observation_turn() {
    let expected = Box::pin(run(Case::Control)).await;
    for case in [Case::Exhausted, Case::Unknown, Case::Cancelled] {
        assert_eq!(Box::pin(run(case)).await, expected, "{case:?}");
    }
}
