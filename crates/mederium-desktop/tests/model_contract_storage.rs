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
    fixture_with(SqliteStore::memory().await.unwrap()).await
}
async fn fixture_with(
    store: SqliteStore,
) -> (
    SqliteStore,
    ConnectionDto,
    ProfileDto,
    ModelContractSettingDto,
) {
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
        review: None,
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
    assert!(store
        .load_validated_model_contract(&profile.id, 10_000_000_000)
        .await
        .is_ok());
}
#[tokio::test]
async fn changed_profile_or_connection_invalidates_live_contract_and_stale_writes() {
    let (store, mut connection, mut profile, setting) = fixture().await;
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 100).await,
        Err(Error::ModelContractMissing)
    ));
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    profile.model_id = "edited".into();
    store.save_profile(profile.clone()).await.unwrap();
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 100).await,
        Err(Error::ModelCapabilitiesChanged)
    ));
    assert!(matches!(
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await,
        Err(Error::ModelContractChanged)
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
        Err(Error::ModelCapabilitiesChanged)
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
    assert!(matches!(loser, Err(Error::ModelContractChanged)));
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

#[tokio::test]
async fn evidence_is_stamped_by_native_clock_and_does_not_expire_by_age() {
    let (store, _, profile, mut setting) = fixture().await;
    setting.spec.capabilities.confirmed_at_ms = 999999;
    setting.spec.capabilities.expires_at_ms = 1;
    let command = uuid::Uuid::new_v4().to_string();
    store
        .save_model_contract(&command, &setting, 200)
        .await
        .unwrap();
    let saved = store
        .model_contract_setting(&profile.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.spec.capabilities.confirmed_at_ms, 200);
    assert!(!serde_json::to_value(&saved)
        .unwrap()
        .to_string()
        .contains("expiresAtMs"));
    assert!(store
        .load_validated_model_contract(&profile.id, 10_000_000_000)
        .await
        .is_ok());
    assert!(
        store
            .save_model_contract(&command, &setting, 10_000_000_000)
            .await
            .unwrap()
            .replayed
    );
    assert_eq!(
        store
            .model_contract_setting(&profile.id)
            .await
            .unwrap()
            .unwrap()
            .spec
            .capabilities
            .confirmed_at_ms,
        200
    );
}

#[tokio::test]
async fn metadata_only_edits_preserve_confirmation_and_changed_limits_request_only_capabilities() {
    let (store, mut connection, mut profile, setting) = fixture().await;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 200)
        .await
        .unwrap();
    profile.source = "edited note".into();
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision += 1;
    connection.name = "edited display name".into();
    store.save_connection(connection).await.unwrap();
    assert!(store
        .load_validated_model_contract(&profile.id, 200)
        .await
        .is_ok());
    profile.max_output = 512;
    store.save_profile(profile.clone()).await.unwrap();
    let saved = store
        .model_contract_setting(&profile.id)
        .await
        .unwrap()
        .unwrap();
    let json = serde_json::to_value(saved).unwrap();
    assert_eq!(json["review"]["capabilitiesRequired"], true);
    assert_eq!(json["review"]["pricingRequired"], false);
}

#[tokio::test]
async fn scoped_reconfirmation_preserves_unaffected_evidence_and_detects_endpoint_changes() {
    let (store, mut connection, mut profile, mut setting) = fixture().await;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 200)
        .await
        .unwrap();
    profile.max_output = 512;
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision = 2;
    setting.profile_revision = 2;
    setting.revision = 1;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 300)
        .await
        .unwrap();
    let saved = store
        .model_contract_setting(&profile.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.spec.capabilities.confirmed_at_ms, 300);
    if let PricingDto::FixedRequest { evidence, .. } = saved.spec.pricing {
        assert_eq!(evidence.confirmed_at_ms, 200);
    } else {
        panic!("wrong price");
    }
    profile.billing_class = "VerifiedNoCharge".into();
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision = 3;
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 400).await,
        Err(Error::ModelPricingChanged)
    ));
    let saved = store
        .model_contract_setting(&profile.id)
        .await
        .unwrap()
        .unwrap();
    assert!(!saved.review.as_ref().unwrap().capabilities_required);
    assert!(saved.review.as_ref().unwrap().pricing_required);
    setting.profile_revision = 3;
    setting.revision = 2;
    assert!(matches!(
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 400)
            .await,
        Err(Error::ModelBillingMismatch)
    ));
    setting.spec.pricing = PricingDto::VerifiedNoCharge {
        evidence: evidence(),
    };
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 400)
        .await
        .unwrap();
    let saved = store
        .model_contract_setting(&profile.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.spec.capabilities.confirmed_at_ms, 300);
    if let PricingDto::VerifiedNoCharge { evidence } = saved.spec.pricing {
        assert_eq!(evidence.confirmed_at_ms, 400);
    } else {
        panic!("wrong price");
    }
    connection.url = "http://localhost:9999/v1".into();
    store.save_connection(connection).await.unwrap();
    let review = store
        .model_contract_setting(&profile.id)
        .await
        .unwrap()
        .unwrap()
        .review
        .unwrap();
    assert!(review.capabilities_required && review.pricing_required);
    assert_eq!(review.reasons, vec!["url"]);
}

