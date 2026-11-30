use mederium_desktop::{management::Change, storage::SqliteStore};
use mederium_domain::Error;

#[tokio::test]
async fn queue_is_durable_target_scoped_fifo_and_preview_does_not_change_active_values() {
    let path = std::env::temp_dir().join(format!("mederium-queue-{}.db", uuid::Uuid::new_v4()));
    let s = SqliteStore::open(&path).await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let mut world = c.world.unwrap();
    world.name = "pending first".into();
    s.accept_management("w1", Change::World(world.clone()), 1, 1)
        .await
        .unwrap();
    world.revision = 2;
    world.name = "pending second".into();
    s.accept_management("w2", Change::World(world.clone()), 2, 1)
        .await
        .unwrap();
    assert_eq!(
        s.accept_management("stale", Change::World(world), 1, 1)
            .await,
        Err(Error::Conflict)
    );
    let mut place = c.place.unwrap();
    place.name = "independent".into();
    s.accept_management("p1", Change::Place(place), 1, 1)
        .await
        .unwrap();
    assert_ne!(
        s.catalog().await.unwrap().world.unwrap().name,
        "pending second"
    );
    let target = s
        .management_targets()
        .await
        .unwrap()
        .into_iter()
        .find(|v| v.target.starts_with("world:"))
        .unwrap();
    assert_eq!((target.accepted_revision, target.applied_revision), (3, 1));
    assert!(format!("{:?}", target.preview).contains("pending second"));
    s.close().await;
    drop(s);
    let s = SqliteStore::open(&path).await.unwrap();
    s.recover().await.unwrap();
    s.apply_management_boundary().await.unwrap();
    assert_eq!(
        s.catalog().await.unwrap().world.unwrap().name,
        "pending second"
    );
    assert_eq!(
        s.catalog().await.unwrap().place.unwrap().name,
        "independent"
    );
    assert_eq!(s.management_status("w1").await.unwrap(), "Applied");
    assert_eq!(s.management_status("w2").await.unwrap(), "Applied");
    assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
    s.apply_management_boundary().await.unwrap();
    assert_eq!(s.catalog().await.unwrap().world.unwrap().revision, 3);
    s.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn failed_chain_does_not_block_unrelated_target_and_explicit_rebase_uses_fresh_revision() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let original = c.agents[0].clone();
    let mut bad = original.clone();
    bad.world_id = "99999999-9999-4999-8999-999999999999".into();
    s.accept_management("bad", Change::Agent(bad.clone()), 1, 1)
        .await
        .unwrap();
    bad.revision = 2;
    s.accept_management("dependent", Change::Agent(bad), 2, 1)
        .await
        .unwrap();
    let mut place = c.place.unwrap();
    place.name = "unrelated success".into();
    s.accept_management("other", Change::Place(place), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary().await.unwrap();
    assert_eq!(s.management_status("bad").await.unwrap(), "Rejected");
    assert_eq!(
        s.management_status("dependent").await.unwrap(),
        "DependencyFailed"
    );
    assert_eq!(s.management_status("other").await.unwrap(), "Applied");
    let mut repaired = original;
    repaired.name = "repaired".into();
    s.accept_management("rebase", Change::Agent(repaired.clone()), 3, 1)
        .await
        .unwrap();
    s.apply_management_boundary().await.unwrap();
    let a = s
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|a| a.id == repaired.id)
        .unwrap();
    assert_eq!(a.name, "repaired");
    assert_eq!(a.revision, 4);
}

#[tokio::test]
async fn duplicate_command_returns_saved_status_and_cannot_replace_payload() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let mut w = s.catalog().await.unwrap().world.unwrap();
    w.name = "once".into();
    s.accept_management("same", Change::World(w.clone()), 1, 1)
        .await
        .unwrap();
    s.accept_management("same", Change::World(w.clone()), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary().await.unwrap();
    s.accept_management("same", Change::World(w.clone()), 1, 1)
        .await
        .unwrap();
    w.name = "different".into();
    assert_eq!(
        s.accept_management("same", Change::World(w), 1, 1).await,
        Err(Error::Conflict)
    );
    assert_eq!(s.catalog().await.unwrap().world.unwrap().revision, 2);
}

