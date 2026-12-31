use super::*;
use crate::resource_ledger::period_adjustment::{
    AccountQuery, Confirmation, DetailQuery, Draft, Scope,
};

#[tauri::command]
pub(super) async fn adjustment_periods(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let query: AccountQuery = arguments(&request)?;
    output(
        state
            .driver
            .store()
            .resources()
            .adjustment_periods(&query)
            .await,
    )
}

#[tauri::command]
pub(super) async fn adjustment_detail(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let query: DetailQuery = arguments(&request)?;
    output(
        state
            .driver
            .store()
            .resources()
            .adjustment_detail(&query)
            .await,
    )
}

#[tauri::command]
pub(super) async fn preview_period_adjustment(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let draft: Draft = arguments(&request)?;
    output(
        state
            .driver
            .store()
            .resources()
            .preview_adjustment(&draft)
            .await,
    )
}

#[tauri::command]
pub(super) async fn confirm_period_adjustment(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let input: Confirmation = arguments(&request)?;
    output(
        state
            .driver
            .store()
            .resources()
            .confirm_adjustment(&input)
            .await,
    )
}

#[tauri::command]
pub(super) async fn export_period_adjustments<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let scope: Scope = arguments(&request)?;
    let _guard = crate::usage_export::ExportGuard::acquire().map_err(safe)?;
    let bytes = state
        .driver
        .store()
        .resources()
        .adjustment_csv(&scope)
        .await
        .map_err(safe)?;
    save_usage_csv(
        window,
        bytes,
        "mederium-usage-adjustments.csv",
        "利用量調整履歴CSVの保存",
    )
    .await
}
