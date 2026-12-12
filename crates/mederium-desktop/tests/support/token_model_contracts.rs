//! Offline capability persistence only; this file never calls a model.
use crate as mederium_desktop;
use mederium_desktop::{
    catalog::{ConnectionDto, ProfileDto},
    generation2::Generation2Store,
    resource_model::TokenModelSetting,
};
const CONNECTION: &str = "55555555-5555-4555-8555-555555555555";
const PROFILE: &str = "66666666-6666-4666-8666-666666666666";
fn setting() -> TokenModelSetting {
    TokenModelSetting {
        profile_id: PROFILE.into(),
        profile_revision: 1,
        connection_revision: 1,
        revision: 0,
        model_name: "凍結モデル名".into(),
        adapter: "OpenAIResponses".into(),
        input_method: "OpenAIExactInputTokens".into(),
        total_output_confirmed: true,
        evidence_source: "offline fixture capability evidence".into(),
        reasoning: Default::default(),
    }
}
async fn fixture() -> Generation2Store {
    let store = Generation2Store::memory().await.unwrap();
    store
        .save_connection(ConnectionDto {
            id: CONNECTION.into(),
            name: "接続".into(),
            url: "https://api.openai.com/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    store
        .save_profile(ProfileDto {
            id: PROFILE.into(),
            connection_id: CONNECTION.into(),
            model_id: "fixture-2026-01-01".into(),
            context_limit: 4096,
            max_output: 512,
            count_towards_world_budget: true,
            verification: "Manual".into(),
            source: "offline fixture".into(),
            confirmed_at: "".into(),
            revision: 0,
        })
        .await
        .unwrap();
    store
}
#[tokio::test]
async fn token_capability_is_independent_of_price_and_requires_fresh_native_revisions() {
    let store = fixture().await;
    let receipt = store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", setting())
        .await
        .unwrap();
    assert_eq!(receipt.revision, 1);
    let loaded = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(loaded.model_name(), "凍結モデル名");
    assert_eq!(loaded.contract().revision(), 1);
    assert_eq!(
        store
            .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", setting())
            .await
            .unwrap(),
        receipt
    );
    let mut changed = setting();
    changed.model_name = "変更後".into();
    assert!(store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", changed.clone())
        .await
        .is_err());
    assert!(store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab", changed.clone())
        .await
        .is_err());
    changed.revision = 1;
    store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab", changed)
        .await
        .unwrap();
    assert_eq!(loaded.model_name(), "凍結モデル名");
    assert_eq!(
        store.load_token_model(PROFILE).await.unwrap().model_name(),
        "変更後"
    );
    assert_eq!(
        store
            .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", setting())
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        store.load_token_model(PROFILE).await.unwrap().model_name(),
        "変更後"
    );
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.model_id = "replacement-2026-01-02".into();
    store.save_profile(profile).await.unwrap();
    assert!(matches!(
        store.load_token_model(PROFILE).await,
        Err(mederium_domain::Error::ModelContractChanged)
    ));
    let mut replacement = setting();
    replacement.revision = 2;
    assert!(matches!(
        store
            .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac", replacement.clone())
            .await,
        Err(mederium_domain::Error::ModelContractChanged)
    ));
    replacement.profile_revision = 2;
    replacement.input_method = "Unavailable".into();
    replacement.total_output_confirmed = false;
    replacement.evidence_source.clear();
    store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac", replacement)
        .await
        .unwrap();
    assert_eq!(
        store
            .load_token_model(PROFILE)
            .await
            .unwrap()
            .profile()
            .model_id,
        "replacement-2026-01-02"
    );
    store.close().await;
}
#[tokio::test]
async fn unproven_output_can_be_loaded_for_postpaid_and_bad_metadata_is_closed() {
    let store = fixture().await;
    let mut unproven = setting();
    unproven.total_output_confirmed = false;
    store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", unproven)
        .await
        .unwrap();
    assert!(store.load_token_model(PROFILE).await.is_ok());
    for bad in ["", " invalid\n", "unbounded-adapter"] {
        let mut next = setting();
        next.revision = 1;
        next.adapter = bad.into();
        assert!(store
            .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab", next)
            .await
            .is_err());
    }
    store.close().await;
}

#[tokio::test]
async fn receipt_failure_cannot_publish_a_token_contract_version_or_repeat_it_later() {
    let store = fixture().await;
    let command = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaabc";
    sqlx::raw_sql("CREATE TRIGGER fail_token_receipt BEFORE INSERT ON resource_commands WHEN NEW.operation='SaveTokenModel' BEGIN SELECT RAISE(ABORT,'injected'); END;")
        .execute(&store.resources().pool).await.unwrap();
    assert!(matches!(
        store.save_token_model(command, setting()).await,
        Err(mederium_domain::Error::Storage)
    ));
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_token_model_versions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_commands WHERE id=?")
        .bind(command)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!((versions, receipts), (0, 0));
    assert!(store.load_token_model(PROFILE).await.is_err());
    sqlx::raw_sql("DROP TRIGGER fail_token_receipt")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let receipt = store.save_token_model(command, setting()).await.unwrap();
    assert_eq!(receipt.revision, 1);
    assert_eq!(
        store.save_token_model(command, setting()).await.unwrap(),
        receipt
    );
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_token_model_versions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(versions, 1);
    store.close().await;
}

#[tokio::test]
async fn concurrent_token_contract_commands_have_one_winner_and_one_frozen_version() {
    let store = fixture().await;
    let mut second = setting();
    second.model_name = "second".into();
    let (left, right) = tokio::join!(
        store.save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaba", setting()),
        store.save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaabb", second),
    );
    assert_eq!(usize::from(left.is_ok()) + usize::from(right.is_ok()), 1);
    assert!(
        matches!(left, Err(mederium_domain::Error::Conflict))
            || matches!(right, Err(mederium_domain::Error::Conflict))
    );
    assert_eq!(
        store
            .load_token_model(PROFILE)
            .await
            .unwrap()
            .contract()
            .revision(),
        1
    );
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_token_model_versions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(versions, 1);
    store.close().await;
}

#[tokio::test]
async fn running_intent_or_an_unfinished_turn_cannot_change_the_token_contract() {
    let store = fixture().await;
    let command = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaba";
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert!(matches!(
        store.save_token_model(command, setting()).await,
        Err(mederium_domain::Error::GateClosed)
    ));
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let turn = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES(?,1,'{}','[]')",
    )
    .bind(&turn)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert!(matches!(
        store.save_token_model(command, setting()).await,
        Err(mederium_domain::Error::GateClosed)
    ));
    sqlx::query(
        "UPDATE simulation_turns SET outcome='interrupted',terminal_result='{}' WHERE id=?",
    )
    .bind(&turn)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .save_token_model(command, setting())
            .await
            .unwrap()
            .revision,
        1
    );
    store.close().await;
}

