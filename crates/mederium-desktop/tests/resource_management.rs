//! Management contracts ported to the current product before legacy retirement.
use mederium_desktop::{
    catalog::sample_draft, generation2::Generation2Store,
    resource_management::ResourceChange as Change,
};
use mederium_domain::Error;

async fn samples() -> Generation2Store {
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    store
}
async fn status(store: &Generation2Store, id: &str) -> String {
    store
        .player_snapshot()
        .await
        .unwrap()
        .pending
        .into_iter()
        .find(|p| p.id == id)
        .unwrap()
        .status
}

#[tokio::test]
async fn fifo_preview_and_both_revision_guards_survive_restart_without_starting_work() {
    let dir =
        std::env::temp_dir().join(format!("mederium-resource-queue-{}", uuid::Uuid::new_v4()));
    let store = Generation2Store::open(&dir).await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let mut world = catalog.world.unwrap();
    world.name = "first".into();
    store
        .accept_resource_change("w1", Change::World(world.clone()), 1, 1)
        .await
        .unwrap();
    world.revision = 2;
    world.name = "second".into();
    store
        .accept_resource_change("w2", Change::World(world.clone()), 2, 1)
        .await
        .unwrap();
    for revisions in [(1, 1), (2, 2)] {
        assert_eq!(
            store
                .accept_resource_change(
                    "stale",
                    Change::World(world.clone()),
                    revisions.0,
                    revisions.1
                )
                .await,
            Err(Error::Conflict)
        );
    }
    let mut place = catalog.place.unwrap();
    place.name = "independent".into();
    store
        .accept_resource_change("p1", Change::Place(place), 1, 1)
        .await
        .unwrap();
    let view = store.player_snapshot().await.unwrap();
    assert_eq!(view.editing_catalog.world.unwrap().name, "second");
    assert_ne!(view.catalog.world.unwrap().name, "second");
    let target = view
        .targets
        .iter()
        .find(|t| t.target.starts_with("world:"))
        .unwrap();
    assert_eq!((target.accepted_revision, target.applied_revision), (3, 1));
    store.close().await;
    let store = Generation2Store::open(&dir).await.unwrap();
    assert_eq!(status(&store, "w2").await, "Accepted");
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(store.catalog().await.unwrap().world.unwrap().name, "second");
    assert_eq!(
        store.catalog().await.unwrap().place.unwrap().name,
        "independent"
    );
    assert_eq!(status(&store, "w1").await, "Applied");
    assert_eq!(status(&store, "w2").await, "Applied");
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(store.catalog().await.unwrap().world.unwrap().revision, 3);
    assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    assert!(store
        .player_snapshot()
        .await
        .unwrap()
        .accounting_executions
        .is_empty());
    store.close().await;
    assert_eq!(dir.parent(), Some(std::env::temp_dir().as_path()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn failed_chain_keeps_unrelated_work_and_rebases_to_effective_value() {
    let store = samples().await;
    let catalog = store.catalog().await.unwrap();
    let original = catalog.agents[0].clone();
    let mut bad = original.clone();
    bad.world_id = "99999999-9999-4999-8999-999999999999".into();
    store
        .accept_resource_change("bad", Change::Agent(bad.clone()), 1, 1)
        .await
        .unwrap();
    bad.revision = 2;
    store
        .accept_resource_change("dependent", Change::Agent(bad), 2, 1)
        .await
        .unwrap();
    let mut place = catalog.place.unwrap();
    place.name = "unrelated".into();
    store
        .accept_resource_change("other", Change::Place(place), 1, 1)
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(status(&store, "bad").await, "Rejected");
    assert_eq!(status(&store, "dependent").await, "DependencyFailed");
    assert_eq!(status(&store, "other").await, "Applied");
    assert_eq!(
        store
            .player_snapshot()
            .await
            .unwrap()
            .editing_catalog
            .agents[0]
            .name,
        original.name
    );
    let mut repair = original;
    repair.name = "repaired".into();
    store
        .accept_resource_change("rebase", Change::Agent(repair.clone()), 3, 1)
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let agent = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|a| a.id == repair.id)
        .unwrap();
    assert_eq!((agent.name.as_str(), agent.revision), ("repaired", 4));
    store.close().await;
}

#[tokio::test]
async fn exact_command_replay_is_idempotent_before_and_after_apply_but_mutations_conflict() {
    let store = samples().await;
    let mut world = store.catalog().await.unwrap().world.unwrap();
    world.name = "once".into();
    for _ in 0..2 {
        store
            .accept_resource_change("same", Change::World(world.clone()), 1, 1)
            .await
            .unwrap();
    }
    store.apply_resource_management_boundary().await.unwrap();
    store
        .accept_resource_change("same", Change::World(world.clone()), 1, 1)
        .await
        .unwrap();
    assert_eq!(
        store
            .accept_resource_change("same", Change::World(world.clone()), 2, 2)
            .await,
        Err(Error::Conflict)
    );
    let mut equivalent_after_normalizing = world.clone();
    equivalent_after_normalizing.name.push(' ');
    assert_eq!(
        store
            .accept_resource_change("same", Change::World(equivalent_after_normalizing), 1, 1)
            .await,
        Err(Error::Conflict)
    );
    world.name = "different".into();
    assert_eq!(
        store
            .accept_resource_change("same", Change::World(world), 1, 1)
            .await,
        Err(Error::Conflict)
    );
    assert_eq!(store.catalog().await.unwrap().world.unwrap().revision, 2);
    assert_eq!(store.player_snapshot().await.unwrap().pending.len(), 1);
    store.close().await;
}

#[tokio::test]
async fn confirmed_and_pending_definition_bodies_are_fixed_while_metadata_stays_editable() {
    let store = samples().await;
    let catalog = store.catalog().await.unwrap();
    let mut world = catalog.world.unwrap();
    world.markdown.push_str("changed");
    assert_eq!(
        store
            .accept_resource_change("world-body", Change::World(world), 1, 1)
            .await,
        Err(Error::DefinitionImmutable)
    );
    let mut agent = catalog.agents[0].clone();
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    agent.markdown = "edited draft".into();
    store
        .accept_resource_change("register", Change::Agent(agent.clone()), 0, 0)
        .await
        .unwrap();
    let mut changed = agent.clone();
    changed.markdown = "replacement".into();
    assert_eq!(
        store.save_agent(changed.clone()).await,
        Err(Error::DefinitionImmutable)
    );
    changed.revision = 1;
    assert_eq!(
        store
            .accept_resource_change("replace", Change::Agent(changed), 1, 0)
            .await,
        Err(Error::DefinitionImmutable)
    );
    agent.revision = 1;
    agent.name = "pending rename".into();
    store
        .accept_resource_change("rename", Change::Agent(agent.clone()), 1, 0)
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let saved = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|a| a.id == agent.id)
        .unwrap();
    assert_eq!(
        (saved.markdown, saved.name, saved.revision),
        (agent.markdown, agent.name, 2)
    );
    store.close().await;
}

#[tokio::test]
async fn unknown_membership_rejects_only_its_command_and_theme_has_no_financial_variant() {
    let store = samples().await;
    store
        .accept_resource_change(
            "bad-member",
            Change::Member {
                agent_id: "99999999-9999-4999-8999-999999999999".into(),
                present: true,
                revision: 0,
            },
            0,
            0,
        )
        .await
        .unwrap();
    store
        .accept_resource_change(
            "theme",
            Change::Theme {
                text: "庭の雨".into(),
            },
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(status(&store, "bad-member").await, "Rejected");
    assert_eq!(status(&store, "theme").await, "Applied");
    for kind in [
        "BudgetTimezone",
        "ActivityBudget",
        "ConnectionTestBudget",
        "BudgetGrant",
        "GlobalBudget",
        "GrantMock",
    ] {
        assert!(
            serde_json::from_value::<Change>(serde_json::json!({"kind":kind,"value":{}})).is_err()
        );
    }
    assert!(store
        .player_settings()
        .await
        .unwrap()
        .world_tokens
        .is_none());
    assert!(store
        .player_snapshot()
        .await
        .unwrap()
        .accounting_executions
        .is_empty());
    store.close().await;
}
