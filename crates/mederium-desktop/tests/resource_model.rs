//! Offline capability persistence only; this file never calls a model.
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
            billing_class: "Unknown".into(),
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
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.max_output = 1024;
    store.save_profile(profile).await.unwrap();
    assert!(store.load_token_model(PROFILE).await.is_err());
    store.close().await;
}
#[tokio::test]
async fn unproven_output_can_be_saved_but_cannot_open_generation_and_bad_metadata_is_closed() {
    let store = fixture().await;
    let mut unproven = setting();
    unproven.total_output_confirmed = false;
    store
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", unproven)
        .await
        .unwrap();
    assert!(store.load_token_model(PROFILE).await.is_err());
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
