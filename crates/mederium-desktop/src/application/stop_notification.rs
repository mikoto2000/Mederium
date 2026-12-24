use super::*;
use crate::resource_driver::{ObservationStopNotice, ObservationStopTarget, StopNotificationSink};
use tauri_plugin_notification::NotificationExt;

pub(crate) fn native_sink(
    app: &tauri::AppHandle,
    observation_open: super::observation_window::ObservationOpen,
) -> StopNotificationSink {
    let window_owner = app.clone();
    let _ = app.notification().on_action(move |action| {
        if action.action_id() != "tap" {
            return;
        }
        if let Some(window) = window_owner.get_webview_window("main") {
            let target = action
                .notification()
                .and_then(|notification| notification.extra().get("observation"))
                .and_then(|value| {
                    serde_json::from_value::<ObservationStopTarget>(value.clone()).ok()
                });
            observation_open.open_to(&window, target);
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
                .extra("observation", notice.target())
                .show();
        });
        Ok(())
    })
}
