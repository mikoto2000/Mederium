//! Full product driver campaign with a fixed clock and an explicit local fake.
use super::*;
use crate::memory::MemoryRecoveryChoice;
use std::collections::BTreeMap;
const SUMMARY: &str = "私は庭のそよ風を覚えている。";
const AWAY: &str = "ABSENT-ONLY-SENTINEL";
struct FixedClock;
impl Clock for FixedClock {
    fn monotonic_millis(&self) -> u64 {
        0
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(0)
    }
}
struct FixedRandom;
impl RandomSource for FixedRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        Ok(u64::MAX)
    }
}

#[tokio::test]
async fn memory_budget_wait_retains_run_intent_and_grant_issues_only_a_fresh_permit() {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let agent = store.catalog().await.unwrap().agents.remove(0);
    store
        .set_member("budget-join", &agent.id, true, 0)
        .await
        .unwrap();
    let mut world = store.catalog().await.unwrap().world.unwrap();
    world.memory_turns = 2;
    store.save_world_dto(world).await.unwrap();
    for n in 0..3 {
        store
            .queue_theme(&format!("budget-long-{n}"), &"花".repeat(3000))
            .await
            .unwrap();
    }
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    for n in 0..2 {
        let snapshot = TurnSnapshot {
            world: "庭".into(),
            place: "花壇".into(),
            agents: vec![AgentInput {
                current_activity: None,
                id: agent.id.clone(),
                name: agent.name.clone(),
                soul: agent.markdown.clone(),
                energy: 0,
                can_decide: false,
                can_speak: false,
                experiences: vec![],
            }],
        };
        let id = format!("budget-history-{n}");
        store.begin_simulation_turn(&id, &snapshot).await.unwrap();
        let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
        turn.arbitrate(0).unwrap();
        store.commit_simulation_turn(&id, &turn).await.unwrap();
    }
    store
        .save_lifecycle(Lifecycle::Stopped, false)
        .await
        .unwrap();
    let driver = Arc::new(
        Driver::new(store, Box::new(FixedClock), Box::new(FixedRandom))
            .await
            .unwrap(),
    );
    driver
        .accept_change(
            "budget-one-credit",
            Change::GrantMock {
                agent_id: agent.id.clone(),
                amount: 1,
                revision: 0,
            },
            0,
            0,
        )
        .await
        .unwrap();
    {
        let mut state = driver.state.lock().await;
        state.continuous_verified = true;
        sqlx::query("UPDATE budget_accounts SET consumed=grant_total-1 WHERE id=?")
            .bind(format!("mock:{}", agent.id))
            .execute(&state.store.pool)
            .await
            .unwrap();
    }
    let mut fake = Campaign {
        owners: BTreeMap::from([(agent.name.clone(), agent.id.clone())]),
        markers: vec![],
        fail_owner: String::new(),
        armed: false,
        failed_execution: None,
        summary_calls: 0,
        decision_calls: 0,
        configuration_changed: false,
        saw_recalled_after_edit: false,
        saw_activity_in_summary: false,
    };
    driver
        .control("budget-continuous-resume", Control::Resume)
        .await
        .unwrap();
    let old = driver.dispatch_permit();
    assert!(old.is_current());
    assert!(driver.run_one(&mut fake).await.unwrap());
    let snapshot = driver.snapshot().await.unwrap();
    assert_eq!(snapshot.lifecycle, "BudgetWaiting");
    assert!(snapshot.run_intent);
    assert!(!old.is_current());
    assert_eq!(fake.summary_calls, 1);
    driver
        .accept_change(
            "budget-more-credit",
            Change::GrantMock {
                agent_id: agent.id.clone(),
                amount: 100,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    assert!(!old.is_current());
    assert!(driver.dispatch_permit().is_current());
    assert!(driver.run_one(&mut fake).await.unwrap());
    assert!(
        driver
            .state
            .lock()
            .await
            .store
            .memory_head(&agent.id)
            .await
            .unwrap()
            .revision
            > 0
    );
}
struct Campaign {
    owners: BTreeMap<String, String>,
    markers: Vec<(String, String)>,
    fail_owner: String,
    armed: bool,
    failed_execution: Option<String>,
    summary_calls: usize,
    decision_calls: usize,
    configuration_changed: bool,
    saw_recalled_after_edit: bool,
    saw_activity_in_summary: bool,
}
impl LlmGateway for Campaign {
    async fn infer(&mut self, request: &Request) -> Result<Response, Error> {
        let value: serde_json::Value = serde_json::from_str(&request.input).unwrap();
        let owner = self
            .owners
            .get(value["data"]["name"].as_str().unwrap())
            .unwrap();
        for (id, marker) in &self.markers {
            if id != owner {
                assert!(!request.input.contains(marker));
            }
        }
        if self.configuration_changed
            && value["data"]["soul"]
                .as_str()
                .unwrap()
                .contains("SOUL-OWNER-0")
            && request.input.contains(SUMMARY)
        {
            self.saw_recalled_after_edit = true;
        }
        let text = match request.purpose {
            Purpose::Summary => {
                self.summary_calls += 1;
                self.saw_activity_in_summary |= request.input.contains("花を眺めている");
                if self.armed && owner == &self.fail_owner && self.failed_execution.is_none() {
                    self.failed_execution = Some(request.execution_id.clone());
                    return Err(Error::InvalidInput);
                }
                SUMMARY.chars().take(request.max_output as usize).collect()
            }
            Purpose::Decision => {
                self.decision_calls += 1;
                r#"{"wantsToSpeak":true,"speakingDesire":40,"reason":"私は花を眺めていたい","currentActivity":"花を眺めている"}"#
                    .into()
            }
            Purpose::Utterance => "花の色がきれいだね。".into(),
            _ => return Err(Error::GateClosed),
        };
        Ok(Response {
            text,
            account_targets: vec![(format!("mock:{owner}"), 1)],
        })
    }
}

#[tokio::test]
async fn memory_alpha_hundred_product_turns_preserve_absence_recall_recovery_and_restart() {
    let path = std::env::temp_dir().join(format!("mederium-alpha-{}.db", uuid::Uuid::new_v4()));
    let store = SqliteStore::open(&path).await.unwrap();
    let mut draft = crate::catalog::sample_draft();
    for (index, agent) in draft.agents.iter_mut().enumerate() {
        agent.markdown = format!("私は庭の住人。SOUL-OWNER-{index}");
    }
    store.register_samples(draft).await.unwrap();
    // The configurable lower threshold exercises repeated compression and
    // recovery within 100 real driver turns; the default 100/20 boundary has
    // its separate storage/driver tests.
    let mut world = store.catalog().await.unwrap().world.unwrap();
    world.memory_turns = 40;
    store.save_world_dto(world).await.unwrap();
    let mut agents = store.catalog().await.unwrap().agents;
    agents.sort_by(|a, b| a.id.cmp(&b.id));
    let mut markers = vec![];
    for (index, agent) in agents.iter().enumerate() {
        markers.push((agent.id.clone(), format!("SOUL-OWNER-{index}")));
        store
            .set_member(&format!("campaign-join-{index}"), &agent.id, true, 0)
            .await
            .unwrap();
    }
    let driver = Arc::new(
        Driver::new(store, Box::new(FixedClock), Box::new(FixedRandom))
            .await
            .unwrap(),
    );
    for (index, agent) in agents.iter().enumerate() {
        driver
            .accept_change(
                &format!("campaign-grant-{index}"),
                Change::GrantMock {
                    agent_id: agent.id.clone(),
                    amount: 5000,
                    revision: 0,
                },
                0,
                0,
            )
            .await
            .unwrap();
    }
    let mut campaign = Campaign {
        owners: agents
            .iter()
            .map(|a| (a.name.clone(), a.id.clone()))
            .collect(),
        markers,
        fail_owner: agents[2].id.clone(),
        armed: false,
        failed_execution: None,
        summary_calls: 0,
        decision_calls: 0,
        configuration_changed: false,
        saw_recalled_after_edit: false,
        saw_activity_in_summary: false,
    };
    let mut recovered = false;
    for turn in 1..=100 {
        if turn == 21 {
            driver
                .state
                .lock()
                .await
                .store
                .set_member("campaign-leave", &agents[1].id, false, 1)
                .await
                .unwrap();
        }
        if turn == 25 {
            driver
                .state
                .lock()
                .await
                .store
                .queue_theme("campaign-away-theme", AWAY)
                .await
                .unwrap();
        }
        if turn == 31 {
            driver
                .state
                .lock()
                .await
                .store
                .set_member("campaign-rejoin", &agents[1].id, true, 2)
                .await
                .unwrap();
        }
        if turn == 51 {
            let state = driver.state.lock().await;
            let before = state
                .store
                .memory_head(&agents[0].id)
                .await
                .unwrap()
                .summary;
            assert!(!before.is_empty());
            let connection = crate::catalog::ConnectionDto {
                id: String::new(),
                name: "unused offline fixture".into(),
                url: "http://127.0.0.1:1/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            };
            state.store.save_connection(connection).await.unwrap();
            let connection_id = state
                .store
                .catalog()
                .await
                .unwrap()
                .connections
                .remove(0)
                .id;
            state
                .store
                .save_profile(crate::catalog::ProfileDto {
                    id: String::new(),
                    connection_id,
                    model_id: "offline-context-fixture".into(),
                    context_limit: 1024,
                    max_output: 128,
                    billing_class: "Unknown".into(),
                    verification: "Manual".into(),
                    source: "offline fake only; never sent".into(),
                    confirmed_at: "2026-11-29".into(),
                    revision: 0,
                })
                .await
                .unwrap();
            let profile_id = state.store.catalog().await.unwrap().profiles.remove(0).id;
            let mut changed = state
                .store
                .catalog()
                .await
                .unwrap()
                .agents
                .into_iter()
                .find(|a| a.id == agents[0].id)
                .unwrap();
            changed.name = "新しい表示名".into();
            changed.model_profile_id = Some(profile_id);
            state.store.save_agent_dto(changed).await.unwrap();
            assert_eq!(
                state
                    .store
                    .memory_head(&agents[0].id)
                    .await
                    .unwrap()
                    .summary,
                before
            );
            campaign
                .owners
                .insert("新しい表示名".into(), agents[0].id.clone());
            campaign.configuration_changed = true;
        }
        if turn == 55 {
            campaign.armed = true;
        }
        driver
            .control(&format!("campaign-step-{turn}"), Control::Step)
            .await
            .unwrap();
        assert!(driver.run_one(&mut campaign).await.unwrap());
        if campaign.failed_execution.is_some() && !recovered {
            let snapshot = driver.snapshot().await.unwrap();
            let status = snapshot
                .memory_statuses
                .iter()
                .find(|s| s.agent_id == agents[2].id)
                .unwrap();
            assert!(status.failure.is_some());
            if let Some(destination) = std::env::var_os("MEDERIUM_PHASE4_REVIEW_FIXTURE_OUTPUT") {
                let destination = std::path::PathBuf::from(destination);
                assert!(destination.is_absolute() && !destination.exists());
                let state = driver.state.lock().await;
                sqlx::query("VACUUM INTO ?")
                    .bind(destination.to_str().unwrap())
                    .execute(&state.store.pool)
                    .await
                    .unwrap();
            }
            let quote = driver
                .review_memory_recovery(
                    status.job_id.as_deref().unwrap(),
                    MemoryRecoveryChoice::Continue { max_steps: 8 },
                )
                .await
                .unwrap();
            assert!(!quote.old_holds.is_empty());
            driver
                .approve_memory_recovery("campaign-recovery", &quote.review_id)
                .await
                .unwrap();
            recovered = true;
        }
    }
    assert!(recovered);
    assert!(campaign.saw_recalled_after_edit);
    assert!(campaign.saw_activity_in_summary);
    assert!(campaign.summary_calls > 3);
    assert!(campaign.decision_calls > 200);
    let snapshot = driver.snapshot().await.unwrap();
    assert_eq!(snapshot.turn_number, 100);
    let public_json = serde_json::to_string(&snapshot).unwrap();
    assert!(!public_json.contains(SUMMARY));
    let (heads, timeline) = {
        let state = driver.state.lock().await;
        let counts: Vec<(String, i64)> = sqlx::query_as(
            "SELECT agent_id,count(*) FROM experienced_turns GROUP BY agent_id ORDER BY agent_id",
        )
        .fetch_all(&state.store.pool)
        .await
        .unwrap();
        for (id, count) in counts {
            assert_eq!(count, if id == agents[1].id { 90 } else { 100 });
        }
        let absent:i64=sqlx::query_scalar("SELECT count(*) FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id WHERE x.agent_id=? AND e.payload LIKE ?").bind(&agents[1].id).bind(format!("%{AWAY}%")).fetch_one(&state.store.pool).await.unwrap();
        assert_eq!(absent, 0);
        let visible:i64=sqlx::query_scalar("SELECT count(*) FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id WHERE x.agent_id=? AND e.payload LIKE ?").bind(&agents[0].id).bind(format!("%{AWAY}%")).fetch_one(&state.store.pool).await.unwrap();
        assert_eq!(visible, 1);
        let mut heads = vec![];
        for agent in &agents {
            let head = state.store.memory_head(&agent.id).await.unwrap();
            assert!(head.revision > 0);
            assert!(!head.summary.is_empty());
            heads.push((agent.id.clone(), head.summary, head.compacted_through));
        }
        let held: i64 = sqlx::query_scalar(
            "SELECT sum(held_remaining) FROM reservations WHERE execution_id=? AND state='Unknown'",
        )
        .bind(campaign.failed_execution.as_deref().unwrap())
        .fetch_one(&state.store.pool)
        .await
        .unwrap();
        assert_eq!(held, 1);
        let replacement: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_attempts WHERE replaces_execution_id=? AND job_generation=2")
            .bind(campaign.failed_execution.as_deref().unwrap()).fetch_one(&state.store.pool).await.unwrap();
        assert_eq!(replacement, 1);
        let timeline = state.store.simulation_timeline(1000).await.unwrap().len();
        assert!(timeline >= 100);
        state.store.close().await;
        (heads, timeline)
    };
    drop(driver);
    let reopened = SqliteStore::open(&path).await.unwrap();
    reopened.recover().await.unwrap();
    for (id, summary, through) in &heads {
        let head = reopened.memory_head(id).await.unwrap();
        assert_eq!(&head.summary, summary);
        assert_eq!(&head.compacted_through, through);
    }
    assert_eq!(
        reopened.simulation_timeline(1000).await.unwrap().len(),
        timeline
    );
    let held: i64 = sqlx::query_scalar(
        "SELECT sum(held_remaining) FROM reservations WHERE execution_id=? AND state='Unknown'",
    )
    .bind(campaign.failed_execution.as_deref().unwrap())
    .fetch_one(&reopened.pool)
    .await
    .unwrap();
    assert_eq!(held, 1);
    assert_eq!(
        reopened.inference_mode().await.unwrap().mode,
        crate::inference_mode::InferenceMode::Mock
    );
    reopened.close().await;
    #[cfg(feature = "memory-inspector")]
    {
        let inspector = crate::memory::inspector::MemoryInspector::open_read_only(&path)
            .await
            .unwrap();
        let detail = inspector
            .detail(&agents[0].id, None, None, 0)
            .await
            .unwrap();
        assert_eq!(detail.summary, heads[0].1);
        assert!(detail.soul.contains("SOUL-OWNER-0"));
        inspector.close().await;
    }
    if let Some(destination) = std::env::var_os("MEDERIUM_PHASE4_FIXTURE_OUTPUT") {
        let destination = std::path::PathBuf::from(destination);
        assert!(destination.is_absolute() && !destination.exists());
        std::fs::copy(&path, &destination).unwrap();
    }
    std::fs::remove_file(path).unwrap();
}
