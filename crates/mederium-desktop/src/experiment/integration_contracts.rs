use super::*;
use crate::resource_driver::OfflineModel;
use mederium_engine::{Clock, RandomSource};
use std::sync::atomic::{AtomicU64, Ordering};

fn id() -> String {
    Uuid::new_v4().to_string()
}

pub(super) struct FixtureClock(Arc<AtomicU64>);

impl Clock for FixtureClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1 + (self.monotonic_millis() / 1000) as i64)
    }
}

pub(super) struct FixtureRandom(Arc<AtomicU64>, u64);
impl RandomSource for FixtureRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        self.0.fetch_add(1, Ordering::AcqRel);
        Ok(self.1)
    }
}

async fn count_requests(store: &Generation2Store) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_executions),
        (SELECT count(*) FROM memory_jobs), (SELECT count(*) FROM resource_metadata_counts)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap()
}

pub(super) type FixtureDriver = ResourceDriver<FixtureClock, FixtureRandom>;

pub(super) struct OfflineFixture {
    pub(super) driver: Arc<FixtureDriver>,
    pub(super) store: Arc<Generation2Store>,
    agent_id: String,
    pub(super) time: Arc<AtomicU64>,
    pub(super) draws: Arc<AtomicU64>,
    profile_b: Uuid,
    session: artifacts::Session,
    // Drop the driver and store before releasing the trial's directory pins.
    trial: Trial,
}

async fn prepare_offline_fixture() -> OfflineFixture {
    prepare_comparison_fixture("fake-a").await
}

