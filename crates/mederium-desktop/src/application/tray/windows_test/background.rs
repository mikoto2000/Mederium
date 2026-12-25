//! Exercise the real scheduler and turn pipeline. Replace only raw I/O and clock.
use super::*;
use crate::{
    dispatch_permit::PermitSignal,
    resource_driver::run_cycle_with_gateway,
    resource_fake_wire_tests::{limits, response, FixedNetwork},
    resource_gateway::ResourceGateway,
    resource_turn_runner::TurnRetryPolicy,
    transport::{ModelEndpoint, RawWire, TransportFailure, TransportLimits},
};
use mederium_domain::budget::ClockReading;
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection, SqlitePool};

const CASE: &str = "MEDERIUM_IMP096_TRAY_ACCOUNTING";
const DECISION: &str = r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"隔離試験","currentActivity":null,"activityKind":null}"#;
const USAGE: i64 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Unknown,
    Known,
}

impl Mode {
    pub(super) fn requested() -> Option<Self> {
        match std::env::var(CASE).as_deref() {
            Ok("unknown") => Some(Self::Unknown),
            Ok("known") => Some(Self::Known),
            _ => None,
        }
    }
}

struct DecisionWire {
    mode: Mode,
    writes: AtomicU64,
    third_sent: Notify,
}

impl DecisionWire {
    fn new(mode: Mode) -> Self {
        Self {
            mode,
            writes: AtomicU64::new(0),
            third_sent: Notify::new(),
        }
    }
}

impl RawWire for DecisionWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        _: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(endpoint, ModelEndpoint::Responses);
        let n = self.writes.fetch_add(1, Ordering::AcqRel) + 1;
        assert!(n <= 3, "unexpected resend or fourth send");
        if n == 3 {
            self.third_sent.notify_one();
        }
        Ok((200, response(DECISION, 37, 3)))
    }

    fn response_delay(&self) -> Duration {
        if self.mode == Mode::Unknown && self.writes.load(Ordering::Acquire) == 3 {
            Duration::from_secs(30)
        } else {
            Duration::ZERO
        }
    }
}

struct Cycle {
    store: Arc<Generation2Store>,
    time: FakeClock,
    wire: Arc<DecisionWire>,
    before_return: Notify,
}

impl ResourceCycleBackend for Cycle {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let now = || {
            Ok(ClockReading {
                utc_ms: self.time.accounting_utc_seconds()? * 1000,
                monotonic_ms: self.time.monotonic_millis(),
            })
        };
        let mut gateway = ResourceGateway::new_product(
            &self.store,
            &FixedNetwork,
            &FixedNetwork,
            &now,
            TransportLimits {
                total: Duration::from_secs(30),
                ..limits()
            },
        );
        gateway.test_wire = Some(self.wire.clone());
        let result = Box::pin(run_cycle_with_gateway(
            &self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel.clone(),
            TurnRetryPolicy::Observation,
        ))
        .await;
        if let Err(error) = &result {
            println!("background-cycle-error {error:?}");
        }
        if self.wire.mode == Mode::Known && self.wire.writes.load(Ordering::Acquire) == 3 {
            // Hold the exclusive cycle after durable accounting has failed, so
            // tray Exit must wait for the same active lease and cancellation.
            self.before_return.notify_one();
            let _ = cancel.wait_for(|value| *value).await;
        }
        result
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn exercise(
    mode: Mode,
    root: &Path,
    window: &WebviewWindow,
    tray: &TraySession,
    tray_hwnd: usize,
    driver: Arc<ResourceDriver<FakeClock, NoDraw>>,
    time: FakeClock,
    network: Arc<PermitSignal>,
) -> Result<(), &'static str> {
    let store = driver.store().clone();
    let pool = &store.resources().pool;
    let world = store.catalog().await.map_err(|_| "catalog")?.world.unwrap();
    let interval = u64::from(world.interval_seconds) * 1000;
    let wire = Arc::new(DecisionWire::new(mode));
    let cycle = Arc::new(Cycle {
        store: store.clone(),
        time: time.clone(),
        wire: wire.clone(),
        before_return: Notify::new(),
    });
    let scheduler_driver = driver.clone();
    let scheduler_cycle = cycle.clone();
    let _scheduler = tauri::async_runtime::spawn(async move {
        scheduler_driver
            .run_background_using(scheduler_cycle.as_ref(), || true)
            .await;
    });
    driver
        .start_fixture(network.permit())
        .await
        .map_err(|_| "background-start")?;
    let lifecycle = driver.status().await;
    println!(
        "background-started lifecycle={} intent={}",
        lifecycle.lifecycle, lifecycle.run_intent
    );
    if let Err(error) = wait_for_silent(pool, 1).await {
        let status = driver.status().await;
        eprintln!(
            "background-first-turn lifecycle={} intent={} sends={} error={:?}",
            status.lifecycle,
            status.run_intent,
            wire.writes.load(Ordering::Acquire),
            status.last_error
        );
        return Err(error);
    }
    require(
        wire.writes.load(Ordering::Acquire) == 1,
        "first-native-send",
    )?;

