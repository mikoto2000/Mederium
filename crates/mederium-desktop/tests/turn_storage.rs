use mederium_desktop::storage::SqliteStore;
use mederium_domain::{turn::Lifecycle, Error};
use mederium_engine::turn::{AgentInput, Decision, Experience, TurnMachine, TurnSnapshot};

async fn prepared() -> (SqliteStore, Vec<String>) {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let ids: Vec<_> = store
        .catalog()
        .await
        .unwrap()
        .agents
        .iter()
        .map(|a| a.id.clone())
        .collect();
    for id in &ids {
        store
            .set_member(&uuid::Uuid::new_v4().to_string(), id, true, 0)
            .await
            .unwrap();
    }
    (store, ids)
}
async fn plan(s: &SqliteStore, ids: &[String]) -> TurnSnapshot {
    let c = s.catalog().await.unwrap();
    let mut agents = vec![];
    for a in c.agents.into_iter().filter(|a| ids.contains(&a.id)) {
        agents.push(AgentInput {
            current_activity: None,
            experiences: s.agent_experiences(&a.id, 100).await.unwrap(),
            id: a.id,
            name: a.name,
            soul: a.markdown,
            energy: 100,
            can_decide: true,
            can_speak: true,
        });
    }
    TurnSnapshot {
        world: c.world.unwrap().markdown,
        place: c.place.unwrap().markdown,
        agents,
    }
}
fn silence(snapshot: TurnSnapshot) -> TurnMachine {
    let draws = vec![0; snapshot.agents.len()];
    let mut m = TurnMachine::new(snapshot, &draws).unwrap();
    for c in m.decision_contexts() {
        m.record_decision(
            &c.agent_id,
            Ok(Decision {
                current_activity: None,
                wants: false,
                desire: 0,
                reason: "聞いていたい".into(),
            }),
            99,
            true,
        )
        .unwrap();
    }
    m.arbitrate(0).unwrap();
    m
}

#[tokio::test]
async fn theme_receipts_are_immediate_durable_and_replaced_by_publication() {
    use mederium_desktop::management::Change;
    let (s, ids) = prepared().await;
    s.accept_management(
        "receipt-theme",
        Change::Theme {
            text: "庭の花".into(),
        },
        0,
        0,
    )
    .await
    .unwrap();
    let (_, notices) = s.observer_timeline(100).await.unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].text, "庭の花");
    assert_eq!(notices[0].id, "receipt-theme");
    assert!(s.simulation_timeline(100).await.unwrap().is_empty());
    s.apply_management_boundary().await.unwrap();
    assert_eq!(s.observer_timeline(100).await.unwrap().1.len(), 1);
    s.accept_management(
        "receipt-theme",
        Change::Theme {
            text: "庭の花".into(),
        },
        0,
        0,
    )
    .await
    .unwrap();
    assert_eq!(s.observer_timeline(100).await.unwrap().1.len(), 1);
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("receipt-turn", &p).await.unwrap();
    let (events, notices) = s.observer_timeline(100).await.unwrap();
    assert!(notices.is_empty());
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == "ThemeIntroduced")
            .count(),
        1
    );
}

#[tokio::test]
async fn themes_publish_only_at_real_turn_and_never_reset_history() {
    let (s, ids) = prepared().await;
    s.queue_theme("theme-1", "庭の花").await.unwrap();
    assert!(s.simulation_timeline(100).await.unwrap().is_empty());
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("turn-1", &p).await.unwrap();
    assert_eq!(
        s.simulation_timeline(100)
            .await
            .unwrap()
            .iter()
            .filter(|e| e.kind == "ThemeIntroduced")
            .count(),
        1
    );
    s.commit_simulation_turn("turn-1", &silence(p))
        .await
        .unwrap();
    let before = s.simulation_timeline(100).await.unwrap().len();
    s.queue_theme("theme-2", "今日も静かな庭").await.unwrap();
    assert_eq!(s.simulation_timeline(100).await.unwrap().len(), before);
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("turn-2", &p).await.unwrap();
    s.commit_simulation_turn("turn-2", &silence(p))
        .await
        .unwrap();
    assert!(s.simulation_timeline(100).await.unwrap().len() > before);
    assert_eq!(
        s.simulation_timeline(100)
            .await
            .unwrap()
            .iter()
            .filter(|e| e.kind == "SilenceRecorded")
            .count(),
        2
    );
}

