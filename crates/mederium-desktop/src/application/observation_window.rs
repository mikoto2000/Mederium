use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use tauri::{Emitter, WebviewWindow};

#[derive(Clone, Default)]
pub(crate) struct ObservationOpen(Arc<AtomicU64>);

impl ObservationOpen {
    pub(crate) fn request(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    pub(crate) fn open(&self, window: &WebviewWindow) {
        let request = self.clone();
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if reveal(&target).is_ok() {
                request.0.fetch_add(1, Ordering::AcqRel);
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
