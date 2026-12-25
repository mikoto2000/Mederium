use super::*;
use serde_json::json;

async fn scope(store: &Generation2Store, name: &str) -> Target {
    let world = uuid::Uuid::new_v4().to_string();
    let place = uuid::Uuid::new_v4().to_string();
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO worlds(id,revision,data) VALUES(?,1,?)")
        .bind(&world)
        .bind(json!({"id":world,"revision":1,"name":name}).to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO places(id,revision,world_id,data) VALUES(?,1,?,?)")
        .bind(&place)
        .bind(&world)
        .bind(json!({"id":place,"revision":1,"worldId":world,"name":"同名の場"}).to_string())
        .execute(pool)
        .await
        .unwrap();
    Target {
        world_id: world,
        place_id: Some(place),
    }
}

async fn turn(store: &Generation2Store, target: &Target, outcome: Option<&str>) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let pool = &store.resources().pool;
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                 SELECT ?,COALESCE(max(number),0)+1,?,'[]',? FROM simulation_turns",
    )
    .bind(&id)
    .bind(json!({"worldId":target.world_id,"placeId":target.place_id}).to_string())
    .bind(outcome)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn event(
    store: &Generation2Store,
    turn: &str,
    visibility: &str,
    kind: &str,
    text: &str,
) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,?,?,?)",
    )
    .bind(&id)
    .bind(turn)
    .bind(visibility)
    .bind(kind)
    .bind(json!({"text":text,"currentActivity":text,"reason":"private reason"}).to_string())
    .execute(&store.resources().pool)
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn public_search_is_scoped_by_ids_and_counts_only_confirmed_public_turns() {
    let store = Generation2Store::memory().await.unwrap();
    let a = scope(&store, "A").await;
    let b = scope(&store, "B").await;
    let first = turn(&store, &a, Some("spoken")).await;
    let source = event(
        &store,
        &first,
        "Place",
        "UtterancePublished",
        "二角取りをしよう",
    )
    .await;
    event(&store, &first, "Place", "ActivityChanged", "ピースを並べた").await;
    event(
        &store,
        &first,
        "Self",
        "ThemeIntroduced",
        "二角取り private memory",
    )
    .await;
    event(
        &store,
        &first,
        "Place",
        "InternalDecision",
        "二角取り internal",
    )
    .await;
    let failed = turn(&store, &a, Some("failed")).await;
    event(
        &store,
        &failed,
        "Place",
        "ActivityChanged",
        "二角取り failed",
    )
    .await;
    let other = turn(&store, &b, Some("spoken")).await;
    event(
        &store,
        &other,
        "Place",
        "UtterancePublished",
        "二角取り other world",
    )
    .await;

    let state = store.companion_tree().await.unwrap();
    assert_eq!(state[0].unread, 1);
    let results = store
        .companion_search(
            &a,
            Search {
                keyword: "二角取り".into(),
                ..Search::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(results.events.len(), 2);
    assert_eq!(results.events[0].source.event_id, source);
    let payload = serde_json::to_string(&results).unwrap();
    for secret in ["private", "internal", "failed", "other world"] {
        assert!(!payload.contains(secret));
    }
    let forged = Target {
        world_id: a.world_id,
        place_id: b.place_id,
    };
    assert_eq!(
        store
            .companion_search(&forged, Search::default())
            .await
            .err(),
        Some(Error::InvalidInput)
    );
}

#[tokio::test]
async fn diary_save_is_atomic_and_uses_the_actual_set_of_frozen_public_turns() {
    use reports::{save_answer_in, Answer};
    let store = Generation2Store::memory().await.unwrap();
    let a = scope(&store, "world A").await;
    let first = turn(&store, &a, Some("spoken")).await;
    event(
        &store,
        &first,
        "Place",
        "UtterancePublished",
        "あとで休憩しよう",
    )
    .await;
    event(&store, &first, "Place", "ActivityChanged", "盤を開いた").await;
    let delayed = turn(&store, &a, None).await;
    event(&store, &delayed, "Place", "ActivityChanged", "休憩した").await;
    let third = turn(&store, &a, Some("silent")).await;
    event(&store, &third, "Place", "SilenceRecorded", "private detail").await;

    let frozen = store.preview_companion_report(&a, None).await.unwrap();
    assert_eq!(
        frozen
            .coverage
            .iter()
            .map(|p| p.position)
            .collect::<Vec<_>>(),
        [1, 3]
    );
    assert_eq!(frozen.events.len(), 3);
    let entry = Entry {
        operation_id: uuid::Uuid::new_v4().to_string(),
        target: a.clone(),
        saved_ms: 1000,
        speaker: store.companion_profile().await.unwrap().name,
        question: None,
        claims: Vec::new(),
        coverage: Vec::new(),
        missing_turns: 0,
        remaining_turns: 0,
        version: 1,
    };
    let valid = Answer {
        claims: vec![Claim {
            kind: ClaimKind::Planned,
            text: "休憩する予定を話した。".into(),
            sources: vec![frozen.events[0].source.clone()],
        }],
        coverage: vec![frozen.coverage[0].clone()],
    };
    let ledger = &store.resources().pool;
    sqlx::query("UPDATE simulation_turns SET outcome='spoken' WHERE id=?")
        .bind(&delayed)
        .execute(ledger)
        .await
        .unwrap();
    let fourth = turn(&store, &a, Some("spoken")).await;
    event(
        &store,
        &fourth,
        "Place",
        "ActivityChanged",
        "休憩から戻った",
    )
    .await;
    {
        let mut tx = ledger.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut invalid = valid.clone();
        invalid.claims[0].sources[0].event_id = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            save_answer_in(&mut tx, &entry, &invalid, &frozen.events, Some(&frozen))
                .await
                .err(),
            Some(Error::InvalidInput)
        );
        let _ = save_answer_in(&mut tx, &entry, &valid, &frozen.events, Some(&frozen))
            .await
            .unwrap();
        tx.rollback().await.unwrap();
    }
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 4);
    assert!(store
        .companion_receipt(&entry.operation_id)
        .await
        .unwrap()
        .is_none());
    {
        let mut tx = ledger.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let saved = save_answer_in(&mut tx, &entry, &valid, &frozen.events, Some(&frozen))
            .await
            .unwrap();
        assert_eq!(saved.remaining_turns, 1);
        let again = save_answer_in(&mut tx, &entry, &valid, &frozen.events, Some(&frozen))
            .await
            .unwrap();
        assert_eq!(again.operation_id, saved.operation_id);
        tx.commit().await.unwrap();
    }
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 3);

    let old = store
        .preview_companion_report(&a, Some((2, 2)))
        .await
        .unwrap();
    let mut explicit = entry.clone();
    explicit.operation_id = uuid::Uuid::new_v4().to_string();
    let answer = Answer {
        claims: vec![Claim {
            kind: ClaimKind::Observed,
            text: "休憩した。".into(),
            sources: vec![old.events[0].source.clone()],
        }],
        coverage: old.coverage.clone(),
    };
    let mut tx = ledger.begin_with("BEGIN IMMEDIATE").await.unwrap();
    save_answer_in(&mut tx, &explicit, &answer, &old.events, Some(&old))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 3);

    let mut profile = store.companion_profile().await.unwrap();
    profile.name = "観察猫".into();
    profile.memory_bytes = 0;
    store.save_companion_profile(profile).await.unwrap();
    let saved = store
        .companion_receipt(&entry.operation_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.speaker, "監視文鳥");
    assert_eq!(saved.claims[0].text, "休憩する予定を話した。");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_memos")
            .fetch_one(ledger)
            .await
            .unwrap(),
        0
    );
    let world = Target {
        world_id: a.world_id.clone(),
        place_id: None,
    };
    assert!(store
        .companion_history(&world, true, None)
        .await
        .unwrap()
        .is_empty());
    assert!(store
        .companion_history(&a, false, None)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        store.companion_history(&a, true, None).await.unwrap().len(),
        2
    );
}

