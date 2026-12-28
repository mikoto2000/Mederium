use super::{ObservationOpen, Window, WindowMode};
use crate::{
    dispatch_permit::SignalPermit,
    generation2::Generation2Store,
    resource_binding::tests::assessed_fixture_with_interface,
    resource_driver::{
        run_cycle_with_gateway, ResourceCycleBackend, ResourceDriver, ResourceFlight, TurnTiming,
    },
    resource_fake_wire_tests::{limits, response, FixedNetwork},
    resource_gateway::ResourceGateway,
    resource_ledger::ResourceClockSession,
    resource_turn_runner::{ResourceTurnOutcome, TurnRetryPolicy},
    transport::{ModelEndpoint, RawWire, TransportFailure, TransportLimits},
};
use mederium_domain::{budget::ClockReading, Error};
use mederium_engine::{Clock, RandomSource};
use serde_json::{json, Value};
use sqlx::Row;
use std::{
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::sync::{watch, Notify};

const SPEECH: &str = "庭で話しましょう。";

#[derive(Clone, Default)]
struct ControlClock(Arc<AtomicU64>);

impl Clock for ControlClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1 + (self.monotonic_millis() / 1000) as i64)
    }
}

#[derive(Clone, Default)]
struct FixedLottery(Arc<AtomicU64>);

impl RandomSource for FixedLottery {
    fn next_u64(&mut self) -> Result<u64, Error> {
        self.0.fetch_add(1, Ordering::AcqRel);
        Ok(u64::MAX)
    }
}

#[derive(Default)]
struct ScriptedWire {
    requests: Mutex<Vec<Value>>,
    utterance_waiting: Notify,
    release_utterance: Notify,
}

impl RawWire for ScriptedWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(endpoint, ModelEndpoint::Responses);
        let request: Value = serde_json::from_slice(body).unwrap();
        let input: Value =
            serde_json::from_str(request["input"][1]["content"].as_str().unwrap()).unwrap();
        let is_utterance = !input["ownDecision"].is_null();
        let mut requests = self.requests.lock().unwrap();
        let (text, output) = match (requests.len(), is_utterance) {
            (0, false) => (
                r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":null,"activityKind":null}"#,
                3,
            ),
            (1, false) => (
                r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"fixture","currentActivity":null,"activityKind":null}"#,
                4,
            ),
            (2, true) => (SPEECH, 5),
            _ => panic!("unexpected or repeated wire request"),
        };
        requests.push(request);
        Ok((200, response(text, 37, output)))
    }

    fn before_response(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            let utterance = self.requests.lock().unwrap().len() == 3;
            if utterance {
                self.utterance_waiting.notify_one();
                self.release_utterance.notified().await;
            }
        })
    }
}

struct NativeCycle {
    store: Arc<Generation2Store>,
    wire: Arc<ScriptedWire>,
}

impl ResourceCycleBackend for NativeCycle {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let reading: ClockReading = clock.observed_reading().ok_or(Error::GateClosed)?;
        let now = || Ok(reading);
        let mut gateway = ResourceGateway::new_product(
            &self.store,
            &FixedNetwork,
            &FixedNetwork,
            &now,
            TransportLimits {
                total: Duration::from_secs(15),
                ..limits()
            },
        );
        gateway.test_wire = Some(self.wire.clone());
        Box::pin(run_cycle_with_gateway(
            &self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
            TurnRetryPolicy::Observation,
        ))
        .await
    }
}

type Driver = ResourceDriver<ControlClock, FixedLottery>;
type Balance = (i64, i64);

#[derive(Debug, PartialEq, Eq)]
struct Execution {
    turn: i64,
    purpose: String,
    world: String,
    resident: String,
    current_period: bool,
    reservation_total: Option<i64>,
    world_held: i64,
    claimed: bool,
    usage: Option<i64>,
    settled: Option<i64>,
    released: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    timing: Option<TurnTiming>,
    lifecycle: &'static str,
    intent: bool,
    busy: bool,
    last_error: Option<Error>,
    generation: i64,
    public_view: Value,
    world: Balance,
    resident: Balance,
    turns: Vec<(i64, Option<String>)>,
    executions: Vec<Execution>,
}

