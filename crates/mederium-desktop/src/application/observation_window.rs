use crate::resource_driver::ObservationStopTarget;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, WebviewWindow};

#[cfg(windows)]
mod compact;
#[cfg(windows)]
pub(super) use compact::WindowMode;

#[derive(Default)]
struct OpenState {
    number: u64,
    target: Option<ObservationStopTarget>,
    #[cfg(windows)]
    compact: compact::CompactWindow,
}

pub(super) struct OpenRequest {
    pub number: u64,
    pub target: Option<ObservationStopTarget>,
    #[cfg(windows)]
    pub window_mode: WindowMode,
}

#[derive(Clone, Default)]
pub(crate) struct ObservationOpen(Arc<Mutex<OpenState>>);

impl ObservationOpen {
    pub(super) fn request(&self) -> OpenRequest {
        let saved = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        OpenRequest {
            number: saved.number,
            target: saved.target.clone(),
            #[cfg(windows)]
            window_mode: saved.compact.mode(),
        }
    }

    #[cfg(windows)]
    pub(super) fn set_window_mode<R: tauri::Runtime>(
        &self,
        window: &WebviewWindow<R>,
        mode: WindowMode,
    ) -> tauri::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .compact
            .set_mode(window, mode)
    }

    #[cfg(all(windows, not(feature = "diagnostic-dev")))]
    pub(crate) fn open(&self, window: &WebviewWindow) {
        self.reveal_and_request(window, None, false);
    }

    pub(crate) fn open_to(
        &self,
        window: &WebviewWindow,
        observation: Option<ObservationStopTarget>,
    ) {
        self.reveal_and_request(window, observation, true);
    }

    fn reveal_and_request(
        &self,
        window: &WebviewWindow,
        observation: Option<ObservationStopTarget>,
        _from_notification: bool,
    ) {
        let request = self.clone();
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if reveal(&target).is_ok() {
                {
                    let mut saved = request
                        .0
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner());
                    #[cfg(windows)]
                    if _from_notification {
                        let _ = saved.compact.set_mode(&target, WindowMode::Normal);
                    }
                    saved.number = saved.number.saturating_add(1);
                    saved.target = observation;
                }
                // Keep the existing payload-free notification-click event.
                // snapshot() also carries the request when the event is missed.
                let _ = target.emit_to("main", "observation-stop-opened", ());
            }
        });
    }
}

pub(super) fn reveal(window: &WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    let _ = window.unminimize();
    // Windows can deny foreground activation; the window is already visible.
    let _ = window.set_focus();
    Ok(())
}
