use mederium_desktop::{management::Change, storage::SqliteStore};
use mederium_domain::Error;

#[tokio::test]
async fn registered_world_and_soul_reject_body_updates_but_allow_metadata_and_place() {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let agent = catalog.agents[0].clone();
    let mut changed_world = world.clone();
    changed_world.markdown.push_str("\nreplacement world");
    assert_eq!(
        store.save_world_dto(changed_world).await,
        Err(Error::DefinitionImmutable)
    );
    let mut changed_agent = agent.clone();
    changed_agent.markdown.push_str("\nreplacement soul");
    assert_eq!(
        store.save_agent_dto(changed_agent).await,
        Err(Error::DefinitionImmutable)
    );
    let mut renamed_world = world.clone();
    renamed_world.name = "表示名だけ".into();
    store.save_world_dto(renamed_world).await.unwrap();
    let mut renamed_agent = agent.clone();
    renamed_agent.name = "別の表示名".into();
    store.save_agent_dto(renamed_agent).await.unwrap();
    let mut place = catalog.place.unwrap();
    place.markdown.push_str("\n雨が降っている。");
    store.save_place_dto(place.clone()).await.unwrap();
    let after = store.catalog().await.unwrap();
    assert_eq!(after.world.unwrap().markdown, world.markdown);
    assert_eq!(after.agents[0].markdown, agent.markdown);
    assert_eq!(after.agents[0].name, "別の表示名");
    assert_eq!(after.place.unwrap().markdown, place.markdown);
}

#[tokio::test]
async fn management_rejects_registered_and_pending_initial_body_replacement() {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let mut world = catalog.world.unwrap();
    world.markdown.push_str("\nnot allowed");
    assert_eq!(
        store
            .accept_management("change-world", Change::World(world), 1, 1)
            .await,
        Err(Error::DefinitionImmutable)
    );
    let mut agent = catalog.agents[0].clone();
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    agent.markdown = "draft edited before confirmation".into();
    store
        .accept_management("register", Change::Agent(agent.clone()), 0, 0)
        .await
        .unwrap();
    let mut direct_replacement = agent.clone();
    direct_replacement.markdown = "different soul through direct DTO".into();
    assert_eq!(
        store.save_agent_dto(direct_replacement).await,
        Err(Error::DefinitionImmutable)
    );
    let mut replacement = agent.clone();
    replacement.revision = 1;
    replacement.markdown = "different pending soul".into();
    assert_eq!(
        store
            .accept_management("replace-pending", Change::Agent(replacement), 1, 0)
            .await,
        Err(Error::DefinitionImmutable)
    );
    store.apply_management_boundary().await.unwrap();
    let saved = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|a| a.id == agent.id)
        .unwrap();
    assert_eq!(saved.markdown, agent.markdown);
}

