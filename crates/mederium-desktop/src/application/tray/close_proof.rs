//! Exercises the production close handler on the private desktop's bare window.
use super::*;
use crate::{
    application::observation_window::WindowMode, generation2::Generation2Store,
    resource_driver::ResourceControl,
};
use std::{path::PathBuf, sync::atomic::AtomicUsize};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Controls::{
            TDM_CLICK_BUTTON, TDM_CLICK_VERIFICATION, TDN_CREATED, TDN_DESTROYED,
            TDN_VERIFICATION_CLICKED,
        },
        WindowsAndMessaging::{
            GetDlgItem, IsIconic, IsWindowVisible, SendMessageTimeoutW, SC_CLOSE, SMTO_ABORTIFHUNG,
            WM_CLOSE, WM_COMMAND, WM_KEYDOWN, WM_SYSCOMMAND,
        },
    },
};
use windows_test::{
    confirmation_dialog, owned_dialog, post, wait_for, FakeClock, FakeCycle, NoDraw,
};

static VERIFICATION: Mutex<Option<(usize, bool)>> = Mutex::new(None);
static DIALOGS_CREATED: AtomicUsize = AtomicUsize::new(0);

pub(in crate::application) unsafe extern "system" fn task_dialog_event(
    hwnd: HWND,
    message: u32,
    parameter: WPARAM,
    _: LPARAM,
    _: isize,
) -> i32 {
    let mut observed = VERIFICATION
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    match message as i32 {
        TDN_CREATED => {
            DIALOGS_CREATED.fetch_add(1, Ordering::AcqRel);
            *observed = Some((hwnd as usize, false));
        }
        TDN_VERIFICATION_CLICKED => *observed = Some((hwnd as usize, parameter != 0)),
        TDN_DESTROYED => *observed = None,
        _ => {}
    }
    0
}

pub(in crate::application) fn start(window: Window, root: PathBuf) {
    let app = window.app_handle().clone();
    let owner = window.hwnd().expect("fixture owner HWND").0 as usize;
    tauri::async_runtime::spawn(async move {
        let result = tokio::time::timeout(Duration::from_secs(55), exercise(window, root)).await;
        app.exit(match result {
            Ok(Ok(())) => 0,
            failure => {
                eprintln!("private-desktop tray close: {failure:?}");
                if let Some(dialog) = owned_dialog(owner) {
                    let _ = post(dialog, WM_CLOSE, 0, 0);
                }
                1
            }
        });
    });
}