#[tokio::test]
async fn profile_survives_reopen_with_no_send_or_observation_changes() {
    let root = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(root.path()).await.unwrap();
    let mut profile = store.companion_profile().await.unwrap();
    assert_eq!((&*profile.name, profile.memory_bytes), ("監視文鳥", 8192));
    profile.name = "庭を見守る猫".into();
    profile.soul = "風の音にも耳を澄ませる。".into();
    profile.memory_bytes = 65_536;
    store.save_companion_profile(profile.clone()).await.unwrap();
    assert_eq!(
        store.save_companion_profile(profile).await.err(),
        Some(Error::Conflict)
    );
    store.close().await;
    let store = Generation2Store::open(root.path()).await.unwrap();
    let actual = store.companion_profile().await.unwrap();
    assert_eq!(
        (&*actual.name, &*actual.soul, actual.memory_bytes),
        ("庭を見守る猫", "風の音にも耳を澄ませる。", 65_536)
    );
    assert!(store.companion_tree().await.unwrap().is_empty());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[tokio::test]
async fn long_public_search_finds_old_sources_and_context_with_bounded_output() {
    let store = Generation2Store::memory().await.unwrap();
    let a = scope(&store, "long").await;
    let b = scope(&store, "other").await;
    let started = std::time::Instant::now();
    let mut evidence = Vec::new();
    for i in 1..=1005 {
        let id = turn(&store, &a, Some("spoken")).await;
        let text = match i {
            8 => "二角取りを始めると話した",
            9 => "盤のピースを並べた",
            950 => "二角取りの手を止め、お茶をいれた",
            1005 => "二角取りを再開した",
            _ => "庭の観察",
        };
        let kind = if i == 8 {
            "UtterancePublished"
        } else {
            "ActivityChanged"
        };
        let id = event(&store, &id, "Place", kind, text).await;
        if [8, 9, 950, 1005].contains(&i) {
            evidence.push(id);
        }
    }
    let secret = turn(&store, &b, Some("spoken")).await;
    event(
        &store,
        &secret,
        "Place",
        "ActivityChanged",
        "二角取り OUTSIDE",
    )
    .await;
    let seeded = started.elapsed();
    let mut samples = Vec::new();
    for _ in 0..30 {
        let clock = std::time::Instant::now();
        let search = store
            .companion_search(
                &a,
                Search {
                    keyword: "二角取り".into(),
                    ..Search::default()
                },
            )
            .await
            .unwrap();
        samples.push(clock.elapsed().as_micros());
        assert!(evidence.iter().all(|id| search
            .events
            .iter()
            .any(|event| &event.source.event_id == id)));
        assert_eq!(
            search
                .events
                .iter()
                .filter(|e| e.text.contains("二角取り"))
                .count(),
            3
        );
        assert!(search
            .events
            .iter()
            .all(|event| event.source.world_id == a.world_id));
        assert!(serde_json::to_vec(&search).unwrap().len() <= REPORT_MAX_BYTES);
    }
    samples.sort_unstable();
    println!(
        "companion-long fixture=1005+1 seed_ms={} search_samples={} p50_us={} p95_us={}",
        seeded.as_millis(),
        samples.len(),
        samples[14],
        samples[28]
    );
    let report = store.preview_companion_report(&a, None).await.unwrap();
    assert!(!report.coverage.is_empty() && report.coverage.len() <= 128);
    assert_eq!(report.remaining_turns + report.coverage.len() as i64, 1005);
    let sources = report
        .coverage
        .iter()
        .map(|p| p.position)
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        (1..=report.coverage.len() as i64).collect::<Vec<_>>()
    );
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 1005);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reply {
    Normal,
    ForgedSource,
    NoUsage,
    Interrupted,
    Overrun,
    SettlementFailure,
}

