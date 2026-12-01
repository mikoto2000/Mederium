use mederium_desktop::{memory::MemoryJobOptions, storage::SqliteStore};
use mederium_domain::turn::Lifecycle;
use mederium_engine::turn::{AgentInput, TurnMachine, TurnSnapshot};

async fn history(count: usize) -> (SqliteStore, String) {
    populate_history(SqliteStore::memory().await.unwrap(), count).await
}
async fn populate_history(store: SqliteStore, count: usize) -> (SqliteStore, String) {
    store.load_samples().await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let agent = &catalog.agents[0];
    store.set_member("join", &agent.id, true, 0).await.unwrap();
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    for n in 0..count {
        let snapshot = TurnSnapshot {
            world: "庭".into(),
            place: "花壇".into(),
            agents: vec![AgentInput {
                current_activity: None,
                id: agent.id.clone(),
                name: agent.name.clone(),
                soul: "私だけの人格".into(),
                energy: 0,
                can_decide: false,
                can_speak: false,
                experiences: vec![],
            }],
        };
        let id = format!("turn-{n}");
        store.begin_simulation_turn(&id, &snapshot).await.unwrap();
        let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
        turn.arbitrate(0).unwrap();
        store.commit_simulation_turn(&id, &turn).await.unwrap();
    }
    store
        .save_lifecycle(Lifecycle::Stopped, false)
        .await
        .unwrap();
    (store, agent.id.clone())
}