async fn exercise(window: Window, root: PathBuf) -> Result<(), &'static str> {
    const VK_ESCAPE: usize = 0x1b;
    let data = root.join("tray-preference");
    std::fs::create_dir(&data).map_err(|_| "fixture-preference-dir")?;
    let preference_file = data.join("tray-confirmation");
    let tray = Arc::new(TraySession::new(&data));
    let registered = Arc::new(AtomicBool::new(true));
    let exits = Arc::new(AtomicUsize::new(0));
    let closing = Arc::new(AtomicBool::new(false));
    let (store, network, _) = crate::resource_binding::tests::assessed_fixture_with_interface(
        Generation2Store::memory().await.map_err(|_| "fake store")?,
        None,
    )
    .await;
    let interval = u64::from(
        store
            .catalog()
            .await
            .map_err(|_| "fake catalog")?
            .world
            .ok_or("fake world missing")?
            .interval_seconds,
    ) * 1000;
    let clock = FakeClock::default();
    let backend = FakeCycle::default();
    let driver = Arc::new(
        ResourceDriver::new(Arc::new(store), clock.clone(), NoDraw)
            .await
            .map_err(|_| "fake observation driver")?,
    );
    driver
        .start_fixture(network.permit())
        .await
        .map_err(|_| "start fake observation")?;
    check(
        driver
            .tick(&backend)
            .await
            .map_err(|_| "visible turn")?
            .is_some(),
        "visible turn",
    )?;
    let registration = registered.clone();
    let close_driver = driver.clone();
    let closing_gate = closing.clone();
    let shutdown = exits.clone();
    let shutdown_driver = driver.clone();
    tray.available.store(true, Ordering::Release);
    bind_close(
        &window,
        tray.clone(),
        move || closing_gate.load(Ordering::Acquire) || close_driver.shutdown_started(),
        move |_, _| registration.load(Ordering::Acquire),
        Arc::new(move || {
            if shutdown_driver.request_shutdown() {
                let driver = shutdown_driver.clone();
                let shutdown = shutdown.clone();
                tauri::async_runtime::spawn(async move {
                    if driver.control(ResourceControl::Stop, false).await.is_ok() {
                        shutdown.fetch_add(1, Ordering::AcqRel);
                    }
                });
            }
        }),
    );
    let owner = window.hwnd().map_err(|_| "owner HWND")?.0 as usize;
    #[cfg(feature = "small-icon-window-proof")]
    let small_icon = {
        let previous = owned_small_icon(owner)?;
        schedule_on_ui(
            &window,
            crate::application::small_icons::install_window_icon,
        )?
        .await
        .map_err(|_| "install small icon on fixture UI thread")?;
        let installed = owned_small_icon(owner)?;
        check(
            installed != 0 && installed != previous,
            "install authored ICON_SMALL",
        )?;
        installed
    };
    let check_owner = |label| {
        check(same_owner(&window, owner), label)?;
        #[cfg(feature = "small-icon-window-proof")]
        check(
            owned_small_icon(owner)? == small_icon,
            "owner ICON_SMALL changed",
        )?;
        Ok::<(), &'static str>(())
    };
    let open = ObservationOpen::default();
    let request = |restore_normal| open.reveal_and_request(&window, None, restore_normal);
    // SAFETY: the handle belongs to the live fixture window on the private desktop.
    let visible = || unsafe { IsWindowVisible(owner as HWND) != 0 };
    let idle = || !tray.close_pending.load(Ordering::Acquire);
    for (event, parameter, label) in [
        (TDM_CLICK_BUTTON as u32, IDCANCEL as usize, "Cancel"),
        (WM_CLOSE, 0, "dialog close"),
        (WM_KEYDOWN, VK_ESCAPE, "Escape"),
        (WM_SYSCOMMAND, SC_CLOSE as usize, "system close"),
    ] {
        let dialog = close_and_get_dialog(owner).await?;
        wait_for_checkbox(dialog, false).await?;
        check(!idle(), "close guard is held while confirmation is active")?;
        post(dialog, TDM_CLICK_VERIFICATION as u32, 1, 0)?;
        wait_for_checkbox(dialog, true).await?;
        let dialogs_at_confirmation = DIALOGS_CREATED.load(Ordering::Acquire);
        if event == TDM_CLICK_BUTTON as u32 {
            for _ in 0..2 {
                send_owned_message(owner, WM_CLOSE, 0, 0)?;
            }
            check(
                owned_dialog(owner) == Some(dialog),
                "repeat close replaced the live confirmation",
            )?;
            click_task_button(dialog, IDCANCEL)?;
        } else {
            post(dialog, event, parameter, isize::from(event == WM_KEYDOWN))?;
        }
        wait_for(|| owned_dialog(owner).is_none() && idle())
            .await
            .map_err(|_| {
                if event == TDM_CLICK_BUTTON as u32 {
                    "parent WM_CLOSE was replayed after Cancel"
                } else {
                    label
                }
            })?;
        schedule_on_ui(&window, |_| ())?
            .await
            .map_err(|_| "main thread did not drain after cancellation")?;
        check(
            visible()
                && !preference_file.exists()
                && idle()
                && DIALOGS_CREATED.load(Ordering::Acquire) == dialogs_at_confirmation,
            "cancel changes nothing",
        )?;
        println!("{label} preserved the visible window and did not save the checked preference");
        if event == TDM_CLICK_BUTTON as u32 {
            println!(
                "two close requests to the parent during confirmation produced no second dialog"
            );
        }
    }

    let dialog = close_and_get_dialog(owner).await?;
    wait_for_checkbox(dialog, false).await?;
    post(dialog, TDM_CLICK_VERIFICATION as u32, 1, 0)?;
    wait_for_checkbox(dialog, true).await?;
    let dialogs_before_shutdown = DIALOGS_CREATED.load(Ordering::Acquire);
    closing.store(true, Ordering::Release);
    click_task_button(dialog, IDOK)?;
    wait_for(|| owned_dialog(owner).is_none() && idle())
        .await
        .map_err(|_| "checked OK during shutdown left the modal pending")?;
    check(
        visible()
            && !preference_file.exists()
            && !tray.confirmation_suppressed()
            && DIALOGS_CREATED.load(Ordering::Acquire) == dialogs_before_shutdown,
        "checked OK after shutdown started hid the window, reprompted or saved",
    )?;
    closing.store(false, Ordering::Release);
    println!(
        "checked OK after the shutdown gate closed neither hid the owner nor saved the preference"
    );

    exercise_fallback(&window, &tray, owner, &preference_file).await?;

    for count in 1..=2 {
        let dialog = close_and_get_dialog(owner).await?;
        wait_for_checkbox(dialog, false).await?;
        click_task_button(dialog, IDOK)?;
        wait_for(|| !visible() && idle())
            .await
            .map_err(|_| "unchecked stash")?;
        check(!preference_file.exists(), "unchecked OK wrote preference")?;
        if count == 1 {
            clock.0.store(interval, Ordering::Release);
            check(
                driver
                    .tick(&backend)
                    .await
                    .map_err(|_| "hidden turn")?
                    .is_some()
                    && driver.status().await.run_intent
                    && !visible(),
                "observing the next Fake turn while hidden",
            )?;
            println!("the existing Native driver completed a Fake turn while the owner was hidden");
        }
        request(false);
        wait_for(|| open.request().number == count && visible())
            .await
            .map_err(|_| "reopen Normal")?;
        check(
            matches!(open.request().window_mode, WindowMode::Normal),
            "restore Normal",
        )?;
        check_owner("restore Normal owner")?;
    }
    println!("unchecked OK hid twice and both normal restorations kept the original HWND");

    set_compact(&window, &open).await?;
    check_owner("Compact transition owner")?;
    std::fs::create_dir(&preference_file).map_err(|_| "block preference replacement")?;
    let dialog = close_and_get_dialog(owner).await?;
    choose_suppression(dialog).await?;
    wait_for(|| owned_dialog(owner).is_some_and(|warning| warning != dialog) && visible())
        .await
        .map_err(|_| "save failure warning")?;
    let warning = owned_dialog(owner).ok_or("save failure warning closed")?;
    post(warning, WM_CLOSE, 0, 0)?;
    wait_for(|| owned_dialog(owner).is_none() && idle())
        .await
        .map_err(|_| "dismiss save failure warning")?;
    check(
        !tray.confirmation_suppressed() && visible(),
        "save failure fallback",
    )?;
    std::fs::remove_dir(&preference_file).map_err(|_| "restore writable preference")?;
    println!("checked OK with a blocked write revealed the existing window and kept confirmation");

    choose_suppression(close_and_get_dialog(owner).await?).await?;
    wait_for(|| !visible() && idle())
        .await
        .map_err(|_| "checked compact stash")?;
    check(tray.confirmation_suppressed(), "confirmed suppression")?;
    check(
        ConfirmationPreference::load(&data).suppressed(),
        "reloaded suppression",
    )?;
    request(false);
    wait_for(|| open.request().number == 3 && visible())
        .await
        .map_err(|_| "reopen Compact")?;
    check(
        matches!(open.request().window_mode, WindowMode::Compact),
        "restore Compact",
    )?;
    check_owner("restore Compact owner")?;

    post(owner, WM_CLOSE, 0, 0)?;
    wait_for(|| !visible() && idle())
        .await
        .map_err(|_| "suppressed compact stash")?;
    check(owned_dialog(owner).is_none(), "direct compact stash")?;
    request(true);
    wait_for(|| open.request().number == 4 && visible())
        .await
        .map_err(|_| "reopen from notification")?;
    check(
        matches!(open.request().window_mode, WindowMode::Normal),
        "notification Normal",
    )?;
    check_owner("notification owner")?;
    post(owner, WM_CLOSE, 0, 0)?;
    wait_for(|| !visible() && idle())
        .await
        .map_err(|_| "suppressed normal stash")?;
    check(owned_dialog(owner).is_none(), "direct normal stash")?;
    request(false);
    wait_for(|| open.request().number == 5 && visible())
        .await
        .map_err(|_| "reopen after direct stash")?;
    check_owner("direct Normal restore owner")?;
    #[cfg(feature = "small-icon-window-proof")]
    println!("authored ICON_SMALL stayed on the original HWND through mode changes and both reveal paths");
    println!(
        "suppressed close applied to both modes, tray kept Compact and notice restored Normal"
    );

    window.minimize().map_err(|_| "minimize")?;
    // SAFETY: the handle belongs to the live fixture window on the private desktop.
    let minimized = || unsafe { IsIconic(owner as HWND) != 0 };
    if wait_for(minimized).await.is_ok() {
        check(
            driver.status().await.run_intent && owned_dialog(owner).is_none(),
            "minimize preserves intent and does not show the close prompt",
        )?;
        println!("Windows minimize preserved observation and did not enter the close confirmation");
    } else {
        println!("minimize did not set the iconic state on the private desktop");
    }
    request(false);
    wait_for(|| open.request().number == 6 && visible() && !minimized())
        .await
        .map_err(|_| "restore from Win32 minimize")?;

    tray.restore_confirmation()
        .map_err(|_| "restore confirmation")?;
    check(
        !ConfirmationPreference::load(&data).suppressed(),
        "reloaded restore",
    )?;
    let dialog = close_and_get_dialog(owner).await?;
    wait_for_checkbox(dialog, false).await?;
    registered.store(false, Ordering::Release);
    choose_suppression(dialog).await?;
    wait_for(|| !tray.available.load(Ordering::Acquire) && idle())
        .await
        .map_err(|_| "tray loss fallback")?;
    check(
        visible()
            && window.title().ok().as_deref() == Some(NO_TRAY)
            && !ConfirmationPreference::load(&data).suppressed()
            && exits.load(Ordering::Acquire) == 0
            && backend.calls.load(Ordering::Acquire) == 2
            && driver.status().await.run_intent,
        "tray registration loss leaves visible exit route and no new opt-in",
    )?;
    post(owner, WM_CLOSE, 0, 0)?;
    wait_for(|| exits.load(Ordering::Acquire) == 1)
        .await
        .map_err(|_| "shutdown completion")?;
    check(
        driver.shutdown_started() && !driver.status().await.run_intent,
        "explicit shutdown stopped observation",
    )?;
    println!(
        "tray loss kept the window visible and the next close requested shutdown exactly once"
    );
    Ok(())
}

