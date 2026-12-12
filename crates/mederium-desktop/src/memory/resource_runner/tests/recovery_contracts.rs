use super::*;

#[tokio::test]
async fn restarting_puts_interrupted_memory_recovery_back_in_the_recovery_list() {
    use crate::memory::MemoryRecoveryChoice;
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum CrashPoint {
        Approved,
        Reserved,
        Dispatched,
        Received,
    }
    use CrashPoint::*;
    for point in [Approved, Reserved, Dispatched, Received] {
        let directory =
            std::env::temp_dir().join(format!("mederium-memory-restart-{}", uuid::Uuid::new_v4()));
        let product = Generation2Store::open(&directory).await.unwrap();
        let (store, signal, clock, jobs, agents, world) = fixture_mode_on(product, 20, true).await;
        let job_id = &jobs[0];
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let prepared = store
            .prepare_resource_memory_recovery(
                job_id,
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap();
        let review = approved.receipt.review_id.clone();
        let mut known_total = None;
        let execution = if point != Approved {
            let active = approved
                .grant
                .unwrap()
                .activate(&store, &clock, now)
                .await
                .unwrap();
            let frontier = store
                .native_catalog()
                .memory_frontier(job_id)
                .await
                .unwrap();
            let step = store
                .native_catalog()
                .plan_frontier_step(
                    &uuid::Uuid::new_v4().to_string(),
                    job_id,
                    approved.receipt.generation,
                    frontier.revision,
                    0,
                    frontier.nodes.len(),
                    512,
                )
                .await
                .unwrap();
            let id = uuid::Uuid::new_v4().to_string();
            active
                .start_attempt(&store, &step.id, &id, &clock, now)
                .await
                .unwrap();
            let draft = active
                .prepare_summary_draft(&store, job_id, &id)
                .await
                .unwrap();
            let attempt = active
                .reserve_summary(&store, draft, &clock, now)
                .await
                .unwrap();
            match point {
                Dispatched => {
                    let ledger = store.resources();
                    ledger
                        .record_send_intent(&attempt.reservation, &clock, 1000)
                        .await
                        .unwrap();
                    ledger
                        .claim_dispatch(
                            &attempt.reservation,
                            attempt.draft.identity(),
                            &clock,
                            1000,
                        )
                        .await
                        .unwrap();
                }
                Received => {
                    let mut network = FakeNetwork {
                        store: &store,
                        clock,
                        generated: 0,
                        metadata: 0,
                        reserved_before_first: 0,
                        oversize_responses: 0,
                        omit_first_usage: false,
                        interruption: None,
                    };
                    assert!(network.generate(&attempt).await.is_ok());
                    known_total = sqlx::query_scalar(
                        "SELECT total FROM resource_effective_usage WHERE execution_id=?",
                    )
                    .bind(&id)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
                    assert!(known_total.is_some());
                }
                _ => {}
            }
            Some(id)
        } else {
            None
        };
        let sources = sqlx::query_as::<_, (String, String)>(
            "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY id",
        )
        .bind(job_id)
        .fetch_all(&store.resources().pool)
        .await
        .unwrap();
        let head = store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap();
        let before = store.resources().world(&world).await.unwrap().unwrap();
        Arc::try_unwrap(store).ok().unwrap().close().await;

        for reopening in 0..2 {
            let reopened = Arc::new(Generation2Store::open(&directory).await.unwrap());
            let pool = &reopened.resources().pool;
            let state: Option<String> = sqlx::query_scalar(
                "SELECT state FROM resource_memory_recovery_runs WHERE review_id=?",
            )
            .bind(&review)
            .fetch_optional(pool)
            .await
            .unwrap();
            assert_eq!(state.as_deref(), Some("Finished"));
            let notices = reopened.player_snapshot().await.unwrap().memory_notices;
            assert!(notices
                .iter()
                .any(|n| n.job_id == *job_id && n.status == "ResultMissing"));
            assert_eq!(reopened.lifecycle().await.unwrap(), "Paused");
            assert!(
                !sqlx::query_scalar::<_, bool>("SELECT run_intent FROM checkpoint")
                    .fetch_one(pool)
                    .await
                    .unwrap()
            );
            let kept = reopened
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap();
            assert_eq!(
                (kept.revision, kept.compacted_through, kept.summary),
                (head.revision, head.compacted_through, head.summary.clone())
            );
            let after = reopened.resources().world(&world).await.unwrap().unwrap();
            assert_eq!((after.consumed, after.held), (before.consumed, before.held));
            assert_eq!(
                sqlx::query_as::<_, (String, String)>(
                    "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY id",
                )
                .bind(job_id)
                .fetch_all(pool)
                .await
                .unwrap(),
                sources
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM resource_executions WHERE purpose='Summary'",
                )
                .fetch_one(pool)
                .await
                .unwrap(),
                i64::from(point != Approved)
            );
            if let Some(id) = &execution {
                let usage: Option<(String, Option<i64>)> = sqlx::query_as(
                    "SELECT status,total FROM resource_effective_usage WHERE execution_id=?",
                )
                .bind(id)
                .fetch_optional(pool)
                .await
                .unwrap();
                match point {
                    Reserved => {
                        assert!(usage.is_none());
                        assert!(sqlx::query_scalar::<_, bool>(
                            "SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)",
                        ).bind(id).fetch_one(pool).await.unwrap());
                    }
                    Dispatched => assert_eq!(usage, Some(("Unknown".into(), None))),
                    Received => {
                        assert_eq!(usage, Some(("Known".into(), known_total)));
                        let candidate: String = sqlx::query_scalar(
                            "SELECT text FROM memory_candidates WHERE execution_id=?",
                        )
                        .bind(id)
                        .fetch_one(pool)
                        .await
                        .unwrap();
                        assert_eq!(candidate, "私は庭で静かに過ごした。");
                    }
                    Approved => unreachable!(),
                }
                let step: String = sqlx::query_scalar(
                    "SELECT status FROM memory_steps WHERE selected_execution_id=?",
                )
                .bind(id)
                .fetch_one(pool)
                .await
                .unwrap();
                assert_eq!(step, "Prepared");
            }
            if reopening == 1 {
                let permit = Arc::new(PermitSignal::new());
                permit.activate();
                let mut fresh_clock = reopened.resources().clock_session().await.unwrap();
                reopened
                    .resources()
                    .observe_clock(&mut fresh_clock, now)
                    .await
                    .unwrap();
                let flight = Arc::new(PermitSignal::new());
                flight.activate();
                let (_cancel, receive) = watch::channel(false);
                let mut network = FakeNetwork {
                    store: &reopened,
                    clock: fresh_clock,
                    generated: 0,
                    metadata: 0,
                    reserved_before_first: 0,
                    oversize_responses: 0,
                    omit_first_usage: false,
                    interruption: None,
                };
                if point == Received {
                    let ordinary = run_with_network(
                        &reopened,
                        &mut network,
                        &jobs[..1],
                        permit.permit(),
                        &flight.permit(),
                        receive.clone(),
                    )
                    .await
                    .unwrap();
                    assert!(matches!(
                        ordinary,
                        ResourceMemoryBatchOutcome::Blocked(
                            crate::memory::MemoryFailure::Interrupted
                        )
                    ));
                    assert_eq!((network.generated, network.metadata), (0, 0));
                }
                if point == Dispatched {
                    assert!(matches!(
                        reopened
                            .prepare_resource_memory_recovery(
                                job_id,
                                MemoryRecoveryChoice::Continue { max_steps: 2 },
                                permit.permit(),
                                &network.clock,
                                now
                            )
                            .await,
                        Err(Error::ConnectionResponseCheckRequired)
                    ));
                    crate::resource_stamina_retry::tests::confirm_connection_fixture(
                        &reopened,
                        permit.permit(),
                        &network.clock,
                        now,
                    )
                    .await;
                }
                let prepared = reopened
                    .prepare_resource_memory_recovery(
                        job_id,
                        MemoryRecoveryChoice::Continue { max_steps: 2 },
                        permit.permit(),
                        &network.clock,
                        now,
                    )
                    .await
                    .unwrap();
                let next = reopened
                    .approve_resource_memory_recovery(
                        &uuid::Uuid::new_v4().to_string(),
                        &prepared,
                        &network.clock,
                        now,
                    )
                    .await
                    .unwrap();
                assert_ne!(next.receipt.review_id, review);
                assert_eq!(next.receipt.generation, approved.receipt.generation + 1);
                let active = next
                    .grant
                    .unwrap()
                    .activate(&reopened, &network.clock, now)
                    .await
                    .unwrap();
                if point == Received {
                    let result = run_recovery_with_network(
                        &reopened,
                        &mut network,
                        active,
                        &flight.permit(),
                        receive,
                    )
                    .await
                    .unwrap();
                    assert!(matches!(result, crate::memory::MemoryRunOutcome::Committed));
                    assert_eq!(network.generated, 0);
                }
                assert_eq!(
                    sqlx::query_scalar::<_, i64>(
                        "SELECT count(*) FROM resource_executions WHERE purpose='Summary'",
                    )
                    .fetch_one(pool)
                    .await
                    .unwrap(),
                    i64::from(point != Approved)
                );
            }
            Arc::try_unwrap(reopened).ok().unwrap().close().await;
        }
        assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[tokio::test]
async fn compatible_reevaluation_runs_with_local_measurement_and_preserves_old_memory() {
    use crate::memory::MemoryRecoveryChoice;
    let (store, signal, clock, jobs, agents, world) = fixture(20).await;
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let head_before = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    let old_sources = sqlx::query_as::<_, (String, String)>(
        "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY id",
    )
    .bind(&jobs[0])
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert!(!old_sources.is_empty());

    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.context_limit = 8192;
    store.save_profile(profile.clone()).await.unwrap();
    store
        .save_token_model(
            &uuid::Uuid::new_v4().to_string(),
            crate::resource_model::TokenModelSetting {
                profile_id: profile.id,
                profile_revision: 2,
                connection_revision: 1,
                revision: 1,
                model_name: "Compatible responses".into(),
                adapter: "OpenAIResponses".into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: "offline fixture".into(),
                reasoning: Default::default(),
            },
        )
        .await
        .unwrap();
    let now = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    assert!(matches!(
        store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 4 },
                signal.permit(),
                &clock,
                now
            )
            .await,
        Err(Error::Conflict)
    ));
    let notices = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    let notices = notices["memoryNotices"].as_array().unwrap();
    for job in &jobs {
        assert!(notices.iter().any(|notice| {
            notice["jobId"] == job.as_str() && notice["recovery"] == "SettingsChanged"
        }));
    }
    let prepared = store
        .prepare_resource_memory_recovery(
            &jobs[0],
            MemoryRecoveryChoice::Reevaluate,
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    let approved = store
        .approve_resource_memory_recovery(&uuid::Uuid::new_v4().to_string(), &prepared, &clock, now)
        .await
        .unwrap();
    assert_ne!(approved.receipt.job_id, jobs[0]);
    let captured = store
        .native_catalog()
        .memory_job(&approved.receipt.job_id)
        .await
        .unwrap();
    assert_eq!(captured.options().measurement_method, "LocalApproximation");
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap()
            .revision,
        head_before.revision
    );
    let active = approved
        .grant
        .unwrap()
        .activate(&store, &clock, now)
        .await
        .unwrap();
    let before = store.resources().world(&world).await.unwrap().unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let mut network = FakeNetwork {
        store: &store,
        clock,
        generated: 0,
        metadata: 0,
        reserved_before_first: 0,
        oversize_responses: 0,
        omit_first_usage: false,
        interruption: None,
    };
    let outcome =
        run_recovery_with_network(&store, &mut network, active, &flight.permit(), receive)
            .await
            .unwrap();
    assert!(matches!(
        outcome,
        crate::memory::MemoryRunOutcome::Committed
    ));
    assert_eq!(network.metadata, 0);
    assert_eq!(network.generated, 1);
    assert!(
        store
            .resources()
            .world(&world)
            .await
            .unwrap()
            .unwrap()
            .consumed
            > before.consumed
    );
    assert_eq!(
        sqlx::query_as::<_, (String, String)>(
            "SELECT id,content_hash FROM memory_sources WHERE job_id=? ORDER BY id",
        )
        .bind(&jobs[0])
        .fetch_all(&store.resources().pool)
        .await
        .unwrap(),
        old_sources
    );
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap()
            .revision,
        head_before.revision + 1
    );
    let snapshot = store.player_snapshot().await.unwrap();
    assert!(!snapshot
        .memory_notices
        .iter()
        .any(|notice| notice.agent_id == agents[0]));
    assert!(snapshot
        .memory_notices
        .iter()
        .any(|notice| notice.agent_id == agents[1]));
    let life: (String, bool) = sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(life, ("Paused".into(), false));
}

