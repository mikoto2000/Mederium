//! Current Driver + full Native cycle with raw Fake I/O, never stub Completed.
use super::*;
#[cfg(feature = "diagnostic-dev")]
use crate::diagnostic::DiagnosticRun;
use crate::{
    catalog::PlaceDto,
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
    input: AtomicU64,
    step: AtomicU64,
    long: AtomicBool,
    exhaust_first_speaker: AtomicBool,
    summaries: AtomicU64,
    fatigue_inputs: AtomicU64,
    failure: AtomicU64,
    stamina_echo: SyncMutex<Option<zeroize::Zeroizing<String>>>,
}
impl RawWire for ScriptWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let body: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert!(matches!(
            body["model"].as_str(),
            Some("fixture-2026-01-01" | "fixture-2026-02-01")
        ));
        let input = self.input.load(Ordering::Relaxed).max(37);
        let own: serde_json::Value =
            serde_json::from_str(body["input"][1]["content"].as_str().unwrap()).unwrap();
        match endpoint {
            ModelEndpoint::ResponseInputTokens => {
                self.metadata.fetch_add(1, Ordering::Relaxed);
                Ok((
                    200,
                    serde_json::to_vec(
                        &serde_json::json!({"object":"response.input_tokens","input_tokens":input}),
                    )
                    .unwrap(),
                ))
            }
            ModelEndpoint::Responses => {
                self.generations.fetch_add(1, Ordering::Relaxed);
                let text = if let Some(candidates) = own.as_array() {
                    // H1 rates the supplied candidate IDs instead of generating prose.
                    self.summaries.fetch_add(1, Ordering::Relaxed);
                    let items: Vec<_> = candidates.iter().map(|candidate| {
                        serde_json::json!({"id": candidate["id"].as_str().unwrap(), "importance": 3})
                    }).collect();
                    serde_json::json!({"items": items}).to_string()
                } else if own.as_object().unwrap().len() == 1 && own.get("soul").is_some() {
                    let soul = own["soul"].as_str().unwrap();
                    let level = (1..=5).find(|n| soul == format!("level {n}")).unwrap_or(3);
                    let secret = self.stamina_echo.lock().unwrap();
                    let reason = secret
                        .as_ref()
                        .map(|s| s.as_str())
                        .unwrap_or("設定に基づく標準");
                    serde_json::json!({"staminaLevel":level,"reason":reason}).to_string()
                } else if own.get("ownMemorySource").is_some() {
                    self.summaries.fetch_add(1, Ordering::Relaxed);
                    "私は庭で静かに過ごした。".to_owned()
                } else if own["ownDecision"].is_object() {
                    if self.exhaust_first_speaker.swap(false, Ordering::Relaxed) {
                        // One long public line exhausts even a level-five resident.
                        "庭の様子が気持ちいいね。".repeat(40)
                    } else {
                        "庭の様子が気持ちいいね。".to_owned()
                    }
                } else if self.long.load(Ordering::Relaxed) {
                    let step = self.step.load(Ordering::Relaxed);
                    let system = body["input"][0]["content"].as_str().unwrap();
                    if system.contains("少し疲れている") || system.contains("かなり疲れている")
                    {
                        self.fatigue_inputs.fetch_add(1, Ordering::Relaxed);
                    }
                    let kind = if step < 30 {
                        "NORMAL"
                    } else {
                        match step % 18 {
                            0..=5 => "REST",
                            6..=11 => "MAINTENANCE",
                            _ => "NORMAL",
                        }
                    };
                    serde_json::json!({"wantsToSpeak":step.is_multiple_of(3),"speakingDesire":if step.is_multiple_of(3) {70}else{0},"reason":"庭の時間を楽しむ","currentActivity":format!("庭で過ごす{step}"),"activityKind":kind}).to_string()
                } else {
                    r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"庭を眺める","currentActivity":null,"activityKind":null}"#.to_owned()
                };
                let is_decision = own.get("name").is_some() && own["ownDecision"].is_null();
                let failure = if is_decision {
                    self.failure.swap(0, Ordering::AcqRel)
                } else {
                    0
                };
                let text = if failure == 1 { "{".to_owned() } else { text };
                let mut raw = response(&text, i64::try_from(input).unwrap(), 3);
                if failure == 2 {
                    let mut value: serde_json::Value = serde_json::from_slice(&raw).unwrap();
                    value.as_object_mut().unwrap().remove("usage");
                    value.as_object_mut().unwrap().remove("output");
                    raw = serde_json::to_vec(&value).unwrap();
                }
                Ok((200, raw))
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
        let outcome = native::execute_stamina_with_gateway(
            store,
            &gateway,
            &self.agent,
            clock,
            admission,
            flight,
            cancel,
        )
        .await?;
        // Native turns require memory traits independently of stamina.
        crate::resource_binding::tests::set_test_short_capacity(store, &self.agent, 12_000).await;
        Ok(outcome)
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
            crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections,
        )
        .await
    }
}
#[cfg(feature = "diagnostic-dev")]
async fn configured() -> (Generation2Store, SignalPermit) {
    configured_on(Generation2Store::memory().await.unwrap()).await
}
async fn configured_on(store: Generation2Store) -> (Generation2Store, SignalPermit) {
    let (store, signal) = crate::resource_binding::tests::fixture_on(store).await;
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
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
    (store, signal.permit())
}
#[cfg(feature = "diagnostic-dev")]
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
    assert_eq!(wire.metadata.load(Ordering::Relaxed), 0);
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
    assert_eq!(recovery["rawBefore"], 100000);
    assert_eq!(recovery["rawAfter"], 100000);
    assert_eq!(recovery["ownApplied"], 0);
    assert!(rows
        .iter()
        .any(|r| r["kind"] == "execution" && r["purpose"] == "Decision" && r["total"] == 40));
    let settled = rows
        .iter()
        .find(|r| {
            r["kind"] == "execution" && r["purpose"] == "Decision" && r["stage"] == "energySettled"
        })
        .unwrap();
    assert_eq!(settled["worldDelta"], 40);
    assert_eq!(settled["worldReleased"], 0);
    assert!(settled["energyDelta"].is_null());
    assert!(settled["energyReleased"].is_null());
    assert!(settled["discardedEnergyCredit"].is_null());
    std::fs::remove_dir_all(directory).unwrap();
}