struct Wire {
    calls: std::sync::atomic::AtomicUsize,
    reply: Reply,
}

impl crate::transport::RawWire for Wire {
    fn respond(
        &self,
        endpoint: crate::transport::ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), crate::transport::TransportFailure> {
        use crate::transport::{ModelEndpoint, TransportFailure};
        use std::sync::atomic::Ordering;
        self.calls.fetch_add(1, Ordering::AcqRel);
        assert_eq!(endpoint, ModelEndpoint::ChatCompletions);
        let wire: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert_eq!(wire["model"], "fixture-2026-01-01");
        assert_eq!(wire["messages"][0]["role"], "system");
        assert_eq!(wire["messages"][1]["role"], "user");
        assert!(wire.get("tools").is_none());
        let input = wire["messages"][1]["content"].as_str().unwrap();
        for secret in [
            "PRIVATE_STATE_CANARY",
            "OTHER_SCOPE_CANARY",
            "own SOUL",
            "WORLD must not enter",
        ] {
            assert!(!input.contains(secret));
        }
        let input: serde_json::Value = serde_json::from_str(input).unwrap();
        let mut source = input["publicEvents"][0]["source"].clone();
        assert_eq!(input["publicEvents"][0]["text"], "二角取りを始めると話した");
        if self.reply == Reply::Interrupted {
            return Err(TransportFailure::ConnectionInterrupted);
        }
        if self.reply == Reply::ForgedSource {
            source["eventId"] = json!("invented");
        }
        let answer = json!({
            "claims":[{"kind":"Planned","text":"二角取りをする予定を話した。","sources":[source]}],
            "coverage":if input["mode"]=="Diary" {input["coverage"].clone()} else {json!([])}
        });
        let total = if self.reply == Reply::Overrun {
            5000
        } else {
            42
        };
        let mut response = json!({
            "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":answer.to_string()}}],
            "usage":{"prompt_tokens":total-9,"completion_tokens":9,"total_tokens":total}
        });
        if self.reply == Reply::NoUsage {
            response.as_object_mut().unwrap().remove("usage");
        }
        Ok((200, serde_json::to_vec(&response).unwrap()))
    }
}

