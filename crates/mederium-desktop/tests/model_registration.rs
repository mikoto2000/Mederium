use mederium_desktop::{
    catalog::{ConnectionDto, ProfileDto},
    storage::SqliteStore,
};
#[tokio::test]
async fn optional_profile_reference_never_proves_pricing_or_inference_readiness() {
    let store = SqliteStore::memory().await.unwrap();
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
    for class in ["Unknown", "Paid", "VerifiedNoCharge"] {
        store
            .save_profile(ProfileDto {
                id: String::new(),
                connection_id: connection.id.clone(),
                model_id: format!("model-{class}"),
                context_limit: 4096,
                max_output: 1024,
                billing_class: class.into(),
                verification: "Manual".into(),
                source: String::new(),
                confirmed_at: String::new(),
                revision: 0,
            })
            .await
            .unwrap();
    }
    for profile in store.catalog().await.unwrap().profiles {
        assert!(profile.source.is_empty());
        assert!(store
            .load_validated_model_contract(&profile.id, 0)
            .await
            .is_err());
        let mut invalid = profile.clone();
        invalid.max_output = invalid.context_limit;
        assert!(store.save_profile(invalid).await.is_err());
    }
    assert!(store.accounting_executions().await.unwrap().is_empty());
}