#[derive(Clone, Copy)]
enum RecoveryFault {
    Unknown,
    Expired,
    Cancelled,
    WorldWrite,
}
struct FaultNetwork<'a> {
    inner: FakeNetwork<'a>,
    fault: RecoveryFault,
    signal: Arc<PermitSignal>,
}
impl MemoryNetwork for FaultNetwork<'_> {
    fn clock(&self) -> &ResourceClockSession {
        self.inner.clock()
    }
    fn utc(&self) -> i64 {
        self.inner.utc()
    }
    async fn count(
        &mut self,
        draft: &NativeResourceDraft,
    ) -> Result<CountedResourceInput, MemoryWorkError> {
        self.inner.count(draft).await
    }
    async fn generate(
        &mut self,
        attempt: &crate::memory::ResourceMemoryWaveAttempt,
    ) -> Result<String, MemoryWorkError> {
        if matches!(self.fault, RecoveryFault::Unknown) {
            attempt
                .draft
                .validate_dispatch_source(self.inner.store)
                .await?;
            let ledger = self.inner.store.resources();
            ledger
                .record_send_intent(&attempt.reservation, &self.inner.clock, 1000)
                .await?;
            let claim = ledger
                .claim_dispatch(
                    &attempt.reservation,
                    attempt.draft.identity(),
                    &self.inner.clock,
                    1000,
                )
                .await?;
            ledger.record_headers(&claim, 200).await?;
            ledger
                .record_outcome(
                    &claim,
                    NativeOutcome {
                        communication: CommunicationFact::Response,
                        result: ResultFact::Valid,
                        usage: ResourceUsage::Normalized(NormalizedUsage::resolve(
                            Report::Missing,
                            None,
                            None,
                        )?),
                    },
                )
                .await?;
            attempt
                .draft
                .record_summary_candidate(self.inner.store, "私は庭で静かに過ごした。")
                .await?;
            return Err(MemoryWorkError::Blocked(
                crate::memory::MemoryFailure::ResultMissing,
            ));
        }
        let text = self.inner.generate(attempt).await?;
        match self.fault {
            RecoveryFault::Expired => {
                for step in 1..=20 {
                    self.inner
                        .store
                        .resources()
                        .observe_clock(
                            &mut self.inner.clock,
                            ClockReading {
                                utc_ms: 1000 + step * 15000,
                                monotonic_ms: (step * 15000) as u64,
                            },
                        )
                        .await?;
                }
            }
            RecoveryFault::Cancelled => self.signal.close(),
            _ => {}
        }
        Ok(text)
    }
}
#[tokio::test]
async fn finite_recovery_keeps_candidates_and_confirmed_costs_when_interrupted() {
    use crate::memory::MemoryRecoveryChoice;
    for fault in [
        RecoveryFault::Unknown,
        RecoveryFault::Expired,
        RecoveryFault::Cancelled,
        RecoveryFault::WorldWrite,
    ] {
        let (store, signal, clock, jobs, agents, world) = fixture(20).await;
        crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
            &store, &agents[0], &world, &clock,
        )
        .await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            now,
        )
        .await;
        let choice = if matches!(fault, RecoveryFault::Expired) {
            let mut profile = store.catalog().await.unwrap().profiles.remove(0);
            profile.context_limit = 8192;
            store.save_profile(profile.clone()).await.unwrap();
            store
                .save_token_model(
                    &uuid::Uuid::new_v4().to_string(),
                    crate::resource_model::TokenModelSetting {
                        profile_id: profile.id,
                        profile_revision: 2,
                        connection_revision: 1,
                        revision: 1,
                        model_name: "Compatible responses".into(),
                        adapter: "OpenAIResponses".into(),
                        input_method: "Unavailable".into(),
                        total_output_confirmed: false,
                        evidence_source: "offline fixture".into(),
                        reasoning: Default::default(),
                    },
                )
                .await
                .unwrap();
            MemoryRecoveryChoice::Reevaluate
        } else {
            MemoryRecoveryChoice::Continue { max_steps: 2 }
        };
        let prepared = store
            .prepare_resource_memory_recovery(&jobs[0], choice, signal.permit(), &clock, now)
            .await
            .unwrap();
        let approved = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap();
        let job_id = approved.receipt.job_id.clone();
        let active = approved
            .grant
            .unwrap()
            .activate(&store, &clock, now)
            .await
            .unwrap();
        let before = store.resources().world(&world).await.unwrap().unwrap();
        let raw = store
            .resources()
            .resource_resident(&agents[0])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw();
        if matches!(fault, RecoveryFault::WorldWrite) {
            sqlx::query("CREATE TRIGGER fail_recovery_world BEFORE INSERT ON resource_account_receipts WHEN NEW.account='World' BEGIN SELECT RAISE(ABORT,'world fault'); END").execute(&store.resources().pool).await.unwrap();
        }
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = watch::channel(false);
        let mut network = FaultNetwork {
            inner: FakeNetwork {
                store: &store,
                clock,
                generated: 0,
                metadata: 0,
                reserved_before_first: 0,
                oversize_responses: 0,
                omit_first_usage: false,
                interruption: None,
            },
            fault,
            signal: signal.clone(),
        };
        let outcome =
            run_recovery_with_network(&store, &mut network, active, &flight.permit(), receive)
                .await;
        if matches!(fault, RecoveryFault::Expired) {
            assert!(matches!(
                outcome,
                Ok(crate::memory::MemoryRunOutcome::Committed)
            ));
            assert_eq!(network.inner.generated, 1);
            assert_eq!(network.inner.metadata, 0);
        } else if matches!(fault, RecoveryFault::Unknown) {
            assert!(matches!(
                outcome,
                Ok(crate::memory::MemoryRunOutcome::Blocked(_))
            ))
        } else {
            assert!(outcome.is_err())
        }
        let (execution,reserved,total):(String,Option<i64>,Option<i64>)=sqlx::query_as("SELECT e.id,e.reservation_total,u.total FROM resource_memory_recovery_executions s JOIN resource_executions e ON e.id=s.execution_id JOIN resource_effective_usage u ON u.execution_id=e.id").fetch_one(&store.resources().pool).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM memory_candidates WHERE execution_id=?"
            )
            .bind(&execution)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM memory_sources WHERE job_id=? AND kind='Staging'"
            )
            .bind(&job_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            i64::from(matches!(fault, RecoveryFault::Expired))
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            i64::from(matches!(fault, RecoveryFault::Expired))
        );
        let after = store.resources().world(&world).await.unwrap().unwrap();
        assert_eq!(
            after.consumed,
            before.consumed
                + if matches!(fault, RecoveryFault::WorldWrite) {
                    0
                } else {
                    total.unwrap_or(0)
                }
        );
        assert_eq!(reserved, None);
        assert_eq!(after.held, 0);
        let energy = store
            .resources()
            .resource_resident(&agents[0])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        if matches!(fault, RecoveryFault::WorldWrite) {
            assert_eq!((energy.raw(), energy.held()), (raw, 0));
            sqlx::query("DROP TRIGGER fail_recovery_world")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            store
                .resources()
                .recover_abandoned_execution(&execution)
                .await
                .unwrap();
            let repaired = store
                .resources()
                .resource_resident(&agents[0])
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap();
            assert_eq!((repaired.raw(), repaired.held()), (raw, 0));
        } else {
            assert_eq!((energy.raw(), energy.held()), (raw, 0));
        }
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT state FROM resource_memory_recovery_runs")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            "Finished"
        );
        assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    }
}