struct OfflineLoopback;
impl crate::network_observation::AddressResolver for OfflineLoopback {
    async fn resolve(
        &self,
        _: &str,
        _: u16,
    ) -> Result<Vec<std::net::SocketAddr>, crate::network_observation::ObservationFailure> {
        panic!("a pinned numeric loopback route never needs a DNS call")
    }
}

impl crate::network_observation::NetworkSource for OfflineLoopback {
    async fn epoch(&self) -> Result<String, crate::network_observation::ObservationFailure> {
        Ok("synthetic loopback epoch".into())
    }
    async fn observe(
        &self,
        addresses: &[std::net::SocketAddr],
        interface: Option<u32>,
    ) -> Result<
        crate::network_observation::ObservedNetwork,
        crate::network_observation::ObservationFailure,
    > {
        assert_eq!(interface, Some(7));
        assert_eq!(addresses, &["127.0.0.1:19876".parse().unwrap()]);
        Ok(crate::network_observation::ObservedNetwork {
            identity: "synthetic loopback".into(),
            epoch: "synthetic loopback epoch".into(),
            interface,
            prefixes: Vec::new(),
        })
    }
}
struct FixedTime;
impl mederium_engine::Clock for FixedTime {
    fn monotonic_millis(&self) -> u64 {
        1000
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1)
    }
}
struct UnusedRandom;
impl mederium_engine::RandomSource for UnusedRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("companion must not draw the observation random source")
    }
}