    let owner = window.hwnd().map_err(|_| "owner-hwnd")?.0 as usize;
    window.close().map_err(|_| "close-to-hide")?;
    wait_for(|| owned_dialog(owner).is_some()).await?;
    post(
        owned_dialog(owner).ok_or("owned-dialog")?,
        WM_COMMAND,
        IDOK as usize,
        0,
    )?;
    wait_for(|| !window.is_visible().unwrap_or(true)).await?;
    require(!driver.shutdown_started(), "hide-leaves-scheduler-live")?;

    // Only the Fake clock advances. The scheduler's real heartbeat discovers
    // the next due turn while the WebView remains hidden.
    time.0.store(interval, Ordering::Release);
    wait_for_silent(pool, 2).await?;
    require(
        !window.is_visible().unwrap_or(true),
        "scheduler-turn-stayed-hidden",
    )?;
    require(
        driver.status().await.run_intent,
        "scheduler-retains-intent-hidden",
    )?;
    require(
        wire.writes.load(Ordering::Acquire) == 2,
        "one-wire-send-per-due-turn",
    )?;
    println!("background-hidden-turn-confirmed number=2 sends=2");

    if mode == Mode::Known {
        sqlx::raw_sql(
            "CREATE TRIGGER imp096_fixture_account_pending BEFORE INSERT ON resource_account_receipts
             BEGIN SELECT RAISE(ABORT,'isolated-account-write-failure'); END",
        )
            .execute(pool)
            .await
            .map_err(|_| "inject-account-failure")?;
    }
    time.0.store(interval * 2, Ordering::Release);
    tokio::time::timeout(Duration::from_secs(20), wire.third_sent.notified())
        .await
        .map_err(|_| "third-wire-send")?;
    if mode == Mode::Known {
        tokio::time::timeout(Duration::from_secs(6), cycle.before_return.notified())
            .await
            .map_err(|_| "known-usage-waiting-on-account")?;
        let facts = decisions(pool).await;
        assert_eq!(facts[2].1.as_deref(), Some("Known"));
        assert_eq!(facts[2].2, Some(USAGE));
        assert_eq!(facts[2].3, 0);
    }
    require(
        driver.status().await.busy,
        "exit-with-active-background-cycle",
    )?;
    require(!window.is_visible().unwrap_or(true), "exit-while-hidden")?;
    let facts = decisions(pool).await;
    require(facts.len() == 3, "three-distinct-dispatch-claims")?;
    std::fs::write(root.join("last-execution"), &facts[2].0).map_err(|_| "save-fixture-id")?;
    println!(
        "tray-exit-while-cycle-active mode={mode:?} execution={}",
        facts[2].0
    );
    menu_command(tray, tray_hwnd, 2)
}

async fn wait_for_silent(pool: &SqlitePool, number: i64) -> Result<(), &'static str> {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let complete: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM simulation_turns WHERE number=? AND outcome='silent')",
            )
            .bind(number)
            .fetch_one(pool)
            .await
            .map_err(|_| "read-native-turn")?;
            if complete {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .map_err(|_| "scheduled-silent-turn")?
}

type Decision = (String, Option<String>, Option<i64>, i64, i64);

async fn decisions(pool: &SqlitePool) -> Vec<Decision> {
    sqlx::query_as(
        "SELECT e.id, u.status, u.total, (
            SELECT count(*) FROM resource_required_accounts a
            JOIN resource_account_versions v ON v.execution_id=a.execution_id
                AND v.account=a.account AND v.usage_revision=u.revision
            WHERE a.execution_id=e.id
         ), (
            SELECT count(*) FROM resource_required_accounts a WHERE a.execution_id=e.id
         )
         FROM resource_executions e JOIN resource_dispatch_claims c ON c.execution_id=e.id
         LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
         WHERE e.scope='World' AND e.purpose='Decision' ORDER BY e.rowid",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn assert_no_retries(pool: &SqlitePool) {
    let retries: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM resource_turn_retries) + (SELECT count(*) FROM observation_generation_retries)")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(retries, 0);
}