async fn set_compact(window: &Window, open: &ObservationOpen) -> Result<(), &'static str> {
    let open = open.clone();
    schedule_on_ui(window, move |target| {
        open.set_window_mode(target, WindowMode::Compact)
    })?
    .await
    .map_err(|_| "compact callback")?
    .map_err(|_| "compact switch")
}

fn schedule_on_ui<T: Send + 'static>(
    window: &Window,
    work: impl FnOnce(&Window) -> T + Send + 'static,
) -> Result<tokio::sync::oneshot::Receiver<T>, &'static str> {
    let target = window.clone();
    let (sent, applied) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = sent.send(work(&target));
        })
        .map_err(|_| "schedule work on fixture UI thread")?;
    Ok(applied)
}

async fn exercise_fallback(
    window: &Window,
    tray: &Arc<TraySession>,
    owner: usize,
    preference_file: &Path,
) -> Result<(), &'static str> {
    for (button, should_hide) in [(IDCANCEL, false), (IDOK, true)] {
        let dialogs_before = DIALOGS_CREATED.load(Ordering::Acquire);
        let state = tray.clone();
        let completed = schedule_on_ui(window, move |target| {
            hide_window(target, &state, || false, |_, _| true, |_| None);
        })?;
        let dialog = confirmation_dialog(owner).await?;
        // SAFETY: the dialog belongs to the fixture. The fixed ID selects a common button.
        let control = unsafe { GetDlgItem(dialog as HWND, button) };
        check(!control.is_null(), "fallback common button is missing")?;
        send_owned_message(dialog, WM_COMMAND, button as usize, control as LPARAM)?;
        completed
            .await
            .map_err(|_| "fallback confirmation callback")?;
        check(
            window.is_visible().ok() == Some(!should_hide)
                && !preference_file.exists()
                && !tray.confirmation_suppressed()
                && DIALOGS_CREATED.load(Ordering::Acquire) == dialogs_before,
            "fallback confirmation hid unexpectedly, did not hide or wrote the preference",
        )?;
    }
    window.show().map_err(|_| "show after fallback stash")?;
    wait_for(|| window.is_visible().unwrap_or(false)).await?;
    println!("forced TaskDialog failure used the owned legacy confirmation; Cancel stayed visible, OK hid and neither saved");
    Ok(())
}

