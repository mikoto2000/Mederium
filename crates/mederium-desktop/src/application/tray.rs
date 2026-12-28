//! Windows-only observation controls on the existing owner window.
use super::observation_window::{reveal_native, ObservationOpen};
use super::tray_confirmation::{dialog, stash, ConfirmationPreference, Decision};
use crate::resource_driver::{
    ObservationStopNotice, ResourceDriver, TrayPause, TrayProjection, TrayStatus,
};
use mederium_engine::{Clock, RandomSource};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WebviewWindow, Window,
};
use unicode_segmentation::UnicodeSegmentation;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        MessageBoxW, IDCANCEL, IDOK, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_OKCANCEL,
    },
};

const TRAY_ID: &str = "mederium-observation";
const OPEN: &str = "observation-tray-open";
const PAUSE: &str = "observation-tray-pause";
const EXIT: &str = "observation-tray-exit";
const UNAVAILABLE: &str = "観察状態を確認できません";
const INITIAL: &str = "観察状態を確認中";
const NO_TRAY: &str = "Mederium — タスクトレイを利用できません。閉じると終了します。";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Play,
    Pause,
    Moon,
    Warning,
}

#[derive(Clone, PartialEq, Eq)]
struct Display {
    tooltip: String,
    mark: Mark,
    pause_enabled: bool,
    closing: bool,
}

struct TrayUi {
    display: Display,
    ticket: Option<TrayPause>,
    menu_ticket: Option<TrayPause>,
}

pub(super) struct TraySession {
    available: AtomicBool,
    confirmation: ConfirmationPreference,
    close_pending: AtomicBool,
    ui: Mutex<TrayUi>,
    #[cfg(all(test, feature = "custom-protocol"))]
    smoke_menu: std::sync::atomic::AtomicIsize,
}

impl TraySession {
    pub(super) fn new(data_dir: &Path) -> Self {
        Self {
            available: AtomicBool::new(false),
            confirmation: ConfirmationPreference::load(data_dir),
            close_pending: AtomicBool::new(false),
            #[cfg(all(test, feature = "custom-protocol"))]
            smoke_menu: std::sync::atomic::AtomicIsize::new(0),
            ui: Mutex::new(TrayUi {
                display: Display {
                    tooltip: INITIAL.into(),
                    mark: Mark::Pause,
                    pause_enabled: false,
                    closing: false,
                },
                ticket: None,
                menu_ticket: None,
            }),
        }
    }

    fn ui(&self) -> std::sync::MutexGuard<'_, TrayUi> {
        self.ui.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn confirmation_suppressed(&self) -> bool {
        self.confirmation.suppressed()
    }

    pub(super) fn restore_confirmation(&self) -> std::io::Result<()> {
        self.confirmation.restore()
    }
}

struct PendingClose(Arc<TraySession>);

impl Drop for PendingClose {
    fn drop(&mut self) {
        self.0.close_pending.store(false, Ordering::Release);
    }
}

pub(super) fn install<C, D>(
    window: &WebviewWindow,
    data_dir: &Path,
    driver: Arc<ResourceDriver<C, D>>,
    observation_open: ObservationOpen,
    shutdown: Arc<dyn Fn() + Send + Sync>,
) -> Arc<TraySession>
where
    C: Clock + Send + Sync + 'static,
    D: RandomSource + Send + Sync + 'static,
{
    let tray = Arc::new(TraySession::new(data_dir));
    let close_driver = driver.clone();
    let native = window.as_ref().window();
    bind_close(
        &native,
        tray.clone(),
        move || close_driver.shutdown_started(),
        tray_registered,
        shutdown.clone(),
    );
    if build(window, driver, observation_open, shutdown, tray.clone()).is_err() {
        lose_tray(&native, &tray);
    }
    tray
}

