use mederium_desktop::{catalog::*, storage::SqliteStore};
use mederium_domain::Error;

#[tokio::test]
async fn connection_profile_and_agent_binding_are_saved_without_inference() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    s.save_connection(ConnectionDto {
        id: String::new(),
        name: "fixture".into(),
        url: "http://127.0.0.1:1/v1".into(),
        auth_mode: "none".into(),
        revision: 0,
    })
    .await
    .unwrap();
    let c = s.catalog().await.unwrap().connections.remove(0);
    s.save_profile(ProfileDto {
        id: String::new(),
        connection_id: c.id,
        model_id: "mock-fixture".into(),
        context_limit: 4096,
        max_output: 256,
        billing_class: "Unknown".into(),
        verification: "Manual".into(),
        source: "test fixture, not an enabled endpoint".into(),
        confirmed_at: "2026-11-28".into(),
        revision: 0,
    })
    .await
    .unwrap();
    let catalog = s.catalog().await.unwrap();
    let p = &catalog.profiles[0];
    let mut a = catalog.agents[0].clone();
    a.model_profile_id = Some(p.id.clone());
    let id = a.id.clone();
    s.save_agent_dto(a).await.unwrap();
    assert_eq!(
        s.catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == id)
            .unwrap()
            .model_profile_id,
        Some(p.id.clone())
    );
}

#[tokio::test]
async fn file_database_preserves_definitions_and_never_resumes_on_reopen() {
    let path = std::env::temp_dir().join(format!("mederium-catalog-{}.db", uuid::Uuid::new_v4()));
    let first = SqliteStore::open(&path).await.unwrap();
    first.recover().await.unwrap();
    assert_eq!(first.lifecycle().await.unwrap(), ("Stopped".into(), false));
    first.load_samples().await.unwrap();
    let a = serde_json::to_string(&first.catalog().await.unwrap()).unwrap();
    first.close().await;
    let second = SqliteStore::open(&path).await.unwrap();
    second.recover().await.unwrap();
    assert_eq!(second.lifecycle().await.unwrap(), ("Paused".into(), false));
    assert_eq!(
        serde_json::to_string(&second.catalog().await.unwrap()).unwrap(),
        a
    );
    second.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn samples_are_non_destructive_and_edits_use_target_revisions() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let a = s.catalog().await.unwrap();
    assert_eq!(a.agents.len(), 3);
    assert_eq!(a.world.as_ref().unwrap().interval_seconds, 180);
    assert_eq!(s.load_samples().await, Err(Error::Conflict));
    let mut world = a.world.unwrap();
    world.name = "編集した世界".into();
    let stale = world.clone();
    s.save_world_dto(world).await.unwrap();
    assert_eq!(s.save_world_dto(stale).await, Err(Error::Conflict));
    let mut agent = a.agents[0].clone();
    agent.name = "新しい名前".into();
    s.save_agent_dto(agent).await.unwrap();
    let b = s.catalog().await.unwrap();
    assert_eq!(b.world.unwrap().name, "編集した世界");
    assert!(b.agents.iter().any(|a| a.name == "新しい名前"));
}

#[tokio::test]
async fn endpoint_metadata_cannot_smuggle_credentials_and_unsupported_fields_are_rejected() {
    let s = SqliteStore::memory().await.unwrap();
    for url in [
        "https://user:secret@example.com/v1",
        "https://example.com/v1?api_key=secret",
        "https://example.com/#secret",
        "file:///etc/passwd",
    ] {
        let c = ConnectionDto {
            id: String::new(),
            name: "接続".into(),
            url: url.into(),
            auth_mode: "none".into(),
            revision: 0,
        };
        assert_eq!(s.save_connection(c).await, Err(Error::InvalidInput));
    }
    assert!(serde_json::from_str::<ConnectionDto>(r#"{"id":"","name":"a","url":"https://example.com/v1","authMode":"none","revision":0,"apiKey":"DUMMY"}"#).is_err());
    assert!(s.catalog().await.unwrap().connections.is_empty());
}