async fn read_observation(driver: &Driver) -> Observation {
    let status = driver.status().await;
    let store = driver.store();
    let snapshot = store.player_snapshot().await.unwrap();
    let pool = &store.resources().pool;
    let world = sqlx::query_as("SELECT consumed,held FROM world_token_periods")
        .fetch_one(pool)
        .await
        .unwrap();
    let resident = sqlx::query_as("SELECT raw,held FROM resident_energy")
        .fetch_one(pool)
        .await
        .unwrap();
    let turns = sqlx::query_as("SELECT number,outcome FROM simulation_turns ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap();
    // Deterministic owner, purpose and turn number identify each execution
    // across the two stores, whose runtime-created UUIDs intentionally differ.
    let executions = sqlx::query(
        "SELECT t.number,e.purpose,e.world_id,e.agent_id,
         e.period_id = w.current_period AS current_period,e.reservation_total,h.held,
         EXISTS(SELECT 1 FROM resource_dispatch_claims c WHERE c.execution_id=e.id) AS claimed,
         u.total,a.target,a.released
         FROM resource_executions e JOIN simulation_turns t ON t.id=e.turn_id
         JOIN world_token_settings w ON w.world_id=e.world_id
         JOIN resource_world_account_state h ON h.execution_id=e.id
         LEFT JOIN resource_effective_usage u ON u.execution_id=e.id AND u.status='Known'
         LEFT JOIN resource_account_versions a ON a.execution_id=e.id
           AND a.account='World' AND a.usage_revision=u.revision
         ORDER BY e.rowid",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| Execution {
        turn: row.get("number"),
        purpose: row.get("purpose"),
        world: row.get("world_id"),
        resident: row.get("agent_id"),
        current_period: row.get("current_period"),
        reservation_total: row.get("reservation_total"),
        world_held: row.get("held"),
        claimed: row.get("claimed"),
        usage: row.get("total"),
        settled: row.get("target"),
        released: row.get("released"),
    })
    .collect();
    Observation {
        timing: status.turn_timing,
        lifecycle: status.lifecycle,
        intent: status.run_intent,
        busy: status.busy,
        last_error: status.last_error,
        generation: status.observation_generation,
        public_view: json!({
            "world": snapshot.catalog.world,
            "place": snapshot.catalog.place,
            "agents": snapshot.catalog.agents,
            "residents": snapshot.residents.iter().map(|resident| json!({
                "id": resident.id, "place": resident.place_id, "gauge": resident.gauge,
                "activity": resident.activity,
            })).collect::<Vec<_>>(),
            "memberships": snapshot.memberships, "timeline": snapshot.timeline,
        }),
        world,
        resident,
        turns,
        executions,
    }
}

async fn round_trip(driver: &Driver, display: Option<(&Window, &ObservationOpen)>) -> Observation {
    let before = read_observation(driver).await;
    let hwnd = display.map(|(window, _)| window.hwnd().unwrap());
    if let Some((window, open)) = display {
        open.set_window_mode(window, WindowMode::Compact).unwrap();
        assert!(matches!(open.request().window_mode, WindowMode::Compact));
        assert_eq!(Some(window.hwnd().unwrap()), hwnd);
        let size = window
            .inner_size()
            .unwrap()
            .to_logical::<f64>(window.scale_factor().unwrap());
        assert!(size.width < 421.0 && size.height < 341.0);
    }
    assert_eq!(read_observation(driver).await, before);
    if let Some((window, open)) = display {
        open.set_window_mode(window, WindowMode::Normal).unwrap();
        assert!(matches!(open.request().window_mode, WindowMode::Normal));
        assert_eq!(Some(window.hwnd().unwrap()), hwnd);
    }
    assert_eq!(read_observation(driver).await, before);
    before
}

