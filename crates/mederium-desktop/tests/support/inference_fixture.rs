include!("budget_plan.rs");
use mederium_desktop::{
    catalog::{ConnectionDto, ProfileDto},
    inference_binding::InferenceOwner,
    model_contract::*,
    model_contract_storage::ModelContractSettingDto,
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
};
use mederium_engine::gateway::{Purpose, Request};
fn basis() -> EvidenceDto {
    EvidenceDto {
        source: "manual fictitious billing contract".into(),
        confirmed_at_ms: 0,
        expires_at_ms: 1000,
    }
}
async fn binding_fixture() -> (
    SqliteStore,
    String,
    String,
    ProfileDto,
    ModelContractSettingDto,
    RouteSnapshot,
    String,
) {
    binding_fixture_with_store(fixture().await).await
}
async fn binding_fixture_with_store(store: SqliteStore) -> (
    SqliteStore, String, String, ProfileDto, ModelContractSettingDto, RouteSnapshot, String,
) {
    let world = store.catalog().await.unwrap().world.unwrap().id;
    let connection = uuid::Uuid::new_v4().to_string();
    let profile_id = uuid::Uuid::new_v4().to_string();
    store
        .save_connection(ConnectionDto {
            id: connection.clone(),
            name: "fixture".into(),
            url: "http://localhost:8888/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let mut profile = ProfileDto {
        id: profile_id.clone(),
        connection_id: connection.clone(),
        model_id: "fixture".into(),
        context_limit: 8192,
        max_output: 1024,
        billing_class: "Paid".into(),
        verification: "Manual".into(),
        source: "manual fictitious model".into(),
        confirmed_at: "1970-01-01T00:00:00Z".into(),
        revision: 0,
    };
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision = 1;
    let mut setting = ModelContractSettingDto {
            review: None,
        id: profile_id.clone(),
        profile_revision: 1,
        connection_revision: 1,
        revision: 0,
        spec: ModelContractDto {
            adapter: "CompatibleChatCompletions".into(),
            output_parameter: "max_tokens".into(),
            capabilities: basis(),
            estimation: InputEstimationDto {
                policy: "UnverifiedUtf8Bytes".into(),
                bytes_per_token: 4,
                fixed_overhead_tokens: 100,
                safety_margin_tokens: 20,
                evidence: basis(),
            },
            pricing: PricingDto::FixedRequest {
                money_per_request: "0.000000003".into(),
                evidence: basis(),
            },
        },
    };
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    setting.revision = 1;
    let route = RouteSnapshot::new(
        "http://localhost:8888/v1",
        &["127.0.0.1:8888".parse().unwrap()],
        "fixture",
        Some(1),
    )
    .unwrap();
    let service = RouteConsentService::new();
    let review = service
        .review(&store, &connection, 1, &route, 0)
        .await
        .unwrap();
    service
        .approve(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::BodyOnly,
            &route,
            1,
        )
        .await
        .unwrap();
    let activity = uuid::Uuid::new_v4().to_string();
    store
        .create_budget_account(
            &BudgetDefinition {
                id: activity.clone(),
                owner_kind: BudgetOwnerKind::ConnectionTest,
                world_id: Some(world.clone()),
                agent_id: None,
                timezone: "UTC".into(),
                spec: BudgetAccountSpec {
                    scope: BudgetScope::Activity,
                    unit: BudgetUnit::Requests,
                    capacity: 10,
                    refill: RefillKind::Manual,
                },
            },
            0,
        )
        .await
        .unwrap();
    let mut calendar = store.budget_calendar_session().await.unwrap();
    store
        .observe_budget_calendar(
            &mut calendar,
            mederium_domain::budget::ClockReading {
                utc_ms: 100,
                monotonic_ms: 100,
            },
        )
        .await
        .unwrap();
    (store, world, profile_id, profile, setting, route, activity)
}
fn test_request() -> Request {
    Request {
        execution_id: uuid::Uuid::new_v4().to_string(),
        purpose: Purpose::ConnectionTest,
        input: "fictional sample only".into(),
        max_output: 16,
    }
}
