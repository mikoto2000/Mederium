use crate::resource_driver::ObservationStopTarget;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, WebviewWindow};

#[derive(Clone, Default)]
pub(crate) struct ObservationOpen(Arc<Mutex<(u64, Option<ObservationStopTarget>)>>);

impl ObservationOpen {
    pub(crate) fn request(&self) -> (u64, Option<ObservationStopTarget>) {
        self.0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    #[cfg(all(windows, not(feature = "diagnostic-dev")))]
    pub(crate) fn open(&self, window: &WebviewWindow) {
        self.open_to(window, None);
    }

    pub(crate) fn open_to(
        &self,
        window: &WebviewWindow,
        observation: Option<ObservationStopTarget>,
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
                    *saved = (saved.0.saturating_add(1), observation);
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
