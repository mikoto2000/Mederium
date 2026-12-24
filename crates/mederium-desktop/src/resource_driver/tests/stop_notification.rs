use super::*;
use crate::{
    generation2::TurnReceipt, resource_gateway::ResourceGatewayFailure as Failure,
    response_contract::ResultFailure, transport::TransportFailure,
};

struct Outcome(Result<ResourceTurnOutcome, Error>);

impl ResourceCycleBackend for Outcome {
    async fn execute(
        &self,
        _: &mut ResourceClockSession,
        _: &mut (dyn RandomSource + Send),
        _: SignalPermit,
        _: ResourceFlight,
        _: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        match &self.0 {
            Ok(ResourceTurnOutcome::Completed { receipt, failure }) => {
                Ok(ResourceTurnOutcome::Completed {
                    receipt: receipt.clone(),
                    failure: *failure,
                })
            }
            Ok(ResourceTurnOutcome::Dormant) => Ok(ResourceTurnOutcome::Dormant),
            Err(error) => Err(*error),
            _ => unreachable!(),
        }
    }
}

fn completed(outcome: &str, failure: Option<Failure>) -> Outcome {
    Outcome(Ok(ResourceTurnOutcome::Completed {
        receipt: TurnReceipt {
            turn_id: "not-for-the-os".into(),
            number: 1,
            outcome: outcome.into(),
        },
        failure,
    }))
}

async fn recording_driver(
    delivery: Result<(), ()>,
) -> (
    Arc<ResourceDriver<Time, Random>>,
    Arc<SyncMutex<Vec<ObservationStopNotice>>>,
) {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let notices = Arc::new(SyncMutex::new(Vec::new()));
    let output = Arc::clone(&notices);
    let driver = ResourceDriver::with_stop_notifications(
        Arc::new(store),
        Time(AtomicU64::new(0)),
        Random,
        Some(Box::new(move |notice| {
            output.lock().unwrap().push(notice);
            delivery
        })),
    )
    .await
    .unwrap();
    (driver, notices)
}

fn network() -> Arc<PermitSignal> {
    let network = Arc::new(PermitSignal::new());
    network.activate();
    network
}

#[tokio::test]
async fn committed_stops_use_fixed_reasons_and_emit_once_per_running_edge() {
    // A failed platform request must preserve committed state and never retry.
    let (driver, notices) = recording_driver(Err(())).await;
    let network = network();
    for (index, (outcome, expected)) in [
        (
            completed(
                "failed",
                Some(Failure::Transport(TransportFailure::Connect)),
            ),
            "通信",
        ),
        (
            completed(
                "failed",
                Some(Failure::Transport(TransportFailure::TotalTimeout)),
            ),
            "タイムアウト",
        ),
        (
            completed("failed", Some(Failure::Result(ResultFailure::Malformed))),
            "応答",
        ),
        (Outcome(Err(Error::MemoryOrganizationFailed)), "記憶"),
        (Outcome(Err(Error::AccountingReviewRequired)), "精算"),
        (Outcome(Err(Error::GateClosed)), "詳細不明"),
        (Outcome(Ok(ResourceTurnOutcome::Dormant)), "予算"),
    ]
    .into_iter()
    .enumerate()
    {
        driver.start_fixture(network.permit()).await.unwrap();
        let _ = driver.tick(&outcome).await;
        let status = driver.status().await;
        assert_ne!(status.lifecycle, "Running");
        let persisted: String = sqlx::query_scalar("SELECT lifecycle FROM checkpoint")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
        assert_eq!(status.lifecycle, persisted);
        for _ in 0..2 {
            let _ = driver.status().await;
            assert!(driver.tick(&outcome).await.unwrap().is_none());
        }
        let got = notices.lock().unwrap();
        assert_eq!(got.len(), index + 1);
        assert!(got[index].body().contains(expected));
        assert!(!got[index].body().contains("not-for-the-os"));
    }
}