#[tokio::test]
async fn compatible_model_accepts_alias_without_claiming_counting_capability() {
    let store = fixture().await;
    let mut connection = store.catalog().await.unwrap().connections.remove(0);
    connection.url = "http://127.0.0.1:18743/v1".into();
    store.save_connection(connection).await.unwrap();
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.model_id = "local-alias".into();
    store.save_profile(profile).await.unwrap();
    let mut compatible = setting();
    compatible.adapter = "OpenAIChatCompletions".into();
    compatible.input_method = "Unavailable".into();
    compatible.total_output_confirmed = false;
    compatible.profile_revision = 2;
    compatible.connection_revision = 2;
    store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaabb", compatible)
        .await
        .unwrap();
    let loaded = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(loaded.profile().model_id, "local-alias");
    assert_eq!(loaded.connection().url, "http://127.0.0.1:18743/v1");
    assert_eq!(loaded.contract().context_limit(), 4096);
}

#[tokio::test]
async fn ordinary_model_configuration_accepts_a_missing_source() {
    let store = fixture().await;
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.source.clear();
    store.save_profile(profile).await.unwrap();

    let mut value = setting();
    value.profile_revision = 2;
    value.input_method = "Unavailable".into();
    value.total_output_confirmed = false;
    value.evidence_source.clear();
    store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", value)
        .await
        .unwrap();
    let loaded = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(loaded.profile().context_limit, 4096);
    assert_eq!(loaded.profile().max_output, 512);
    assert_eq!(loaded.memory_measurement_method(), "LocalApproximation");
}