fn same_owner(window: &Window, owner: usize) -> bool {
    window.hwnd().is_ok_and(|hwnd| hwnd.0 as usize == owner)
}

async fn close_and_get_dialog(owner: usize) -> Result<usize, &'static str> {
    post(owner, WM_CLOSE, 0, 0)?;
    confirmation_dialog(owner)
        .await
        .map_err(|_| "close did not open an owned confirmation")
}

async fn choose_suppression(dialog: usize) -> Result<(), &'static str> {
    wait_for_checkbox(dialog, false).await?;
    post(dialog, TDM_CLICK_VERIFICATION as u32, 1, 0)?;
    wait_for_checkbox(dialog, true).await?;
    click_task_button(dialog, IDOK)
}

fn click_task_button(dialog: usize, button: i32) -> Result<(), &'static str> {
    send_owned_message(dialog, TDM_CLICK_BUTTON as u32, button as usize, 0).map(|_| ())
}

#[cfg(feature = "small-icon-window-proof")]
fn owned_small_icon(owner: usize) -> Result<usize, &'static str> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ICON_SMALL, WM_GETICON};
    send_owned_message(owner, WM_GETICON, ICON_SMALL as usize, 0)
}

fn send_owned_message(
    target: usize,
    message: u32,
    parameter: usize,
    data: LPARAM,
) -> Result<usize, &'static str> {
    let mut response = 0;
    // SAFETY: targets are the fixture's owner and its modal, with numeric message parameters.
    let delivered = unsafe {
        SendMessageTimeoutW(
            target as HWND,
            message,
            parameter,
            data,
            SMTO_ABORTIFHUNG,
            1000,
            &mut response,
        )
    };
    check(delivered != 0, "owned window message timed out")?;
    Ok(response)
}

fn check(condition: bool, message: &'static str) -> Result<(), &'static str> {
    condition.then_some(()).ok_or(message)
}

async fn wait_for_checkbox(dialog: usize, checked: bool) -> Result<(), &'static str> {
    wait_for(|| {
        *VERIFICATION
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            == Some((dialog, checked))
    })
    .await
    .map_err(|_| "task dialog did not report the expected verification state")
}