#[tokio::test]
async fn legacy_expired_contract_migrates_without_rewriting_receipts_or_guessing_stale_facts() {
    use sqlx::SqlitePool;
    for stale in [false, true] {
        let path =
            std::env::temp_dir().join(format!("mederium-confirmation-{}.db", uuid::Uuid::new_v4()));
        let (store, mut connection, profile, setting) =
            fixture_with(SqliteStore::open(&path).await.unwrap()).await;
        let command = uuid::Uuid::new_v4().to_string();
        store
            .save_model_contract(&command, &setting, 200)
            .await
            .unwrap();
        if stale {
            connection.url = "http://localhost:9999/v1".into();
            store.save_connection(connection).await.unwrap();
        }
        let pool = SqlitePool::connect(&format!("sqlite:{}", path.display()))
            .await
            .unwrap();
        sqlx::query("ALTER TABLE model_contract_versions DROP COLUMN facts_json")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::raw_sql("DROP TRIGGER immutable_world_markdown_update; DROP TRIGGER immutable_world_markdown_insert; DROP TRIGGER immutable_agent_markdown_update; DROP TRIGGER immutable_agent_markdown_insert;")
            .execute(&pool).await.unwrap();
        sqlx::query("DELETE FROM schema_migrations WHERE version>=38")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE model_contract_versions SET spec_json=json_set(spec_json,'$.capabilities.expiresAtMs',1,'$.estimation.evidence.expiresAtMs',1,'$.pricing.evidence.expiresAtMs',1)").execute(&pool).await.unwrap();
        sqlx::query("UPDATE model_contract_receipts SET input_json=json_set(input_json,'$.spec.capabilities.expiresAtMs',1,'$.spec.estimation.evidence.expiresAtMs',1,'$.spec.pricing.evidence.expiresAtMs',1)").execute(&pool).await.unwrap();
        let receipt: String = sqlx::query_scalar("SELECT input_json FROM model_contract_receipts")
            .fetch_one(&pool)
            .await
            .unwrap();
        pool.close().await;
        store.close().await;
        drop(store);
        let store = SqliteStore::open(&path).await.unwrap();
        let review = store
            .model_contract_setting(&profile.id)
            .await
            .unwrap()
            .unwrap()
            .review
            .unwrap();
        assert_eq!(review.capabilities_required, stale);
        assert_eq!(review.pricing_required, stale);
        if !stale {
            assert!(store
                .load_validated_model_contract(&profile.id, 10_000_000_000)
                .await
                .is_ok());
        }
        assert!(
            store
                .save_model_contract(&command, &setting, 10_000_000_000)
                .await
                .unwrap()
                .replayed
        );
        let pool = SqlitePool::connect(&format!("sqlite:{}", path.display()))
            .await
            .unwrap();
        let retained: String = sqlx::query_scalar("SELECT input_json FROM model_contract_receipts")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(receipt, retained);
        pool.close().await;
        store.close().await;
        drop(store);
        std::fs::remove_file(path).unwrap();
    }
}