async fn run(display: Option<(&Window, &ObservationOpen)>) -> (Vec<Observation>, Vec<Value>, u64) {
    let (store, network, _) =
        assessed_fixture_with_interface(Generation2Store::memory().await.unwrap(), Some(7)).await;
    let store = Arc::new(store);
    let interval = u64::from(
        store
            .catalog()
            .await
            .unwrap()
            .world
            .unwrap()
            .interval_seconds,
    ) * 1000;
    let time = ControlClock::default();
    let lottery = FixedLottery::default();
    let driver = ResourceDriver::new(store.clone(), time.clone(), lottery.clone())
        .await
        .unwrap();
    let wire = Arc::new(ScriptedWire::default());
    let cycle = NativeCycle {
        store,
        wire: wire.clone(),
    };
    let initial = read_observation(&driver).await;
    driver.start_fixture(network.permit()).await.unwrap();
    let first = Box::pin(driver.tick(&cycle)).await.unwrap().unwrap();
    assert!(
        matches!(first, ResourceTurnOutcome::Completed { receipt, failure: None }
        if receipt.number == 1 && receipt.outcome == "silent")
    );

    time.0.store(interval / 2, Ordering::Release);
    let waiting = round_trip(&driver, display).await;
    assert_eq!(
        waiting.timing,
        Some(TurnTiming::Waiting {
            remaining_ms: interval / 2
        })
    );
    assert!(waiting.intent && !waiting.busy);
    assert!(Box::pin(driver.tick(&cycle)).await.unwrap().is_none());
    assert_eq!(wire.requests.lock().unwrap().len(), 1);

    time.0.store(interval, Ordering::Release);
    let check_pending = async {
        wire.utterance_waiting.notified().await;
        let pending = round_trip(&driver, display).await;
        assert_eq!(pending.timing, Some(TurnTiming::Processing));
        assert!(pending.intent && pending.busy);
        let utterance = pending.executions.last().unwrap();
        assert_eq!(
            (utterance.turn, utterance.purpose.as_str()),
            (2, "Utterance")
        );
        assert!(utterance.claimed && utterance.usage.is_none() && utterance.settled.is_none());
        assert_eq!(pending.world, (initial.world.0 + 81, 0));
        assert_eq!(wire.requests.lock().unwrap().len(), 3);
        wire.release_utterance.notify_one();
        pending
    };
    let (second, pending) = tokio::join!(Box::pin(driver.tick(&cycle)), check_pending);
    assert!(
        matches!(second.unwrap().unwrap(), ResourceTurnOutcome::Completed { receipt, failure: None }
        if receipt.number == 2 && receipt.outcome == "spoken")
    );
    let settled = read_observation(&driver).await;
    assert_eq!(settled.generation, waiting.generation);
    assert!(settled.intent && !settled.busy);
    assert_eq!(
        settled.turns,
        [(1, Some("silent".into())), (2, Some("spoken".into()))]
    );
    assert_eq!(settled.world, (initial.world.0 + 123, 0));
    assert!(settled.resident.0 < pending.resident.0);
    assert_eq!(settled.resident.1, 0);
    let last = settled.public_view["timeline"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(last["kind"], "UtterancePublished");
    assert_eq!(last["text"], SPEECH);
    assert_eq!(settled.executions.len(), 3);
    for (execution, expected) in settled.executions.iter().zip([40, 41, 42]) {
        assert!(execution.claimed);
        assert_eq!(
            Some(execution.world.as_str()),
            settled.public_view["world"]["id"].as_str()
        );
        assert_eq!(
            Some(execution.resident.as_str()),
            settled.public_view["residents"][0]["id"].as_str()
        );
        // Live turns register postpaid executions under the world and resident.
        // Unsettled legacy holds do not belong to these new requests.
        assert!(execution.current_period && execution.reservation_total.is_none());
        assert_eq!(execution.world_held, 0);
        assert_eq!(
            (execution.usage, execution.settled, execution.released),
            (Some(expected), Some(expected), Some(0))
        );
    }
    let requests = wire.requests.lock().unwrap().clone();
    let draws = lottery.0.load(Ordering::Acquire);
    assert_eq!(draws, 1);
    (vec![initial, waiting, pending, settled], requests, draws)
}

pub(super) async fn exercise(window: &Window) {
    let open = ObservationOpen::default();
    tokio::time::timeout(Duration::from_secs(25), async {
        let control = run(None).await;
        let switched = run(Some((window, &open))).await;
        assert_eq!(switched, control);
    })
    .await
    .expect("the paired native runs must reach the same completed turn");
    println!(
        "paired clock, public observations, wire order, reservations, usage and balances match"
    );
}