#[tokio::test]
async fn a_new_recovery_approval_postprocesses_only_known_work_and_never_adopts_an_unknown_candidate(
) {
    use crate::memory::MemoryRecoveryChoice;
    for fault in [RecoveryFault::Expired, RecoveryFault::Unknown] {
        let (store, signal, clock, jobs, agents, world) = fixture(20).await;
        crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
            &store, &agents[0], &world, &clock,
        )
        .await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            now,
        )
        .await;
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 1 },
                signal.permit(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let active = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now,
            )
            .await
            .unwrap()
            .grant
            .unwrap()
            .activate(&store, &clock, now)
            .await
            .unwrap();
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = watch::channel(false);
        let mut failed = FaultNetwork {
            inner: FakeNetwork {
                store: &store,
                clock,
                generated: 0,
                metadata: 0,
                reserved_before_first: 0,
                oversize_responses: 0,
                omit_first_usage: false,
                interruption: None,
            },
            fault,
            signal: signal.clone(),
        };
        let first = run_recovery_with_network(
            &store,
            &mut failed,
            active,
            &flight.permit(),
            receive.clone(),
        )
        .await;
        assert!(first.is_err() || matches!(first, Ok(crate::memory::MemoryRunOutcome::Blocked(_))));
        let first_id: String =
            sqlx::query_scalar("SELECT execution_id FROM resource_memory_recovery_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
        if matches!(fault, RecoveryFault::Expired) {
            // Model the state written by the old application when it rejected
            // a saved, settled candidate after the deadline.
            let pool = &store.resources().pool;
            sqlx::query("INSERT INTO resource_generation_timings(execution_id,timeout_ms,elapsed_ms) VALUES(?,500000,300001)")
                .bind(&first_id).execute(pool).await.unwrap();
            sqlx::query("UPDATE memory_attempts SET state='Rejected',failure='MemorySummaryValidationFailed' WHERE execution_id=?")
                .bind(&first_id).execute(pool).await.unwrap();
            sqlx::query(
                "UPDATE memory_steps SET status='ResultMissing' WHERE selected_execution_id=?",
            )
            .bind(&first_id)
            .execute(pool)
            .await
            .unwrap();
            sqlx::query("UPDATE memory_jobs SET status='ResultMissing',failure='MemorySummaryValidationFailed' WHERE id=?")
                .bind(&jobs[0]).execute(pool).await.unwrap();
        }
        let mut network = failed.inner;
        let now = network.clock.observed_reading().unwrap();
        if matches!(fault, RecoveryFault::Unknown) {
            crate::resource_stamina_retry::tests::confirm_connection_fixture(
                &store,
                signal.permit(),
                &network.clock,
                now,
            )
            .await;
        }
        let held = store.resources().world(&world).await.unwrap().unwrap().held;
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 1 },
                signal.permit(),
                &network.clock,
                now,
            )
            .await
            .unwrap();
        let active = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &network.clock,
                now,
            )
            .await
            .unwrap()
            .grant
            .unwrap()
            .activate(&store, &network.clock, now)
            .await
            .unwrap();
        let outcome =
            run_recovery_with_network(&store, &mut network, active, &flight.permit(), receive)
                .await
                .unwrap();
        assert!(matches!(
            outcome,
            crate::memory::MemoryRunOutcome::Committed
        ));
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            1
        );
        assert_eq!(
            store.resources().world(&world).await.unwrap().unwrap().held,
            held
        );
        assert_eq!(
            store
                .resources()
                .resource_resident(&agents[0])
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .held(),
            held
        );
        let accepted: String =
            sqlx::query_scalar("SELECT execution_id FROM memory_attempts WHERE state='Accepted'")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        if matches!(fault, RecoveryFault::Unknown) {
            assert_ne!(accepted, first_id);
        } else {
            assert_eq!(accepted, first_id);
        }
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM resource_memory_recovery_executions"
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            if matches!(fault, RecoveryFault::Unknown) {
                2
            } else {
                1
            }
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM resource_memory_recovery_runs WHERE state='Finished'"
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            2
        );
    }
}
#[cfg(windows)]
#[tokio::test]
#[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
async fn local_resource_tls_finite_recovery_reaches_head_commit_without_unlocking_normal_work() {
    use crate::{
        memory::MemoryRecoveryChoice,
        resource_gateway::{
            tests::{loopback::Loopback, LOCAL_TLS_LOCK},
            tls_fixture::FixedServer,
            ResourceGateway,
        },
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
        transport::{tls_contract::Certificates, TransportLimits},
    };
    let _local_tls = LOCAL_TLS_LOCK.lock().await;
    let certificates = Certificates::create_for_host("api.openai.com");
    let (store, signal, mut clock, jobs, agents, world) = fixture(20).await;
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let connection = store.catalog().await.unwrap().connections.remove(0);
    let route = RouteSnapshot::new(
        &connection.url,
        &["127.0.0.1:443".parse().unwrap()],
        "fixture",
        Some(1),
    )
    .unwrap();
    let service = RouteConsentService::new();
    let review = service
        .review(store.native_catalog(), &connection.id, 1, &route, 0)
        .await
        .unwrap();
    service
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            1,
        )
        .await
        .unwrap();
    crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
        &store, &agents[0], &world, &clock,
    )
    .await;
    let now = || {
        Ok(ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        })
    };
    crate::resource_stamina_retry::tests::confirm_connection_fixture(
        &store,
        signal.permit(),
        &clock,
        now().unwrap(),
    )
    .await;
    let prepared = store
        .prepare_resource_memory_recovery(
            &jobs[0],
            MemoryRecoveryChoice::Continue { max_steps: 2 },
            signal.permit(),
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    let active = store
        .approve_resource_memory_recovery(
            &uuid::Uuid::new_v4().to_string(),
            &prepared,
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap()
        .grant
        .unwrap()
        .activate(&store, &clock, now().unwrap())
        .await
        .unwrap();
    let mut server = FixedServer::memory_recovery_cycle(&certificates.directory);
    let mut gateway = ResourceGateway::new(
        &store,
        &Loopback,
        &Loopback,
        &now,
        TransportLimits {
            connect: std::time::Duration::from_secs(2),
            body_idle: std::time::Duration::from_secs(2),
            total: std::time::Duration::from_secs(5),
            max_body: 16384,
        },
    );
    gateway.test_root = Some(certificates.root());
    let (_cancel, receive) = watch::channel(false);
    let outcome = run_resource_memory_recovery(
        &store,
        &gateway,
        active,
        &signal.permit(),
        &mut clock,
        receive,
    )
    .await
    .unwrap();
    assert!(matches!(
        outcome,
        crate::memory::MemoryRunOutcome::Committed
    ));
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap()
            .revision,
        1
    );
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[1])
            .await
            .unwrap()
            .revision,
        0
    );
    assert_eq!(
        store.resources().world(&world).await.unwrap().unwrap().held,
        0
    );
    assert_eq!(
        store
            .resources()
            .resource_resident(&agents[0])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .held(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_metadata")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        4
    );
    assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert_eq!(
        ResourceLedger::normal_commit_guard_in(&mut tx, &world).await,
        Ok(())
    );
    tx.commit().await.unwrap();
    server.finish();
    drop(gateway);
    std::sync::Arc::try_unwrap(store)
        .ok()
        .unwrap()
        .close()
        .await;
}
#[tokio::test]
async fn finite_recovery_commits_only_its_approved_head_and_keeps_old_world_and_energy_unknown() {
    use crate::memory::MemoryRecoveryChoice;
    let (store, signal, clock, jobs, agents, world) = fixture(20).await;
    let old = crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
        &store, &agents[0], &world, &clock,
    )
    .await;
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    crate::resource_stamina_retry::tests::confirm_connection_fixture(
        &store,
        signal.permit(),
        &clock,
        now,
    )
    .await;
    let prepared = store
        .prepare_resource_memory_recovery(
            &jobs[0],
            MemoryRecoveryChoice::Continue { max_steps: 2 },
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    let active = store
        .approve_resource_memory_recovery(&uuid::Uuid::new_v4().to_string(), &prepared, &clock, now)
        .await
        .unwrap()
        .grant
        .unwrap()
        .activate(&store, &clock, now)
        .await
        .unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let mut network = FakeNetwork {
        store: &store,
        clock,
        generated: 0,
        metadata: 0,
        reserved_before_first: 0,
        oversize_responses: 0,
        omit_first_usage: false,
        interruption: None,
    };
    let outcome =
        run_recovery_with_network(&store, &mut network, active, &flight.permit(), receive)
            .await
            .unwrap();
    assert!(matches!(
        outcome,
        crate::memory::MemoryRunOutcome::Committed
    ));
    assert_eq!(network.generated, 1);
    let budget_counts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_memory_recovery_executions e
         JOIN resource_metadata_counts c ON c.generation_id=e.execution_id",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(budget_counts, 0);
    let head = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    assert_eq!((head.revision, head.compacted_through), (1, 1));
    assert_eq!(head.summary, "私は庭で静かに過ごした。");
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[1])
            .await
            .unwrap()
            .revision,
        0
    );
    assert_eq!(
        store
            .native_catalog()
            .memory_job(&jobs[1])
            .await
            .unwrap()
            .generation,
        1
    );
    assert_eq!(
        store.resources().world(&world).await.unwrap().unwrap().held,
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT held FROM resource_energy_account_state WHERE execution_id=?"
        )
        .bind(&old)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        0
    );
    assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT run_intent FROM checkpoint")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT state FROM resource_memory_recovery_runs")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        "Finished"
    );
}

