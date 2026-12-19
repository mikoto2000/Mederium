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
            let sink = crate::application::native_sink(app.handle());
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
