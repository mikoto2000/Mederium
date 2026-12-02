//! Current Driver + full Native cycle with raw Fake I/O, never stub Completed.
use super::*;
use crate::{
    catalog::PlaceDto,
    diagnostic::DiagnosticRun,
    resource_fake_wire_tests::{limits, response, FixedNetwork},
    resource_gateway::{ResourceGateway, ResourceGatewayFailure},
    resource_ledger::{ResourceResidentView, WorldConfiguration},
    resource_management::ResourceChange,
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
#[derive(Clone)]
struct GameTime {
    elapsed: Arc<AtomicU64>,
    reads: Arc<AtomicU64>,
}
impl GameTime {
    fn new() -> Self {
        Self {
            elapsed: Arc::new(AtomicU64::new(0)),
            reads: Arc::new(AtomicU64::new(0)),
        }
    }
    fn reading(&self) -> Result<ClockReading, Error> {
        Ok(ClockReading {
            utc_ms: self
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?,
            monotonic_ms: self.monotonic_millis(),
        })
    }
}
impl Clock for GameTime {
    fn monotonic_millis(&self) -> u64 {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.elapsed.load(Ordering::Acquire)
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        Ok(
            1 + i64::try_from(self.elapsed.load(Ordering::Acquire) / 1000)
                .map_err(|_| Error::Overflow)?,
        )
    }
}
struct GameRandom {
    state: u64,
    words: Arc<SyncMutex<Vec<u64>>>,
}
impl RandomSource for GameRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut word = self.state;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d049bb133111eb);
        word ^= word >> 31;
        self.words.lock().unwrap().push(word);
        Ok(word)
    }
}
#[derive(Default)]
struct ScriptWire {
    metadata: AtomicU64,
    generations: AtomicU64,
}
impl RawWire for ScriptWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let body: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert_eq!(body["model"], "fixture-2026-01-01");
        let own: serde_json::Value =
            serde_json::from_str(body["input"][1]["content"].as_str().unwrap()).unwrap();
        match endpoint {
            ModelEndpoint::ResponseInputTokens => {
                self.metadata.fetch_add(1, Ordering::Relaxed);
                Ok((
                    200,
                    br#"{"object":"response.input_tokens","input_tokens":37}"#.to_vec(),
                ))
            }
            ModelEndpoint::Responses => {
                self.generations.fetch_add(1, Ordering::Relaxed);
                let text = if own.as_object().unwrap().len() == 1 && own.get("soul").is_some() {
                    r#"{"staminaLevel":3,"reason":"設定に基づく標準"}"#.to_owned()
                } else if own.get("ownMemorySource").is_some() {
                    "私は庭で静かに過ごした。".to_owned()
                } else if own["ownDecision"].is_object() {
                    "庭の様子が気持ちいいね。".to_owned()
                } else {
                    r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"庭を眺める","currentActivity":null,"activityKind":null}"#.to_owned()
                };
                Ok((200, response(&text, 37, 3)))
            }
            _ => panic!("only finite current Responses/count wire requests are scripted"),
        }
    }
}
struct Assessment {
    agent: String,
    time: GameTime,
    wire: Arc<ScriptWire>,
}
impl ResourceStoppedBackend for Assessment {
    type Output = ResourceResidentView;
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<Self::Output, ResourceGatewayFailure> {
        let now = || self.time.reading();
        let mut gateway = ResourceGateway::new(store, &FixedNetwork, &FixedNetwork, &now, limits());
        gateway.test_wire = Some(self.wire);
        native::execute_stamina_with_gateway(
            store,
            &gateway,
            &self.agent,
            clock,
            admission,
            flight,
            cancel,
        )
        .await
    }
}
struct Cycle {
    store: Arc<Generation2Store>,
    time: GameTime,
    wire: Arc<ScriptWire>,
}
impl ResourceCycleBackend for Cycle {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let now = || self.time.reading();
        let mut gateway =
            ResourceGateway::new(&self.store, &FixedNetwork, &FixedNetwork, &now, limits());
        gateway.test_wire = Some(self.wire.clone());
        native::run_cycle_with_gateway(
            &self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
        )
        .await
    }
}
async fn configured() -> (Generation2Store, SignalPermit) {
    let (store, original) = crate::resource_gateway::tests::fixture().await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    store
        .save_place(PlaceDto {
            id: "22222222-2222-4222-8222-222222222222".into(),
            world_id: world.id.clone(),
            name: "garden".into(),
            markdown: "public garden".into(),
            revision: 0,
        })
        .await
        .unwrap();
    store
        .resources()
        .configure(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbd",
            &world.id,
            0,
            WorldConfiguration {
                policy: Policy::capped(
                    100_000_000,
                    mederium_domain::resources::world::Cycle::Manual,
                )
                .unwrap(),
                cycle: mederium_domain::resources::world::Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let route = RouteSnapshot::new(
        "https://api.openai.com/v1",
        &["8.8.8.8:443".parse().unwrap()],
        "offline-network",
        Some(7),
    )
    .unwrap();
    let consent = RouteConsentService::new();
    let review = consent
        .review(
            store.native_catalog(),
            &catalog.connections[0].id,
            1,
            &route,
            0,
        )
        .await
        .unwrap();
    consent
        .approve_generation2(
            &store,
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbe",
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            1,
        )
        .await
        .unwrap();
    (store, original.signal().clone())
}
#[tokio::test]
async fn current_native_cycle_records_fresh_stamina_without_extra_generation_or_rng() {
    let (store, network) = configured().await;
    let time = GameTime::new();
    let words = Arc::new(SyncMutex::new(Vec::new()));
    let driver = ResourceDriver::new(
        Arc::new(store),
        time.clone(),
        GameRandom {
            state: 1,
            words: words.clone(),
        },
    )
    .await
    .unwrap();
    let directory =
        std::env::temp_dir().join(format!("mederium-c5-current-{}", uuid::Uuid::new_v4()));
    let diagnostic = DiagnosticRun::start(&directory, driver.diagnostic_run_id(), true).unwrap();
    driver
        .store
        .resources()
        .attach_diagnostics(diagnostic.link());
    let wire = Arc::new(ScriptWire::default());
    let agent = driver.store.catalog().await.unwrap().agents[0].id.clone();
    driver
        .run_stopped(
            Assessment {
                agent: agent.clone(),
                time: time.clone(),
                wire: wire.clone(),
            },
            ResourceNetworkSession::fixture(network.clone()),
            network.clone(),
            true,
        )
        .await
        .unwrap();
    driver
        .accept_change(
            &uuid::Uuid::new_v4().to_string(),
            ResourceChange::Member {
                agent_id: agent,
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    driver.start_fixture(network).await.unwrap();
    let cycle = Cycle {
        store: driver.store.clone(),
        time,
        wire: wire.clone(),
    };
    let outcome = driver.tick(&cycle).await.unwrap().unwrap();
    let ResourceTurnOutcome::Completed { receipt, failure } = outcome else {
        panic!("expected an actual Native cycle result")
    };
    assert_eq!(receipt.outcome, "silent");
    assert!(failure.is_none());
    let normal: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')",
    )
    .fetch_one(&driver.store.resources().pool)
    .await
    .unwrap();
    assert_eq!(normal, 1);
    assert_eq!(wire.generations.load(Ordering::Relaxed), 2);
    assert_eq!(wire.metadata.load(Ordering::Relaxed), 2);
    assert!(words.lock().unwrap().is_empty());
    diagnostic.finish();
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let assessment = rows
        .iter()
        .find(|r| r["kind"] == "stamina")
        .expect("fresh validated assessment must be observed");
    assert_eq!(assessment["level"], 3);
    assert_eq!(assessment["capacity"], 100000);
    assert_eq!(assessment["reason"], "設定に基づく標準");
    let start = rows
        .iter()
        .find(|r| r["kind"] == "residentStart")
        .expect("committed admission observes actual starting energy");
    assert_eq!(start["raw"], 100000);
    assert_eq!(start["held"], 0);
    assert_eq!(start["decisionSelected"], true);
    let end = rows
        .iter()
        .find(|r| r["kind"] == "turnEnd")
        .expect("actual terminal commit must be observed");
    assert_eq!(end["outcome"], "silent");
    assert!(rows
        .iter()
        .any(|r| r["kind"] == "decision" && r["wants"] == false));
    let lottery = rows.iter().find(|r| r["kind"] == "lottery").unwrap();
    assert_eq!(lottery["total"], "0");
    assert!(lottery["draw"].is_null());
    let recovery = rows.iter().find(|r| r["kind"] == "recovery").unwrap();
    assert_eq!(recovery["rawBefore"], 99960);
    assert_eq!(recovery["rawAfter"], 100000);
    assert_eq!(recovery["ownApplied"], 40);
    assert!(rows
        .iter()
        .any(|r| r["kind"] == "execution" && r["purpose"] == "Decision" && r["total"] == 40));
    std::fs::remove_dir_all(directory).unwrap();
}