#[tokio::test]
async fn local_responses_rejects_official_input_count_at_configuration() {
    let store = fixture().await;
    let mut connection = store.catalog().await.unwrap().connections.remove(0);
    connection.url = "http://local-model.test:8888".into();
    store.save_connection(connection).await.unwrap();
    let mut value = setting();
    value.connection_revision = 2;
    assert_eq!(
        store
            .save_token_model(&uuid::Uuid::new_v4().to_string(), value)
            .await,
        Err(mederium_domain::Error::ModelApiFormatInvalid)
    );
}

#[tokio::test]
async fn delete_profile_preserves_model_versions_and_excludes_stale_writes() {
    use crate::resource_management::ResourceChange;
    use mederium_domain::Error;
    let store = fixture().await;
    let profile = store.catalog().await.unwrap().profiles.remove(0);
    store
        .save_token_model(&uuid::Uuid::new_v4().to_string(), setting())
        .await
        .unwrap();
    store
        .accept_resource_change("edit-profile", ResourceChange::Profile(profile), 1, 1)
        .await
        .unwrap();
    assert_eq!(store.delete_profile(PROFILE, 1).await, Err(Error::Conflict));
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(store.delete_profile(PROFILE, 1).await, Err(Error::Conflict));
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let mut agent = store.catalog().await.unwrap().agents.remove(0);
    agent.model_profile_id = Some(PROFILE.into());
    store
        .accept_resource_change("assign", ResourceChange::Agent(agent.clone()), 1, 1)
        .await
        .unwrap();
    assert_eq!(
        store.delete_profile(PROFILE, 2).await,
        Err(Error::ModelInUse)
    );
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(
        store.delete_profile(PROFILE, 2).await,
        Err(Error::ModelInUse)
    );
    agent.revision = 2;
    agent.model_profile_id = None;
    store
        .accept_resource_change("unassign", ResourceChange::Agent(agent.clone()), 2, 2)
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();

    let profile = store.catalog().await.unwrap().profiles.remove(0);
    store.delete_profile(PROFILE, 2).await.unwrap();
    assert!(store.catalog().await.unwrap().profiles.is_empty());
    let view = store.player_snapshot().await.unwrap();
    assert!(view.catalog.profiles.is_empty() && view.editing_catalog.profiles.is_empty());
    assert!(store
        .player_settings()
        .await
        .unwrap()
        .token_models
        .is_empty());
    assert!(store.load_token_model(PROFILE).await.is_err());
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_token_model_versions WHERE profile_id=?"
        )
        .bind(PROFILE)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        1
    );
    assert!(store.save_profile(profile.clone()).await.is_err());
    assert!(store
        .accept_resource_change("stale-edit", ResourceChange::Profile(profile), 2, 2)
        .await
        .is_err());
    agent.revision = 3;
    agent.model_profile_id = Some(PROFILE.into());
    assert!(store
        .accept_resource_change("stale-assign", ResourceChange::Agent(agent.clone()), 3, 3)
        .await
        .is_err());
    assert!(store.save_agent(agent).await.is_err());
}

