use super::*;
use crate::observation_companion::{Request, Search, Target};
use serde_json::{json, Value};
use std::sync::atomic::AtomicUsize;
use tokio::sync::Notify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    Control,
    Exhausted,
    Success,
    Overrun,
    KnownUnsettled,
    Unknown,
    Cancelled,
    CancelledAfterSend,
    CancelledWithoutTerminal,
}

struct CompanionWire {
    case: Case,
    claimed: Notify,
    started: Notify,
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

    fn response_delay(&self) -> Duration {
        match self.case {
            Case::CancelledAfterSend => Duration::from_millis(120),
            Case::CancelledWithoutTerminal => Duration::from_secs(10),
            _ => Duration::ZERO,
        }
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(endpoint, ModelEndpoint::ChatCompletions);
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.started.notify_one();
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
        let mut response = json!({
            "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":answer.to_string()}}]
        });
        if self.case != Case::Unknown {
            let total = if self.case == Case::Overrun {
                100_001
            } else {
                42
            };
            response["usage"] =
                json!({"prompt_tokens":total - 2,"completion_tokens":2,"total_tokens":total});
        }
        Ok((200, serde_json::to_vec(&response).unwrap()))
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
    let mut preference = store.companion_profile().await.unwrap();
    preference.model_profile_id = Some(profile.clone());
    store.save_companion_profile(preference).await.unwrap();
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
        started: Notify::new(),
        calls: AtomicUsize::new(0),
    });
    let now = || driver.reading();
    let limits = crate::transport::TransportLimits {
        total: Duration::from_millis(1000),
        ..native::limits()
    };
    let mut gateway = ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits);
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
            // Issue #340: a zero companion capacity no longer blocks the review;
            // the request proceeds through the normal send path.
            Case::Exhausted
            | Case::Success
            | Case::Overrun
            | Case::KnownUnsettled
            | Case::Unknown => {
                if case == Case::KnownUnsettled {
                    sqlx::raw_sql("CREATE TRIGGER fixture_companion_known BEFORE UPDATE OF consumed ON companion_periods
                                   BEGIN SELECT RAISE(ABORT,'synthetic settlement failure'); END;")
                        .execute(&ledger.pool).await.unwrap();
                }
                let request = candidate.unwrap();
                let result = driver
                    .run_companion_fixture(&request.id, signal.permit(), &gateway)
                    .await;
                let usage = store.companion_usage(&world).await.unwrap();
                let row = &usage[0];
                assert_eq!(row.communication, "Response");
                match case {
                    Case::Success | Case::Exhausted => {
                        assert!(result.is_ok());
                        assert_eq!(
                            (row.known, row.accounted, row.settlement.as_str()),
                            (Some(42), 42, "Settled")
                        );
                    }
                    Case::Overrun => {
                        assert_eq!(result.err(), Some(Error::AccountingReviewRequired));
                        assert!(row.overrun && !row.overrun_cleared);
                        assert_eq!(
                            (row.known, row.accounted, row.settlement.as_str()),
                            (Some(100_001), 100_001, "Settled")
                        );
                    }
                    Case::KnownUnsettled => {
                        assert_eq!(result.err(), Some(Error::Storage));
                        assert_eq!(
                            (row.known, row.accounted, row.settlement.as_str()),
                            (Some(42), 0, "Held")
                        );
                        sqlx::query("DROP TRIGGER fixture_companion_known")
                            .execute(&ledger.pool)
                            .await
                            .unwrap();
                    }
                    Case::Unknown => {
                        assert_eq!(result.err(), Some(Error::AccountingReviewRequired));
                        assert_eq!(
                            (row.known, row.accounted, row.settlement.as_str()),
                            (None, 0, "Held")
                        );
                    }
                    _ => unreachable!(),
                }
                assert_eq!(
                    store
                        .companion_receipt(&request.id)
                        .await
                        .unwrap()
                        .is_some(),
                    matches!(case, Case::Success | Case::Exhausted)
                );
            }
            Case::Cancelled | Case::CancelledAfterSend | Case::CancelledWithoutTerminal => {
                let request = candidate.unwrap();
                let send = driver.run_companion_fixture(&request.id, signal.permit(), &gateway);
                let stop = async {
                    if case == Case::Cancelled {
                        companion_wire.claimed.notified().await;
                    } else {
                        companion_wire.started.notified().await;
                        assert_eq!(companion_wire.calls.load(Ordering::Relaxed), 1);
                    }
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
                .expect("user stop during the synthetic exchange");
                assert_eq!(result.err(), Some(Error::GateClosed));
                let usage = store.companion_usage(&world).await.unwrap();
                let row = &usage[0];
                let expected = match case {
                    Case::Cancelled => ("NotDispatched", Some(0), 0, "Settled"),
                    Case::CancelledAfterSend => ("Response", Some(42), 42, "Settled"),
                    Case::CancelledWithoutTerminal => ("Interrupted", None, 0, "Held"),
                    _ => unreachable!(),
                };
                assert_eq!(
                    (
                        row.communication.as_str(),
                        row.known,
                        row.accounted,
                        row.settlement.as_str()
                    ),
                    expected
                );
                assert!(store
                    .companion_receipt(&request.id)
                    .await
                    .unwrap()
                    .is_none());
            }
            Case::Control => unreachable!(),
        }
    }
    assert_eq!(
        companion_wire.calls.load(Ordering::Relaxed),
        usize::from(!matches!(case, Case::Control | Case::Cancelled))
    );
    let hold = ledger.resource_connection_hold(connection).await.unwrap();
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
    let requests_before = wire.state.lock().unwrap().requests;
    let second = Box::pin(driver.tick(&backend)).await.unwrap();
    if case == Case::CancelledWithoutTerminal {
        assert!(hold.is_some_and(|hold| hold.active));
        assert!(
            store
                .companion_budget(&world)
                .await
                .unwrap()
                .unwrap()
                .guarded
        );
        assert!(second.is_none());
        assert_eq!(draws.load(Ordering::Relaxed), 1);
        assert_eq!(wire.state.lock().unwrap().requests, requests_before);
        assert_eq!(ledger.world(&world).await.unwrap().unwrap().consumed, 60);
        stop_server.send(()).unwrap();
        server.await.unwrap();
        return Value::Null;
    }
    assert!(hold.is_none());
    assert!(
        matches!(second,Some(ResourceTurnOutcome::Completed {ref receipt,failure:None}) if receipt.outcome=="spoken" && receipt.number==2),
        "{case:?}: {second:?}"
    );
    assert_eq!(draws.load(Ordering::Relaxed), 2);
    // Issue #340: budget threshold alerts are retired.
    assert_eq!(ledger.refresh_budget_alerts().await.unwrap(), 0);
    assert!(ledger.budget_alerts().await.unwrap().is_empty());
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
        "alerts": ledger.budget_alerts().await.unwrap().len(),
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
    for case in [
        Case::Exhausted,
        Case::Success,
        Case::Overrun,
        Case::KnownUnsettled,
        Case::Unknown,
        Case::Cancelled,
        Case::CancelledAfterSend,
    ] {
        assert_eq!(Box::pin(run(case)).await, expected, "{case:?}");
    }
}

