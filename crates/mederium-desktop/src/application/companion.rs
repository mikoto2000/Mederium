//! Typed, normal-window IPC for companion-only reads and explicit operations.

use super::*;
use crate::observation_companion::{
    generation::CompanionFailure, Correction, Profile, Request, Search, Source, Target,
};
use serde_json::{json, Value};

fn companion_output<T: Serialize>(value: Result<T, CompanionFailure>) -> Result<Value, Value> {
    match value {
        Ok(value) => output(Ok(value)).map_err(Value::String),
        Err(failure) => {
            let code = safe(failure.code);
            Err(match failure.guidance {
                Some(guidance) => json!({ "code": code, "guidance": guidance }),
                None => Value::String(code),
            })
        }
    }
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Action {
    Tree {},
    Profile {},
    SaveProfile {
        profile: Profile,
    },
    History {
        target: Target,
        diary: bool,
        before: Option<String>,
    },
    DiaryCandidate {
        target: Target,
    },
    Search {
        target: Target,
        search: Search,
    },
    Source {
        target: Target,
        source: Source,
    },
    Budget {
        world_id: String,
    },
    Usage {
        world_id: String,
    },
    UsagePage {
        world_id: String,
        period_id: Option<String>,
        before_id: Option<String>,
    },
    CorrectUsage {
        review: Correction,
    },
    RepairUsage {
        world_id: String,
        operation_id: String,
    },
    AcknowledgeOverrun {
        world_id: String,
        operation_id: String,
    },
    NewPeriod {
        world_id: String,
        expected_period: Option<String>,
        capacity: i64,
    },
    Review {
        target: Target,
        request: Request,
        model_profile_id: String,
    },
    Approve {
        review_id: String,
    },
    Cancel {
        review_id: String,
    },
    Approval {},
    ApproveCompanion {
        expected_profile_revision: i64,
        model_profile_id: String,
    },
    RevokeApproval {},
    Send {
        target: Target,
        request: Request,
        model_profile_id: String,
    },
}

#[tauri::command]
pub(super) async fn observation_companion(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Value, Value> {
    let action: Action = arguments(&request)?;
    let driver = &state.driver;
    let store = driver.store();
    match action {
        Action::Tree {} => output(store.companion_tree().await),
        Action::Profile {} => output(store.companion_profile().await),
        Action::SaveProfile { profile } => output(store.save_companion_profile(profile).await),
        Action::History {
            target,
            diary,
            before,
        } => output(store.companion_history(&target, diary, before).await),
        Action::DiaryCandidate { target } => output(store.companion_diary_candidate(&target).await),
        Action::Search { target, search } => output(store.companion_search(&target, search).await),
        Action::Source { target, source } => output(store.companion_source(&target, source).await),
        Action::Budget { world_id } => output(store.companion_budget(&world_id).await),
        Action::Usage { world_id } => output(store.companion_usage(&world_id).await),
        Action::UsagePage {
            world_id,
            period_id,
            before_id,
        } => output(
            store
                .companion_usage_page(&world_id, period_id.as_deref(), before_id.as_deref())
                .await,
        ),
        Action::CorrectUsage { review } => output(store.correct_companion_usage(review).await),
        Action::RepairUsage {
            world_id,
            operation_id,
        } => output(store.repair_companion_usage(&world_id, &operation_id).await),
        Action::AcknowledgeOverrun {
            world_id,
            operation_id,
        } => output(
            store
                .acknowledge_companion_overrun(&world_id, &operation_id)
                .await,
        ),
        Action::NewPeriod {
            world_id,
            expected_period,
            capacity,
        } => output(
            driver
                .set_companion_period(&world_id, expected_period.as_deref(), capacity)
                .await,
        ),
        Action::Review {
            target,
            request,
            model_profile_id,
        } => {
            return companion_output(
                driver
                    .review_companion(
                        target,
                        request,
                        &model_profile_id,
                        state.inference_enabled(),
                    )
                    .await,
            )
        }
        Action::Approve { review_id } => {
            let driver = driver.clone();
            let enabled = state.inference_enabled();
            // Own the request through accounting even if the webview stops awaiting it.
            return companion_output(
                tauri::async_runtime::spawn(async move {
                    driver
                        .run_companion_with_guidance(&review_id, enabled)
                        .await
                })
                .await
                .map_err(|_| safe(Error::Storage))?,
            );
        }
        Action::Cancel { review_id } => output(driver.cancel_companion(&review_id).await),
        Action::Approval {} => output(store.companion_approval().await),
        Action::ApproveCompanion {
            expected_profile_revision,
            model_profile_id,
        } => output(
            driver
                .approve_companion(
                    expected_profile_revision,
                    &model_profile_id,
                    state.inference_enabled(),
                )
                .await,
        ),
        Action::RevokeApproval {} => output(driver.revoke_companion_approval().await),
        Action::Send {
            target,
            request,
            model_profile_id,
        } => {
            let driver = driver.clone();
            let enabled = state.inference_enabled();
            // Own the request through accounting even if the webview stops awaiting it.
            return companion_output(
                tauri::async_runtime::spawn(async move {
                    driver
                        .send_companion(target, request, &model_profile_id, enabled)
                        .await
                })
                .await
                .map_err(|_| safe(Error::Storage))?,
            );
        }
    }
    .map_err(Value::String)
}