#[tokio::test]
async fn sqlite_update_and_replace_cannot_bypass_registered_body_invariance() {
    let path = std::env::temp_dir().join(format!("mederium-immutable-{}.db", uuid::Uuid::new_v4()));
    let store = SqliteStore::open(&path).await.unwrap();
    store.load_samples().await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let agent = catalog.agents[0].clone();
    let pool = sqlx::SqlitePool::connect(&format!("sqlite:{}", path.display()))
        .await
        .unwrap();
    for (update, id) in [
        (
            "UPDATE worlds SET data=json_set(data,'$.markdown','replaced') WHERE id=?",
            &world.id,
        ),
        (
            "UPDATE agents SET data=json_set(data,'$.markdown','replaced') WHERE id=?",
            &agent.id,
        ),
    ] {
        assert!(sqlx::query(update).bind(id).execute(&pool).await.is_err());
    }
    assert!(sqlx::query("INSERT OR REPLACE INTO agents(id,revision,world_id,model_profile_id,data) SELECT id,revision,world_id,model_profile_id,json_set(data,'$.markdown','replaced') FROM agents WHERE id=?").bind(&agent.id).execute(&pool).await.is_err());
    pool.close().await;
    store.close().await;
    let reopened = SqliteStore::open(&path).await.unwrap();
    let saved = reopened.catalog().await.unwrap();
    assert_eq!(saved.world.unwrap().markdown, world.markdown);
    assert_eq!(saved.agents[0].markdown, agent.markdown);
    reopened.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn rejected_soul_change_and_metadata_rename_preserve_experiences_memory_and_activity() {
    use mederium_domain::turn::Lifecycle;
    use mederium_engine::turn::{AgentInput, Decision, TurnMachine, TurnSnapshot};
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let c = store.catalog().await.unwrap();
    let agent = c.agents[0].clone();
    store.set_member("join", &agent.id, true, 0).await.unwrap();
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    let plan = TurnSnapshot {
        world: c.world.unwrap().markdown,
        place: c.place.unwrap().markdown,
        agents: vec![AgentInput {
            id: agent.id.clone(),
            name: agent.name.clone(),
            soul: agent.markdown.clone(),
            current_activity: None,
            experiences: vec![],
            energy: 100,
            can_decide: true,
            can_speak: true,
        }],
    };
    store
        .begin_simulation_turn("immutable-seed", &plan)
        .await
        .unwrap();
    let mut turn = TurnMachine::new(plan, &[0]).unwrap();
    turn.record_decision(
        &agent.id,
        Ok(Decision {
            wants: false,
            desire: 0,
            reason: "静かな時間を楽しむ".into(),
            current_activity: Some("庭を眺めている".into()),
        }),
        99,
        true,
    )
    .unwrap();
    turn.arbitrate(0).unwrap();
    store
        .commit_simulation_turn("immutable-seed", &turn)
        .await
        .unwrap();
    let experiences = store.agent_experiences(&agent.id, 100).await.unwrap();
    let head = store.memory_head(&agent.id).await.unwrap();
    let timeline = serde_json::to_string(&store.simulation_timeline(100).await.unwrap()).unwrap();
    let mut bad = agent.clone();
    bad.markdown.push_str("different");
    assert_eq!(
        store.save_agent_dto(bad).await,
        Err(Error::DefinitionImmutable)
    );
    let mut renamed = agent.clone();
    renamed.name = "新しい表示名".into();
    store.save_agent_dto(renamed).await.unwrap();
    assert_eq!(
        store.agent_experiences(&agent.id, 100).await.unwrap(),
        experiences
    );
    let after = store.memory_head(&agent.id).await.unwrap();
    assert_eq!(
        (after.revision, after.compacted_through, after.summary),
        (head.revision, head.compacted_through, head.summary)
    );
    assert_eq!(
        store.current_activity(&agent.id).await.unwrap().as_deref(),
        Some("庭を眺めている")
    );
    assert_eq!(
        serde_json::to_string(&store.simulation_timeline(100).await.unwrap()).unwrap(),
        timeline
    );
}

#[tokio::test]
async fn sample_draft_is_editable_before_atomic_registration_only() {
    let store = SqliteStore::memory().await.unwrap();
    let mut draft = mederium_desktop::catalog::sample_draft();
    assert!(store.catalog().await.unwrap().world.is_none());
    draft.world.markdown = "reviewed world\r\n".into();
    draft.agents[0].markdown = "reviewed soul\r\n".into();
    store.register_samples(draft.clone()).await.unwrap();
    let saved = store.catalog().await.unwrap();
    assert_eq!(saved.world.unwrap().markdown, draft.world.markdown);
    assert_eq!(saved.agents[0].markdown, draft.agents[0].markdown);
    draft.agents[0].markdown.push_str("overwrite");
    assert_eq!(store.register_samples(draft).await, Err(Error::Conflict));
}

#[tokio::test]
async fn invalid_sample_draft_leaves_no_partial_registration() {
    let store = SqliteStore::memory().await.unwrap();
    let mut draft = mederium_desktop::catalog::sample_draft();
    draft.agents[2].name.clear();
    assert_eq!(
        store.register_samples(draft).await,
        Err(Error::InvalidInput)
    );
    let catalog = store.catalog().await.unwrap();
    assert!(catalog.world.is_none() && catalog.place.is_none() && catalog.agents.is_empty());
}