#[tokio::test]
async fn purpose_reasoning_roundtrip_binds_only_selected_wire() {
    use crate::{
        resource_binding::bind_payload,
        resource_ledger::TokenPurpose,
        resource_model::{PurposeReasoning, ReasoningMode, ReasoningSupport},
        resource_payload::FrozenResourcePayload,
    };
    let store = fixture().await;
    let legacy = serde_json::to_string(&setting()).unwrap();
    assert!(!legacy.contains("reasoning"));
    let mut config: TokenModelSetting = serde_json::from_str(&legacy).unwrap();
    assert_eq!(config.reasoning, PurposeReasoning::default());
    config.input_method = "Unavailable".into();
    config.total_output_confirmed = false;
    let build = || FrozenResourcePayload::for_summary("fixture-2026-01-01", 64, "memory").unwrap();
    let baseline = build();
    config.reasoning.summary = ReasoningMode::NonReasoning;
    let command = || uuid::Uuid::new_v4().to_string();
    assert!(matches!(
        store.save_token_model(&command(), config.clone()).await,
        Err(mederium_domain::Error::ModelReasoningUnavailable)
    ));
    config.reasoning.support = ReasoningSupport::ResponsesNone;
    let mut unsupported = config.clone();
    unsupported.adapter = "OpenAIChatCompletions".into();
    assert!(matches!(
        store.save_token_model(&command(), unsupported).await,
        Err(mederium_domain::Error::ModelReasoningUnavailable)
    ));
    config.revision = store
        .save_token_model(&command(), config.clone())
        .await
        .unwrap()
        .revision;
    let loaded = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(loaded.contract().revision(), config.revision);
    let bound = bind_payload(&loaded, build()).unwrap();
    let raw: serde_json::Value = serde_json::from_slice(bound.generation_body()).unwrap();
    assert_eq!(raw["reasoning"]["effort"], "none");
    assert_ne!(bound.payload_sha256(), baseline.payload_sha256());
    assert_eq!(bound.count_body(), baseline.count_body());
    for purpose in [
        TokenPurpose::Decision,
        TokenPurpose::Utterance,
        TokenPurpose::Stamina,
        TokenPurpose::ConnectionTest,
    ] {
        assert_eq!(loaded.reasoning_for(purpose), ReasoningMode::Default);
    }
    config.reasoning.summary = ReasoningMode::Default;
    config.reasoning.decision = ReasoningMode::NonReasoning;
    config.revision = store
        .save_token_model(&command(), config.clone())
        .await
        .unwrap()
        .revision;
    let reloaded = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(
        reloaded.reasoning_for(TokenPurpose::Decision),
        ReasoningMode::NonReasoning
    );
    assert_eq!(
        reloaded.reasoning_for(TokenPurpose::Utterance),
        ReasoningMode::Default
    );
    assert_eq!(
        bind_payload(&reloaded, build()).unwrap().generation_body(),
        baseline.generation_body()
    );
    config.reasoning.decision = ReasoningMode::Default;
    config.reasoning.utterance = ReasoningMode::NonReasoning;
    store.save_token_model(&command(), config).await.unwrap();
    let reloaded = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(
        reloaded.reasoning_for(TokenPurpose::Utterance),
        ReasoningMode::NonReasoning
    );
    assert_eq!(
        reloaded.reasoning_for(TokenPurpose::Decision),
        ReasoningMode::Default
    );
    assert_eq!(
        reloaded.reasoning_for(TokenPurpose::Summary),
        ReasoningMode::Default
    );
}

#[tokio::test]
async fn astra_low_requires_evidence_and_is_bound_to_profile_and_only_summary() {
    use crate::{
        resource_binding::bind_payload,
        resource_ledger::TokenPurpose,
        resource_model::{ConfirmedReasoning, ReasoningEvidenceSource, ReasoningMode},
        resource_payload::FrozenResourcePayload,
    };
    let store = fixture().await;
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.model_id = "gpt-6.3-astra".into();
    profile.max_output = 8000;
    profile.context_limit = 50_000;
    store.save_profile(profile).await.unwrap();
    let mut config = setting();
    config.profile_revision = 2;
    config.input_method = "Unavailable".into();
    config.total_output_confirmed = false;
    config.evidence_source.clear();
    config.reasoning.summary = ReasoningMode::Low;
    let cmd = || uuid::Uuid::new_v4().to_string();
    assert!(matches!(
        store.save_token_model(&cmd(), config.clone()).await,
        Err(mederium_domain::Error::ModelReasoningUnavailable)
    ));
    config.reasoning.confirmed = Some(ConfirmedReasoning {
        source: ReasoningEvidenceSource::OfficialSpecification,
        efforts: [ReasoningMode::Low, ReasoningMode::Medium]
            .into_iter()
            .collect(),
    });
    let mut wrong = config.clone();
    wrong.reasoning.decision = ReasoningMode::High;
    assert!(matches!(
        store.save_token_model(&cmd(), wrong).await,
        Err(mederium_domain::Error::ModelReasoningUnavailable)
    ));
    store.save_token_model(&cmd(), config).await.unwrap();
    let model = store.load_token_model(PROFILE).await.unwrap();
    for purpose in [
        TokenPurpose::Decision,
        TokenPurpose::Utterance,
        TokenPurpose::Stamina,
        TokenPurpose::MemoryTraits,
        TokenPurpose::ConnectionTest,
    ] {
        assert_eq!(model.reasoning_for(purpose), ReasoningMode::Default);
    }
    let bound = bind_payload(
        &model,
        FrozenResourcePayload::for_summary(
            &model.profile().model_id,
            8000,
            "Synthetic summary input",
        )
        .unwrap(),
    )
    .unwrap();
    let wire: serde_json::Value = serde_json::from_slice(bound.generation_body()).unwrap();
    assert_eq!(wire["model"], "gpt-6.3-astra");
    assert_eq!(wire["reasoning"]["effort"], "low");
    let mut changed = model.profile().clone();
    changed.model_id = "different-model".into();
    store.save_profile(changed).await.unwrap();
    assert!(matches!(
        store.load_token_model(PROFILE).await,
        Err(mederium_domain::Error::ModelContractChanged)
    ));
}