fn bind_close(
    window: &Window,
    tray: Arc<TraySession>,
    closing: impl Fn() -> bool + Send + Sync + 'static,
    registered: impl Fn(&Window, &TraySession) -> bool + Send + Sync + 'static,
    shutdown: Arc<dyn Fn() + Send + Sync>,
) {
    let close_window = window.clone();
    let closing = Arc::new(closing);
    let registered = Arc::new(registered);
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            if closing() || tray.close_pending.swap(true, Ordering::AcqRel) {
                return;
            }
            let pending = PendingClose(tray.clone());
            // This comes before all evaluation stopping, cancellation and DB
            // work. A successful hide leaves the existing HWND and run alone.
            if tray.available.load(Ordering::Acquire) {
                let window = close_window.clone();
                let closing = closing.clone();
                let registered = registered.clone();
                // Return the CloseRequested response before entering the
                // native confirmation dialog's nested message loop.
                tauri::async_runtime::spawn(async move {
                    let target = window.clone();
                    let _ = window.run_on_main_thread(move || {
                        hide_window(
                            &target,
                            &pending.0,
                            || closing(),
                            |w, t| registered(w, t),
                            dialog::ask,
                        );
                        // Tao delivers close events buffered by the modal's nested
                        // loop after this callback returns. Keep the guard through
                        // that delivery by posting its release from a worker.
                        tauri::async_runtime::spawn(async move {
                            let _ = target.run_on_main_thread(move || drop(pending));
                        });
                    });
                });
            } else {
                shutdown();
            }
        }
    });
}

fn build<C, D>(
    window: &WebviewWindow,
    driver: Arc<ResourceDriver<C, D>>,
    observation_open: ObservationOpen,
    shutdown: Arc<dyn Fn() + Send + Sync>,
    tray: Arc<TraySession>,
) -> tauri::Result<()>
where
    C: Clock + Send + Sync + 'static,
    D: RandomSource + Send + Sync + 'static,
{
    let app = window.app_handle();
    let open = MenuItem::with_id(app, OPEN, "観察画面を開く", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, PAUSE, "一時停止", false, None::<&str>)?;
    let exit = MenuItem::with_id(app, EXIT, "終了", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &exit])?;
    #[cfg(all(test, feature = "custom-protocol"))]
    tray.smoke_menu.store(
        tauri::menu::ContextMenu::hpopupmenu(&menu)?,
        Ordering::Release,
    );

    let click_driver = driver.clone();
    let click_window = window.clone();
    let click_open = observation_open.clone();
    let click_tray = tray.clone();
    let menu_driver = driver.clone();
    let menu_window = window.clone();
    let menu_tray = tray.clone();
    let pause_item = pause.clone();
    let icon = TrayIconBuilder::with_id(TRAY_ID)
        .icon(mark_icon(Mark::Pause))
        .tooltip(INITIAL)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |_, event| {
            if !click_tray.available.load(Ordering::Acquire) || click_driver.shutdown_started() {
                return;
            }
            match event {
                TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                    click_open.open(&click_window);
                }
                TrayIconEvent::Click { button: MouseButton::Right, button_state: MouseButtonState::Down, .. } => {
                    // Windows opens the menu on right-button release. Pin the
                    // ticket before then so an open menu cannot gain authority
                    // over a subsequently started observation.
                    let mut ui = click_tray.ui();
                    ui.menu_ticket = ui.ticket.clone();
                }
                _ => {}
            }
        })
        .on_menu_event(move |_, event| {
            if !menu_tray.available.load(Ordering::Acquire) || menu_driver.shutdown_started() {
                return;
            }
            let action: &str = event.id().as_ref();
            if !matches!(action, OPEN | PAUSE | EXIT) {
                return;
            }
            let ticket = menu_tray.ui().menu_ticket.take();
            match action {
                OPEN => observation_open.open(&menu_window),
                PAUSE => {
                    if let Some(ticket) = ticket {
                        if pause_item.set_enabled(false).is_err() {
                            lose_tray(&menu_window.as_ref().window(), &menu_tray);
                        }
                        menu_tray.ui().display.pause_enabled = false;
                        let driver = menu_driver.clone();
                        let window = menu_window.clone();
                        let observation_open = observation_open.clone();
                        tauri::async_runtime::spawn(async move {
                            if driver.pause_from_tray(&ticket).await.is_err()
                                && !driver.shutdown_started()
                            {
                                observation_open.open(&window);
                                let target = window.clone();
                                let _ = window.run_on_main_thread(move || {
                                    message(
                                        &target.as_ref().window(),
                                        "一時停止の保存結果を確認できません。観察画面で状態と復旧の案内を確認してください。",
                                        MB_OK | MB_ICONWARNING,
                                    );
                                });
                            }
                        });
                    }
                }
                EXIT => shutdown(),
                _ => {}
            }
        })
        .build(app)?;

    // tray-icon can return a handle even if Windows rejected NIM_ADD.
    // NIM_MODIFY, via set_tooltip(), positively checks that it registered.
    #[cfg(all(test, feature = "custom-protocol"))]
    if windows_test::fails_initial_registration() {
        return Err(std::io::Error::other("IsolatedTrayRegistrationFailure").into());
    }
    icon.set_tooltip(Some(INITIAL))?;
    tray.available.store(true, Ordering::Release);
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            // Keep checking the Windows recovery route even if a storage read stalls.
            let projection = tokio::time::timeout(Duration::from_secs(1), driver.tray_projection())
                .await
                .ok()
                .and_then(Result::ok);
            let target = window.clone();
            let driver = driver.clone();
            let tray = tray.clone();
            let items = [open.clone(), pause.clone(), exit.clone()];
            let (done, applied) = tokio::sync::oneshot::channel();
            if window
                .run_on_main_thread(move || {
                    let available = tray.available.load(Ordering::Acquire);
                    if available {
                        let projection =
                            projection.filter(|value| driver.tray_projection_current(value));
                        if update(&target, &tray, &items, projection).is_err()
                            && !driver.shutdown_started()
                        {
                            lose_tray(&target.as_ref().window(), &tray);
                        }
                    }
                    let _ = done
                        .send(tray.available.load(Ordering::Acquire) && !driver.shutdown_started());
                })
                .is_err()
                || !applied.await.unwrap_or(false)
            {
                break;
            }
            // Wait for the read and main-thread application before scheduling
            // another update. A blocked UI never accumulates callbacks.
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
    Ok(())
}

