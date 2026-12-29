use super::*;
use crate::{
    dispatch_permit::SignalPermit,
    generation2::{Generation2Store, TurnReceipt},
    resource_driver::{ResourceCycleBackend, ResourceFlight},
    resource_ledger::ResourceClockSession,
    resource_turn_runner::ResourceTurnOutcome,
};
use mederium_domain::Error;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicU64,
    time::Instant,
};
use tauri::Listener;
use tokio::sync::{watch, Notify};
use windows_sys::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM},
        UI::{
            Controls::{TDM_CLICK_BUTTON, TDM_CLICK_VERIFICATION},
            WindowsAndMessaging::{
                EnumThreadWindows, GetClassNameW, GetMenuItemID, GetWindow,
                GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GW_OWNER, WM_CLOSE,
                WM_COMMAND, WM_LBUTTONDBLCLK, WM_RBUTTONDOWN,
            },
        },
    },
};

// The synthetic click messages target only this test's tray HWND. This is the
// callback message in the lockfile's tray-icon 0.25.1 Windows implementation.
const TRAY_CALLBACK: u32 = 6002;
const ROOT: &str = "MEDERIUM_IMP096_SMOKE_CHILD_ROOT";
const REOPEN: &str = "MEDERIUM_IMP096_SMOKE_REOPEN";
const STARTUP_FAILURE: &str = "MEDERIUM_IMP096_TRAY_STARTUP_FAILURE";

mod background;
mod retry;

pub(super) fn fails_initial_registration() -> bool {
    std::env::var_os(ROOT).is_some() && startup_failure_requested()
}

fn startup_failure_requested() -> bool {
    std::env::var_os(STARTUP_FAILURE).as_deref() == Some(std::ffi::OsStr::new("1"))
}

#[derive(Clone, Default)]
pub(super) struct FakeClock(pub(super) Arc<AtomicU64>);
impl Clock for FakeClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1 + (self.monotonic_millis() / 1000) as i64)
    }
}

pub(super) struct NoDraw;
impl RandomSource for NoDraw {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("the Fake must not draw");
    }
}

#[derive(Default)]
pub(super) struct FakeCycle {
    pub(super) calls: AtomicU64,
    active: Notify,
    finish: Notify,
}
impl ResourceCycleBackend for FakeCycle {
    async fn execute(
        &self,
        _: &mut ResourceClockSession,
        _: &mut (dyn RandomSource + Send),
        _: SignalPermit,
        _: ResourceFlight,
        _: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let number = self.calls.fetch_add(1, Ordering::AcqRel) + 1;
        if number == 3 {
            self.active.notify_one();
            self.finish.notified().await;
        }
        let outcome = if number == 2 { "spoken" } else { "silent" };
        println!("fake-cycle {number} {outcome}");
        Ok(ResourceTurnOutcome::Completed {
            receipt: TurnReceipt {
                turn_id: format!("fixture-{number}"),
                number: number as i64,
                outcome: outcome.into(),
            },
            failure: None,
        })
    }
}