#[tokio::test]
async fn lost_selected_attempt_requires_explicit_recovery_after_reopen() {
    use mederium_desktop::memory::MemoryRange;
    let path = std::env::temp_dir().join(format!(
        "mederium-memory-reopen-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (store, agent) = populate_history(SqliteStore::open(&path).await.unwrap(), 100).await;
    let job = store
        .begin_memory_job("crash-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    store
        .plan_memory_step("crash-step", &job.id, 1, &ranges, 1)
        .await
        .unwrap();
    store
        .start_memory_attempt("first-crash", "crash-step", 0, "crash-execution", None)
        .await
        .unwrap();
    store.close().await;
    let reopened = SqliteStore::open(&path).await.unwrap();
    reopened.recover().await.unwrap();
    assert_eq!(
        reopened.memory_step("crash-step").await.unwrap().status,
        "ResultMissing"
    );
    assert_eq!(reopened.memory_head(&agent).await.unwrap().revision, 0);
    assert!(reopened
        .start_memory_attempt("bad-auto", "crash-step", 1, "auto-execution", None)
        .await
        .is_err());
    assert!(reopened
        .start_memory_attempt(
            "manual",
            "crash-step",
            1,
            "manual-execution",
            Some("crash-execution")
        )
        .await
        .unwrap()
        .is_fresh());
    reopened.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn hundred_turn_snapshot_selects_twenty_without_deleting_or_leaking() {
    let (store, agent) = history(100).await;
    let timeline = store.simulation_timeline(1000).await.unwrap().len();
    let job = store
        .begin_memory_job("job-1", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.source_turn_count, 20);
    assert_eq!(job.compacted_through, 20);
    assert_eq!(job.expected_head_revision, 0);
    assert!(job.sources.iter().all(|s| s.turn_number <= 20));
    assert!(job.sources.iter().any(|s| s.text.contains("静か")));
    assert_eq!(
        store.simulation_timeline(1000).await.unwrap().len(),
        timeline
    );
    let head = store.memory_head(&agent).await.unwrap();
    assert_eq!(head.revision, 0);
    assert_eq!(head.compacted_through, 0);
    assert!(head.summary.is_empty());
    let normal = serde_json::to_string(&store.memory_statuses().await.unwrap()).unwrap();
    assert!(!normal.contains("静か"));
    assert!(!normal.contains("sourceHash"));
    assert!(store
        .begin_memory_job("duplicate", &agent, &MemoryJobOptions::mock(false))
        .await
        .is_err());
}

#[tokio::test]
async fn below_threshold_needs_no_job_but_token_pressure_can_select_early() {
    let (store, agent) = history(99).await;
    assert!(store
        .begin_memory_job("nothing", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .is_none());
    let job = store
        .begin_memory_job("early", &agent, &MemoryJobOptions::mock(true))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.source_turn_count, 19);
    assert_eq!(job.compacted_through, 19);
}

#[tokio::test]
async fn oversized_background_without_compressible_memory_is_a_visible_configuration_block() {
    use mederium_desktop::memory::{run_memory_job, MemoryFailure, MemoryRunOutcome};
    let (store, agent) = history(0).await;
    let job = store
        .begin_memory_job("empty-pressure", &agent, &MemoryJobOptions::mock(true))
        .await
        .unwrap()
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Blocked(MemoryFailure::ConfigurationBlocked)
    ));
    assert_eq!(backend.measurements, 0);
    assert_eq!(backend.calls, 0);
    let status = store
        .memory_statuses()
        .await
        .unwrap()
        .into_iter()
        .find(|s| s.agent_id == agent)
        .unwrap();
    assert_eq!(
        status.failure.as_deref(),
        Some("MemoryConfigurationBlocked")
    );
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
}

async fn billed_mock(store: &SqliteStore, agent: &str, execution: &str, text: &str) {
    use mederium_engine::gateway::{ExecutionStore, Response};
    let account = format!("mock:{agent}");
    if store.balance(&account).await.is_err() {
        store.create_account(&account, 100).await.unwrap();
    }
    store
        .reserve(execution, &[(account.as_str(), 1)])
        .await
        .unwrap();
    store.record_send_intent(execution).await.unwrap();
    store
        .record_response(
            execution,
            &Response {
                text: text.into(),
                account_targets: vec![(account, 1)],
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn accepted_staging_commits_one_head_and_never_reinjects_old_raw() {
    use mederium_desktop::memory::{MemoryMeasured, MemoryRange};
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("commit-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    let step = store
        .plan_memory_step("step-1", &job.id, 1, &ranges, 1)
        .await
        .unwrap();
    let lease = store
        .start_memory_attempt("initial", &step.id, 0, "summary-execution", None)
        .await
        .unwrap();
    let summary = "私は静かな庭を覚えている。";
    billed_mock(&store, &agent, lease.execution_id(), summary).await;
    store
        .accept_memory_result(
            &lease,
            summary,
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock(summary),
        )
        .await
        .unwrap();
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    store
        .commit_memory_head(&job.id, 1, &step.id)
        .await
        .unwrap();
    let head = store.memory_head(&agent).await.unwrap();
    assert_eq!(head.revision, 1);
    assert_eq!(head.compacted_through, 20);
    assert_eq!(head.summary, summary);
    let active = store.active_memory(&agent).await.unwrap();
    assert_eq!(active.retained_turns, 80);
    assert_eq!(active.summary, summary);
    assert!(active.experiences.len() < store.agent_experiences(&agent, 100).await.unwrap().len());
    assert!(store
        .commit_memory_head(&job.id, 1, &step.id)
        .await
        .is_err());
}

#[tokio::test]
async fn explicit_new_attempt_excludes_late_old_text_but_preserves_both_fees() {
    use mederium_desktop::memory::{MemoryFailure, MemoryMeasured, MemoryRange};
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("retry-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    let step = store
        .plan_memory_step("retry-step", &job.id, 1, &ranges, 1)
        .await
        .unwrap();
    let old = store
        .start_memory_attempt("first", &step.id, 0, "old-summary", None)
        .await
        .unwrap();
    store
        .fail_memory_attempt(&old, MemoryFailure::ResultMissing)
        .await
        .unwrap();
    assert!(store
        .start_memory_attempt("bad-auto", &step.id, 1, "unapproved", None)
        .await
        .is_err());
    let new = store
        .start_memory_attempt(
            "explicit-recovery",
            &step.id,
            1,
            "new-summary",
            Some("old-summary"),
        )
        .await
        .unwrap();
    let replay = store
        .start_memory_attempt(
            "explicit-recovery",
            &step.id,
            1,
            "new-summary",
            Some("old-summary"),
        )
        .await
        .unwrap();
    assert!(!replay.is_fresh());
    billed_mock(&store, &agent, old.execution_id(), "古い要約").await;
    assert!(store
        .accept_memory_result(
            &old,
            "古い要約",
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock("古い要約")
        )
        .await
        .is_err());
    billed_mock(&store, &agent, new.execution_id(), "新しい主観").await;
    store
        .accept_memory_result(
            &new,
            "新しい主観",
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock("新しい主観"),
        )
        .await
        .unwrap();
    store
        .commit_memory_head(&job.id, 1, &step.id)
        .await
        .unwrap();
    assert_eq!(
        store.memory_head(&agent).await.unwrap().summary,
        "新しい主観"
    );
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 2);
}

async fn accepted_step(
    store: &SqliteStore,
    agent: &str,
    job: &str,
    id: &str,
    ranges: &[mederium_desktop::memory::MemoryRange],
    depth: u8,
    text: &str,
) -> mederium_desktop::memory::MemoryStep {
    use mederium_desktop::memory::MemoryMeasured;
    let step = store
        .plan_memory_step(id, job, 1, ranges, depth)
        .await
        .unwrap();
    let lease = store
        .start_memory_attempt(
            &format!("{id}-command"),
            id,
            0,
            &format!("{id}-execution"),
            None,
        )
        .await
        .unwrap();
    billed_mock(store, agent, lease.execution_id(), text).await;
    store
        .accept_memory_result(
            &lease,
            text,
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock(text),
        )
        .await
        .unwrap();
    store.memory_step(id).await.unwrap()
}

#[tokio::test]
async fn missing_or_reordered_source_coverage_cannot_become_active() {
    use mederium_desktop::memory::MemoryRange;
    for reverse in [false, true] {
        let (store, agent) = history(100).await;
        let job = store
            .begin_memory_job("coverage-job", &agent, &MemoryJobOptions::mock(false))
            .await
            .unwrap()
            .unwrap();
        let mut ranges: Vec<_> = job
            .sources
            .iter()
            .map(|s| MemoryRange {
                source_id: s.id.clone(),
                start: 0,
                end: s.text.len(),
            })
            .collect();
        if reverse {
            ranges.reverse();
        } else {
            ranges.pop();
        }
        accepted_step(
            &store,
            &agent,
            &job.id,
            "incomplete",
            &ranges,
            1,
            "私の主観",
        )
        .await;
        assert!(store
            .commit_memory_head(&job.id, 1, "incomplete")
            .await
            .is_err());
        assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    }
}

#[tokio::test]
async fn intermediate_provenance_merges_cover_all_originals_in_order() {
    use mederium_desktop::memory::MemoryRange;
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("tree-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    let middle = ranges.len() / 2;
    let left = accepted_step(
        &store,
        &agent,
        &job.id,
        "left",
        &ranges[..middle],
        1,
        "左の印象",
    )
    .await;
    let right = accepted_step(
        &store,
        &agent,
        &job.id,
        "right",
        &ranges[middle..],
        1,
        "右の印象",
    )
    .await;
    let merged = vec![
        MemoryRange {
            source_id: left.output_source.unwrap(),
            start: 0,
            end: "左の印象".len(),
        },
        MemoryRange {
            source_id: right.output_source.unwrap(),
            start: 0,
            end: "右の印象".len(),
        },
    ];
    accepted_step(&store, &agent, &job.id, "root", &merged, 2, "私の印象").await;
    store.commit_memory_head(&job.id, 1, "root").await.unwrap();
    assert_eq!(store.memory_head(&agent).await.unwrap().summary, "私の印象");
}

#[tokio::test]
async fn failure_in_last_commit_rolls_back_head_but_retains_accepted_staging() {
    use mederium_desktop::memory::MemoryRange;
    let path = std::env::temp_dir().join(format!(
        "mederium-memory-atomic-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (store, agent) = populate_history(SqliteStore::open(&path).await.unwrap(), 100).await;
    let job = store
        .begin_memory_job("atomic-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    accepted_step(
        &store,
        &agent,
        &job.id,
        "atomic-step",
        &ranges,
        1,
        "私は庭を覚えている。",
    )
    .await;
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::raw_sql("CREATE TRIGGER fail_memory_commit BEFORE UPDATE ON memory_jobs WHEN NEW.status='Committed' BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&pool).await.unwrap();
    assert!(store
        .commit_memory_head(&job.id, 1, "atomic-step")
        .await
        .is_err());
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    assert_eq!(
        store.memory_step("atomic-step").await.unwrap().status,
        "Accepted"
    );
    sqlx::raw_sql("DROP TRIGGER fail_memory_commit;")
        .execute(&pool)
        .await
        .unwrap();
    store
        .commit_memory_head(&job.id, 1, "atomic-step")
        .await
        .unwrap();
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 1);
    store.close().await;
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn received_candidate_survives_crash_without_a_second_generation() {
    use mederium_desktop::memory::{MemoryMeasured, MemoryRange};
    let path = std::env::temp_dir().join(format!(
        "mederium-memory-candidate-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (store, agent) = populate_history(SqliteStore::open(&path).await.unwrap(), 100).await;
    let job = store
        .begin_memory_job("candidate-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    let step = store
        .plan_memory_step("candidate-step", &job.id, 1, &ranges, 1)
        .await
        .unwrap();
    let lease = store
        .start_memory_attempt(
            "candidate-command",
            &step.id,
            0,
            "candidate-execution",
            None,
        )
        .await
        .unwrap();
    let text = "私は静かな庭にいた。";
    billed_mock(&store, &agent, lease.execution_id(), text).await;
    store.record_memory_candidate(&lease, text).await.unwrap();
    store.close().await;
    let reopened = SqliteStore::open(&path).await.unwrap();
    reopened.recover().await.unwrap();
    let candidate = reopened
        .resume_memory_candidate(&step.id)
        .await
        .unwrap()
        .unwrap();
    assert!(!candidate.attempt.is_fresh());
    assert_eq!(candidate.text, text);
    reopened
        .accept_memory_result(
            &candidate.attempt,
            &candidate.text,
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock(text),
        )
        .await
        .unwrap();
    reopened
        .commit_memory_head(&job.id, 1, &step.id)
        .await
        .unwrap();
    assert_eq!(reopened.memory_head(&agent).await.unwrap().summary, text);
    assert_eq!(
        reopened.balance(&format!("mock:{agent}")).await.unwrap().1,
        1
    );
    reopened.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn durable_frontier_split_and_stage_replacement_use_revision_cas() {
    use mederium_desktop::memory::MemoryMeasured;
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("frontier-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let frontier = store.memory_frontier(&job.id).await.unwrap();
    assert_eq!(frontier.nodes.len(), job.sources.len());
    store
        .split_memory_node(&job.id, 1, frontier.revision, 0, None)
        .await
        .unwrap();
    assert!(store
        .split_memory_node(&job.id, 1, frontier.revision, 0, None)
        .await
        .is_err());
    let next = store.memory_frontier(&job.id).await.unwrap();
    assert_eq!(next.nodes.len(), frontier.nodes.len() + 1);
    let step = store
        .plan_frontier_step(
            "frontier-step",
            &job.id,
            1,
            next.revision,
            0,
            next.nodes.len(),
            64,
        )
        .await
        .unwrap();
    let lease = store
        .start_memory_attempt("frontier-command", &step.id, 0, "frontier-execution", None)
        .await
        .unwrap();
    assert!(store
        .split_memory_node(&job.id, 1, next.revision, 0, None)
        .await
        .is_err());
    let text = "私には静かな庭だった。";
    billed_mock(&store, &agent, lease.execution_id(), text).await;
    store
        .accept_memory_result(
            &lease,
            text,
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock(text),
        )
        .await
        .unwrap();
    let finished = store.memory_frontier(&job.id).await.unwrap();
    assert_eq!(finished.nodes.len(), 1);
    assert!(finished.nodes[0].ready);
    store
        .commit_memory_head(&job.id, 1, &step.id)
        .await
        .unwrap();
}

#[tokio::test]
async fn measurement_wait_preserves_received_candidate_but_no_progress_requires_new_attempt() {
    use mederium_desktop::memory::{MemoryFailure, MemoryRange};
    for failure in [MemoryFailure::BudgetWaiting, MemoryFailure::NoProgress] {
        let (store, agent) = history(100).await;
        let job = store
            .begin_memory_job("wait-job", &agent, &MemoryJobOptions::mock(false))
            .await
            .unwrap()
            .unwrap();
        let ranges: Vec<_> = job
            .sources
            .iter()
            .map(|s| MemoryRange {
                source_id: s.id.clone(),
                start: 0,
                end: s.text.len(),
            })
            .collect();
        let step = store
            .plan_memory_step("wait-step", &job.id, 1, &ranges, 1)
            .await
            .unwrap();
        let lease = store
            .start_memory_attempt("wait-command", &step.id, 0, "wait-execution", None)
            .await
            .unwrap();
        let text = "私は花を見た。";
        billed_mock(&store, &agent, lease.execution_id(), text).await;
        store.record_memory_candidate(&lease, text).await.unwrap();
        store.fail_memory_attempt(&lease, failure).await.unwrap();
        let candidate = store.resume_memory_candidate(&step.id).await.unwrap();
        assert_eq!(
            candidate.is_some(),
            matches!(failure, MemoryFailure::BudgetWaiting)
        );
        if let Some(candidate) = candidate {
            assert!(!candidate.attempt.is_fresh());
            store
                .fail_memory_attempt(&candidate.attempt, MemoryFailure::Interrupted)
                .await
                .unwrap();
            assert!(store
                .resume_memory_candidate(&step.id)
                .await
                .unwrap()
                .is_some());
        }
        assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 1);
        assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    }
}

struct SubjectiveMock<'a> {
    store: &'a SqliteStore,
    calls: usize,
    measurements: usize,
    source_limit: usize,
    wait_once: bool,
}
impl mederium_desktop::memory::MemoryBackend for SubjectiveMock<'_> {
    async fn measure(
        &mut self,
        _: &mederium_desktop::memory::MemoryJob,
        text: &str,
    ) -> Result<mederium_desktop::memory::MemoryMeasured, mederium_desktop::memory::MemoryWorkError>
    {
        self.measurements += 1;
        if self.wait_once && text == "私は静かな庭を覚えている。" {
            self.wait_once = false;
            return Err(mederium_desktop::memory::MemoryWorkError::Blocked(
                mederium_desktop::memory::MemoryFailure::InputCountUnavailable,
            ));
        }
        Ok(mederium_desktop::memory::MemoryMeasured::mock(text))
    }
    async fn fits(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        request: &mederium_engine::gateway::Request,
    ) -> Result<bool, mederium_desktop::memory::MemoryWorkError> {
        let body: serde_json::Value = serde_json::from_str(&request.input).unwrap();
        let source_chars: usize = body["data"]["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["text"].as_str().unwrap().chars().count())
            .sum();
        Ok(request.input.chars().count() + request.max_output as usize
            <= job.options().context_limit as usize
            && source_chars <= self.source_limit)
    }
    async fn generate(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        request: &mederium_engine::gateway::Request,
    ) -> Result<String, mederium_desktop::memory::MemoryWorkError> {
        self.calls += 1;
        let text = "私は静かな庭を覚えている。"
            .chars()
            .take(request.max_output as usize)
            .collect::<String>();
        billed_mock(self.store, &job.agent_id, &request.execution_id, &text).await;
        Ok(text)
    }
}

#[tokio::test]
async fn generic_memory_runner_commits_subjective_summary_with_one_billed_generation() {
    use mederium_desktop::memory::{run_memory_job, MemoryRunOutcome};
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("runner-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    assert_eq!(backend.calls, 1);
    let head = store.memory_head(&agent).await.unwrap();
    assert_eq!(head.compacted_through, 20);
    assert_eq!(head.summary, "私は静かな庭を覚えている。");
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 1);
}

#[tokio::test]
async fn runner_rejects_stale_agent_configuration_before_any_model_operation() {
    use mederium_desktop::memory::run_memory_job;
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("stale-runner", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let mut changed = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|a| a.id == agent)
        .unwrap();
    changed.name.push_str("（新しい表示名）");
    store.save_agent_dto(changed).await.unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await,
        Err(mederium_domain::Error::Conflict)
    ));
    assert_eq!(backend.calls, 0);
    assert_eq!(backend.measurements, 0);
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 0);
}

#[tokio::test]
async fn changed_place_fences_the_old_job_without_erasing_history() {
    use mederium_desktop::memory::run_memory_job;
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("place-change", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let before = store.simulation_timeline(1000).await.unwrap().len();
    let mut place = store.catalog().await.unwrap().place.unwrap();
    place.markdown.push_str("\n今は雨の庭。");
    store.save_place_dto(place).await.unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await,
        Err(mederium_domain::Error::Conflict)
    ));
    assert_eq!(backend.measurements, 0);
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    assert_eq!(store.simulation_timeline(1000).await.unwrap().len(), before);
}

#[tokio::test]
async fn runner_advances_empty_interrupted_turns_without_generation() {
    use mederium_desktop::memory::{run_memory_job, MemoryRunOutcome};
    let path = std::env::temp_dir().join(format!("mederium-empty-{}.db", uuid::Uuid::new_v4()));
    let (store, agent) = populate_history(SqliteStore::open(&path).await.unwrap(), 0).await;
    let pool = sqlx::SqlitePool::connect(&format!("sqlite:{}", path.display()))
        .await
        .unwrap();
    sqlx::query("DELETE FROM publication_pending")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    for n in 0..100 {
        let snapshot = TurnSnapshot {
            world: "庭".into(),
            place: "花壇".into(),
            agents: vec![AgentInput {
                current_activity: None,
                id: agent.clone(),
                name: "本人".into(),
                soul: "人格".into(),
                energy: 0,
                can_decide: false,
                can_speak: false,
                experiences: vec![],
            }],
        };
        let id = format!("interrupted-{n}");
        store.begin_simulation_turn(&id, &snapshot).await.unwrap();
        let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
        turn.interrupt();
        store.commit_simulation_turn(&id, &turn).await.unwrap();
    }
    store
        .save_lifecycle(Lifecycle::Stopped, false)
        .await
        .unwrap();
    let job = store
        .begin_memory_job("empty-runner", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    assert!(job.sources.is_empty());
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    assert_eq!(backend.calls, 0);
    let head = store.memory_head(&agent).await.unwrap();
    assert_eq!(head.compacted_through, 20);
    assert_eq!(head.summary, "");
    assert_eq!(
        store.active_memory(&agent).await.unwrap().retained_turns,
        80
    );
    store.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn runner_resumes_received_body_after_count_budget_wait_without_regeneration() {
    use mederium_desktop::memory::{run_memory_job, MemoryFailure, MemoryRunOutcome};
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("count-wait-runner", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: true,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Blocked(MemoryFailure::InputCountUnavailable)
    ));
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    assert_eq!(backend.calls, 1);
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    assert_eq!(backend.calls, 1);
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 1);
}

#[tokio::test]
async fn runner_splits_context_then_merges_but_never_renews_exhausted_step_cap() {
    use mederium_desktop::memory::{run_memory_job, MemoryFailure, MemoryRunOutcome};
    for cap in [1, 128] {
        let (store, agent) = history(100).await;
        let mut options = MemoryJobOptions::mock(false);
        options.max_steps = cap;
        let job = store
            .begin_memory_job("bounded-runner", &agent, &options)
            .await
            .unwrap()
            .unwrap();
        let mut backend = SubjectiveMock {
            store: &store,
            calls: 0,
            measurements: 0,
            source_limit: 100,
            wait_once: false,
        };
        let outcome = run_memory_job(&store, &mut backend, &job.id).await.unwrap();
        if cap == 1 {
            assert!(matches!(
                outcome,
                MemoryRunOutcome::Blocked(MemoryFailure::LimitReached)
            ));
            let measurements = backend.measurements;
            assert!(matches!(
                run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
                MemoryRunOutcome::Blocked(MemoryFailure::LimitReached)
            ));
            assert_eq!(backend.calls, 1);
            assert_eq!(backend.measurements, measurements);
            assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
        } else {
            assert!(matches!(outcome, MemoryRunOutcome::Committed));
            assert!(backend.calls > 1);
            assert_eq!(
                store.memory_head(&agent).await.unwrap().compacted_through,
                20
            );
        }
    }
}

struct WaitForGrant<'a> {
    inner: SubjectiveMock<'a>,
    waiting: bool,
}
impl mederium_desktop::memory::MemoryBackend for WaitForGrant<'_> {
    async fn measure(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        text: &str,
    ) -> Result<mederium_desktop::memory::MemoryMeasured, mederium_desktop::memory::MemoryWorkError>
    {
        self.inner.measure(job, text).await
    }
    async fn fits(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        request: &mederium_engine::gateway::Request,
    ) -> Result<bool, mederium_desktop::memory::MemoryWorkError> {
        self.inner.fits(job, request).await
    }
    async fn generate(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        request: &mederium_engine::gateway::Request,
    ) -> Result<String, mederium_desktop::memory::MemoryWorkError> {
        if self.waiting {
            self.waiting = false;
            return Err(mederium_desktop::memory::MemoryWorkError::Blocked(
                mederium_desktop::memory::MemoryFailure::BudgetWaiting,
            ));
        }
        self.inner.generate(job, request).await
    }
}
#[tokio::test]
async fn known_unsent_budget_wait_reuses_only_the_unused_attempt_after_grant() {
    use mederium_desktop::memory::{run_memory_job, MemoryFailure, MemoryRunOutcome};
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("unsent-runner", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let mut backend = WaitForGrant {
        inner: SubjectiveMock {
            store: &store,
            calls: 0,
            measurements: 0,
            source_limit: usize::MAX,
            wait_once: false,
        },
        waiting: true,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Blocked(MemoryFailure::BudgetWaiting)
    ));
    assert_eq!(backend.inner.calls, 0);
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    assert_eq!(backend.inner.calls, 1);
    assert_eq!(
        store
            .memory_statuses()
            .await
            .unwrap()
            .into_iter()
            .find(|s| s.agent_id == agent)
            .unwrap()
            .started_steps,
        0
    );
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 1);
}

#[tokio::test]
async fn approved_finite_generation_reuses_staging_and_replay_cannot_reset_caps_twice() {
    use mederium_desktop::memory::{
        run_memory_job, MemoryFailure, MemoryRecoveryChoice, MemoryRunOutcome,
    };
    let (store, agent) = history(100).await;
    let mut options = MemoryJobOptions::mock(false);
    options.max_steps = 1;
    let job = store
        .begin_memory_job("finite-recovery", &agent, &options)
        .await
        .unwrap()
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: 100,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Blocked(MemoryFailure::LimitReached)
    ));
    assert_eq!(backend.calls, 1);
    let before = store.memory_frontier(&job.id).await.unwrap();
    assert!(before.nodes.iter().any(|n| n.ready));
    let quote = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 8 }, 0)
        .await
        .unwrap();
    assert_eq!(quote.view().max_steps, 8);
    let receipt = store
        .approve_memory_recovery("approved-finite", quote, 0)
        .await
        .unwrap();
    assert_eq!(receipt.generation, 2);
    let restored = store.memory_frontier(&job.id).await.unwrap();
    assert!(before
        .nodes
        .iter()
        .map(|n| &n.range)
        .eq(restored.nodes.iter().map(|n| &n.range)));
    assert!(restored.nodes.iter().all(|n| n.depth == 0));
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    assert!(backend.calls > 1 && backend.calls <= 9);
    assert_eq!(
        store.memory_head(&agent).await.unwrap().compacted_through,
        20
    );
    let replay = store
        .memory_recovery_receipt("approved-finite")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(replay.generation, 2);
    assert_eq!(store.memory_job(&job.id).await.unwrap().generation, 2);
}

#[tokio::test]
async fn finite_continuation_postprocesses_saved_candidate_without_another_generation() {
    use mederium_desktop::memory::{
        run_memory_job, MemoryFailure, MemoryMeasured, MemoryRange, MemoryRecoveryChoice,
        MemoryRunOutcome,
    };
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("candidate-epoch", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    let step = store
        .plan_memory_step("candidate-epoch-step", &job.id, 1, &ranges, 1)
        .await
        .unwrap();
    let old = store
        .start_memory_attempt(
            "candidate-epoch-command",
            &step.id,
            0,
            "candidate-epoch-execution",
            None,
        )
        .await
        .unwrap();
    let text = "私は静かな庭を覚えている。";
    billed_mock(&store, &agent, old.execution_id(), text).await;
    store.record_memory_candidate(&old, text).await.unwrap();
    store
        .fail_memory_attempt(&old, MemoryFailure::InputCountUnavailable)
        .await
        .unwrap();
    let quote = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 1 }, 0)
        .await
        .unwrap();
    store
        .approve_memory_recovery("candidate-epoch-approve", quote, 0)
        .await
        .unwrap();
    assert!(store
        .fail_memory_attempt(&old, MemoryFailure::NoProgress)
        .await
        .is_err());
    assert!(store
        .accept_memory_result(
            &old,
            text,
            MemoryMeasured::mock(&step.input),
            MemoryMeasured::mock(text)
        )
        .await
        .is_err());
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    assert_eq!(backend.calls, 0);
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 1);
}

