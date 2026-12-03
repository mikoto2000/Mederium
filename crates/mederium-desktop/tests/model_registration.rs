use mederium_desktop::{
    catalog::{ConnectionDto, ProfileDto},
    generation2::Generation2Store,
};
#[tokio::test]
async fn optional_profile_reference_never_proves_capabilities_or_inference_readiness() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .save_connection(ConnectionDto {
            id: String::new(),
            name: "LAN".into(),
            url: "http://127.0.0.1:8888/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let connection = store.catalog().await.unwrap().connections.remove(0);
    for verification in ["Unknown", "Manual", "DocVerified"] {
        store
            .save_profile(ProfileDto {
                id: String::new(),
                connection_id: connection.id.clone(),
                model_id: format!("model-{verification}"),
                context_limit: 4096,
                max_output: 1024,
                count_towards_world_budget: true,
                verification: verification.into(),
                source: String::new(),
                confirmed_at: String::new(),
                revision: 0,
            })
            .await
            .unwrap();
    }
    for profile in store.catalog().await.unwrap().profiles {
        let mut retired = serde_json::to_value(&profile).unwrap();
        retired["billingClass"] = serde_json::json!("Paid");
        assert!(serde_json::from_value::<ProfileDto>(retired).is_err());
        assert!(profile.source.is_empty());
        assert!(store.load_token_model(&profile.id).await.is_err());
        let mut invalid = profile.clone();
        invalid.max_output = invalid.context_limit;
        assert!(store.save_profile(invalid).await.is_err());
    }
}