#[tokio::test]
async fn approved_raw_wire_companion_has_its_own_account_on_the_registered_local_model() {
    use crate::{
        dispatch_permit::PermitSignal,
        resource_binding::tests::fixture_with_url,
        resource_driver::ResourceDriver,
        resource_gateway::ResourceGateway,
        resource_ledger::{ResourceLedger, WorldConfiguration},
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
    };
    use mederium_domain::{
        budget::ClockReading,
        resources::world::{Cycle, Policy},
    };
    use std::sync::{atomic::Ordering, Arc};

    for reply in [
        Reply::Normal,
        Reply::ForgedSource,
        Reply::NoUsage,
        Reply::Interrupted,
        Reply::Overrun,
        Reply::SettlementFailure,
    ] {
        let url = "http://127.0.0.1:19876/v1";
        let root = tempfile::tempdir().unwrap();
        let (store, _) =
            fixture_with_url(Generation2Store::open(root.path()).await.unwrap(), url).await;
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap().id;
        let place = uuid::Uuid::new_v4().to_string();
        let target = Target {
            world_id: world.clone(),
            place_id: Some(place.clone()),
        };
        let model = &catalog.profiles[0];
        let connection = &catalog.connections[0];
        let route = RouteSnapshot::new(
            url,
            &["127.0.0.1:19876".parse().unwrap()],
            "synthetic loopback",
            Some(7),
        )
        .unwrap();
        let consent = RouteConsentService::new();
        let review = consent
            .review(
                store.native_catalog(),
                &connection.id,
                connection.revision,
                &route,
                0,
            )
            .await
            .unwrap();
        consent
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();
        store
            .save_place(crate::catalog::PlaceDto {
                id: place,
                world_id: world.clone(),
                name: "庭".into(),
                markdown: "PRIVATE_STATE_CANARY".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let id = turn(&store, &target, Some("spoken")).await;
        event(
            &store,
            &id,
            "Place",
            "UtterancePublished",
            "二角取りを始めると話した",
        )
        .await;
        event(&store, &id, "Self", "AgentJoined", "PRIVATE_STATE_CANARY").await;
        let other = scope(&store, "other").await;
        let id = turn(&store, &other, Some("spoken")).await;
        event(
            &store,
            &id,
            "Place",
            "ActivityChanged",
            "二角取り OTHER_SCOPE_CANARY",
        )
        .await;
        let ledger = store.resources();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&ledger.pool)
            .await
            .unwrap();
        ledger
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world,
                0,
                WorldConfiguration {
                    policy: Policy::capped(100, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let store = Arc::new(store);
        let driver = ResourceDriver::new(store.clone(), FixedTime, UnusedRandom)
            .await
            .unwrap();
        let original = driver.status().await;
        let request = || Request::Diary {
            from: None,
            through: None,
        };
        assert_eq!(
            driver
                .review_companion(target.clone(), request(), &model.id, false)
                .await
                .err(),
            Some(Error::SendingDisabled)
        );
        assert_eq!(
            driver
                .review_companion(target.clone(), request(), &model.id, true)
                .await
                .err(),
            Some(Error::WorldBudgetUnconfigured)
        );
        let small = driver.set_companion_period(&world, None, 0).await.unwrap();
        assert_eq!(
            driver
                .review_companion(target.clone(), request(), &model.id, true)
                .await
                .err(),
            Some(Error::BudgetInsufficient)
        );
        let period = driver
            .set_companion_period(&world, Some(&small.period_id), 12_000)
            .await
            .unwrap();
        let wire = Arc::new(Wire {
            calls: Default::default(),
            reply,
        });
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 1000,
            })
        };
        let mut gateway = ResourceGateway::new(
            &store,
            &OfflineLoopback,
            &OfflineLoopback,
            &now,
            crate::resource_fake_wire_tests::limits(),
        );
        gateway.test_wire = Some(wire.clone());
        let network = Arc::new(PermitSignal::new());
        network.activate();

        let cancelled = driver
            .review_companion(
                target.clone(),
                Request::Diary {
                    from: None,
                    through: None,
                },
                &model.id,
                true,
            )
            .await
            .unwrap();
        driver.cancel_companion(&cancelled.id).await.unwrap();
        assert_eq!(
            driver
                .run_companion_fixture(&cancelled.id, network.permit(), &gateway)
                .await
                .err(),
            Some(Error::GateClosed)
        );
        assert_eq!(wire.calls.load(Ordering::Acquire), 0);
        assert!(store.companion_usage(&world).await.unwrap().is_empty());
        let review = driver
            .review_companion(
                target.clone(),
                Request::Diary {
                    from: None,
                    through: None,
                },
                &model.id,
                true,
            )
            .await
            .unwrap();
        assert_eq!(review.maximum_tokens, 4096);
        assert_eq!(review.events.len(), 1);
        if reply == Reply::SettlementFailure {
            sqlx::raw_sql("CREATE TRIGGER fixture_fail_settlement BEFORE UPDATE OF consumed ON companion_periods
                BEGIN SELECT RAISE(ABORT,'synthetic settlement failure'); END;")
                .execute(&store.resources().pool).await.unwrap();
        }
        let result = driver
            .run_companion_fixture(&review.id, network.permit(), &gateway)
            .await;
        assert_eq!(
            wire.calls.load(Ordering::Acquire),
            1,
            "model must be called exactly once"
        );
        assert_eq!(result.is_ok(), reply == Reply::Normal);
        assert!(driver
            .run_companion_fixture(&review.id, network.permit(), &gateway)
            .await
            .is_err());
        assert_eq!(wire.calls.load(Ordering::Acquire), 1);
        assert_eq!(
            store
                .companion_history(&target, true, None)
                .await
                .unwrap()
                .len(),
            usize::from(reply == Reply::Normal)
        );
        let usage = &store.companion_usage(&world).await.unwrap()[0];
        assert_eq!(usage.period_id, period.period_id);
        assert_eq!(usage.model, model.model_id);
        assert_eq!(usage.overrun, reply == Reply::Overrun);
        assert_eq!(
            usage.settlement == "Held",
            matches!(
                reply,
                Reply::NoUsage | Reply::Interrupted | Reply::SettlementFailure
            )
        );
        let view = store.resources().world(&world).await.unwrap().unwrap();
        assert_eq!((view.consumed, view.held), (0, 0));
        let again = driver.status().await;
        assert_eq!(
            (
                original.run_intent,
                original.lifecycle,
                original.observation_generation
            ),
            (
                again.run_intent,
                again.lifecycle,
                again.observation_generation
            )
        );
        let mut tx = store.resources().pool.begin().await.unwrap();
        assert_eq!(
            ResourceLedger::connection_ready_in(&mut tx, &connection.id)
                .await
                .is_err(),
            reply == Reply::Interrupted
        );
        tx.rollback().await.unwrap();

        let next = driver
            .set_companion_period(&world, Some(&period.period_id), 12_000)
            .await
            .unwrap();
        assert_eq!(next.consumed, 0);
        assert_eq!(next.available, if next.guarded { 0 } else { 12_000 });
        assert_eq!(
            next.guarded,
            matches!(
                reply,
                Reply::NoUsage | Reply::Interrupted | Reply::Overrun | Reply::SettlementFailure
            )
        );
        if reply == Reply::Normal {
            let chat = driver
                .review_companion(
                    target.clone(),
                    Request::Chat {
                        question: "「二角取り」はどうなった？".into(),
                        search: Search::default(),
                        source: None,
                    },
                    &model.id,
                    true,
                )
                .await
                .unwrap();
            assert_eq!(chat.search_keyword.as_deref(), Some("二角取り"));
            let entry = driver
                .run_companion_fixture(&chat.id, network.permit(), &gateway)
                .await
                .unwrap();
            assert_eq!(entry.claims[0].kind, ClaimKind::Planned);
            assert_eq!(wire.calls.load(Ordering::Acquire), 2);
            assert_eq!(
                store
                    .companion_history(&target, false, None)
                    .await
                    .unwrap()
                    .len(),
                1
            );
            assert_eq!(
                store
                    .companion_history(&target, true, None)
                    .await
                    .unwrap()
                    .len(),
                1
            );
            assert_eq!(
                store
                    .companion_tree()
                    .await
                    .unwrap()
                    .iter()
                    .find(|w| w.id == world)
                    .unwrap()
                    .unread,
                0
            );
            assert_eq!(
                store
                    .resources()
                    .world(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .consumed,
                0
            );
        }
        if reply == Reply::Normal {
            for _ in 0..16 {
                let id = turn(&store, &target, Some("spoken")).await;
                event(
                    &store,
                    &id,
                    "Place",
                    "ActivityChanged",
                    &"公開描写。".repeat(44),
                )
                .await;
            }
            let report = driver
                .review_companion(target.clone(), request(), &model.id, true)
                .await
                .unwrap();
            assert!(!report.events.is_empty());
            assert_eq!(report.events.len() as i64 + report.remaining_turns, 16);
            assert!(report.remaining_turns > 0);
            assert_eq!(report.events[0].position, 2);
            driver.cancel_companion(&report.id).await.unwrap();
            assert_eq!(wire.calls.load(Ordering::Acquire), 2);
        }
        if reply == Reply::SettlementFailure {
            assert_eq!(usage.known, Some(42));
            assert_eq!(usage.accounted, 0);
            sqlx::query("DROP TRIGGER fixture_fail_settlement")
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        drop(gateway);
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
        let store = Generation2Store::open(root.path()).await.unwrap();
        assert_eq!(
            wire.calls.load(Ordering::Acquire),
            if reply == Reply::Normal { 2 } else { 1 }
        );
        assert_eq!(
            store.companion_receipt(&review.id).await.unwrap().is_some(),
            reply == Reply::Normal
        );
        if reply == Reply::SettlementFailure {
            let received = store.companion_usage(&world).await.unwrap();
            assert_eq!(received[0].accounted, 42);
            assert_eq!(received[0].settlement, "Settled");
            assert!(
                !store
                    .companion_budget(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .guarded
            );
        }
        if reply == Reply::NoUsage {
            let approval = uuid::Uuid::new_v4().to_string();
            for _ in 0..2 {
                store
                    .correct_companion_usage(Correction {
                        world_id: world.clone(),
                        operation_id: review.id.clone(),
                        approval_id: approval.clone(),
                        previously_known: None,
                        previous_revision: 0,
                        confirmed_total: 57,
                        provider_ended: true,
                    })
                    .await
                    .unwrap();
            }
            let old: (i64, i64) =
                sqlx::query_as("SELECT consumed,held FROM companion_periods WHERE id=?")
                    .bind(&period.period_id)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
            assert_eq!(old, (57, 0));
            assert!(
                !store
                    .companion_budget(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .guarded
            );
        }
    }
}
