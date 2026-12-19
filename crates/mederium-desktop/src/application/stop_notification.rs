use super::*;
use crate::resource_driver::{ObservationStopNotice, StopNotificationSink};
use tauri::{Emitter, WebviewWindow};
use tauri_plugin_notification::NotificationExt;

pub(crate) fn native_sink(app: &tauri::AppHandle) -> StopNotificationSink {
    let window_owner = app.clone();
    let _ = app.notification().on_action(move |action| {
        if action.action_id() != "tap" {
            return;
        }
        if let Some(window) = window_owner.get_webview_window("main") {
            open_observation(window);
        }
    });
    let app = app.clone();
    Box::new(move |notice| {
        // Desktop permission is managed by the OS. The plugin queues the
        // request and the driver never waits for delivery or retries it.
        app.notification()
            .builder()
            .title(ObservationStopNotice::TITLE)
            .body(notice.body())
            .show()
            .map_err(|_| ())
    })
}

fn open_observation(window: WebviewWindow) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        let _ = target.show();
        let _ = target.unminimize();
        let _ = target.set_focus();
        let _ = target.emit_to("main", "observation-stop-opened", ());
    });
}