fn hide_window(
    window: &Window,
    tray: &TraySession,
    closing: impl Fn() -> bool,
    registered: impl FnOnce(&Window, &TraySession) -> bool,
    ask: impl FnOnce(HWND) -> Option<Decision>,
) {
    if closing() || !tray.available.load(Ordering::Acquire) || !window.is_visible().unwrap_or(true)
    {
        return;
    }
    let saved = stash(
        &tray.confirmation,
        || confirm_hide(window, ask),
        || hide_with_tray(window, tray, &closing, registered),
    );
    if saved.is_err() && !closing() {
        let _ = reveal_native(window);
        message(
            window,
            "確認を省略する設定を保存できませんでした。",
            MB_OK | MB_ICONWARNING,
        );
    }
}

fn confirm_hide(window: &Window, ask: impl FnOnce(HWND) -> Option<Decision>) -> Decision {
    let Ok(hwnd) = window.hwnd() else {
        return Decision::Cancel;
    };
    ask(hwnd.0.cast()).unwrap_or_else(|| {
        if message(window, dialog::PROMPT, MB_OKCANCEL | MB_ICONINFORMATION) == IDOK {
            Decision::Stash
        } else {
            Decision::Cancel
        }
    })
}

fn tray_registered(window: &Window, tray: &TraySession) -> bool {
    // Recheck immediately before hide in case Explorer restarted during the
    // confirmation dialog. The tooltip check also works in icon overflow.
    let tooltip = tray.ui().display.tooltip.clone();
    window
        .app_handle()
        .tray_by_id(TRAY_ID)
        .is_some_and(|icon| icon.set_tooltip(Some(tooltip)).is_ok())
}

fn hide_with_tray(
    window: &Window,
    tray: &TraySession,
    closing: impl Fn() -> bool,
    registered: impl FnOnce(&Window, &TraySession) -> bool,
) -> bool {
    if closing() || !tray.available.load(Ordering::Acquire) {
        return false;
    }
    if !registered(window, tray) {
        lose_tray(window, tray);
        return false;
    }
    if closing() {
        return false;
    }
    if window.hide().is_ok() && matches!(window.is_visible(), Ok(false)) {
        return true;
    }
    let _ = reveal_native(window);
    message(
        window,
        "タスクトレイに格納できませんでした。ウィンドウから観察を続けられます。",
        MB_OK | MB_ICONWARNING,
    );
    false
}

