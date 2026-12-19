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
        // Hand the immutable payload off before entering the platform adapter.
        // Windows owns display permissions and may suppress the toast.
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = app
                .notification()
                .builder()
                .title(ObservationStopNotice::TITLE)
                .body(notice.body())
                .show();
        });
        Ok(())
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