#[test]
#[ignore = "Interactive Windows shell smoke with a dedicated app ID, profile, Fake and database"]
fn windows_owned_tray_smoke() {
    let temp = std::env::temp_dir().canonicalize().unwrap();
    if let Some(root) = std::env::var_os(ROOT) {
        let fixture_root = checked_root(&temp, &PathBuf::from(root));
        if std::env::var_os(REOPEN).is_some() {
            verify_reopened_snapshot(&fixture_root);
        } else {
            assert!(fixture_root.read_dir().unwrap().next().is_none());
            if retry::requested() {
                retry::run_child(&fixture_root);
            } else {
                run_smoke_child(&fixture_root);
            }
        }
        return;
    }

    let fixture_root = temp.join(format!("mederium-imp096-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&fixture_root).unwrap();
    println!("isolated-root: {}", fixture_root.display());
    let status = run_fixture_process(&fixture_root, false);
    let check_restart = !startup_failure_requested();
    let reopened = if check_restart && status.is_some_and(|status| status.success()) {
        run_fixture_process(&fixture_root, true)
    } else {
        None
    };
    // Tauri and WebView2 can retain handles after run_return. The parent owns
    // cleanup after the complete fixture process has exited.
    let resolved = checked_root(&temp, &fixture_root);
    for attempt in 0..50 {
        match std::fs::remove_dir_all(&resolved) {
            Ok(()) => break,
            Err(error) if attempt == 49 => panic!("isolated fixture cleanup: {error}"),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    assert!(!fixture_root.exists());
    println!("isolated-root-removed");
    assert!(
        status.is_some_and(|status| status.success()),
        "fixture status: {status:?}"
    );
    if check_restart {
        assert!(
            reopened.is_some_and(|status| status.success()),
            "reopened fixture status: {reopened:?}"
        );
    }
}

fn run_fixture_process(root: &Path, reopen: bool) -> Option<std::process::ExitStatus> {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "application::tray::windows_test::windows_owned_tray_smoke",
            "--ignored",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(ROOT, root);
    if reopen {
        command.env(REOPEN, "1");
    } else {
        command.env_remove(REOPEN);
    }
    let mut child = command.spawn().unwrap();
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        if started.elapsed() >= Duration::from_secs(80) {
            child.kill().unwrap();
            child.wait().unwrap();
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn verify_reopened_snapshot(root: &Path) {
    use super::super::{with_commands, ApplicationService};
    use crate::runtime::{SystemClock, SystemRandom};

    let state_root = root.join("state");
    let tray = Arc::new(TraySession::new(&state_root));
    let expect_suppressed =
        background::Mode::requested().is_none() && !retry::requested() && !tray_loss_requested();
    assert_eq!(tray.confirmation_suppressed(), expect_suppressed);
    assert!(state_root.join("generation-2/mederium.db").is_file());
    let driver = tauri::async_runtime::block_on(async {
        if let Some(mode) = background::Mode::requested() {
            background::verify_stopped_database(root, mode).await;
        }
        let store = Arc::new(Generation2Store::open(&state_root).await.unwrap());
        if let Some(mode) = background::Mode::requested() {
            background::verify_recovered_database(root, mode, &store).await;
        }
        ResourceDriver::new(store, SystemClock::default(), SystemRandom)
            .await
            .unwrap()
    });
    let app = with_commands(tauri::test::mock_builder())
        .manage(tray.clone())
        .manage(ApplicationService {
            driver: driver.clone(),
            world_sets: crate::world_set::native::WorldSetFiles::new(driver.clone()),
            observation_backups: crate::observation_backup::native::ObservationBackupFiles::new(
                driver,
            ),
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            native_inference_ready: false,
            credential_storage_ready: false,
            browser_storage_disabled: Arc::new(AtomicBool::new(true)),
            observation_open: ObservationOpen::default(),
        })
        .build(tauri::generate_context!())
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let request = |command: &str| tauri::webview::InvokeRequest {
        cmd: command.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: "http://tauri.localhost".parse().unwrap(),
        body: tauri::ipc::InvokeBody::Json(serde_json::json!({})),
        headers: Default::default(),
        invoke_key: tauri::test::INVOKE_KEY.into(),
    };
    let snapshot: serde_json::Value = tauri::test::get_ipc_response(&window, request("snapshot"))
        .unwrap()
        .deserialize()
        .unwrap();

    println!(
        "restart-snapshot lifecycle={} run-intent={}",
        snapshot["lifecycle"], snapshot["runIntent"],
    );
    assert_eq!(snapshot["lifecycle"], "Stopped");
    assert_eq!(snapshot["runIntent"], false);
    assert!(snapshot["turnTiming"].is_null());
    assert_eq!(snapshot["observationOpenRequest"], "0");
    assert_eq!(snapshot["trayConfirmationSuppressed"], expect_suppressed);
    if expect_suppressed {
        tauri::test::get_ipc_response(&window, request("restore_tray_confirmation")).unwrap();
        assert!(!tray.confirmation_suppressed());
        assert!(!ConfirmationPreference::load(&state_root).suppressed());
        println!("tray-confirmation-restored-by-settings-ipc");
    }
}

fn checked_root(temp: &Path, root: &Path) -> PathBuf {
    let resolved = root.canonicalize().unwrap();
    assert_eq!(resolved.parent(), Some(temp));
    assert_eq!(resolved.file_name(), root.file_name());
    let name = resolved.file_name().unwrap().to_str().unwrap();
    assert!(name
        .strip_prefix("mederium-imp096-")
        .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok()));
    resolved
}

fn tray_loss_requested() -> bool {
    std::env::var_os("MEDERIUM_IMP096_TRAY_LOSS").as_deref() == Some(std::ffi::OsStr::new("1"))
}

fn run_smoke_child(fixture_root: &Path) {
    let lose_route = tray_loss_requested();
    let (store, network, _) = tauri::async_runtime::block_on(async {
        let store = Generation2Store::open(&fixture_root.join("state"))
            .await
            .unwrap();
        let interface = background::Mode::requested().map(|_| 7);
        crate::resource_binding::tests::assessed_fixture_with_interface(store, interface).await
    });
    let store = Arc::new(store);
    let clock = FakeClock::default();
    let driver =
        tauri::async_runtime::block_on(ResourceDriver::new(store.clone(), clock.clone(), NoDraw))
            .unwrap();
    let setup_driver = driver.clone();
    let path = fixture_root.to_path_buf();
    let mut context = tauri::generate_context!();
    context.set_default_window_icon(Some(mark_icon(Mark::Pause)));
    let config = context.config_mut();
    config.identifier = "dev.mederium.imp096.smoke".into();
    config.app.app_directories_override = Some(tauri::utils::config::AppDirectoriesOverride::Root(
        fixture_root.join("app").into(),
    ));
    config.app.windows[0].data_directory = Some(fixture_root.join("webview"));
    config.app.windows[0].title = "Mederium IMP-096 — isolated Fake".into();
    let app = tauri::Builder::default()
        .any_thread()
        .setup(move |app| {
            let window = app.get_webview_window("main").unwrap();
            let handle = app.handle().clone();
            let open = ObservationOpen::default();
            let events = Arc::new(AtomicU64::new(0));
            let observed = events.clone();
            window.listen("observation-stop-opened", move |_| {
                observed.fetch_add(1, Ordering::AcqRel);
            });
            let tray = install(
                &window,
                &path.join("state"),
                setup_driver.clone(),
                open.clone(),
                super::super::shutdown_action(&handle, setup_driver.clone()),
            );
            tauri::async_runtime::spawn(async move {
                let test = async {
                    if fails_initial_registration() {
                        require(
                            !tray.available.load(Ordering::Acquire),
                            "failed-registration-does-not-enable-tray",
                        )?;
                        require(handle.tray_by_id(TRAY_ID).is_none(), "no-partial-tray")?;
                        require(
                            window.is_visible().unwrap_or(false),
                            "visible-after-startup-failure",
                        )?;
                        require(
                            window.title().as_deref().ok() == Some(NO_TRAY),
                            "startup-failure-shows-exit-route",
                        )?;
                        setup_driver
                            .start_fixture(network.permit())
                            .await
                            .map_err(|_| "fake-start-after-registration-failure")?;
                        require(
                            setup_driver.status().await.run_intent,
                            "observation-usable-after-registration-failure",
                        )?;
                        println!("initial-registration-failure-visible-and-usable");
                        window.close().map_err(|_| "initial-failure-close")?;
                        return Ok(());
                    }
                    let hwnd = window.hwnd().map_err(|_| "main-hwnd")?.0 as usize;
                    let tray_hwnd = handle
                        .tray_by_id(TRAY_ID)
                        .ok_or("tray-registration")?
                        .with_inner_tray_icon(|icon| icon.window_handle() as usize)
                        .map_err(|_| "tray-hwnd")?;
                    require(tray.available.load(Ordering::Acquire), "tray-available")?;
                    if let Some(mode) = background::Mode::requested() {
                        return background::exercise(
                            mode,
                            &path,
                            &window,
                            &tray,
                            tray_hwnd,
                            setup_driver.clone(),
                            clock,
                            network,
                        )
                        .await;
                    }
                    setup_driver
                        .start_fixture(network.permit())
                        .await
                        .map_err(|_| "fake-start")?;
                    let backend = FakeCycle::default();
                    let interval = u64::from(
                        setup_driver
                            .store()
                            .catalog()
                            .await
                            .map_err(|_| "catalog")?
                            .world
                            .ok_or("no-fixture-world")?
                            .interval_seconds,
                    ) * 1000;
                    require(
                        setup_driver
                            .tick(&backend)
                            .await
                            .map_err(|_| "visible-cycle")?
                            .is_some(),
                        "visible-cycle",
                    )?;
                    window.minimize().map_err(|_| "minimize")?;
                    wait_for(|| window.is_minimized().unwrap_or(false)).await?;
                    clock.0.store(interval, Ordering::Release);
                    require(
                        setup_driver
                            .tick(&backend)
                            .await
                            .map_err(|_| "minimized-cycle")?
                            .is_some(),
                        "minimized-cycle",
                    )?;
                    require(
                        setup_driver.status().await.run_intent,
                        "intent-after-minimize",
                    )?;
                    window.unminimize().map_err(|_| "unminimize")?;

                    for (message, parameter) in
                        [(TDM_CLICK_BUTTON as u32, IDCANCEL as usize), (WM_CLOSE, 0)]
                    {
                        window.close().map_err(|_| "close-to-cancel")?;
                        let dialog = confirmation_dialog(hwnd).await?;
                        post(dialog, TDM_CLICK_VERIFICATION as u32, 1, 0)?;
                        post(dialog, message, parameter, 0)?;
                        wait_for(|| {
                            owned_dialog(hwnd).is_none()
                                && !tray.close_pending.load(Ordering::Acquire)
                        })
                        .await?;
                        require(window.is_visible().unwrap_or(false), "cancel-keeps-visible")?;
                        require(!tray.confirmation_suppressed(), "cancel-keeps-confirmation")?;
                    }

                    clock.0.store(interval * 2 - 1, Ordering::Release);
                    require(
                        setup_driver
                            .tick(&backend)
                            .await
                            .map_err(|_| "early-cycle")?
                            .is_none(),
                        "no-early-turn",
                    )?;
                    clock.0.store(interval * 2, Ordering::Release);
                    let hide_during_turn = async {
                        backend.active.notified().await;
                        let result = async {
                            window.close().map_err(|_| "close-to-hide")?;
                            accept_confirmation(hwnd, false).await?;
                            wait_for(|| !window.is_visible().unwrap_or(true)).await?;
                            require(
                                !tray.confirmation_suppressed(),
                                "unchecked-confirmation-keeps-prompt",
                            )?;
                            require(
                                !setup_driver.shutdown_started(),
                                "hide-does-not-start-shutdown",
                            )?;
                            require(
                                setup_driver
                                    .tray_projection()
                                    .await
                                    .map_err(|_| "active-projection")?
                                    .status
                                    == TrayStatus::Processing,
                                "processing-while-hidden",
                            )?;
                            require(
                                setup_driver.status().await.run_intent,
                                "intent-continues-hidden",
                            )
                        }
                        .await;
                        backend.finish.notify_one();
                        result
                    };
                    let (cycle, hidden) =
                        tokio::join!(setup_driver.tick(&backend), hide_during_turn);
                    hidden?;
                    require(cycle.map_err(|_| "hidden-cycle")?.is_some(), "hidden-cycle")?;
                    require(
                        backend.calls.load(Ordering::Acquire) == 3,
                        "exactly-three-fake-cycles",
                    )?;

                    if lose_route {
                        let tray_app = handle.clone();
                        let (send, removed) = tokio::sync::oneshot::channel();
                        window
                            .run_on_main_thread(move || {
                                let removed = tray_app.remove_tray_by_id(TRAY_ID);
                                let present = removed.is_some();
                                drop(removed);
                                let _ = send.send(present);
                            })
                            .map_err(|_| "schedule-tray-loss")?;
                        require(removed.await.unwrap_or(false), "remove-owned-tray")?;
                        println!("owned-tray-removed");
                        wait_for(|| !tray.available.load(Ordering::Acquire))
                            .await
                            .map_err(|_| "tray-loss-not-detected")?;
                        println!("tray-loss-detected");
                        wait_for(|| window.is_visible().unwrap_or(false))
                            .await
                            .map_err(|_| "tray-loss-did-not-reveal-window")?;
                        require(
                            window.title().as_deref().ok() == Some(NO_TRAY),
                            "tray-loss-shows-exit-route",
                        )?;
                        require(
                            setup_driver.status().await.run_intent,
                            "loss-keeps-observing",
                        )?;
                        println!("visible-fallback-confirmed");
                        window.close().map_err(|_| "fallback-close")?;
                    } else {
                        post(tray_hwnd, TRAY_CALLBACK, 0, WM_LBUTTONDBLCLK as isize)?;
                        wait_for(|| {
                            window.is_visible().unwrap_or(false) && open.request().number == 1
                        })
                        .await?;
                        require(
                            window.hwnd().map_err(|_| "reopened-hwnd")?.0 as usize == hwnd,
                            "same-main-hwnd",
                        )?;
                        require(
                            handle
                                .tray_by_id(TRAY_ID)
                                .ok_or("same-tray")?
                                .with_inner_tray_icon(|icon| icon.window_handle() as usize)
                                .map_err(|_| "reopened-tray")?
                                == tray_hwnd,
                            "same-tray-hwnd",
                        )?;
                        wait_for(|| events.load(Ordering::Acquire) == 1).await?;
                        println!("same-window-and-tray-restored");

                        window.close().map_err(|_| "repeat-close")?;
                        accept_confirmation(hwnd, true).await?;
                        wait_for(|| {
                            !window.is_visible().unwrap_or(true) && tray.confirmation_suppressed()
                        })
                        .await?;

                        menu_command(&tray, tray_hwnd, 0)?;
                        wait_for(|| {
                            window.is_visible().unwrap_or(false) && open.request().number == 2
                        })
                        .await?;
                        window.close().map_err(|_| "direct-close")?;
                        wait_for(|| !window.is_visible().unwrap_or(true)).await?;
                        require(owned_dialog(hwnd).is_none(), "repeat-without-prompt")?;
                        println!("repeat-hide-confirmed");

                        menu_command(&tray, tray_hwnd, 0)?;
                        wait_for(|| {
                            window.is_visible().unwrap_or(false) && open.request().number == 3
                        })
                        .await?;
                        wait_for(|| tray.ui().ticket.is_some()).await?;
                        post(tray_hwnd, TRAY_CALLBACK, 0, WM_RBUTTONDOWN as isize)?;
                        wait_for(|| tray.ui().menu_ticket.is_some()).await?;
                        menu_command(&tray, tray_hwnd, 1)?;
                        tokio::time::timeout(Duration::from_secs(5), async {
                            while setup_driver.status().await.run_intent {
                                tokio::time::sleep(Duration::from_millis(25)).await;
                            }
                        })
                        .await
                        .map_err(|_| "pause-not-accepted")?;
                        menu_command(&tray, tray_hwnd, 0)?;
                        wait_for(|| open.request().number == 4).await?;
                        require(
                            !setup_driver.status().await.run_intent,
                            "reopen-does-not-start",
                        )?;
                        println!("menu-open-pause-reopen-confirmed");
                        menu_command(&tray, tray_hwnd, 2)?;
                    }
                    Ok::<(), &'static str>(())
                };
                match tokio::time::timeout(Duration::from_secs(65), test).await {
                    Ok(Ok(())) => println!("isolated-window-operations-complete"),
                    result => {
                        eprintln!("isolated-window-operations-failed: {result:?}");
                        handle.exit(1);
                    }
                }
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    let code = app.run_return(|_, _| {});
    let (closing, status) = tauri::async_runtime::block_on(async {
        let status: String = sqlx::query_scalar("SELECT lifecycle FROM checkpoint")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        (driver.shutdown_started(), status)
    });
    if code == 0 {
        if let Some(mode) = background::Mode::requested() {
            tauri::async_runtime::block_on(background::verify_before_reopen(
                fixture_root,
                mode,
                &store.resources().pool,
            ));
        }
    }
    println!("shutdown-fence={closing} durable-lifecycle={status}");
    drop(driver);
    tauri::async_runtime::block_on(store.resources().pool.close());
    drop(store);
    assert_eq!(code, 0);
    assert!(closing);
    assert_eq!(status, "Stopped");
}

fn require(condition: bool, operation: &'static str) -> Result<(), &'static str> {
    condition.then_some(()).ok_or(operation)
}

pub(super) async fn wait_for(condition: impl Fn() -> bool) -> Result<(), &'static str> {
    tokio::time::timeout(Duration::from_secs(4), async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .map_err(|_| "window or tray condition timed out")
}

pub(super) async fn confirmation_dialog(owner: usize) -> Result<usize, &'static str> {
    wait_for(|| owned_dialog(owner).is_some()).await?;
    owned_dialog(owner).ok_or("confirmation-dialog")
}

async fn accept_confirmation(owner: usize, suppress: bool) -> Result<(), &'static str> {
    let dialog = confirmation_dialog(owner).await?;
    if suppress {
        post(dialog, TDM_CLICK_VERIFICATION as u32, 1, 0)?;
    }
    post(dialog, TDM_CLICK_BUTTON as u32, IDOK as usize, 0)
}

pub(super) fn post(
    window: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> Result<(), &'static str> {
    // SAFETY: callers use only the HWNDs of this test app's window, tray, or
    // exact owned dialog. Parameters are numeric Windows message data.
    require(
        unsafe { PostMessageW(window as HWND, message, wparam, lparam) } != 0,
        "post-owned-message",
    )
}

fn menu_command(tray: &TraySession, window: usize, position: i32) -> Result<(), &'static str> {
    let menu = tray.smoke_menu.load(Ordering::Acquire);
    require(menu != 0, "owned-menu-handle")?;
    // SAFETY: the fixture retains the tray and its menu for these commands.
    let id = unsafe { GetMenuItemID(menu as _, position) };
    require(id < u16::MAX.into(), "owned-menu-id")?;
    post(window, WM_COMMAND, id as usize, 0)
}

pub(super) fn owned_dialog(window: usize) -> Option<usize> {
    const DIALOG_CLASS: [u16; 6] = [
        b'#' as u16,
        b'3' as u16,
        b'2' as u16,
        b'7' as u16,
        b'7' as u16,
        b'0' as u16,
    ];
    unsafe extern "system" fn find(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: EnumThreadWindows calls synchronously with this live tuple.
        let (owner, found) = unsafe { &mut *(data as *mut (HWND, Option<usize>)) };
        let mut class = [0u16; 16];
        // SAFETY: Win32 writes at most the declared class buffer size.
        if unsafe {
            GetWindow(hwnd, GW_OWNER) == *owner
                && IsWindowVisible(hwnd) != 0
                && GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) == 6
        } && class[..6] == DIALOG_CLASS
        {
            *found = Some(hwnd as usize);
            return 0;
        }
        1
    }
    let mut search = (window as HWND, None);
    // SAFETY: enumerate only this test window's UI thread. find additionally
    // requires the exact owner HWND and the standard dialog window class.
    unsafe {
        let thread = GetWindowThreadProcessId(search.0, std::ptr::null_mut());
        if thread != 0 {
            EnumThreadWindows(thread, Some(find), (&mut search as *mut _) as LPARAM);
        }
    }
    search.1
}