fn lose_tray(window: &Window, tray: &TraySession) {
    tray.available.store(false, Ordering::Release);
    {
        let mut ui = tray.ui();
        ui.ticket = None;
        ui.menu_ticket = None;
    }
    // Leave the exit route visible and actionable immediately, even if the
    // tray is lost while the app has no foreground window.
    let _ = window.set_title(NO_TRAY);
    let _ = reveal_native(window);
    drop(window.app_handle().remove_tray_by_id(TRAY_ID));
}

fn message(window: &Window, text: &str, flags: u32) -> i32 {
    let Ok(hwnd) = window.hwnd() else {
        return IDCANCEL;
    };
    let text = dialog::wide(text);
    let title = dialog::wide("Mederium");
    // SAFETY: the window is owned by this UI thread and both buffers are
    // NUL-terminated and live for the synchronous dialog call.
    unsafe { MessageBoxW(hwnd.0.cast(), text.as_ptr(), title.as_ptr(), flags) }
}

fn update(
    window: &WebviewWindow,
    tray: &TraySession,
    [open, pause, exit]: &[MenuItem<tauri::Wry>; 3],
    projection: Option<TrayProjection>,
) -> tauri::Result<()> {
    let icon = window
        .app_handle()
        .tray_by_id(TRAY_ID)
        .ok_or_else(|| std::io::Error::other("ObservationTrayUnavailable"))?;
    let display = display(projection.as_ref());
    let old = tray.ui().display.clone();
    if old.tooltip != display.tooltip || icon.rect()?.is_none() {
        // When Explorer has removed the icon, NIM_MODIFY fails even if Tauri
        // still has the in-process tray object. A missing rect alone can also
        // mean the icon is in overflow, so it is insufficient.
        icon.set_tooltip(Some(&display.tooltip))?;
    }
    if old.mark != display.mark {
        icon.set_icon(Some(mark_icon(display.mark)))?;
    }
    if old.pause_enabled != display.pause_enabled {
        pause.set_enabled(display.pause_enabled)?;
    }
    if old.closing != display.closing {
        open.set_enabled(!display.closing)?;
        exit.set_enabled(!display.closing)?;
    }
    let mut ui = tray.ui();
    ui.display = display;
    ui.ticket = projection.and_then(|value| value.pause);
    Ok(())
}

fn display(projection: Option<&TrayProjection>) -> Display {
    let Some(projection) = projection else {
        return Display {
            tooltip: UNAVAILABLE.into(),
            mark: Mark::Warning,
            pause_enabled: false,
            closing: false,
        };
    };
    let (status, mark) = match projection.status {
        TrayStatus::NoWorld => ("世界が未登録", Mark::Pause),
        TrayStatus::Waiting => ("観察中・待機中", Mark::Play),
        TrayStatus::Processing => ("観察中・処理中", Mark::Play),
        TrayStatus::Pausing => ("一時停止の準備中", Mark::Pause),
        TrayStatus::Stopping => ("停止の準備中", Mark::Pause),
        TrayStatus::Paused => ("一時停止中", Mark::Pause),
        TrayStatus::Stopped => ("停止中", Mark::Pause),
        TrayStatus::Dormant => ("世界は休眠中", Mark::Moon),
        TrayStatus::Halted(_) => ("観察が停止しました", Mark::Warning),
        TrayStatus::Recovery => ("復旧の確認が必要", Mark::Warning),
        TrayStatus::Closing => ("終了中", Mark::Pause),
    };
    let status = match projection.status {
        TrayStatus::Halted(reason) => {
            format!("{status} — {}", ObservationStopNotice::reason_label(reason))
        }
        _ => status.into(),
    };
    let detail = projection
        .turn
        .map_or(status.clone(), |turn| format!("{status}\nターン {turn}"));
    let name = projection
        .world_name
        .as_ref()
        .map(|world| match &projection.place_name {
            Some(place) => format!("{world} / {place}"),
            None => world.clone(),
        });
    Display {
        tooltip: tooltip(name.as_deref(), &detail),
        mark,
        pause_enabled: projection.pause.is_some(),
        closing: projection.status == TrayStatus::Closing,
    }
}