pub(super) async fn verify_before_reopen(root: &Path, mode: Mode, pool: &SqlitePool) {
    let facts = decisions(pool).await;
    require_persisted(root, mode, &facts, false);
    assert_no_retries(pool).await;
    if mode == Mode::Unknown {
        let failure: (String, String) = sqlx::query_as(
            "SELECT evidence,reason FROM resource_transport_failures WHERE execution_id=?",
        )
        .bind(&facts[2].0)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(failure.0, "Unknown");
        assert!(matches!(
            failure.1.as_str(),
            "Cancelled" | "DispatchInvalidated"
        ));
    }
    println!(
        "tray-exit-durable mode={mode:?} execution={} accounts=0 claims=3 retries=0",
        facts[2].0
    );
}

fn require_persisted(root: &Path, mode: Mode, facts: &[Decision], fully_settled: bool) {
    assert_eq!(facts.len(), 3);
    for decision in &facts[..2] {
        assert_eq!(decision.1.as_deref(), Some("Known"));
        assert_eq!(decision.2, Some(USAGE));
        assert!(decision.4 > 0);
        assert_eq!(decision.3, decision.4);
    }
    let id = std::fs::read_to_string(root.join("last-execution")).unwrap();
    let original = &facts[2];
    assert_eq!(original.0, id);
    assert!(original.4 > 0);
    assert_eq!(original.3, if fully_settled { original.4 } else { 0 });
    match mode {
        Mode::Unknown => {
            assert_eq!(original.1.as_deref(), Some("Unknown"));
            assert_eq!(original.2, None);
        }
        Mode::Known => {
            assert_eq!(original.1.as_deref(), Some("Known"));
            assert_eq!(original.2, Some(USAGE));
        }
    }
}

pub(super) async fn verify_stopped_database(root: &Path, mode: Mode) {
    if mode != Mode::Known {
        return;
    }
    let state = root.join("state");
    // A persistent injected write fault must prevent startup rather than
    // silently report its saved usage as settled or attempt another send.
    assert!(matches!(
        Generation2Store::open(&state).await,
        Err(Error::Storage)
    ));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().filename(state.join("generation-2/mederium.db")))
        .await
        .unwrap();
    require_persisted(root, mode, &decisions(&pool).await, false);
    let mut connection: SqliteConnection = pool.acquire().await.unwrap().detach();
    sqlx::raw_sql("DROP TRIGGER imp096_fixture_account_pending")
        .execute(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();
    pool.close().await;
    println!("restart-with-fault-kept-known-usage-unsettled-and-blocked-open");
}

pub(super) async fn verify_recovered_database(
    root: &Path,
    mode: Mode,
    store: &Arc<Generation2Store>,
) {
    let pool = &store.resources().pool;
    let world = store.catalog().await.unwrap().world.unwrap();
    let time = FakeClock::default();
    time.0
        .store(u64::from(world.interval_seconds) * 2_000, Ordering::Release);
    let driver = ResourceDriver::new(store.clone(), time.clone(), NoDraw)
        .await
        .unwrap();
    assert!(!driver.status().await.run_intent);
    let wire = Arc::new(DecisionWire::new(mode));
    let cycle = Cycle {
        store: store.clone(),
        time,
        wire: wire.clone(),
        before_return: Notify::new(),
    };
    let iterations = Arc::new(tokio::sync::Semaphore::new(0));
    let scheduled = iterations.clone();
    let scheduler = driver.clone();
    let task = tauri::async_runtime::spawn(async move {
        scheduler
            .run_background_using(&cycle, || {
                scheduled.add_permits(1);
                true
            })
            .await;
    });
    // Let the normal scheduler make one complete stopped pass and wake on its
    // next heartbeat. No state or dispatch hook activates the reopened driver.
    tokio::time::timeout(Duration::from_secs(20), iterations.acquire_many(2))
        .await
        .unwrap()
        .unwrap()
        .forget();
    assert!(driver.request_shutdown());
    task.await.unwrap();
    assert_eq!(wire.writes.load(Ordering::Acquire), 0);
    let facts = decisions(pool).await;
    require_persisted(root, mode, &facts, mode == Mode::Known);
    let accounts = facts[2].3;
    let terminal: String =
        sqlx::query_scalar("SELECT outcome FROM simulation_turns WHERE number=3")
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(matches!(terminal.as_str(), "failed" | "interrupted"));
    let attempts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_executions WHERE scope='World' AND purpose='Decision'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(attempts, 3);
    assert_no_retries(pool).await;
    println!(
        "restart-accounting mode={mode:?} execution={} accounts={accounts} claims=3 retries=0 extra-sends=0",
        facts[2].0
    );
}