#[tokio::test]
async fn absent_agents_never_receive_events_and_zero_budget_members_still_experience_publication() {
    let (s, ids) = prepared().await;
    s.set_member("leave", &ids[2], false, 1).await.unwrap();
    s.queue_theme("theme", "PUBLIC-SENTINEL").await.unwrap();
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let mut p = plan(&s, &ids[..2]).await;
    p.agents[1].can_decide = false;
    p.agents[1].energy = 0;
    s.begin_simulation_turn("turn", &p).await.unwrap();
    let mut m = TurnMachine::new(p, &[0, 0]).unwrap();
    for c in m.decision_contexts() {
        m.record_decision(
            &c.agent_id,
            Ok(Decision {
                wants: false,
                desire: 0,
                reason: "PRIVATE".into(),
                current_activity: Some("本を読んでいる".into()),
            }),
            99,
            true,
        )
        .unwrap();
    }
    m.arbitrate(0).unwrap();
    s.commit_simulation_turn("turn", &m).await.unwrap();
    let own = s.agent_experiences(&ids[1], 100).await.unwrap();
    assert!(format!("{own:?}").contains("PUBLIC-SENTINEL"));
    assert!(!own.iter().any(|e| matches!(e, Experience::OwnDecision(_))));
    assert!(own
        .iter()
        .any(|e| matches!(e,Experience::Public(t) if t.contains("本を読んでいる"))));
    assert!(s.agent_experiences(&ids[2], 100).await.unwrap().is_empty());
}

#[tokio::test]
async fn terminal_commit_is_atomic_and_idempotent_and_unknown_turns_cannot_be_reused() {
    let (s, ids) = prepared().await;
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("turn", &p).await.unwrap();
    assert_eq!(
        s.begin_simulation_turn("overlap", &p).await,
        Err(Error::Conflict)
    );
    s.commit_simulation_turn("turn", &silence(p.clone()))
        .await
        .unwrap();
    let before = s.simulation_timeline(100).await.unwrap().len();
    s.commit_simulation_turn("turn", &silence(p.clone()))
        .await
        .unwrap();
    assert_eq!(s.simulation_timeline(100).await.unwrap().len(), before);
    assert_eq!(
        s.begin_simulation_turn("turn", &p).await,
        Err(Error::Conflict)
    );
    s.begin_simulation_turn("unfinished", &p).await.unwrap();
    s.recover().await.unwrap();
    assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
    assert_eq!(
        s.turn_outcome("unfinished").await.unwrap(),
        Some("interrupted".into())
    );
    assert_eq!(
        s.begin_simulation_turn("unfinished", &p).await,
        Err(Error::Conflict)
    );
}

#[tokio::test]
async fn public_activities_commit_atomically_without_speech_and_survive_replay() {
    let (s, ids) = prepared().await;
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("activity-1", &p).await.unwrap();
    let mut m = TurnMachine::new(p, &[0, 0, 0]).unwrap();
    for c in m.decision_contexts() {
        m.record_decision(
            &c.agent_id,
            Ok(Decision {
                wants: false,
                desire: 0,
                reason: "PRIVATE-REASON".into(),
                current_activity: Some("本を読んでいる".into()),
            }),
            99,
            true,
        )
        .unwrap();
    }
    assert_eq!(s.current_activity(&ids[0]).await.unwrap(), None);
    m.arbitrate(0).unwrap();
    s.commit_simulation_turn("activity-1", &m).await.unwrap();
    s.commit_simulation_turn("activity-1", &m).await.unwrap();
    assert_eq!(
        s.current_activity(&ids[0]).await.unwrap().as_deref(),
        Some("本を読んでいる")
    );
    let events = s.simulation_timeline(100).await.unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == "ActivityChanged")
            .count(),
        3
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == "SilenceRecorded")
            .count(),
        1
    );
    assert!(!events.iter().any(|e| e.text.contains("PRIVATE-REASON")));
    for id in &ids {
        assert_eq!(
            s.agent_experiences(id, 100)
                .await
                .unwrap()
                .iter()
                .filter(|e| matches!(e, Experience::Public(t) if t.contains("本を読んでいる")))
                .count(),
            3
        );
    }
}

