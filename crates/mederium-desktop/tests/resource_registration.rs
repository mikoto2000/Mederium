use mederium_desktop::{
    catalog::{sample_draft, AgentDto},
    generation2::Generation2Store,
    resource_driver::ResourceDriver,
    runtime::{SystemClock, SystemRandom},
};
use mederium_domain::Error;
use std::sync::Arc;

#[tokio::test]
async fn registration_is_pending_and_replay_never_becomes_a_later_assessment_trigger() {
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    let agent = AgentDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: store.catalog().await.unwrap().world.unwrap().id,
        name: "new resident".into(),
        markdown: " ".into(),
        revision: 0,
        model_profile_id: None,
        icon_data_url: None,
    };
    let command = uuid::Uuid::new_v4().to_string();
    let first = driver
        .register_resident(&command, agent.clone(), true, false)
        .await
        .unwrap();
    assert!(!first.replayed);
    assert_eq!(first.assessment_state, "Pending");
    // Even a later ready native gate does not rehydrate registration consent.
    let replay = driver
        .register_resident(&command, agent.clone(), true, true)
        .await
        .unwrap();
    assert!(replay.replayed);
    assert_eq!(replay.assessment_state, "Pending");
    assert_eq!(
        driver
            .register_resident(&command, agent.clone(), false, true)
            .await
            .err(),
        Some(Error::Conflict)
    );
    assert_eq!(
        driver
            .register_resident(&uuid::Uuid::new_v4().to_string(), agent.clone(), true, true)
            .await
            .err(),
        Some(Error::Conflict)
    );
    let mut rename = agent;
    rename.name = "renamed".into();
    rename.revision = 1;
    store.save_agent(rename.clone()).await.unwrap();
    let snapshot = store.player_snapshot().await.unwrap();
    let value = serde_json::to_value(snapshot).unwrap();
    assert_eq!(
        value["residents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == rename.id)
            .unwrap()["gauge"]["ratio"],
        serde_json::Value::Null
    );
    let status = driver.status().await;
    assert_eq!(status.lifecycle, "Paused");
    assert!(!status.run_intent);
    assert!(!status.busy);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn registration_and_samples_wait_for_an_explicit_invitation() {
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let sample = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(sample["memberships"].as_array().unwrap().len(), 3);
    assert!(
        sample["memberships"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["present"] == false),
        "registration must not silently adopt Q52 automatic participation"
    );
    let mut existing = store.catalog().await.unwrap().agents.remove(0);
    existing.name = "renamed".into();
    store.save_agent(existing).await.unwrap();
    let fresh = AgentDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: store.catalog().await.unwrap().world.unwrap().id,
        name: "fresh".into(),
        markdown: "SOUL".into(),
        revision: 0,
        model_profile_id: None,
        icon_data_url: None,
    };
    store.save_agent(fresh.clone()).await.unwrap();
    let value = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(value["memberships"].as_array().unwrap().len(), 4);
    assert!(value["memberships"]
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["present"] == false));
    store
        .accept_resource_change(
            &uuid::Uuid::new_v4().to_string(),
            mederium_desktop::resource_management::ResourceChange::Member {
                agent_id: fresh.id.clone(),
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let value = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(
        value["memberships"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["present"] == true)
            .count(),
        1
    );
    assert_eq!(
        value["memberships"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["present"] == true)
            .unwrap()["agentId"],
        fresh.id
    );
    store.close().await;
}
