//! Real WebView2, product IPC and a native cycle with a fake raw wire.
use super::*;
use crate::{
    application::{with_commands, ApplicationService},
    resource_driver::run_cycle_with_gateway,
    resource_fake_wire_tests::{limits, response, FixedNetwork},
    resource_gateway::ResourceGateway,
    resource_turn_runner::TurnRetryPolicy,
    runtime::{SystemClock, SystemRandom},
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use webview2_com::{CoTaskMemPWSTR, ExecuteScriptCompletedHandler};

pub(super) fn requested() -> bool {
    std::env::var("MEDERIUM_ISSUE257_WEBVIEW").as_deref() == Ok("1")
}

struct RetryCycle {
    store: Arc<Generation2Store>,
    wire: Arc<RetryWire>,
}
#[derive(Default)]
struct RetryWire(AtomicU64);
impl RawWire for RetryWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        _: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(endpoint, ModelEndpoint::Responses);
        let text = match self.0.fetch_add(1, Ordering::AcqRel) {
            0 => "{}",
            1 => {
                r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"隔離試験","currentActivity":null,"activityKind":null}"#
            }
            _ => panic!("unexpected generation"),
        };
        Ok((200, response(text, 37, 3)))
    }
}
impl ResourceCycleBackend for RetryCycle {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let reading = clock.observed_reading().ok_or(Error::GateClosed)?;
        let now = || Ok(reading);
        let mut gateway =
            ResourceGateway::new_product(&self.store, &FixedNetwork, &FixedNetwork, &now, limits());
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

pub(super) fn run_child(root: &Path) {
    let (store, network, _) = tauri::async_runtime::block_on(async {
        let store = Generation2Store::open(&root.join("state")).await.unwrap();
        crate::resource_binding::tests::assessed_fixture_with_interface(store, Some(7)).await
    });
    let store = Arc::new(store);
    let driver = tauri::async_runtime::block_on(ResourceDriver::new(
        store.clone(),
        SystemClock::default(),
        SystemRandom,
    ))
    .unwrap();
    let mut context = tauri::generate_context!();
    context.set_default_window_icon(Some(mark_icon(Mark::Pause)));
    let config = context.config_mut();
    config.identifier = "dev.mederium.issue257.smoke".into();
    config.app.app_directories_override = Some(tauri::utils::config::AppDirectoriesOverride::Root(
        root.join("app").into(),
    ));
    config.app.windows[0].data_directory = Some(root.join("webview"));
    config.app.windows[0].title = "Mederium #257 — isolated Fake".into();
    let browser_storage_disabled = Arc::new(AtomicBool::new(false));
    let app = with_commands(tauri::Builder::default().any_thread())
        .manage(ApplicationService {
            driver: driver.clone(), resident_files_enabled: false,
            world_sets: crate::world_set::native::WorldSetFiles::new(driver.clone()),
            observation_backups:
                crate::observation_backup::native::ObservationBackupFiles::new(driver.clone()),
            resident_import_previews: Default::default(), native_inference_ready: false,
            credential_storage_ready: false, browser_storage_disabled: browser_storage_disabled.clone(),
            observation_open: ObservationOpen::default(),
        })
        .setup(move |app| {
            let window = app.get_webview_window("main").unwrap();
            crate::webview_security::install(&window, browser_storage_disabled)
                .map_err(|_| "install the browser storage fence")?;
            let app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let attempt = tokio::time::timeout(Duration::from_secs(40), async {
                    wait_for_dom(&window, "document.querySelector('.simulation-status') !== null").await?;
                    driver.start_fixture(network.permit()).await.map_err(|_| "start fixture")?;
                    let wire = Arc::new(RetryWire::default());
                    let cycle = RetryCycle { store, wire: wire.clone() };
                    let wait = async {
                        wait_for_dom(&window,
                            "document.querySelector('.simulation-status')?.textContent.includes('再試行 1 / 3') === true && document.querySelector('[role=timer]')?.textContent.includes('開始まで') === true"
                        ).await?;
                        require(wire.0.load(Ordering::Acquire) == 1, "retry wait has one send")?;
                        println!("webview-retry-wait ordinal=1 maximum=3 sends=1");
                        Ok::<(), &'static str>(())
                    };
                    let (outcome, visible) = tokio::join!(Box::pin(driver.tick(&cycle)), wait);
                    visible?;
                    require(matches!(outcome, Ok(Some(ResourceTurnOutcome::Completed { receipt, failure: None }))
                        if receipt.number == 1 && receipt.outcome == "silent"), "same turn completes")?;
                    require(wire.0.load(Ordering::Acquire) == 2, "exactly two sends")?;
                    wait_for_dom(&window,
                        "document.querySelector('[role=timer]')?.textContent.includes('次のターンまで') === true"
                    ).await?;
                    println!("webview-normal-wait after-turn=1 sends=2");
                    wait_for_dom(&window,
                        "(() => {const b = Array.from(document.querySelectorAll('button')).find(b => b.textContent.trim() === '停止'); if (!b) return false; b.click(); return true;})()"
                    ).await?;
                    wait_for_dom(&window,
                        "(() => {const b = Array.from(document.querySelectorAll('dialog[open] button')).find(b => b.textContent.trim() === '停止を確定する'); if (!b) return false; b.click(); return true;})()"
                    ).await?;
                    wait_for_dom(&window,
                        "document.querySelector('.simulation-status')?.textContent.includes('お休み中') === true && document.querySelector('[role=timer]') === null"
                    ).await?;
                    require(!driver.status().await.run_intent, "native stop via UI")?;
                    require(wire.0.load(Ordering::Acquire) == 2, "stop did not send")?;
                    println!("webview-stop timer=none extra-sends=0");
                    Ok::<(), &'static str>(())
                }).await;
                match attempt {
                    Ok(Ok(())) => app.exit(0),
                    failure => {
                        eprintln!("isolated observation retry WebView2 failed: {failure:?}");
                        app.exit(1);
                    }
                }
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    assert_eq!(app.run_return(|_, _| {}), 0);
}

async fn wait_for_dom(window: &WebviewWindow, predicate: &'static str) -> Result<(), &'static str> {
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let (send, receive) = tokio::sync::oneshot::channel();
            window
                .with_webview(move |platform| {
                    let callback =
                        ExecuteScriptCompletedHandler::create(Box::new(move |code, result| {
                            let _ = send.send(code.is_ok() && result == "true");
                            Ok(())
                        }));
                    let script = CoTaskMemPWSTR::from(predicate);
                    // Tauri runs this closure on the owning COM thread. The test
                    // invokes only the fixed DOM predicates in this isolated window.
                    unsafe {
                        let _ = platform.controller().CoreWebView2().and_then(|webview| {
                            webview.ExecuteScript(*script.as_ref().as_pcwstr(), &callback)
                        });
                    }
                })
                .map_err(|_| "read WebView2 DOM")?;
            if receive.await.map_err(|_| "read WebView2 result")? {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(75)).await;
        }
    })
    .await
    .map_err(|_| predicate)?
}