#[tokio::test]
async fn current_reasoning_evidence_overrides_legacy_none_and_remains_revoked() {
    use crate::{
        resource_binding::bind_payload,
        resource_model::{
            ConfirmedReasoning, ReasoningEvidenceSource, ReasoningMode, ReasoningSupport,
        },
        resource_payload::FrozenResourcePayload,
    };
    let store = fixture().await;
    let mut config = setting();
    let command = || uuid::Uuid::new_v4().to_string();
    let payload =
        || FrozenResourcePayload::for_summary("fixture-2026-01-01", 64, "memory").unwrap();
    let read_effort = |model: &crate::resource_model::LoadedTokenModel| {
        let bound = bind_payload(model, payload()).unwrap();
        let value: serde_json::Value = serde_json::from_slice(bound.generation_body()).unwrap();
        value["reasoning"]["effort"].clone()
    };
    config.reasoning.support = ReasoningSupport::ResponsesNone;
    config.reasoning.summary = ReasoningMode::NonReasoning;
    config.revision = store
        .save_token_model(&command(), config.clone())
        .await
        .unwrap()
        .revision;
    let legacy_model = store.load_token_model(PROFILE).await.unwrap();
    assert_eq!(read_effort(&legacy_model), "none");

    let mut evidence = ConfirmedReasoning {
        source: ReasoningEvidenceSource::UserConfirmed,
        efforts: [ReasoningMode::NonReasoning, ReasoningMode::Low]
            .into_iter()
            .collect(),
    };
    config.reasoning.confirmed = Some(evidence.clone());
    config.revision = store
        .save_token_model(&command(), config.clone())
        .await
        .unwrap()
        .revision;
    assert_eq!(
        read_effort(&store.load_token_model(PROFILE).await.unwrap()),
        "none"
    );

    evidence.efforts.remove(&ReasoningMode::NonReasoning);
    config.reasoning.confirmed = Some(evidence);
    assert!(matches!(
        store.save_token_model(&command(), config.clone()).await,
        Err(mederium_domain::Error::ModelReasoningUnavailable)
    ));
    config.reasoning.summary = ReasoningMode::Default;
    config.reasoning.decision = ReasoningMode::Low;
    config.revision = store
        .save_token_model(&command(), config.clone())
        .await
        .unwrap()
        .revision;
    assert!(read_effort(&store.load_token_model(PROFILE).await.unwrap()).is_null());
    assert_eq!(read_effort(&legacy_model), "none");

    config.reasoning.support = ReasoningSupport::Unknown;
    config.reasoning.confirmed = None;
    config.reasoning.decision = ReasoningMode::Default;
    config.revision = store
        .save_token_model(&command(), config.clone())
        .await
        .unwrap()
        .revision;
    assert!(read_effort(&store.load_token_model(PROFILE).await.unwrap()).is_null());
    config.reasoning.summary = ReasoningMode::NonReasoning;
    assert!(matches!(
        store.save_token_model(&command(), config).await,
        Err(mederium_domain::Error::ModelReasoningUnavailable)
    ));
}