fn command() -> String {
    uuid::Uuid::new_v4().to_string()
}
async fn token_setting(store: &Generation2Store) -> crate::resource_model::TokenModelSetting {
    let text: String = sqlx::query_scalar(
        "SELECT data FROM resource_token_model_versions ORDER BY revision DESC LIMIT 1",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    serde_json::from_str(&text).unwrap()
}
async fn prepare_campaign(store: Generation2Store) -> (Generation2Store, SignalPermit) {
    let (store, network) = configured_on(store).await;
    let mut catalog = store.catalog().await.unwrap();
    let mut profile = catalog.profiles.remove(0);
    profile.context_limit = 32768;
    store.save_profile(profile).await.unwrap();
    let mut setting = token_setting(&store).await;
    setting.profile_revision = 2;
    store.save_token_model(&command(), setting).await.unwrap();
    let world = catalog.world.unwrap();
    store.save_world(world.clone()).await.unwrap();
    let original = catalog.agents.remove(0);
    // Fresh residents are registered through the product API; no normal turn,
    // usage, energy, experience, summary or terminal result is inserted by SQL.
    for level in 1..=5 {
        let mut agent = original.clone();
        if level != 3 {
            agent.id = format!("33333333-3333-4333-8333-33333333333{level}");
            agent.revision = 0;
        } else {
            agent.revision = 1;
        }
        // SOUL is immutable after registration: the original keeps its level3 SOUL.
        if level != 3 {
            agent.markdown = format!("level {level}");
        }
        agent.name = format!("resident {level}");
        store.save_agent(agent).await.unwrap();
    }
    (store, network)
}
#[cfg(feature = "diagnostic-dev")]
#[tokio::test]
async fn current_native_five_hundred_normal_turns_preserve_resources_across_reopen() {
    let directory = std::env::temp_dir().join(format!("mederium-c5-long-{}", command()));
    let (store, network) =
        prepare_campaign(Generation2Store::open(&directory).await.unwrap()).await;
    let time = GameTime::new();
    let words = Arc::new(SyncMutex::new(Vec::new()));
    let mut driver = ResourceDriver::new(
        Arc::new(store),
        time.clone(),
        GameRandom {
            state: 1,
            words: words.clone(),
        },
    )
    .await
    .unwrap();
    let wire = Arc::new(ScriptWire::default());
    wire.input.store(20000, Ordering::Relaxed);
    wire.exhaust_first_speaker.store(true, Ordering::Relaxed);
    wire.long.store(true, Ordering::Relaxed);
    let trace_dir = directory.join("trace-before-reopen");
    let mut diagnostic =
        Some(DiagnosticRun::start(&trace_dir, driver.diagnostic_run_id(), true).unwrap());
    driver
        .store
        .resources()
        .attach_diagnostics(diagnostic.as_ref().unwrap().link());
    let catalog = driver.store.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    for agent in &catalog.agents {
        let result = driver
            .run_stopped(
                Assessment {
                    agent: agent.id.clone(),
                    time: time.clone(),
                    wire: wire.clone(),
                },
                ResourceNetworkSession::fixture(network.clone()),
                network.clone(),
                true,
            )
            .await
            .unwrap();
        assert_eq!(
            result.energy.unwrap().capacity(),
            result.energy.unwrap().level().capacity()
        );
        if agent.name.ends_with(['1', '3', '5']) {
            driver
                .accept_change(
                    &command(),
                    ResourceChange::Member {
                        agent_id: agent.id.clone(),
                        present: true,
                        revision: 1,
                    },
                    1,
                    1,
                )
                .await
                .unwrap();
        }
    }
    assert_eq!(wire.generations.load(Ordering::Relaxed), 5);
    driver
        .configure_world_vigor(&command(), &world, 0, "Calm")
        .await
        .unwrap();
    driver.start_fixture(network.clone()).await.unwrap();
    let mut cycle = Cycle {
        store: driver.store.clone(),
        time: time.clone(),
        wire: wire.clone(),
    };
    let mut spoken = 0;
    let mut silent = 0;
    for index in 0..500 {
        wire.step.store(index, Ordering::Relaxed);
        time.elapsed.fetch_add(180000, Ordering::AcqRel);
        let result = driver
            .tick(&cycle)
            .await
            .unwrap()
            .expect("scheduled real cycle");
        let ResourceTurnOutcome::Completed { receipt, failure } = result else {
            panic!("normal turn {index}: {result:?}")
        };
        assert!(failure.is_none(), "turn {index}: {failure:?}");
        match receipt.outcome.as_str() {
            "spoken" => spoken += 1,
            "silent" => silent += 1,
            other => panic!("turn {index}: {other}"),
        }
        if index == 165 || index == 330 {
            let revision = if index == 165 { 1 } else { 2 };
            driver
                .configure_world_vigor(
                    &command(),
                    &world,
                    revision,
                    if index == 165 { "Moderate" } else { "Lively" },
                )
                .await
                .unwrap();
        }
        if index % 50 == 49 {
            let before = driver
                .store
                .resources()
                .world(&world)
                .await
                .unwrap()
                .unwrap();
            let care = command();
            driver.care(&care, &world).await.unwrap();
            driver.care(&care, &world).await.unwrap();
            let after = driver
                .store
                .resources()
                .world(&world)
                .await
                .unwrap()
                .unwrap();
            assert_eq!((before.consumed, before.held), (after.consumed, after.held));
            let count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM care_energy_receipts WHERE command_id=?")
                    .bind(&care)
                    .fetch_one(&driver.store.resources().pool)
                    .await
                    .unwrap();
            assert_eq!(count, 5, "care includes both absent assessed residents");
        }
        if index == 249 {
            driver.control(ResourceControl::Stop, true).await.unwrap();
            let random = driver.state.lock().await.random.take().unwrap();
            let store = driver.store.clone();
            drop(cycle);
            drop(driver);
            Arc::try_unwrap(store).ok().unwrap().close().await;
            diagnostic.take().unwrap().finish();
            let generations = wire.generations.load(Ordering::Relaxed);
            driver = ResourceDriver::new(
                Arc::new(Generation2Store::open(&directory).await.unwrap()),
                time.clone(),
                random,
            )
            .await
            .unwrap();
            let run = DiagnosticRun::start(
                &directory.join("trace-after-reopen"),
                driver.diagnostic_run_id(),
                true,
            )
            .unwrap();
            driver.store.resources().attach_diagnostics(run.link());
            diagnostic = Some(run);
            cycle = Cycle {
                store: driver.store.clone(),
                time: time.clone(),
                wire: wire.clone(),
            };
            assert!(!driver.status().await.run_intent);
            assert!(driver.tick(&cycle).await.unwrap().is_none());
            assert_eq!(wire.generations.load(Ordering::Relaxed), generations);
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM resident_assessments WHERE stamina_level IS NOT NULL"
                )
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
                5
            );
            driver.start_fixture(network.clone()).await.unwrap();
        }
    }
    assert_eq!(spoken + silent, 500);
    assert!(spoken > 0 && silent > 0);
    let pool = &driver.store.resources().pool;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')"
        )
        .fetch_one(pool)
        .await
        .unwrap(),
        500
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM turn_recovery_receipts")
            .fetch_one(pool)
            .await
            .unwrap(),
        1500
    );
    let free: i64 = sqlx::query_scalar("SELECT count(*) FROM turn_no_inference_witness")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(free, 0, "zero energy still permits the necessary decisions");
    let debits: (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE after_raw=0) FROM speech_energy_debits",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(debits.0, spoken);
    assert!(debits.1 > 0);
    assert!(wire.summaries.load(Ordering::Relaxed) > 0);
    assert!(wire.fatigue_inputs.load(Ordering::Relaxed) > 0);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resident_energy WHERE raw>capacity OR held!=0"
        )
        .fetch_one(pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_heads WHERE revision>0")
            .fetch_one(pool)
            .await
            .unwrap(),
        3
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_executions WHERE purpose='Stamina'"
        )
        .fetch_one(pool)
        .await
        .unwrap(),
        5
    );
    let world_balance = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(world_balance.held, 0);
    driver.control(ResourceControl::Stop, true).await.unwrap();
    let report = serde_json::json!({"normalTurns":500,"spoken":spoken,"silent":silent,"freeTurns":free,"generations":wire.generations.load(Ordering::Relaxed),"metadata":wire.metadata.load(Ordering::Relaxed),"summaries":wire.summaries.load(Ordering::Relaxed),"fatigueInputs":wire.fatigue_inputs.load(Ordering::Relaxed),"randomWords":words.lock().unwrap().len(),"worldConsumed":world_balance.consumed,"worldHeld":world_balance.held,"residentCount":5,"presentCount":3,"reopens":1,"realHttp":0,"paidApi":0});
    println!("C5_LONG {report}");
    drop(cycle);
    let store = driver.store.clone();
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
    diagnostic.take().unwrap().finish();
    if let Ok(root) = std::env::var("MEDERIUM_C5_ARTIFACT_DIR") {
        let root = std::path::PathBuf::from(root);
        assert!(root.is_absolute());
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("long-current-native.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
        for name in ["trace-before-reopen", "trace-after-reopen"] {
            let target = root.join(name);
            std::fs::create_dir_all(&target).unwrap();
            for entry in std::fs::read_dir(directory.join(name)).unwrap() {
                let entry = entry.unwrap();
                if entry.path().extension().is_some_and(|v| v == "jsonl") {
                    std::fs::copy(entry.path(), target.join(entry.file_name())).unwrap();
                }
            }
        }
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[cfg(feature = "diagnostic-dev")]
#[tokio::test]
async fn failed_native_turn_end_energy_is_observed_without_free_recovery() {
    for mode in [1, 2] {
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
        let directory = std::env::temp_dir().join(format!("mederium-c5-failed-{}", command()));
        let diagnostic =
            DiagnosticRun::start(&directory, driver.diagnostic_run_id(), true).unwrap();
        driver
            .store
            .resources()
            .attach_diagnostics(diagnostic.link());
        let agent = driver.store.catalog().await.unwrap().agents[0].id.clone();
        let wire = Arc::new(ScriptWire::default());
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
                &command(),
                ResourceChange::Member {
                    agent_id: agent.clone(),
                    present: true,
                    revision: 1,
                },
                1,
                1,
            )
            .await
            .unwrap();
        driver.start_fixture(network.clone()).await.unwrap();
        wire.failure.store(mode, Ordering::Release);
        let cycle = Cycle {
            store: driver.store.clone(),
            time,
            wire: wire.clone(),
        };
        let ResourceTurnOutcome::Completed { receipt, failure } =
            driver.tick(&cycle).await.unwrap().unwrap()
        else {
            panic!("real terminal failure required")
        };
        assert_eq!(receipt.outcome, "failed");
        assert!(failure.is_some());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM turn_recovery_receipts")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let energy = driver
            .store
            .resources()
            .resource_resident(&agent)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        assert_eq!((energy.raw(), energy.held()), (100000, 0));
        assert_eq!(wire.generations.load(Ordering::Relaxed), 2);
        assert!(words.lock().unwrap().is_empty());
        diagnostic.finish();
        let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
        let rows: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let end = rows
            .iter()
            .find(|r| r["kind"] == "residentEnd")
            .expect("failed turn still needs actual post-cost ending energy");
        assert_eq!(end["raw"], energy.raw());
        assert_eq!(end["held"], energy.held());
        assert!(!rows.iter().any(|r| r["kind"] == "recovery"));
        if mode == 2 {
            assert!(rows.iter().any(|r| r["kind"] == "execution"
                && r["usage"] == "Unknown"
                && r["total"].is_null()
                && r["worldHeld"] == 0
                && r["energyHeld"].is_null()));
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
}

async fn fake_campaign<T>(
    store: Generation2Store,
    attach: impl FnOnce(&ResourceDriver<GameTime, GameRandom>) -> T,
) -> (serde_json::Value, T) {
    let (store, network) = prepare_campaign(store).await;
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
    let observer = attach(&driver);
    let wire = Arc::new(ScriptWire::default());
    wire.input.store(20000, Ordering::Relaxed);
    wire.long.store(true, Ordering::Relaxed);
    let catalog = driver.store.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    for agent in catalog.agents {
        driver
            .run_stopped(
                Assessment {
                    agent: agent.id.clone(),
                    time: time.clone(),
                    wire: wire.clone(),
                },
                ResourceNetworkSession::fixture(network.clone()),
                network.clone(),
                true,
            )
            .await
            .unwrap();
        if agent.name.ends_with(['1', '3', '5']) {
            driver
                .accept_change(
                    &command(),
                    ResourceChange::Member {
                        agent_id: agent.id,
                        present: true,
                        revision: 1,
                    },
                    1,
                    1,
                )
                .await
                .unwrap();
        }
    }
    driver.start_fixture(network).await.unwrap();
    let cycle = Cycle {
        store: driver.store.clone(),
        time: time.clone(),
        wire: wire.clone(),
    };
    for index in 0..36 {
        time.elapsed.fetch_add(180000, Ordering::AcqRel);
        wire.step.store(index, Ordering::Relaxed);
        let ResourceTurnOutcome::Completed { receipt, failure } =
            driver.tick(&cycle).await.unwrap().unwrap()
        else {
            panic!("normal current Native cycle required")
        };
        assert!(failure.is_none());
        assert!(matches!(receipt.outcome.as_str(), "spoken" | "silent"));
        if index == 17 {
            driver.care(&command(), &world).await.unwrap();
        }
    }
    driver.control(ResourceControl::Stop, true).await.unwrap();
    let pool = &driver.store.resources().pool;
    let outcomes: Vec<(i64, String)> =
        sqlx::query_as("SELECT number,outcome FROM simulation_turns ORDER BY number")
            .fetch_all(pool)
            .await
            .unwrap();
    let energy:Vec<(String,i64,i64,i64,i64)>=sqlx::query_as("SELECT e.agent_id,a.stamina_level,e.capacity,e.raw,e.held FROM resident_energy e JOIN resident_assessments a USING(agent_id) ORDER BY agent_id").fetch_all(pool).await.unwrap();
    let usage:Vec<(String,i64,i64)>=sqlx::query_as("SELECT e.purpose,count(*),sum(u.total) FROM resource_executions e JOIN resource_effective_usage u ON u.execution_id=e.id GROUP BY e.purpose ORDER BY e.purpose").fetch_all(pool).await.unwrap();
    let memory: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT agent_id,revision,compacted_through FROM memory_heads ORDER BY agent_id",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let experiences: Vec<(String, i64)> = sqlx::query_as(
        "SELECT agent_id,count(*) FROM experienced_turns GROUP BY agent_id ORDER BY agent_id",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let activities:Vec<(String,String,String)>=sqlx::query_as("SELECT a.agent_id,a.text,k.kind FROM current_activities a JOIN current_activity_kinds k USING(agent_id) ORDER BY agent_id").fetch_all(pool).await.unwrap();
    let summaries:Vec<String>=sqlx::query_scalar("SELECT s.text FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id ORDER BY h.agent_id").fetch_all(pool).await.unwrap();
    let balance = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    let history:Vec<(i64,String,Option<String>,String)>=sqlx::query_as("SELECT t.number,e.kind,e.subject_agent_id,e.payload FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id WHERE e.visibility='Place' ORDER BY t.number,e.sequence").fetch_all(pool).await.unwrap();
    let result = serde_json::json!({"history":history,"outcomes":outcomes,"energy":energy,"usage":usage,"memory":memory,"experiences":experiences,"activities":activities,"summaries":summaries,"worldConsumed":balance.consumed,"worldHeld":balance.held,"generations":wire.generations.load(Ordering::Relaxed),"metadata":wire.metadata.load(Ordering::Relaxed),"randomWords":*words.lock().unwrap(),"clockReads":time.reads.load(Ordering::Relaxed)});
    (result, observer)
}

#[cfg(feature = "diagnostic-dev")]
async fn invariant_campaign(mode: u8) -> serde_json::Value {
    let directory = std::env::temp_dir().join(format!("mederium-c5-invariant-{}", command()));
    let (result, diagnostic) = fake_campaign(Generation2Store::memory().await.unwrap(), |driver| {
        let diagnostic = if mode == 2 {
            DiagnosticRun::with_write_failure_for_test(&directory, driver.diagnostic_run_id())
                .unwrap()
        } else {
            DiagnosticRun::start(&directory, driver.diagnostic_run_id(), mode == 1).unwrap()
        };
        driver
            .store
            .resources()
            .attach_diagnostics(diagnostic.link());
        diagnostic
    })
    .await;
    diagnostic.finish();
    if mode == 0 {
        assert!(!directory.exists());
    } else {
        let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
        if mode == 2 {
            assert!(text.is_empty());
        } else {
            let rows: Vec<serde_json::Value> = text
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            assert_eq!(rows.last().unwrap()["complete"], true);
            assert!(rows.iter().all(|r| r["droppedRecords"] == 0));
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
    result
}

#[cfg(feature = "experiment-dev")]
#[tokio::test]
async fn isolated_database_uses_the_same_native_results_rng_and_accounting() {
    let (_trial, isolated) = crate::experiment::fresh_test_store().await;
    let (worker, ()) = fake_campaign(isolated, |_| ()).await;
    let (product, ()) = fake_campaign(Generation2Store::memory().await.unwrap(), |_| ()).await;
    assert_eq!(worker["outcomes"].as_array().unwrap().len(), 36);
    assert!(!worker["randomWords"].as_array().unwrap().is_empty());
    assert_eq!(worker, product);
}

#[cfg(feature = "diagnostic-dev")]
#[tokio::test]
async fn current_native_trace_on_off_and_actual_writer_failure_preserve_results_accounts_rng_and_clock(
) {
    let disabled = invariant_campaign(0).await;
    let enabled = invariant_campaign(1).await;
    let failed = invariant_campaign(2).await;
    assert_eq!(disabled, enabled);
    assert_eq!(disabled, failed);
    println!("C5_INVARIANCE trace off/on/real write failure: 36 normal turns each, identical outcomes/energy/usage/Memory/activity/clock/RNG; real API 0");
}

#[cfg(feature = "diagnostic-dev")]
#[tokio::test]
async fn current_native_model_revision_budget_dormant_renewal_and_explicit_stop_keep_distinct_state(
) {
    let (store, network) = configured().await;
    let time = GameTime::new();
    let words = Arc::new(SyncMutex::new(Vec::new()));
    let driver = ResourceDriver::new(
        Arc::new(store),
        time.clone(),
        GameRandom { state: 1, words },
    )
    .await
    .unwrap();
    let directory = std::env::temp_dir().join(format!("mederium-c5-model-budget-{}", command()));
    let diagnostic = DiagnosticRun::start(&directory, driver.diagnostic_run_id(), true).unwrap();
    driver
        .store
        .resources()
        .attach_diagnostics(diagnostic.link());
    let catalog = driver.store.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    let agent = catalog.agents[0].id.clone();
    let wire = Arc::new(ScriptWire::default());
    wire.long.store(true, Ordering::Relaxed);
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
            &command(),
            ResourceChange::Member {
                agent_id: agent.clone(),
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    driver.start_fixture(network.clone()).await.unwrap();
    let cycle = Cycle {
        store: driver.store.clone(),
        time: time.clone(),
        wire: wire.clone(),
    };
    for _ in 0..8 {
        time.elapsed.fetch_add(180000, Ordering::AcqRel);
        let ResourceTurnOutcome::Completed { receipt, failure } =
            driver.tick(&cycle).await.unwrap().unwrap()
        else {
            panic!("normal spoken required")
        };
        assert!(failure.is_none());
        assert_eq!(receipt.outcome, "spoken");
    }
    driver.control(ResourceControl::Stop, true).await.unwrap();
    let before = driver
        .store
        .resources()
        .resource_resident(&agent)
        .await
        .unwrap()
        .unwrap();
    let energy = before.energy.unwrap();
    assert!(energy.raw() < energy.capacity());
    let balance = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    let mut profile = driver.store.catalog().await.unwrap().profiles.remove(0);
    profile.model_id = "fixture-2026-02-01".into();
    driver
        .accept_change(&command(), ResourceChange::Profile(profile), 1, 1)
        .await
        .unwrap();
    assert!(
        driver.start_fixture(network.clone()).await.is_err(),
        "changed source cannot use the stale capability"
    );
    let mut setting = token_setting(&driver.store).await;
    setting.profile_revision = 2;
    driver.save_token_model(&command(), setting).await.unwrap();
    let after = driver
        .store
        .resources()
        .resource_resident(&agent)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.energy, Some(energy));
    let after_balance = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            after_balance.period_id,
            after_balance.consumed,
            after_balance.held
        ),
        (balance.period_id, balance.consumed, balance.held)
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_executions WHERE purpose='Stamina'"
        )
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap(),
        1
    );
    let current = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    driver
        .configure_world(
            &command(),
            &world,
            current.revision,
            crate::resource_player::PlayerWorldConfiguration {
                mode: "Capped".into(),
                limit: Some(current.consumed.to_string()),
                cycle: "Manual".into(),
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
        )
        .await
        .unwrap();
    driver.start_fixture(network.clone()).await.unwrap();
    time.elapsed.fetch_add(180000, Ordering::AcqRel);
    let calls = wire.generations.load(Ordering::Relaxed);
    assert!(driver.tick(&cycle).await.unwrap().is_none());
    assert_eq!(wire.generations.load(Ordering::Relaxed), calls);
    assert!(driver.status().await.run_intent);
    assert_eq!(driver.status().await.lifecycle, "Dormant");
    let metadata = wire.metadata.load(Ordering::Relaxed);
    time.elapsed.fetch_add(180000, Ordering::AcqRel);
    assert!(driver.tick(&cycle).await.unwrap().is_none());
    assert_eq!(wire.metadata.load(Ordering::Relaxed), metadata);
    let old = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    driver
        .renew_world_period(&command(), &world, old.revision)
        .await
        .unwrap();
    time.elapsed.fetch_add(180000, Ordering::AcqRel);
    let ResourceTurnOutcome::Completed { receipt, failure } =
        driver.tick(&cycle).await.unwrap().unwrap()
    else {
        panic!("renewal reconsiders existing intent")
    };
    assert_eq!(receipt.outcome, "spoken");
    assert!(failure.is_none());
    let renewed = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(renewed.period_id, old.period_id);
    assert_eq!(renewed.consumed, 80);
    driver.control(ResourceControl::Stop, true).await.unwrap();
    let current = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    driver
        .renew_world_period(&command(), &world, current.revision)
        .await
        .unwrap();
    time.elapsed.fetch_add(180000, Ordering::AcqRel);
    let calls = wire.generations.load(Ordering::Relaxed);
    assert!(driver.tick(&cycle).await.unwrap().is_none());
    assert!(!driver.status().await.run_intent);
    assert_eq!(wire.generations.load(Ordering::Relaxed), calls);
    diagnostic.finish();
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(rows
        .iter()
        .any(|r| r["kind"] == "runReason" && r["reason"] == "worldAdmissionInsufficient"));
    assert!(
        rows.iter()
            .any(|r| r["kind"] == "runReason" && r["reason"] == "readinessReconsidered"),
        "actual budget/scene reconsideration needs a specific cause"
    );
    std::fs::remove_dir_all(directory).unwrap();
}

#[cfg(windows)]
#[cfg(feature = "diagnostic-dev")]
#[tokio::test]
async fn current_native_credential_echo_never_becomes_a_diagnostic_stamina_reason() {
    struct OwnedKey(String);
    impl Drop for OwnedKey {
        fn drop(&mut self) {
            let _ = crate::credentials::Generation2CredentialVault.delete(&self.0, 1);
        }
    }
    let (store, network) = configured().await;
    let mut catalog = store.catalog().await.unwrap();
    let mut connection = catalog.connections.remove(0);
    connection.id = command();
    connection.revision = 0;
    connection.auth_mode = "bearer".into();
    store.save_connection(connection.clone()).await.unwrap();
    let mut profile = catalog.profiles.remove(0);
    profile.id = command();
    profile.connection_id = connection.id.clone();
    profile.revision = 0;
    store.save_profile(profile.clone()).await.unwrap();
    let mut setting = token_setting(&store).await;
    setting.profile_id = profile.id.clone();
    setting.profile_revision = 1;
    setting.revision = 0;
    store.save_token_model(&command(), setting).await.unwrap();
    let mut agent = catalog.agents[0].clone();
    agent.model_profile_id = Some(profile.id);
    store.save_agent(agent).await.unwrap();
    let time = GameTime::new();
    let driver = ResourceDriver::new(
        Arc::new(store),
        time.clone(),
        GameRandom {
            state: 1,
            words: Arc::new(SyncMutex::new(Vec::new())),
        },
    )
    .await
    .unwrap();
    let owned = OwnedKey(connection.id.clone());
    let secret = zeroize::Zeroizing::new(format!(
        "x{}",
        &uuid::Uuid::new_v4().simple().to_string()[..7]
    ));
    driver
        .store_credential(
            &crate::credential_commands::CredentialMutation {
                command_id: command(),
                connection_id: owned.0.clone(),
                connection_revision: 1,
                credential_revision: 0,
            },
            secret.clone(),
            true,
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
        .review(driver.store.native_catalog(), &owned.0, 1, &route, 0)
        .await
        .unwrap();
    consent
        .approve_generation2(
            &driver.store,
            &command(),
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            1,
        )
        .await
        .unwrap();
    let agent = catalog.agents[0].id.clone();
    // The short owned dummy passes the general reason policy. Safety here must
    // come from the actual authorized credential echo check, not that policy.
    let candidate = serde_json::json!({"staminaLevel":3,"reason":secret.as_str()}).to_string();
    let sample = ResourceResidentView {
        state: crate::resource_ledger::ResidentAssessmentState::Assessed,
        revision: 1,
        energy: Some(mederium_domain::resources::energy::Energy::full(
            mederium_domain::resources::energy::StaminaLevel::new(3).unwrap(),
        )),
    };
    let projection =
        crate::diagnostic::stamina_observation(&agent, &command(), &sample, Some(&candidate))
            .unwrap();
    assert!(serde_json::to_value(projection).unwrap()["reason"].is_string());
    let directory = std::env::temp_dir().join(format!("mederium-c5-secret-{}", command()));
    let diagnostic = DiagnosticRun::start(&directory, driver.diagnostic_run_id(), true).unwrap();
    driver
        .store
        .resources()
        .attach_diagnostics(diagnostic.link());
    let wire = Arc::new(ScriptWire::default());
    *wire.stamina_echo.lock().unwrap() = Some(secret.clone());
    let result = driver
        .run_stopped(
            Assessment {
                agent: agent.clone(),
                time,
                wire: wire.clone(),
            },
            ResourceNetworkSession::fixture(network.clone()),
            network,
            true,
        )
        .await;
    assert!(result.is_err());
    let resident = driver
        .store
        .resources()
        .resource_resident(&agent)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        resident.state,
        crate::resource_ledger::ResidentAssessmentState::Pending
    );
    assert!(resident.energy.is_none());
    let world = driver.store.catalog().await.unwrap().world.unwrap().id;
    let balance = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((balance.consumed, balance.held), (40, 0));
    assert_eq!(wire.generations.load(Ordering::Relaxed), 1);
    diagnostic.finish();
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    assert!(!text.contains(secret.as_str()));
    let rows: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let event = rows.iter().find(|r| r["kind"] == "stamina").unwrap();
    assert!(event["reason"].is_null());
    assert_eq!(event["reasonState"], "notAssessed");
    driver
        .remove_credential(
            &crate::credential_commands::CredentialMutation {
                command_id: command(),
                connection_id: owned.0.clone(),
                connection_revision: 1,
                credential_revision: 1,
            },
            true,
        )
        .await
        .unwrap();
    assert!(crate::credentials::Generation2CredentialVault
        .read_for_dispatch(&owned.0, 1)
        .is_err());
    drop(owned);
    std::fs::remove_dir_all(directory).unwrap();
}

#[cfg(feature = "diagnostic-dev")]
#[path = "resource_c5_performance.rs"]
mod performance;