#[tokio::test]
async fn companion_user_stop_without_terminal_evidence_uses_the_shared_connection_gate() {
    Box::pin(run(Case::CancelledWithoutTerminal)).await;
}

#[tokio::test]
async fn companion_settlement_overflow_preserves_restart_observation_and_explicit_correction() {
    use crate::observation_companion::Correction;

    let root = tempfile::tempdir().unwrap();
    let CompatibleFixture {
        store,
        signal,
        wire,
        stop_server,
        server,
    } = compatible_fixture_in(
        Generation2Store::open(root.path()).await.unwrap(),
        "OpenAIChatCompletions",
        false,
        "",
    )
    .await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    let profile = &catalog.profiles[0].id;
    let connection = &catalog.connections[0].id;
    let place = uuid::Uuid::new_v4().to_string();
    store
        .save_place(PlaceDto {
            id: place.clone(),
            world_id: world.clone(),
            name: "合成の庭".into(),
            markdown: "再起動の試験".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let target = Target {
        world_id: world.clone(),
        place_id: Some(place.clone()),
    };
    let mut preference = store.companion_profile().await.unwrap();
    preference.model_profile_id = Some(profile.clone());
    store.save_companion_profile(preference).await.unwrap();
    let store = Arc::new(store);
    let ledger = store.resources();
    let budget = ledger.world(&world).await.unwrap().unwrap();
    ledger
        .configure(
            &uuid::Uuid::new_v4().to_string(),
            &world,
            budget.revision,
            WorldConfiguration {
                policy: Policy::capped(150, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Lottery)
        .await
        .unwrap();
    let agent_id = uuid::Uuid::new_v4().to_string();
    wire.state.lock().unwrap().script =
        [r#"{"staminaLevel":3,"reason":"synthetic"}"#; 4].into_iter();
    driver
        .register_resident_fixture(
            &uuid::Uuid::new_v4().to_string(),
            AgentDto {
                id: agent_id.clone(),
                world_id: world.clone(),
                name: "合成の庭番".into(),
                markdown: "再起動の庭番".into(),
                revision: 0,
                icon_data_url: None,
                model_profile_id: Some(profile.clone()),
            },
            true,
            true,
            Assessment(agent_id.clone(), wire.clone()),
            ResourceNetworkSession::fixture(signal.permit()),
        )
        .await
        .unwrap();
    store
        .accept_resource_change(
            &uuid::Uuid::new_v4().to_string(),
            crate::resource_management::ResourceChange::Member {
                agent_id,
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let script = || {
        [
        r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"庭を楽しむ","currentActivity":null,"activityKind":null}"#,
        "再起動の庭にいます。",
        r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"庭を眺める","currentActivity":null,"activityKind":null}"#,
        "庭は静かです。",
    ].into_iter()
    };
    wire.state.lock().unwrap().script = script();
    driver.start_fixture(signal.permit()).await.unwrap();
    let first = Box::pin(driver.tick(&CycleBackend(&store, &wire, TurnRetryPolicy::Observation)))
        .await
        .unwrap();
    assert!(
        matches!(first, Some(ResourceTurnOutcome::Completed {ref receipt, failure: None}) if receipt.number == 1 && receipt.outcome == "spoken"),
        "{first:?}"
    );

    // A terminal response and reservation are durable even when a separately
    // persisted period total cannot represent their sum.
    let original = driver
        .set_companion_period(&world, None, 100_000)
        .await
        .unwrap();
    let current = driver
        .set_companion_period(&world, Some(&original.period_id), 100_000)
        .await
        .unwrap();
    let overflow = uuid::Uuid::new_v4().to_string();
    let healthy = uuid::Uuid::new_v4().to_string();
    let before = i64::MAX - 10;
    for (period, id, consumed, known) in [
        (&original.period_id, &overflow, before, 42),
        (&current.period_id, &healthy, 0, 9),
    ] {
        sqlx::query("UPDATE companion_periods SET consumed=?,held=4096 WHERE id=?")
            .bind(consumed)
            .bind(period)
            .execute(&ledger.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO companion_executions(id,world_id,place_id,period_id,purpose,connection_id,
             connection_name,profile_id,model,contract_revision,upper,used_ms,coverage,http_status,
             communication,result,reported,known)
             VALUES(?,?,?,?,'Chat',?,'synthetic connection',?,'mock-local',2,4096,1000,'[]',200,
                    'Response','Valid',?,?)",
        )
        .bind(id)
        .bind(&world)
        .bind(&place)
        .bind(period)
        .bind(connection)
        .bind(profile)
        .bind(known)
        .bind(known)
        .execute(&ledger.pool)
        .await
        .unwrap();
    }
    assert_eq!(
        store.repair_companion_usage(&world, &overflow).await,
        Err(Error::Overflow)
    );
    let calls_before_restart = wire.state.lock().unwrap().requests;
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;

    let store = Arc::new(
        Generation2Store::open(root.path())
            .await
            .expect("companion overflow must not prevent product startup"),
    );
    let ledger = store.resources();
    assert_eq!(wire.state.lock().unwrap().requests, calls_before_restart);
    let usage = store.companion_usage(&world).await.unwrap();
    let stuck = usage
        .iter()
        .find(|row| row.operation_id == overflow)
        .unwrap();
    assert_eq!(stuck.period_id, original.period_id);
    assert_eq!(
        (
            stuck.known,
            stuck.accounted,
            stuck.upper,
            stuck.settlement.as_str()
        ),
        (Some(42), 0, 4096, "Held")
    );
    let paid = usage
        .iter()
        .find(|row| row.operation_id == healthy)
        .unwrap();
    assert_eq!(
        (paid.known, paid.accounted, paid.settlement.as_str()),
        (Some(9), 9, "Settled")
    );
    let original_balance = || async {
        sqlx::query_as::<_, (i64, i64)>("SELECT consumed,held FROM companion_periods WHERE id=?")
            .bind(&original.period_id)
            .fetch_one(&ledger.pool)
            .await
            .unwrap()
    };
    assert_eq!(original_balance().await, (before, 4096));
    let guard = store.companion_budget(&world).await.unwrap().unwrap();
    assert_eq!(
        (
            guard.period_id.as_str(),
            guard.consumed,
            guard.available,
            guard.guarded
        ),
        (current.period_id.as_str(), 9, 0, true)
    );
    assert!(ledger
        .resource_connection_hold(connection)
        .await
        .unwrap()
        .is_none());

    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(180_000)), Lottery)
        .await
        .unwrap();
    let ask = Request::Chat {
        question: "庭について".into(),
        search: Search::default(),
        source: None,
    };
    assert_eq!(
        driver
            .review_companion(target, ask, profile, true)
            .await
            .err()
            .map(|failure| failure.code),
        Some(Error::AccountingReviewRequired)
    );
    wire.state.lock().unwrap().script = script();
    driver.start_fixture(signal.permit()).await.unwrap();
    let next = Box::pin(driver.tick(&CycleBackend(&store, &wire, TurnRetryPolicy::Observation)))
        .await
        .unwrap();
    assert!(
        matches!(next, Some(ResourceTurnOutcome::Completed {ref receipt, failure: None}) if receipt.number == 2 && receipt.outcome == "spoken"),
        "{next:?}"
    );
    assert_eq!(original_balance().await, (before, 4096));

    let approval = uuid::Uuid::new_v4().to_string();
    let correction = || Correction {
        world_id: world.clone(),
        operation_id: overflow.clone(),
        approval_id: approval.clone(),
        previously_known: Some(42),
        previous_revision: 0,
        confirmed_total: 6,
        provider_ended: true,
    };
    store.correct_companion_usage(correction()).await.unwrap();
    store.correct_companion_usage(correction()).await.unwrap();
    assert_eq!(original_balance().await, (before + 6, 0));
    let balance = store.companion_budget(&world).await.unwrap().unwrap();
    assert_eq!(
        (
            balance.period_id.as_str(),
            balance.consumed,
            balance.held,
            balance.guarded
        ),
        (current.period_id.as_str(), 9, 0, false)
    );
    let corrections: Vec<(Option<i64>, i64)> = sqlx::query_as(
        "SELECT previous_total,total FROM companion_usage_corrections WHERE execution_id=?",
    )
    .bind(&overflow)
    .fetch_all(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(corrections, [(Some(42), 6)]);
    let resolved = store
        .companion_usage(&world)
        .await
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == overflow)
        .unwrap();
    assert_eq!(
        (
            resolved.known,
            resolved.accounted,
            resolved.usage_revision,
            resolved.settlement.as_str()
        ),
        (Some(6), 6, 1, "Settled")
    );
    stop_server.send(()).unwrap();
    server.await.unwrap();
}