pub(super) async fn prepare_comparison_fixture(model: &str) -> OfflineFixture {
    let trial_id = Uuid::new_v4();
    let experiment = Uuid::new_v4();
    let mut trial = Trial::create(experiment, trial_id).unwrap();
    let store = Arc::new(
        Generation2Store::open(trial.prepare_database().unwrap())
            .await
            .unwrap(),
    );
    let world_id = id();
    let agent_id = id();
    store
        .register_definitions(
            WorldDto {
                id: world_id.clone(),
                name: "庭".into(),
                markdown: "庭".into(),
                revision: 0,
                interval_seconds: 1,
            },
            PlaceDto {
                id: id(),
                world_id: world_id.clone(),
                name: "広場".into(),
                markdown: "静かな庭".into(),
                revision: 0,
            },
            vec![AgentDto {
                id: agent_id.clone(),
                world_id,
                name: "住人".into(),
                markdown: "毎日庭を眺める".into(),
                revision: 0,
                icon_data_url: None,
                model_profile_id: None,
            }],
        )
        .await
        .unwrap();

    let time = Arc::new(AtomicU64::new(0));
    let draws = Arc::new(AtomicU64::new(0));
    let driver = ResourceDriver::new(
        store.clone(),
        FixtureClock(time.clone()),
        FixtureRandom(
            draws.clone(),
            if model == "offline-public-fixture" {
                u64::MAX
            } else {
                17
            },
        ),
    )
    .await
    .unwrap();
    let profile_b = Uuid::new_v4();
    driver
        .configure_offline(OfflineSettings {
            connection_id: Uuid::new_v4(),
            profile_id: Uuid::new_v4(),
            model: model.into(),
            world_token_limit: 100_000_000,
            alternate_models: vec![OfflineModel {
                connection_id: Uuid::new_v4(),
                profile_id: profile_b,
                model: "fake-b".into(),
                reasoning: Some(
                    serde_json::from_value(
                        json!({"support":"responsesNone","summary":"nonReasoning"}),
                    )
                    .unwrap(),
                ),
            }],
        })
        .await
        .unwrap();
    let session = artifacts::Session {
        experiment_id: experiment,
        trial_id,
        session_id: Uuid::new_v4(),
        started: std::time::Instant::now(),
    };
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    artifacts::schema(&mut tx).await.unwrap();
    sqlx::query("INSERT INTO experiment_initialization VALUES (1,?,?,?,1)")
        .bind(id())
        .bind("e".repeat(64))
        .bind(json!({"trialId":trial_id, "state":"Paused"}).to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    for completed_turns in (25..=600).step_by(25) {
        let request = artifacts::Observe {
            completed_turns,
            public_transcript: true,
            memory_diffs: true,
            approval_ref: Some(Uuid::new_v4()),
        };
        sqlx::query("INSERT INTO experiment_observation_schedule VALUES(?,?,NULL)")
            .bind(completed_turns)
            .bind(serde_json::to_string(&request).unwrap())
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
    OfflineFixture {
        driver,
        store,
        agent_id,
        time,
        draws,
        profile_b,
        session,
        trial,
    }
}

async fn assert_offline_turn(
    driver: &FixtureDriver,
    store: &Generation2Store,
    time: &AtomicU64,
    stop: &watch::Receiver<bool>,
    target: i64,
    expected: i64,
) {
    time.fetch_add(1000, Ordering::AcqRel);
    // Keep the driver future out of the debug test's enclosing future.
    let result = match Box::pin(driver.tick_offline(target, stop)).await {
        Ok(result) => result,
        Err(error) => {
            let jobs: Vec<(String, String, Option<String>)> = sqlx::query_as(
                "SELECT json_extract(context_json, '$.prompt_revision'),status,failure FROM memory_jobs WHERE status NOT IN ('Committed','Superseded') ORDER BY id",
            )
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
            let provider_failures: Vec<String> = sqlx::query_scalar(
                "SELECT f.failure FROM resource_result_failures f JOIN resource_executions e ON e.id=f.execution_id WHERE e.purpose='Summary' ORDER BY e.created_ms",
            )
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
            panic!(
                "turn {expected}: {error:?}; active memory jobs: {jobs:?}; summary result failures: {provider_failures:?}"
            );
        }
    };
    assert!(
        matches!(&result, Some(ResourceTurnOutcome::Completed { receipt, failure:None }) if receipt.number == expected && receipt.outcome == "silent"),
        "turn {expected}: {result:?}"
    );
}

#[tokio::test]
async fn ir06_one_offline_turn() {
    let fixture = Box::pin(prepare_offline_fixture()).await;
    let (_owner, stop) = watch::channel(false);
    assert!(Box::pin(fixture.driver.start_offline(&stop)).await.unwrap());
    assert_offline_turn(
        &fixture.driver,
        &fixture.store,
        &fixture.time,
        &stop,
        500,
        1,
    )
    .await;
    assert!(count_requests(&fixture.store).await.0 > 0);
}

#[tokio::test]
async fn reaches_500_and_600_without_starting_an_extra_native_cycle() {
    let OfflineFixture {
        trial,
        store,
        agent_id,
        time,
        driver,
        draws: _,
        profile_b,
        session,
    } = Box::pin(prepare_offline_fixture()).await;
    let experiment = session.experiment_id;
    let trial_id = session.trial_id;
    let mut last_checkpoint = None;
    let mut snapshots = 0;
    let (observation_root, _observation_pin) = trial.artifact_root("observations", true).unwrap();
    let mut memory_captured = false;
    let (_owner, stop) = watch::channel(false);
    for (from, target) in [(0, 500), (500, 600)] {
        // Keep the large driver futures out of the debug test's campaign state.
        assert!(Box::pin(driver.start_offline(&stop)).await.unwrap());
        for expected in (from + 1)..=target {
            assert_offline_turn(&driver, &store, &time, &stop, target, expected).await;
            if expected % 25 == 0 {
                let before = count_requests(&store).await;
                let observed =
                    artifacts::capture_scheduled_at(&observation_root, &store, session, expected)
                        .await
                        .unwrap()
                        .unwrap();
                let data: Value = serde_json::from_slice(
                    &std::fs::read(
                        observation_root
                            .join(format!("{}.json", observed["artifactId"].as_str().unwrap())),
                    )
                    .unwrap(),
                )
                .unwrap();
                memory_captured |= data["memoryDiffs"]["entries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|entry| entry["kind"] == "Experience" && entry["text"].is_string());
                assert_eq!(count_requests(&store).await, before);
                snapshots += 1;
            }
        }
        let before_denial = count_requests(&store).await;
        time.fetch_add(1000, Ordering::AcqRel);
        assert!(Box::pin(driver.tick_offline(target, &stop))
            .await
            .unwrap()
            .is_none());
        assert_eq!(count_requests(&store).await, before_denial);
        driver.control(ResourceControl::Pause, false).await.unwrap();
        let progress = driver.experiment_progress().await.unwrap();
        assert_eq!(progress.completed_turns, target);
        assert_eq!(progress.last_turn_number, Some(target));
        assert!(progress.ready_stopped);
        let checkpoint_id = Uuid::new_v4();
        let checkpoint = artifacts::checkpoint(
            &trial,
            &store,
            session,
            if target == 500 { 1 } else { 2 },
            target,
            Some(target),
            checkpoint_id,
        )
        .await
        .unwrap();
        last_checkpoint = Some((
            checkpoint_id,
            checkpoint["digest"].as_str().unwrap().to_string(),
        ));
        if target == 500 {
            let mut agent = store.catalog().await.unwrap().agents.remove(0);
            let prior_resources = count_requests(&store).await;
            let conserved: (i64,i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM experienced_turns), (SELECT sum(raw) FROM resident_energy),
                 (SELECT sum(consumed) FROM world_token_periods),
                 (SELECT count(*) FROM simulation_events), (SELECT sum(revision) FROM memory_heads)").fetch_one(&store.resources().pool).await.unwrap();
            agent.model_profile_id = Some(profile_b.to_string());
            driver
                .apply_offline_switch(
                    Uuid::new_v4(),
                    "fixture",
                    2,
                    vec![agent],
                    &serde_json::json!({}),
                )
                .await
                .unwrap();
            assert_eq!(count_requests(&store).await, prior_resources);
            let after = sqlx::query_as("SELECT (SELECT count(*) FROM experienced_turns), (SELECT sum(raw) FROM resident_energy),
                 (SELECT sum(consumed) FROM world_token_periods),
                 (SELECT count(*) FROM simulation_events), (SELECT sum(revision) FROM memory_heads)").fetch_one(&store.resources().pool).await.unwrap();
            assert_eq!(conserved, after);
        }
    }
    assert_eq!(snapshots, 24);
    assert!(memory_captured);
    let mut cursor = 0;
    let mut normal = 0;
    loop {
        let page = artifacts::events(&store.resources().pool, session, cursor, 128)
            .await
            .unwrap();
        let records = page["events"].as_array().unwrap();
        for record in records {
            cursor += 1;
            assert_eq!(record["seq"], cursor);
            normal += i64::from(record["kind"] == "mederium.turnCommitted");
        }
        assert_eq!(page["nextCursor"], cursor);
        if page["complete"] == true {
            break;
        }
    }
    assert_eq!(normal, 600);
    let approval = Uuid::new_v4();
    let mut after = 0;
    loop {
        let params = serde_json::from_value(json!({
            "completedTurns":600,"approvalRef":approval,"after":after,"limit":128
        }))
        .unwrap();
        let page = super::capture::page(&trial, &store, Uuid::new_v4(), params)
            .await
            .unwrap();
        assert_eq!(page["omittedRows"], 0);
        after = page["nextCursor"].as_i64().unwrap();
        if page["hasMore"] == false {
            assert_eq!(page["complete"], true);
            assert_eq!(page["sourceCount"], after);
            break;
        }
    }
    let public_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM simulation_events WHERE visibility='Place'")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(after, public_count);
    assert!(after >= 600);
    let expected_requests = count_requests(&store).await;
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
    drop(trial);
    let (artifact, digest) = last_checkpoint.unwrap();
    let source = artifacts::restore_source(experiment, trial_id, artifact, Some(&digest))
        .await
        .unwrap();
    let mut fork = Trial::create(experiment, Uuid::new_v4()).unwrap();
    let path = fork.prepare_database().unwrap();
    artifacts::copy_to_new(source, path).unwrap();
    let restored = Generation2Store::open(path).await.unwrap();
    assert_eq!(restored.lifecycle().await.unwrap(), "Paused");
    assert_eq!(count_requests(&restored).await, expected_requests);
    let capacity: (i64, i64, i64, String, String) = sqlx::query_as(
        "SELECT short_capacity,long_capacity,revision,origin,table_version
         FROM resident_memory_traits WHERE agent_id=?",
    )
    .bind(&agent_id)
    .fetch_one(&restored.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        capacity,
        (
            8_000,
            4_000,
            1,
            "Assessed".into(),
            "resident-memory-capacity-v1".into()
        )
    );
}