#[tokio::test]
async fn finite_recovery_reaches_the_measurement_and_metadata_caps_without_refilling_or_sending() {
    use crate::memory::{MemoryCountPreparation, MemoryRecoveryChoice};
    let (store, signal, clock, jobs, _, _) = fixture(20).await;
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let prepared = store
        .prepare_resource_memory_recovery(
            &jobs[0],
            MemoryRecoveryChoice::Continue { max_steps: 1 },
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    assert_eq!(prepared.review().max_metadata_requests, 1025);
    let active = store
        .approve_resource_memory_recovery(&uuid::Uuid::new_v4().to_string(), &prepared, &clock, now)
        .await
        .unwrap()
        .grant
        .unwrap()
        .activate(&store, &clock, now)
        .await
        .unwrap();
    let job = store.native_catalog().memory_job(&jobs[0]).await.unwrap();
    let frontier = store
        .native_catalog()
        .memory_frontier(&jobs[0])
        .await
        .unwrap();
    let step = store
        .native_catalog()
        .plan_frontier_step(
            &uuid::Uuid::new_v4().to_string(),
            &jobs[0],
            job.generation,
            frontier.revision,
            0,
            frontier.nodes.len(),
            512,
        )
        .await
        .unwrap();
    let execution = uuid::Uuid::new_v4().to_string();
    active
        .start_attempt(&store, &step.id, &execution, &clock, now)
        .await
        .unwrap();
    for index in 0..1024 {
        let MemoryCountPreparation::Ready(draft) = active
            .prepare_meter(
                &store,
                &jobs[0],
                &format!("own bounded measurement {index}"),
            )
            .await
            .unwrap()
        else {
            panic!()
        };
        let count = store
            .resources()
            .prepare_metadata_count(
                &uuid::Uuid::new_v4().to_string(),
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        draft
            .recovery_binding()
            .unwrap()
            .link_count(&store, &count, &draft, &clock, now)
            .await
            .unwrap();
    }
    assert!(matches!(
        active
            .prepare_meter(&store, &jobs[0], "another bounded measurement")
            .await,
        Err(Error::GateClosed)
    ));
    let summary = active
        .prepare_summary_draft(&store, &jobs[0], &execution)
        .await
        .unwrap();
    let count = store
        .resources()
        .prepare_metadata_count(
            &uuid::Uuid::new_v4().to_string(),
            summary.generation_id(),
            summary.payload(),
            summary.identity(),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let binding = summary.recovery_binding().unwrap();
    binding
        .link_count(&store, &count, &summary, &clock, now)
        .await
        .unwrap();
    assert!(matches!(
        binding
            .link_count(&store, &count, &summary, &clock, now)
            .await,
        Err(Error::AlreadySent)
    ));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_metadata")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1025
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_recovery_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    active.finish(&store).await.unwrap();
    assert_eq!(
        binding.validate_count(&store, &summary, &clock, now).await,
        Err(Error::GateClosed)
    );
}

#[tokio::test]
async fn a_finite_generation_cap_preserves_partial_staging_without_an_extra_summary_or_head_commit()
{
    use crate::memory::{MemoryFailure, MemoryRecoveryChoice, MemoryRunOutcome};
    let (store, signal, clock, jobs, agents, world) = fixture(200).await;
    crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
        &store, &agents[0], &world, &clock,
    )
    .await;
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    crate::resource_stamina_retry::tests::confirm_connection_fixture(
        &store,
        signal.permit(),
        &clock,
        now,
    )
    .await;
    let prepared = store
        .prepare_resource_memory_recovery(
            &jobs[0],
            MemoryRecoveryChoice::Continue { max_steps: 1 },
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    let active = store
        .approve_resource_memory_recovery(&uuid::Uuid::new_v4().to_string(), &prepared, &clock, now)
        .await
        .unwrap()
        .grant
        .unwrap()
        .activate(&store, &clock, now)
        .await
        .unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_cancel, receive) = watch::channel(false);
    let mut network = FakeNetwork {
        store: &store,
        clock,
        generated: 0,
        metadata: 0,
        reserved_before_first: 0,
        oversize_responses: 0,
        omit_first_usage: false,
        interruption: None,
    };
    let result = run_recovery_with_network(&store, &mut network, active, &flight.permit(), receive)
        .await
        .unwrap();
    assert!(matches!(
        result,
        MemoryRunOutcome::Blocked(MemoryFailure::LimitReached)
    ));
    assert_eq!(network.generated, 1);
    let (count,reserved):(i64,i64)=sqlx::query_as("SELECT count(*),COALESCE(sum(e.reservation_total),0) FROM resource_memory_recovery_executions s JOIN resource_executions e ON e.id=s.execution_id").fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(count, 1);
    assert_eq!(reserved, 0);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM memory_sources WHERE job_id=? AND kind='Staging'"
        )
        .bind(&jobs[0])
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap()
            .revision,
        0
    );
    assert_eq!(
        store.resources().world(&world).await.unwrap().unwrap().held,
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT state FROM resource_memory_recovery_runs")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        "Finished"
    );
}

#[tokio::test]
async fn memory_recovery_guidance_distinguishes_continuing_from_replanning() {
    let (store, _, _, jobs, _, _) = fixture_mode(20, true).await;
    let job = &jobs[0];
    let recovery = || async {
        let snapshot = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        snapshot["memoryNotices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|notice| notice["jobId"] == job.as_str())
            .unwrap()["recovery"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let pool = &store.resources().pool;
    sqlx::query(
        "UPDATE memory_jobs SET status='ResultMissing',failure='MemoryProviderFailed' WHERE id=?",
    )
    .bind(job)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(recovery().await, "Incomplete");

    sqlx::query("UPDATE memory_jobs SET status='NoProgress',failure='MemoryNoProgress' WHERE id=?")
        .bind(job)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(recovery().await, "ReplanNeeded");

    sqlx::query("UPDATE memory_jobs SET context_json=json_set(context_json,'$.profile_revision',0) WHERE id=?")
        .bind(job)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(recovery().await, "SettingsChanged");
}