#[tokio::test]
async fn continuation_retains_old_unknown_and_late_old_fee_cannot_replace_the_new_head() {
    use mederium_desktop::memory::{
        run_memory_job, MemoryRange, MemoryRecoveryChoice, MemoryRunOutcome,
    };
    use mederium_engine::gateway::{ExecutionStore, Response};
    let (store, agent) = history(100).await;
    let job = store
        .begin_memory_job("unknown-epoch", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .unwrap();
    let ranges: Vec<_> = job
        .sources
        .iter()
        .map(|s| MemoryRange {
            source_id: s.id.clone(),
            start: 0,
            end: s.text.len(),
        })
        .collect();
    let step = store
        .plan_memory_step("unknown-epoch-step", &job.id, 1, &ranges, 1)
        .await
        .unwrap();
    let lease = store
        .start_memory_attempt(
            "unknown-epoch-command",
            &step.id,
            0,
            "unknown-epoch-execution",
            None,
        )
        .await
        .unwrap();
    let account = format!("mock:{agent}");
    store
        .reserve(lease.execution_id(), &[(account.as_str(), 1)])
        .await
        .unwrap();
    store
        .record_send_intent(lease.execution_id())
        .await
        .unwrap();
    store.recover().await.unwrap();
    let quote = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 1 }, 0)
        .await
        .unwrap();
    assert_eq!(quote.view().old_holds.len(), 1);
    assert_eq!(quote.view().old_holds[0].state, "Unknown");
    store
        .approve_memory_recovery("unknown-epoch-approve", quote, 0)
        .await
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: usize::MAX,
        wait_once: false,
    };
    assert!(matches!(
        run_memory_job(&store, &mut backend, &job.id).await.unwrap(),
        MemoryRunOutcome::Committed
    ));
    let head = store.memory_head(&agent).await.unwrap();
    assert_eq!(store.balance(&account).await.unwrap().2, 1);
    store
        .record_response(
            lease.execution_id(),
            &Response {
                text: "旧い本文".into(),
                account_targets: vec![(account.clone(), 1)],
            },
        )
        .await
        .unwrap();
    assert!(store
        .record_memory_candidate(&lease, "旧い本文")
        .await
        .is_err());
    assert_eq!(store.balance(&account).await.unwrap().1, 2);
    assert_eq!(
        store.memory_head(&agent).await.unwrap().summary,
        head.summary
    );
}