#[tokio::test]
async fn initial_waiting_silence_and_manual_controls_do_not_notify() {
    let (driver, notices) = recording_driver(Ok(())).await;
    let network = network();
    assert!(driver
        .tick(&Outcome(Err(Error::GateClosed)))
        .await
        .unwrap()
        .is_none());
    driver.start_fixture(network.permit()).await.unwrap();
    driver
        .tick(&completed("silent", None))
        .await
        .unwrap()
        .unwrap();
    assert!(driver
        .tick(&Outcome(Err(Error::GateClosed)))
        .await
        .unwrap()
        .is_none());
    assert_eq!(driver.status().await.lifecycle, "Running");
    for command in [ResourceControl::Pause, ResourceControl::Stop] {
        driver.control(command, true).await.unwrap();
        assert!(driver
            .tick(&Outcome(Err(Error::Storage)))
            .await
            .unwrap()
            .is_none());
        driver.start_fixture(network.permit()).await.unwrap();
    }
    assert!(driver.request_shutdown());
    assert!(driver
        .tick(&Outcome(Err(Error::GateClosed)))
        .await
        .unwrap()
        .is_none());
    assert!(notices.lock().unwrap().is_empty());
}

#[tokio::test]
async fn explicit_pause_stop_and_close_win_against_in_flight_completion() {
    for command in [
        Some(ResourceControl::Pause),
        Some(ResourceControl::Stop),
        None,
    ] {
        let (driver, notices) = recording_driver(Ok(())).await;
        let network = network();
        driver.start_fixture(network.permit()).await.unwrap();
        let backend = Arc::new(Blocking {
            entered: Notify::new(),
            release: Notify::new(),
            pause_is_graceful: matches!(command, Some(ResourceControl::Pause)),
        });
        let work = {
            let backend = backend.clone();
            let driver = driver.clone();
            tokio::spawn(async move { driver.tick(backend.as_ref()).await.unwrap() })
        };
        backend.entered.notified().await;
        assert_eq!(
            driver.status().await.turn_timing,
            Some(TurnTiming::Processing)
        );
        assert!(notices.lock().unwrap().is_empty());
        match command {
            Some(command) => driver.control(command, true).await.unwrap(),
            None => assert!(driver.request_shutdown()),
        }
        backend.release.notify_one();
        work.await.unwrap();
        assert!(!driver.status().await.run_intent);
        assert!(notices.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn network_invalidation_notifies_but_reopening_does_not_replay_the_stop() {
    let (driver, notices) = recording_driver(Ok(())).await;
    let network = network();
    driver.start_fixture(network.permit()).await.unwrap();
    network.close();
    let normal = completed("silent", None);
    assert!(driver.tick(&normal).await.unwrap().is_none());
    {
        let notices = notices.lock().unwrap();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].body().contains("詳細不明"));
        assert!(notices[0].body().contains("世界『"));
    }
    let store = driver.store.clone();
    drop(driver);
    let reopened = ResourceDriver::with_stop_notifications(
        store,
        Time(AtomicU64::new(0)),
        Random,
        Some(Box::new(|_| panic!("recovery must not replay a stop"))),
    )
    .await
    .unwrap();
    assert!(reopened.tick(&normal).await.unwrap().is_none());
    assert!(!reopened.status().await.run_intent);
}

#[cfg(all(
    windows,
    feature = "app-shell",
    feature = "custom-protocol",
    not(feature = "diagnostic-dev")
))]
#[test]
#[ignore = "Interactive Windows toast check with an isolated in-memory world"]
fn windows_toast_smoke() {
    use std::time::Duration;
    use tauri::{Listener, Manager};

    let minimize = std::env::var_os("MEDERIUM_IMP094_VISIBLE").is_none();

    let mut context = tauri::generate_context!();
    let config = context.config_mut();
    config.identifier = "dev.mederium.imp094.smoke".into();
    let profile = std::env::temp_dir().join(format!("mederium-toast-{}", uuid::Uuid::new_v4()));
    config.app.windows[0].data_directory = Some(profile);
    config.app.windows[0].title = "Mederium — IMP-094 Windows smoke".into();
    let app = tauri::Builder::default()
        .any_thread()
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            let sink = crate::application::native_sink(
                app.handle(),
                crate::application::ObservationOpen::default(),
            );
            let window = app.get_webview_window("main").unwrap();
            let handle = app.handle().clone();
            window.listen("observation-stop-opened", |_| {
                println!("toast-opened-observation")
            });
            if minimize {
                window.minimize()?;
            }
            tauri::async_runtime::spawn(async move {
                let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
                let driver = ResourceDriver::with_stop_notifications(
                    Arc::new(store),
                    Time(AtomicU64::new(0)),
                    Random,
                    Some(Box::new(move |notice| {
                        println!("toast-request: {}", notice.body());
                        sink(notice)
                    })),
                )
                .await
                .unwrap();
                tokio::time::sleep(Duration::from_secs(15)).await;
                println!(
                    "window-minimized={} window-foreground={}",
                    window.is_minimized().unwrap(),
                    window.is_focused().unwrap(),
                );
                driver.start_fixture(network().permit()).await.unwrap();
                let _ = driver
                    .tick(&completed(
                        "failed",
                        Some(Failure::Transport(TransportFailure::TotalTimeout)),
                    ))
                    .await;
                assert_eq!(driver.status().await.lifecycle, "Paused");
                tokio::time::sleep(Duration::from_secs(30)).await;
                handle.exit(0);
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    assert_eq!(app.run_return(|_, _| {}), 0);
}

#[tokio::test]
async fn in_memory_observation_stop_is_reported_when_checkpoint_cannot_be_written() {
    struct CheckpointFailure(Arc<Generation2Store>);
    impl ResourceCycleBackend for CheckpointFailure {
        async fn execute(
            &self,
            _: &mut ResourceClockSession,
            _: &mut (dyn RandomSource + Send),
            _: SignalPermit,
            _: ResourceFlight,
            _: watch::Receiver<bool>,
        ) -> Result<ResourceTurnOutcome, Error> {
            sqlx::query(
                "CREATE TRIGGER test_checkpoint_write_failure BEFORE UPDATE ON checkpoint
                 BEGIN SELECT RAISE(ABORT,'fixture checkpoint failure'); END",
            )
            .execute(&self.0.resources().pool)
            .await
            .unwrap();
            Err(Error::Storage)
        }
    }

    let (driver, notices) = recording_driver(Ok(())).await;
    driver.start_fixture(network().permit()).await.unwrap();
    let failure = CheckpointFailure(driver.store.clone());
    assert!(matches!(driver.tick(&failure).await, Err(Error::Storage)));
    assert_eq!(driver.status().await.lifecycle, "Paused");
    assert!(matches!(driver.tick(&failure).await, Err(Error::Storage)));
    let notices = notices.lock().unwrap();
    assert_eq!(notices.len(), 1);
    assert!(notices[0].body().contains("内部エラー"));
    assert!(!notices[0].body().contains("fixture checkpoint failure"));
}

#[tokio::test]
async fn budget_clock_guard_records_and_notifies_one_stop() {
    let (driver, notices) = recording_driver(Ok(())).await;
    let world = driver.store.catalog().await.unwrap().world.unwrap();
    let budget = driver
        .store
        .resources()
        .world(&world.id)
        .await
        .unwrap()
        .unwrap();
    driver.time.0.store(60000, Ordering::Release);
    driver.start_fixture(network().permit()).await.unwrap();
    driver.time.0.store(0, Ordering::Release);
    let outcome = driver
        .renew_world_period(
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
            &world.id,
            budget.revision,
        )
        .await;
    assert!(
        matches!(outcome, Err(Error::AccountingReviewRequired)),
        "{outcome:?}"
    );
    let status = driver.status().await;
    assert_eq!(status.lifecycle, "Paused");
    assert!(!status.run_intent);
    assert_eq!(status.last_error, Some(Error::AccountingReviewRequired));
    assert!(driver
        .tick(&completed("silent", None))
        .await
        .unwrap()
        .is_none());
    let notices = notices.lock().unwrap();
    assert_eq!(notices.len(), 1);
    assert!(notices[0].body().contains("精算"));
}

#[tokio::test]
async fn pre_dispatch_checkpoint_failure_stops_without_stranding_work() {
    let (driver, notices) = recording_driver(Ok(())).await;
    let network = network();
    driver.start_fixture(network.permit()).await.unwrap();
    let executions_before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER reject_running_checkpoint BEFORE UPDATE ON checkpoint
                 WHEN NEW.lifecycle='Running' BEGIN SELECT RAISE(ABORT,'fixture'); END",
    )
    .execute(&driver.store.resources().pool)
    .await
    .unwrap();
    struct MustNotRun;
    impl ResourceCycleBackend for MustNotRun {
        async fn execute(
            &self,
            _: &mut ResourceClockSession,
            _: &mut (dyn RandomSource + Send),
            _: SignalPermit,
            _: ResourceFlight,
            _: watch::Receiver<bool>,
        ) -> Result<ResourceTurnOutcome, Error> {
            panic!("a failed checkpoint cannot admit Backend work");
        }
    }
    assert!(matches!(
        driver.tick(&MustNotRun).await,
        Err(Error::Storage)
    ));
    let status = driver.status().await;
    assert_eq!(status.lifecycle, "Paused");
    assert_eq!(status.last_error, Some(Error::Storage));
    assert!(!driver.state.lock().await.run.active());
    {
        let got = notices.lock().unwrap();
        assert_eq!(got.len(), 1);
        assert!(got[0].body().contains("内部エラー"));
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let executions_after: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    assert_eq!(executions_after, executions_before);
    assert!(matches!(
        driver.start_fixture(network.permit()).await,
        Err(Error::Storage)
    ));
    sqlx::query("DROP TRIGGER reject_running_checkpoint")
        .execute(&driver.store.resources().pool)
        .await
        .unwrap();
    driver.start_fixture(network.permit()).await.unwrap();
    driver
        .tick(&completed("silent", None))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(driver.status().await.lifecycle, "Running");
    assert_eq!(notices.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_accepted_before_clock_stop_suppresses_only_the_notice() {
    use std::sync::Barrier;
    struct ReviewClock {
        rollback: AtomicBool,
        entered: Notify,
        release: Barrier,
    }
    impl Clock for ReviewClock {
        fn monotonic_millis(&self) -> u64 {
            0
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            if self.rollback.swap(false, Ordering::AcqRel) {
                self.entered.notify_one();
                self.release.wait();
                Ok(1)
            } else {
                Ok(61)
            }
        }
    }
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let notices = Arc::new(SyncMutex::new(Vec::new()));
    let sink_output = notices.clone();
    let driver = ResourceDriver::with_stop_notifications(
        Arc::new(store),
        ReviewClock {
            rollback: AtomicBool::new(false),
            entered: Notify::new(),
            release: Barrier::new(2),
        },
        Random,
        Some(Box::new(move |notice| {
            sink_output.lock().unwrap().push(notice);
            Ok(())
        })),
    )
    .await
    .unwrap();
    driver.start_fixture(network().permit()).await.unwrap();
    driver.time.rollback.store(true, Ordering::Release);
    let tick = {
        let driver = driver.clone();
        tokio::spawn(async move { driver.tick(&completed("silent", None)).await })
    };
    driver.time.entered.notified().await;
    let pause = {
        let driver = driver.clone();
        tokio::spawn(async move { driver.control(ResourceControl::Pause, true).await })
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while driver.admission.permit().is_current() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(!pause.is_finished());
    driver.time.release.wait();
    assert!(tick.await.unwrap().unwrap().is_none());
    pause.await.unwrap().unwrap();
    let status = driver.status().await;
    assert_eq!(status.lifecycle, "Paused");
    assert_eq!(status.last_error, Some(Error::AccountingReviewRequired));
    assert!(notices.lock().unwrap().is_empty());
}

#[tokio::test]
async fn dormant_retries_do_not_notify_until_observation_really_resumes() {
    let (driver, notices) = recording_driver(Ok(())).await;
    driver.start_fixture(network().permit()).await.unwrap();
    let short = Outcome(Ok(ResourceTurnOutcome::Dormant));
    driver.tick(&short).await.unwrap().unwrap();
    for (index, outcome) in [&short, &completed("silent", None)].into_iter().enumerate() {
        let mut place = driver.store.catalog().await.unwrap().place.unwrap();
        place.markdown.push_str(" changed");
        driver
            .accept_change(
                &uuid::Uuid::new_v4().to_string(),
                crate::resource_management::ResourceChange::Place(place),
                i64::try_from(index).unwrap() + 1,
                i64::try_from(index).unwrap() + 1,
            )
            .await
            .unwrap();
        driver.tick(outcome).await.unwrap().unwrap();
        assert_eq!(notices.lock().unwrap().len(), 1);
    }
    driver.time.0.store(180000, Ordering::Release);
    driver.tick(&short).await.unwrap().unwrap();
    assert_eq!(notices.lock().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn old_scheduler_error_cannot_pause_a_restart_while_the_notice_is_delivering() {
    use std::{sync::mpsc, task::Poll, time::Duration};
    struct OnceFail(AtomicBool);
    impl ResourceCycleBackend for OnceFail {
        async fn execute(
            &self,
            clock: &mut ResourceClockSession,
            random: &mut (dyn RandomSource + Send),
            admission: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<ResourceTurnOutcome, Error> {
            if !self.0.swap(true, Ordering::AcqRel) {
                return Err(Error::TurnCommunicationFailed);
            }
            completed("silent", None)
                .execute(clock, random, admission, flight, cancel)
                .await
        }
    }

    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let entered = Arc::new(Notify::new());
    let (release, released) = mpsc::channel();
    let released = SyncMutex::new(released);
    let calls = Arc::new(AtomicU64::new(0));
    let driver = ResourceDriver::with_stop_notifications(
        Arc::new(store),
        Time(AtomicU64::new(0)),
        Random,
        Some(Box::new({
            let entered = entered.clone();
            let calls = calls.clone();
            move |_| {
                if calls.fetch_add(1, Ordering::AcqRel) == 0 {
                    entered.notify_one();
                    tokio::task::block_in_place(|| {
                        released
                            .lock()
                            .unwrap()
                            .recv_timeout(Duration::from_secs(10))
                            .unwrap();
                    });
                }
                Ok(())
            }
        })),
    )
    .await
    .unwrap();

    driver.start_fixture(network().permit()).await.unwrap();
    let next_round = Arc::new(Notify::new());
    let background = {
        let driver = driver.clone();
        let next_round = next_round.clone();
        tokio::spawn(async move {
            let iterations = AtomicU64::new(0);
            driver
                .run_background_using(&OnceFail(AtomicBool::new(false)), || {
                    if iterations.fetch_add(1, Ordering::AcqRel) > 0 {
                        next_round.notify_one();
                    }
                    true
                })
                .await;
        })
    };
    entered.notified().await;
    let mut lock = Box::pin(driver.state.lock());
    // Poll once before allowing the old effect to return. When the old code
    // holds the mutex, this puts the replacement Start ahead of its fallback.
    let first = std::future::poll_fn(|cx| Poll::Ready(lock.as_mut().poll(cx))).await;
    let effect_is_outside_state = first.is_ready();
    let effect_is_outside_lease = !driver.busy.load(Ordering::Acquire);
    if let Poll::Ready(state) = first {
        drop(state);
        let start = tokio::time::timeout(
            Duration::from_secs(5),
            driver.start_fixture(network().permit()),
        )
        .await;
        release.send(()).unwrap();
        start.unwrap().unwrap();
    } else {
        release.send(()).unwrap();
        let mut state = lock.await;
        driver.wait_idle().await;
        let _lease = driver.lease().unwrap();
        state.run.start_at(0, true, false).unwrap();
        state.last_error = None;
        state.session = Some(ResourceNetworkSession::fixture(network().permit()));
        driver.admission.activate();
        driver.flight.activate();
        driver.persist(&state).await.unwrap();
    }
    driver.wake.notify_one();
    tokio::time::timeout(std::time::Duration::from_secs(5), next_round.notified())
        .await
        .unwrap();
    let live = driver.status().await;
    let count = calls.load(Ordering::Acquire);
    driver.request_shutdown();
    background.await.unwrap();
    assert_eq!(
        (live.lifecycle, live.last_error, count),
        ("Running", None, 1)
    );
    assert!(effect_is_outside_state && effect_is_outside_lease);
}

#[tokio::test]
async fn clock_stop_confirmed_before_pause_keeps_its_notice_and_world_snapshot() {
    let (driver, notices) = recording_driver(Ok(())).await;
    let world_name = driver.store.catalog().await.unwrap().world.unwrap().name;
    driver.time.0.store(60000, Ordering::Release);
    driver.start_fixture(network().permit()).await.unwrap();
    driver.time.0.store(0, Ordering::Release);
    let mut notice = driver.defer_stop();
    {
        let mut state = driver.state.lock().await;
        assert!(!driver
            .observe_observation_clock(&mut state, driver.reading().unwrap(), &mut notice)
            .await
            .unwrap());
    }
    assert!(notices.lock().unwrap().is_empty());
    driver.control(ResourceControl::Pause, true).await.unwrap();
    driver.state.lock().await.observation_world_name = Some("another fixture".into());
    drop(notice);
    let status = driver.status().await;
    assert_eq!(status.last_error, Some(Error::AccountingReviewRequired));
    assert_eq!(status.lifecycle, "Paused");
    let got = notices.lock().unwrap();
    assert_eq!(got.len(), 1);
    assert!(got[0].body().contains(&format!("世界『{world_name}』")));
    assert!(!got[0].body().contains("another fixture"));
}

#[tokio::test]
async fn dormant_retry_can_notify_a_distinct_terminal_cause() {
    let (driver, notices) = recording_driver(Ok(())).await;
    driver.start_fixture(network().permit()).await.unwrap();
    driver
        .tick(&Outcome(Ok(ResourceTurnOutcome::Dormant)))
        .await
        .unwrap()
        .unwrap();
    let mut place = driver.store.catalog().await.unwrap().place.unwrap();
    place.markdown.push_str(" changed");
    driver
        .accept_change(
            &uuid::Uuid::new_v4().to_string(),
            crate::resource_management::ResourceChange::Place(place),
            1,
            1,
        )
        .await
        .unwrap();
    let timeout = completed(
        "failed",
        Some(Failure::Transport(TransportFailure::TotalTimeout)),
    );
    driver.tick(&timeout).await.unwrap().unwrap();
    assert_eq!(
        driver.status().await.last_error,
        Some(Error::ConnectionTimedOut)
    );
    assert!(driver.tick(&timeout).await.unwrap().is_none());
    let notices = notices.lock().unwrap();
    assert_eq!(notices.len(), 2);
    assert!(notices[0].body().contains("予算"));
    assert!(notices[1].body().contains("タイムアウト"));
}

#[tokio::test]
async fn tray_reason_tracks_only_the_current_confirmed_stop() {
    use super::super::tray::TrayStatus;
    let (driver, notices) = recording_driver(Err(())).await;
    let network = network();
    driver.start_fixture(network.permit()).await.unwrap();
    driver
        .tick(&completed(
            "failed",
            Some(Failure::Transport(TransportFailure::TotalTimeout)),
        ))
        .await
        .unwrap();
    let stopped = driver.tray_projection().await.unwrap();
    assert_eq!(
        stopped.status,
        TrayStatus::Halted(Some(Error::ConnectionTimedOut))
    );
    assert!(stopped.pause.is_none());
    driver.control(ResourceControl::Stop, false).await.unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Stopped
    );
    driver.start_fixture(network.permit()).await.unwrap();
    driver.tick(&completed("silent", None)).await.unwrap();
    assert_eq!(
        driver.tray_projection().await.unwrap().status,
        TrayStatus::Waiting
    );
    assert_eq!(notices.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn stopping_and_reselecting_restores_only_the_original_places_status() {
    let (driver, notices) = recording_driver(Ok(())).await;
    let catalog = driver.store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let second = crate::catalog::PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "別の場".into(),
        revision: 0,
        ..place.clone()
    };
    driver.store.save_place(second.clone()).await.unwrap();
    let target = |place_id, place_revision| crate::resident_transfer::DestinationGuard {
        world_id: world.id.clone(),
        world_revision: world.revision,
        place_id,
        place_revision,
    };

    let permit = network();
    driver.start_fixture(permit.permit()).await.unwrap();
    driver
        .tick(&Outcome(Err(Error::ConnectionTimedOut)))
        .await
        .unwrap_err();
    let scoped = {
        let captured = notices.lock().unwrap();
        let notice = &captured[0];
        assert!(notice.body().contains(&place.name));
        serde_json::to_value(notice.target()).unwrap()
    };
    assert_eq!(
        scoped,
        serde_json::json!({"worldId":world.id,"placeId":place.id,"runGeneration":"1"})
    );

    driver.control(ResourceControl::Stop, false).await.unwrap();
    driver
        .select_observation_scope(&target(second.id, 1), &driver.operation_context())
        .await
        .unwrap();
    assert_eq!(driver.status().await.last_error, None);
    assert_eq!(driver.status().await.observation_generation, 0);

    driver
        .select_observation_scope(
            &target(place.id, place.revision),
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert_eq!(
        driver.status().await.last_error,
        Some(Error::ConnectionTimedOut)
    );
    assert_eq!(driver.status().await.observation_generation, 1);
    assert_eq!(notices.lock().unwrap().len(), 1);
    driver.start_fixture(permit.permit()).await.unwrap();
    assert_eq!(driver.status().await.observation_generation, 2);
    assert_eq!(driver.status().await.last_error, None);
}
