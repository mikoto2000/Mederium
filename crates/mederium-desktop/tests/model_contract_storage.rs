use mederium_desktop::{
    catalog::{ConnectionDto, ProfileDto},
    model_contract::*,
    model_contract_storage::ModelContractSettingDto,
    storage::SqliteStore,
};
use mederium_domain::{budget::Pricing, Error};
fn evidence() -> EvidenceDto {
    EvidenceDto {
        source: "manual fixture".into(),
        confirmed_at_ms: 0,
        expires_at_ms: 1000,
    }
}
async fn fixture() -> (
    SqliteStore,
    ConnectionDto,
    ProfileDto,
    ModelContractSettingDto,
) {
    let store = SqliteStore::memory().await.unwrap();
    let mut connection = ConnectionDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "fixture".into(),
        url: "http://localhost:8888/v1".into(),
        auth_mode: "none".into(),
        revision: 0,
    };
    store.save_connection(connection.clone()).await.unwrap();
    connection.revision = 1;
    let mut profile = ProfileDto {
        id: uuid::Uuid::new_v4().to_string(),
        connection_id: connection.id.clone(),
        model_id: "fixture".into(),
        context_limit: 8192,
        max_output: 1024,
        billing_class: "Paid".into(),
        verification: "Manual".into(),
        source: "manual fixture".into(),
        confirmed_at: "1970-01-01T00:00:00Z".into(),
        revision: 0,
    };
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision = 1;
    let setting = ModelContractSettingDto {
        id: profile.id.clone(),
        profile_revision: 1,
        connection_revision: 1,
        revision: 0,
        spec: ModelContractDto {
            adapter: "CompatibleChatCompletions".into(),
            output_parameter: "max_tokens".into(),
            capabilities: evidence(),
            estimation: InputEstimationDto {
                policy: "UnverifiedUtf8Bytes".into(),
                bytes_per_token: 4,
                fixed_overhead_tokens: 100,
                safety_margin_tokens: 20,
                evidence: evidence(),
            },
            pricing: PricingDto::FixedRequest {
                money_per_request: "0.000000003".into(),
                evidence: evidence(),
            },
        },
    };
    (store, connection, profile, setting)
}
#[tokio::test]
async fn model_contract_versions_and_receipts_preserve_old_fee_without_reactivating_it() {
    let (store, _, profile, mut setting) = fixture().await;
    let command = uuid::Uuid::new_v4().to_string();
    let receipt = store
        .save_model_contract(&command, &setting, 100)
        .await
        .unwrap();
    assert_eq!(receipt.revision, 1);
    let frozen = store
        .load_validated_model_contract(&profile.id, 100)
        .await
        .unwrap();
    assert_eq!(frozen.contract.pricing(), Pricing::FixedRequest(3));
    let old = setting.clone();
    setting.revision = 1;
    setting.spec.pricing = PricingDto::FixedRequest {
        money_per_request: "0.000000008".into(),
        evidence: evidence(),
    };
    assert_eq!(
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap()
            .revision,
        2
    );
    assert_eq!(frozen.contract.pricing(), Pricing::FixedRequest(3));
    assert!(
        store
            .save_model_contract(&command, &old, 2000)
            .await
            .unwrap()
            .replayed
    );
    assert!(matches!(
        store.save_model_contract(&command, &setting, 100).await,
        Err(Error::Conflict)
    ));
    let latest = store
        .load_validated_model_contract(&profile.id, 100)
        .await
        .unwrap();
    assert_eq!(latest.revision, 2);
    assert_eq!(latest.contract.pricing(), Pricing::FixedRequest(8));
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 1000).await,
        Err(Error::GateClosed)
    ));
}
#[tokio::test]
async fn changed_profile_or_connection_invalidates_live_contract_and_stale_writes() {
    let (store, mut connection, mut profile, setting) = fixture().await;
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 100).await,
        Err(Error::GateClosed)
    ));
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    profile.model_id = "edited".into();
    store.save_profile(profile.clone()).await.unwrap();
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 100).await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await,
        Err(Error::Conflict)
    ));
    let mut refreshed = setting;
    refreshed.profile_revision = 2;
    refreshed.revision = 1;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &refreshed, 100)
        .await
        .unwrap();
    connection.url = "http://localhost:9999/v1".into();
    store.save_connection(connection).await.unwrap();
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 100).await,
        Err(Error::GateClosed)
    ));
}

#[tokio::test]
async fn concurrent_contract_edits_have_one_winner_and_inflight_work_blocks_changes() {
    use mederium_domain::turn::Lifecycle;
    let (store, _, profile, setting) = fixture().await;
    let first = uuid::Uuid::new_v4().to_string();
    let second = uuid::Uuid::new_v4().to_string();
    let (a, b) = tokio::join!(
        store.save_model_contract(&first, &setting, 100),
        store.save_model_contract(&second, &setting, 100)
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    let (winner, loser) = if a.is_ok() { (&first, b) } else { (&second, a) };
    assert!(matches!(loser, Err(Error::Conflict)));
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    assert!(
        store
            .save_model_contract(winner, &setting, 100)
            .await
            .unwrap()
            .replayed
    );
    let mut edited = setting;
    edited.revision = 1;
    assert!(matches!(
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &edited, 100)
            .await,
        Err(Error::Conflict)
    ));
    store
        .save_lifecycle(Lifecycle::Paused, false)
        .await
        .unwrap();
    store.create_account("fixture", 5).await.unwrap();
    store.reserve("pending", &[("fixture", 1)]).await.unwrap();
    store.record_send_intent("pending").await.unwrap();
    assert!(matches!(
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &edited, 100)
            .await,
        Err(Error::Conflict)
    ));
    assert_eq!(
        store
            .model_contract_setting(&profile.id)
            .await
            .unwrap()
            .unwrap()
            .revision,
        1
    );
}