#[tokio::test]
async fn expired_or_changed_review_cannot_renew_caps_and_reevaluation_preserves_memory() {
    use mederium_desktop::memory::{run_memory_job, MemoryRecoveryChoice};
    let (store, agent) = history(100).await;
    let mut options = MemoryJobOptions::mock(false);
    options.max_steps = 1;
    let job = store
        .begin_memory_job("review-guards", &agent, &options)
        .await
        .unwrap()
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: 100,
        wait_once: false,
    };
    run_memory_job(&store, &mut backend, &job.id).await.unwrap();
    let expired = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 8 }, 0)
        .await
        .unwrap();
    assert!(store
        .approve_memory_recovery("expired-approval", expired, 300_000)
        .await
        .is_err());
    assert_eq!(store.memory_job(&job.id).await.unwrap().generation, 1);
    let changed = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 8 }, 0)
        .await
        .unwrap();
    let mut place = store.catalog().await.unwrap().place.unwrap();
    place.markdown.push_str("\n雨の場所");
    store.save_place_dto(place).await.unwrap();
    assert!(store
        .approve_memory_recovery("changed-approval", changed, 0)
        .await
        .is_err());
    assert_eq!(store.memory_job(&job.id).await.unwrap().generation, 1);
    let timeline = store.simulation_timeline(1000).await.unwrap().len();
    let reevaluate = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Reevaluate, 0)
        .await
        .unwrap();
    assert_eq!(reevaluate.view().max_steps, 0);
    store
        .approve_memory_recovery("reevaluate-approval", reevaluate, 0)
        .await
        .unwrap();
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    assert!(store
        .memory_job(&job.id)
        .await
        .unwrap()
        .sources
        .iter()
        .any(|s| s.kind == "Staging"));
    assert_eq!(
        store.simulation_timeline(1000).await.unwrap().len(),
        timeline
    );
    assert_eq!(backend.calls, 1);
    assert!(store
        .begin_memory_job("reevaluated-job", &agent, &MemoryJobOptions::mock(false))
        .await
        .unwrap()
        .is_some());
}