#[tokio::test]
async fn active_turn_accepts_configuration_but_only_its_terminal_boundary_applies_it() {
    use mederium_domain::turn::Lifecycle;
    use mederium_engine::turn::{AgentInput, TurnMachine, TurnSnapshot};
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let a = c.agents[0].clone();
    s.set_member("join", &a.id, true, 0).await.unwrap();
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let plan = TurnSnapshot {
        world: "world".into(),
        place: "place".into(),
        agents: vec![AgentInput {
            current_activity: None,
            id: a.id,
            name: a.name,
            soul: a.markdown,
            energy: 0,
            can_decide: false,
            can_speak: false,
            experiences: vec![],
        }],
    };
    s.begin_simulation_turn("active", &plan).await.unwrap();
    let mut w = c.world.unwrap();
    w.name = "apply after terminal".into();
    s.accept_management("edit", Change::World(w), 1, 1)
        .await
        .unwrap();
    assert_eq!(s.apply_management_boundary().await, Err(Error::Conflict));
    assert_ne!(
        s.catalog().await.unwrap().world.unwrap().name,
        "apply after terminal"
    );
    let mut machine = TurnMachine::new(plan, &[0]).unwrap();
    machine.arbitrate(0).unwrap();
    s.commit_simulation_turn("active", &machine).await.unwrap();
    s.apply_management_boundary().await.unwrap();
    assert_eq!(
        s.catalog().await.unwrap().world.unwrap().name,
        "apply after terminal"
    );
}

#[tokio::test]
async fn membership_theme_and_finite_mock_refill_apply_at_management_boundary_without_a_turn() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let agent = s.catalog().await.unwrap().agents.remove(0).id;
    s.accept_management(
        "join",
        Change::Member {
            agent_id: agent.clone(),
            present: true,
            revision: 0,
        },
        0,
        0,
    )
    .await
    .unwrap();
    s.accept_management(
        "theme",
        Change::Theme {
            text: "庭の花".into(),
        },
        0,
        0,
    )
    .await
    .unwrap();
    s.accept_management(
        "refill",
        Change::GrantMock {
            agent_id: agent.clone(),
            amount: 10,
            revision: 0,
        },
        0,
        0,
    )
    .await
    .unwrap();
    assert!(s.memberships().await.unwrap().is_empty());
    s.apply_management_boundary().await.unwrap();
    assert!(s.memberships().await.unwrap()[0].present);
    assert_eq!(
        s.balance(&format!("mock:{agent}")).await.unwrap(),
        (110, 0, 0)
    );
    assert!(s.simulation_timeline(100).await.unwrap().is_empty());
    s.apply_management_boundary().await.unwrap();
    assert_eq!(
        s.balance(&format!("mock:{agent}")).await.unwrap(),
        (110, 0, 0)
    );
    s.accept_management(
        "leave",
        Change::Member {
            agent_id: agent.clone(),
            present: false,
            revision: 1,
        },
        1,
        1,
    )
    .await
    .unwrap();
    s.apply_management_boundary().await.unwrap();
    s.accept_management(
        "join-again",
        Change::Member {
            agent_id: agent.clone(),
            present: true,
            revision: 2,
        },
        2,
        2,
    )
    .await
    .unwrap();
    s.apply_management_boundary().await.unwrap();
    assert_eq!(
        s.balance(&format!("mock:{agent}")).await.unwrap(),
        (110, 0, 0)
    );
}

#[tokio::test]
async fn invalid_membership_rejects_only_that_command_and_does_not_hide_an_unrelated_theme() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    s.accept_management(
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
    s.accept_management(
        "theme",
        Change::Theme {
            text: "unrelated".into(),
        },
        0,
        0,
    )
    .await
    .unwrap();
    s.apply_management_boundary().await.unwrap();
    assert_eq!(s.management_status("bad-member").await.unwrap(), "Rejected");
    assert_eq!(s.management_status("theme").await.unwrap(), "Applied");
}
