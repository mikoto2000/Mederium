//! Opt-in offline CLI verification. The transport also refuses real sends in this build.
use super::super::LocalEvaluation;
use crate::{
    catalog::{ConnectionDto, ProfileDto},
    generation2::Generation2Store,
    inference_mode::InferenceMode,
    resource_model::TokenModelSetting,
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    storage::SqliteStore,
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use mederium_domain::Error;
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

const CONNECTION: &str = "6182f5d8-e2d1-411f-9817-83a8d5824801";
const PROFILE: &str = "6182f5d8-e2d1-411f-9817-83a8d5824802";
const CONTRACT: &str = "6182f5d8-e2d1-411f-9817-83a8d5824803";
const ENDPOINT: &str = "http://127.0.0.1:18743/v1";
const MODEL: &str = "offline-fixture";
const ADAPTER: &str = "OpenAIChatCompletions";
const CONTEXT: u32 = 4096;
const OUTPUT: u32 = 512;

fn setup_error(_: Error) -> &'static str {
    "OfflineFixtureCatalogUnavailable"
}

pub(super) async fn setup(store: &Generation2Store) -> Result<Value, String> {
    let catalog = store.catalog().await.map_err(setup_error)?;
    if !catalog
        .connections
        .iter()
        .any(|entry| entry.id == CONNECTION)
    {
        store
            .save_connection(ConnectionDto {
                id: CONNECTION.into(),
                name: "Offline fixture".into(),
                revision: 0,
                url: ENDPOINT.into(),
                auth_mode: "none".into(),
            })
            .await
            .map_err(setup_error)?;
    }
    if !catalog.profiles.iter().any(|entry| entry.id == PROFILE) {
        store
            .save_profile(ProfileDto {
                id: PROFILE.into(),
                connection_id: CONNECTION.into(),
                model_id: MODEL.into(),
                context_limit: CONTEXT,
                max_output: OUTPUT,
                count_towards_world_budget: true,
                verification: "Manual".into(),
                source: "offline fixture".into(),
                confirmed_at: String::new(),
                revision: 0,
            })
            .await
            .map_err(setup_error)?;
    }
    store
        .save_token_model(
            CONTRACT,
            TokenModelSetting {
                profile_id: PROFILE.into(),
                profile_revision: 1,
                connection_revision: 1,
                revision: 0,
                model_name: MODEL.into(),
                adapter: ADAPTER.into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: "offline fixture".into(),
                reasoning: Default::default(),
            },
        )
        .await
        .map_err(setup_error)?;
    let mode = store
        .native_catalog()
        .inference_mode()
        .await
        .map_err(setup_error)?;
    if mode.mode != InferenceMode::Native {
        store
            .native_catalog()
            .set_inference_mode(
                &Uuid::new_v4().to_string(),
                mode.revision,
                InferenceMode::Native,
            )
            .await
            .map_err(setup_error)?;
    }
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| "OfflineFixtureCatalogUnavailable")?;
    let approval = SqliteStore::approved_route_in(&mut tx, CONNECTION, 1).await;
    tx.commit()
        .await
        .map_err(|_| "OfflineFixtureCatalogUnavailable")?;
    if matches!(approval, Err(Error::GateClosed)) {
        let route = RouteSnapshot::new(
            ENDPOINT,
            &["127.0.0.1:18743".parse().unwrap()],
            "selected-fixture",
            Some(1),
        )
        .map_err(setup_error)?;
        let consents = RouteConsentService::new();
        let review = consents
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .map_err(setup_error)?;
        consents
            .approve_generation2(
                store,
                &Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .map_err(setup_error)?;
    } else {
        approval.map_err(setup_error)?;
    }
    Ok(json!({
        "profileId": PROFILE, "connectionId": CONNECTION, "modelId": MODEL,
        "destination": ENDPOINT, "adapter": ADAPTER, "contextLimit": CONTEXT,
        "maxOutput": OUTPUT,
        "generationTimeoutSeconds": crate::resource_ledger::DEFAULT_GENERATION_TIMEOUT_SECONDS,
    }))
}

pub(super) fn attach(mut evaluation: LocalEvaluation) -> LocalEvaluation {
    evaluation.selected.wire = Some(Arc::new(Wire));
    evaluation
}

struct Wire;

impl RawWire for Wire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        bytes: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let invalid = TransportFailure::InvalidConfiguration;
        if endpoint != ModelEndpoint::ChatCompletions {
            return Err(invalid);
        }
        let payload: Value = serde_json::from_slice(bytes).map_err(|_| invalid)?;
        let messages = &payload["messages"];
        let system = messages[0]["content"].as_str().ok_or(invalid)?;
        let input: Value = serde_json::from_str(messages[1]["content"].as_str().ok_or(invalid)?)
            .map_err(|_| invalid)?;
        let text = if system == crate::memory_trait_contract::SYSTEM {
            r#"{"shortTermMemory":{"level":1,"basis":"supported"},"longTermMemory":{"level":1,"basis":"supported"}}"#
        } else if input["name"].is_null() {
            r#"{"staminaLevel":3,"reason":"合成応答"}"#
        } else if input["ownDecision"].is_object() {
            "合成発話"
        } else if input["experiences"].to_string().contains("合成発話") {
            r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"花を見た","currentActivity":"石を見る","activityKind":"NORMAL"}"#
        } else {
            r#"{"wantsToSpeak":true,"speakingDesire":90,"reason":"庭にいる","currentActivity":"花を見る","activityKind":"NORMAL"}"#
        };
        let reply = json!({
            "choices":[{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],
            "usage":{"prompt_tokens":9,"completion_tokens":3,"total_tokens":12}
        });
        serde_json::to_vec(&reply)
            .map(|body| (200, body))
            .map_err(|_| invalid)
    }
}