#[tokio::test]
async fn failed_recovery_receipt_rolls_back_generation_limits_and_frontier() {
    use mederium_desktop::memory::{run_memory_job, MemoryRecoveryChoice};
    let path = std::env::temp_dir().join(format!("mederium-recovery-{}.db", uuid::Uuid::new_v4()));
    let (store, agent) = populate_history(SqliteStore::open(&path).await.unwrap(), 100).await;
    let mut options = MemoryJobOptions::mock(false);
    options.max_steps = 1;
    let job = store
        .begin_memory_job("atomic-generation", &agent, &options)
        .await
        .unwrap()
        .unwrap();
    let mut backend = SubjectiveMock {
        store: &store,
        calls: 0,
        measurements: 0,
        source_limit: 100,
        wait_once: false,
    };
    run_memory_job(&store, &mut backend, &job.id).await.unwrap();
    let before = store.memory_frontier(&job.id).await.unwrap();
    let quote = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 8 }, 0)
        .await
        .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::raw_sql("CREATE TRIGGER reject_recovery_receipt BEFORE INSERT ON memory_recovery_receipts BEGIN SELECT RAISE(ABORT,'injected'); END").execute(&pool).await.unwrap();
    assert!(store
        .approve_memory_recovery("failed-atomic-generation", quote, 0)
        .await
        .is_err());
    let after = store.memory_frontier(&job.id).await.unwrap();
    assert_eq!(before.revision, after.revision);
    assert_eq!(store.memory_job(&job.id).await.unwrap().generation, 1);
    assert_eq!(
        store.memory_job(&job.id).await.unwrap().options().max_steps,
        1
    );
    assert!(store
        .memory_recovery_receipt("failed-atomic-generation")
        .await
        .unwrap()
        .is_none());
    assert_eq!(store.balance(&format!("mock:{agent}")).await.unwrap().1, 1);
    sqlx::raw_sql("DROP TRIGGER reject_recovery_receipt")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    store.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn oversized_persisted_job_is_rejected_before_loading_but_can_be_reevaluated() {
    use mederium_desktop::memory::MemoryRecoveryChoice;
    let path =
        std::env::temp_dir().join(format!("mederium-memory-bound-{}.db", uuid::Uuid::new_v4()));
    let (store, agent) = populate_history(SqliteStore::open(&path).await.unwrap(), 1).await;
    let job = store
        .begin_memory_job("resource-bound", &agent, &MemoryJobOptions::mock(true))
        .await
        .unwrap()
        .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash) VALUES('oversized',?,65536,'Staging',0,CAST(zeroblob(67108865) AS TEXT),'fault-fixture')").bind(&job.id).execute(&pool).await.unwrap();
    assert!(matches!(
        store.memory_job(&job.id).await,
        Err(mederium_domain::Error::GateClosed)
    ));
    let quote = store
        .review_memory_recovery(&job.id, MemoryRecoveryChoice::Reevaluate, 0)
        .await
        .unwrap();
    store
        .approve_memory_recovery("bounded-reevaluation", quote, 0)
        .await
        .unwrap();
    assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
    let length: i64 = sqlx::query_scalar(
        "SELECT length(CAST(text AS BLOB)) FROM memory_sources WHERE id='oversized'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(length, 67108865);
    pool.close().await;
    store.close().await;
    std::fs::remove_file(path).unwrap();
}