#[tokio::test]
async fn activities_reopen_rollback_and_continue_without_duplicate_experience() {
    use sqlx::SqlitePool;
    let path = std::env::temp_dir().join(format!("mederium-activity-{}.db", uuid::Uuid::new_v4()));
    let s = SqliteStore::open(&path).await.unwrap();
    s.load_samples().await.unwrap();
    let ids: Vec<_> = s
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .map(|a| a.id)
        .collect();
    for id in &ids {
        s.set_member(&uuid::Uuid::new_v4().to_string(), id, true, 0)
            .await
            .unwrap();
    }
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("persist", &p).await.unwrap();
    let mut m = TurnMachine::new(p, &[0, 0, 0]).unwrap();
    for c in m.decision_contexts() {
        m.record_decision(
            &c.agent_id,
            Ok(Decision {
                wants: false,
                desire: 0,
                reason: "PRIVATE".into(),
                current_activity: Some("本を読んでいる".into()),
            }),
            99,
            true,
        )
        .unwrap();
    }
    m.arbitrate(0).unwrap();
    let pool = SqlitePool::connect(&format!("sqlite:{}", path.display()))
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER fail_activity BEFORE INSERT ON current_activities BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&pool).await.unwrap();
    assert_eq!(
        s.commit_simulation_turn("persist", &m).await,
        Err(Error::Storage)
    );
    assert_eq!(s.current_activity(&ids[0]).await.unwrap(), None);
    assert!(!s
        .simulation_timeline(100)
        .await
        .unwrap()
        .iter()
        .any(|e| e.kind == "ActivityChanged"));
    sqlx::query("DROP TRIGGER fail_activity")
        .execute(&pool)
        .await
        .unwrap();
    s.commit_simulation_turn("persist", &m).await.unwrap();
    let before = s
        .simulation_timeline(100)
        .await
        .unwrap()
        .iter()
        .filter(|e| e.kind == "ActivityChanged")
        .count();
    let mut p = plan(&s, &ids).await;
    for a in &mut p.agents {
        a.current_activity = s.current_activity(&a.id).await.unwrap();
    }
    s.begin_simulation_turn("continue", &p).await.unwrap();
    let mut m = silence(p);
    s.commit_simulation_turn("continue", &m).await.unwrap();
    assert_eq!(
        s.simulation_timeline(100)
            .await
            .unwrap()
            .iter()
            .filter(|e| e.kind == "ActivityChanged")
            .count(),
        before
    );
    let mut p = plan(&s, &ids).await;
    for a in &mut p.agents {
        a.current_activity = s.current_activity(&a.id).await.unwrap();
    }
    s.begin_simulation_turn("interrupt", &p).await.unwrap();
    m = silence(p);
    m.interrupt_unpublished();
    s.commit_simulation_turn("interrupt", &m).await.unwrap();
    s.save_lifecycle(Lifecycle::Paused, false).await.unwrap();
    pool.close().await;
    s.close().await;
    drop(s);
    let reopened = SqliteStore::open(&path).await.unwrap();
    assert_eq!(
        reopened.current_activity(&ids[0]).await.unwrap().as_deref(),
        Some("本を読んでいる")
    );
    reopened.close().await;
    drop(reopened);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn speaker_label_is_removed_before_timeline_and_attendee_experiences_are_saved() {
    let (s, ids) = prepared().await;
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    let p = plan(&s, &ids).await;
    s.begin_simulation_turn("speaker-label", &p).await.unwrap();
    let mut machine = TurnMachine::new(p, &[0, 0, 0]).unwrap();
    for c in machine.decision_contexts() {
        machine
            .record_decision(
                &c.agent_id,
                Ok(Decision {
                    wants: true,
                    desire: 50,
                    reason: "話したい".into(),
                    current_activity: None,
                }),
                99,
                true,
            )
            .unwrap();
    }
    machine.arbitrate(0).unwrap();
    let winner = machine.take_utterance().unwrap().unwrap();
    machine
        .finish_utterance(Ok(format!("{}：……うん。", winner.name)))
        .unwrap();
    s.commit_simulation_turn("speaker-label", &machine)
        .await
        .unwrap();
    let timeline = s.simulation_timeline(100).await.unwrap();
    let event = timeline
        .iter()
        .find(|e| e.kind == "UtterancePublished")
        .unwrap();
    assert_eq!(event.speaker.as_deref(), Some(winner.name.as_str()));
    assert_eq!(event.text, "……うん。");
    let expected = format!("{}: ……うん。", winner.name);
    for id in ids {
        let experiences = s.agent_experiences(&id, 100).await.unwrap();
        assert!(
            experiences
                .iter()
                .any(|e| matches!(e, Experience::Public(t) if t == &expected)),
            "{experiences:?}"
        );
    }
}