fn tooltip(world_name: Option<&str>, detail: &str) -> String {
    // NOTIFYICONDATAW::szTip has room for 127 UTF-16 units and the NUL.
    let cleaned: String = world_name.unwrap_or("").chars()
        .filter(|c| !c.is_control() && !matches!(c,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{206f}'
        )).collect();
    let name = cleaned.trim();
    let available = 127usize.saturating_sub(detail.encode_utf16().count() + 1);
    if name.is_empty() || available == 0 {
        return detail.into();
    }
    if name.encode_utf16().count() <= available {
        return format!("{name}\n{detail}");
    }
    let mut prefix = String::new();
    let mut used = 0;
    for cluster in name.graphemes(true) {
        used += cluster.encode_utf16().count();
        if used >= available {
            break;
        }
        prefix.push_str(cluster);
    }
    format!("{prefix}…\n{detail}")
}

fn mark_icon(mark: Mark) -> Image<'static> {
    const SIZE: usize = 32;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0i32..SIZE as i32 {
        for x in 0i32..SIZE as i32 {
            let radius = (x - 15).pow(2) + (y - 15).pow(2);
            let shape = match mark {
                Mark::Play => (10..=23).contains(&x) && (y - 15).abs() <= (23 - x) * 2 / 3,
                Mark::Pause => {
                    ((9..=13).contains(&x) || (18..=22).contains(&x)) && (8..=23).contains(&y)
                }
                Mark::Moon => {
                    (x - 15).pow(2) + (y - 15).pow(2) <= 81
                        && (x - 20).pow(2) + (y - 11).pow(2) > 64
                }
                Mark::Warning => {
                    let width = (y - 6) * 2 / 3;
                    (6..=23).contains(&y)
                        && (x - 15).abs() <= width
                        && (width - (x - 15).abs() <= 1
                            || y >= 22
                            || ((14..=16).contains(&x) && ((12..=17).contains(&y) || y == 19)))
                }
            };
            rgba.extend_from_slice(&if radius > 225 {
                [0, 0, 0, 0]
            } else if shape {
                [255, 255, 255, 255]
            } else if radius >= 185 {
                [224, 230, 237, 255]
            } else {
                [38, 59, 80, 255]
            });
        }
    }
    Image::new_owned(rgba, SIZE as u32, SIZE as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_prioritizes_status_and_turn_and_trims_on_graphemes() {
        let name = format!("\u{202e}庭\n{}", "👩🏿‍🌾".repeat(50));
        let detail = "観察中・処理中\nターン 9223372036854775807";
        let text = tooltip(Some(&name), detail);
        assert!(text.encode_utf16().count() <= 127);
        let (head, tail) = text.split_once('\n').unwrap();
        assert_eq!(tail, detail);
        let clusters: Vec<_> = head.graphemes(true).collect();
        assert_eq!(clusters.first(), Some(&"庭"));
        assert_eq!(clusters.last(), Some(&"…"));
        assert!(clusters[1..clusters.len() - 1]
            .iter()
            .all(|cluster| *cluster == "👩🏿‍🌾"));
        assert_eq!(tooltip(Some("\u{200f}\n"), detail), detail);
    }

    #[test]
    fn glyphs_use_distinct_white_shapes_on_the_same_background() {
        let mut icons = std::collections::HashSet::new();
        for mark in [Mark::Play, Mark::Pause, Mark::Moon, Mark::Warning] {
            let image = mark_icon(mark);
            let white: Vec<_> = image
                .rgba()
                .chunks_exact(4)
                .map(|pixel| pixel == [255, 255, 255, 255])
                .collect();
            assert!(white.iter().any(|pixel| *pixel));
            assert!(icons.insert(white));
        }
    }
}

#[cfg(all(test, feature = "custom-protocol"))]
mod windows_test;

#[cfg(all(test, feature = "custom-protocol", feature = "compact-window-proof"))]
pub(super) mod close_proof;