struct CompletedLongSummary<'a> {
    inner: SubjectiveMock<'a>,
    output: String,
    seen_limits: Vec<u32>,
}
impl mederium_desktop::memory::MemoryBackend for CompletedLongSummary<'_> {
    async fn measure(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        text: &str,
    ) -> Result<mederium_desktop::memory::MemoryMeasured, mederium_desktop::memory::MemoryWorkError>
    {
        mederium_desktop::memory::MemoryBackend::measure(&mut self.inner, job, text).await
    }
    async fn fits(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        request: &mederium_engine::gateway::Request,
    ) -> Result<bool, mederium_desktop::memory::MemoryWorkError> {
        mederium_desktop::memory::MemoryBackend::fits(&mut self.inner, job, request).await
    }
    async fn generate(
        &mut self,
        job: &mederium_desktop::memory::MemoryJob,
        request: &mederium_engine::gateway::Request,
    ) -> Result<String, mederium_desktop::memory::MemoryWorkError> {
        self.inner.calls += 1;
        let body: serde_json::Value = serde_json::from_str(&request.input).unwrap();
        let pieces = body["data"]["segments"].as_array().unwrap();
        let source = pieces
            .iter()
            .map(|p| p["text"].as_str().unwrap().chars().count())
            .sum::<usize>()
            + pieces.len().saturating_sub(1);
        assert_eq!(
            body["sizeGoal"]["targetTokens"],
            source.div_ceil(2).max(1) as u64
        );
        self.seen_limits.push(request.max_output);
        if self.output.chars().count() > request.max_output as usize {
            return Err(mederium_desktop::memory::MemoryWorkError::Blocked(
                mederium_desktop::memory::MemoryFailure::ProviderFailed,
            ));
        }
        billed_mock(
            self.inner.store,
            &job.agent_id,
            &request.execution_id,
            &self.output,
        )
        .await;
        Ok(self.output.clone())
    }
}
#[tokio::test]
async fn completed_summary_can_miss_size_goal_without_a_smaller_generation_ceiling() {
    use mederium_desktop::memory::{run_memory_job, MemoryFailure, MemoryRunOutcome};
    for length in [400, 513] {
        let (store, agent) = history(100).await;
        let timeline = store.simulation_timeline(1000).await.unwrap().len();
        let mut options = MemoryJobOptions::mock(false);
        options.target_tokens = 32;
        options.output_limit = 512;
        options.max_steps = 1;
        let job = store
            .begin_memory_job("soft-size-job", &agent, &options)
            .await
            .unwrap()
            .unwrap();
        let mut backend = CompletedLongSummary {
            inner: SubjectiveMock {
                store: &store,
                calls: 0,
                measurements: 0,
                source_limit: usize::MAX,
                wait_once: false,
            },
            output: "覚".repeat(length),
            seen_limits: vec![],
        };
        let outcome = run_memory_job(&store, &mut backend, &job.id).await.unwrap();
        assert_eq!(backend.seen_limits, vec![512]);
        assert_eq!(backend.inner.calls, 1);
        if length == 400 {
            assert!(matches!(outcome, MemoryRunOutcome::Committed));
            let active = store.active_memory(&agent).await.unwrap();
            assert_eq!(active.summary.chars().count(), 400);
            assert_eq!(active.retained_turns, 80);
        } else {
            assert!(matches!(
                outcome,
                MemoryRunOutcome::Blocked(MemoryFailure::ProviderFailed)
            ));
            assert_eq!(store.memory_head(&agent).await.unwrap().revision, 0);
        }
        assert_eq!(
            store.simulation_timeline(1000).await.unwrap().len(),
            timeline
        );
    }
}
