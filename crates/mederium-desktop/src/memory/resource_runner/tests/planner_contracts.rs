//! G2 storage fixtures, not generated normal turns or paid-provider evidence.
use super::*;
use crate::memory::run_memory_job;

struct NoModelWork;
impl MemoryBackend for NoModelWork {
    async fn measure(&mut self, _: &MemoryJob, _: &str) -> Result<MemoryMeasured, MemoryWorkError> {
        panic!("this storage contract must not count or generate");
    }
    async fn fits(
        &mut self,
        _: &MemoryJob,
        _: &mederium_engine::inference::Request,
    ) -> Result<bool, MemoryWorkError> {
        panic!("this storage contract must not count or generate");
    }
    async fn generate(
        &mut self,
        _: &MemoryJob,
        _: &mederium_engine::inference::Request,
        _: MemoryAttempt,
    ) -> (MemoryAttempt, Result<String, MemoryWorkError>) {
        panic!("this storage contract must not count or generate");
    }
}

#[tokio::test]
async fn resident_capacity_selects_oldest_half_and_keeps_other_resident_private() {
    let (store, _, _, _, agents, _) =
        fixture_mode_on(Generation2Store::memory().await.unwrap(), 1, false).await;
    let world = store.catalog().await.unwrap().world.unwrap();
    store.save_world(world).await.unwrap();
    for number in 2..=100_i64 {
        let turn = format!("history-{number}");
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')")
            .bind(&turn).bind(number).execute(&store.resources().pool).await.unwrap();
        for (i, agent) in agents.iter().enumerate() {
            let event = format!("history-event-{number}-{i}");
            sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
                .bind(agent)
                .bind(&turn)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Self','SpeakingIntentDeclared',?)")
                .bind(&event).bind(&turn).bind(agent).bind(serde_json::json!({"wantsToSpeak":false,"reason":if i==0 {"私の静かな庭"}else{"OTHER-PRIVATE-SENTINEL"}}).to_string()).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(agent)
                .bind(&event)
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
    }
    for (agent, limit) in [(&agents[0], 100), (&agents[1], 120)] {
        crate::resource_binding::tests::set_test_short_capacity(&store, agent, limit).await;
        sqlx::query("INSERT INTO memory_turn_capacity SELECT agent_id,turn_id,'memory-utf8-v1',1 FROM experienced_turns WHERE agent_id=?")
            .bind(agent).execute(&store.resources().pool).await.unwrap();
    }
    assert!(store
        .begin_legacy_memory_job_fixture("under-capacity", &agents[1], false)
        .await
        .unwrap()
        .is_none());
    let job = store
        .begin_legacy_memory_job_fixture("selected-fifty", &agents[0], false)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            job.source_turn_count,
            job.compacted_through,
            job.expected_head_revision
        ),
        (50, 50, 0)
    );
    assert_eq!(job.sources.len(), 50);
    assert!(job
        .sources
        .iter()
        .all(|s| s.turn_number <= 50 && !s.text.contains("OTHER-PRIVATE-SENTINEL")));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM experienced_turns WHERE agent_id=?")
            .bind(&agents[0])
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        100
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM agent_experiences WHERE agent_id=?")
            .bind(&agents[0])
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        100
    );
    let head = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    assert_eq!(
        (head.revision, head.compacted_through, head.summary.as_str()),
        (0, 0, "")
    );
    let notices =
        serde_json::to_string(&store.native_catalog().memory_statuses().await.unwrap()).unwrap();
    assert!(!notices.contains("私の静かな庭") && !notices.contains("OTHER-PRIVATE-SENTINEL"));
    assert!(store
        .begin_legacy_memory_job_fixture("duplicate-job", &agents[0], false)
        .await
        .is_err());
}

#[tokio::test]
async fn threshold_defers_snapshot_but_pressure_can_capture_without_model_or_budget_work() {
    let (store, _, _, _, agents, world) =
        fixture_mode_on(Generation2Store::memory().await.unwrap(), 1, false).await;
    let before = store.resources().world(&world).await.unwrap().unwrap();
    let executions = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert!(store
        .begin_legacy_memory_job_fixture("below-threshold", &agents[0], false)
        .await
        .unwrap()
        .is_none());
    let job = store
        .begin_legacy_memory_job_fixture("early-pressure", &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.source_turn_count, 1);
    assert_eq!(
        job.measurement_key(),
        format!(
            "memory-meter-v1:OpenAIExactInputTokens:{}:{}:{}:summary-capacity-v1",
            job.context.profile_id.as_deref().unwrap(),
            job.context.profile_revision.unwrap(),
            job.context.contract_revision.unwrap()
        )
    );

    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        executions
    );
    let after = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (before.consumed, before.held));
}

#[tokio::test]
async fn stale_agent_or_place_fences_the_job_before_any_model_work_without_losing_sources() {
    for change_agent in [true, false] {
        let (store, _, _, _, agents, _) =
            fixture_mode_on(Generation2Store::memory().await.unwrap(), 1, false).await;
        let job = store
            .begin_legacy_memory_job_fixture("stale-job", &agents[0], true)
            .await
            .unwrap()
            .unwrap();
        let catalog = store.catalog().await.unwrap();
        if change_agent {
            let mut agent = catalog
                .agents
                .into_iter()
                .find(|a| a.id == agents[0])
                .unwrap();
            agent.name.push_str("新しい表示名");
            store.save_agent(agent).await.unwrap();
        } else {
            let mut place = catalog.place.unwrap();
            place.markdown.push_str("\n雨の庭。");
            store.save_place(place).await.unwrap();
        }
        assert!(matches!(
            run_memory_job(store.native_catalog(), &mut NoModelWork, &job.id).await,
            Err(Error::Conflict)
        ));
        let retained = store.native_catalog().memory_job(&job.id).await.unwrap();
        assert_eq!(retained.sources[0].text, job.sources[0].text);
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
    }
}

#[tokio::test]
async fn frontier_split_cas_and_prepared_attempt_cannot_be_overwritten() {
    let (store, _, _, _, agents, _) =
        fixture_mode_on(Generation2Store::memory().await.unwrap(), 3, false).await;
    let job = store
        .begin_legacy_memory_job_fixture("frontier-job", &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    let catalog = store.native_catalog();
    let initial = catalog.memory_frontier(&job.id).await.unwrap();
    catalog
        .split_memory_node(&job.id, job.generation, initial.revision, 0, None)
        .await
        .unwrap();
    assert!(matches!(
        catalog
            .split_memory_node(&job.id, job.generation, initial.revision, 0, None)
            .await,
        Err(Error::Conflict)
    ));
    let split = catalog.memory_frontier(&job.id).await.unwrap();
    assert_eq!(split.nodes.len(), initial.nodes.len() + 1);
    let step = catalog
        .plan_frontier_step(
            "frontier-step",
            &job.id,
            job.generation,
            split.revision,
            0,
            split.nodes.len(),
            128,
        )
        .await
        .unwrap();
    let execution = uuid::Uuid::new_v4().to_string();
    catalog
        .start_memory_attempt("frontier-command", &step.id, 0, &execution, None)
        .await
        .unwrap();
    assert!(matches!(
        catalog
            .split_memory_node(&job.id, job.generation, split.revision, 0, None)
            .await,
        Err(Error::Conflict)
    ));
    let same = catalog.memory_frontier(&job.id).await.unwrap();
    assert_eq!(same.revision, split.revision);
    assert!(same
        .nodes
        .iter()
        .map(|n| &n.range)
        .eq(split.nodes.iter().map(|n| &n.range)));
    assert_eq!(catalog.memory_head(&agents[0]).await.unwrap().revision, 0);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions WHERE id=?")
            .bind(execution)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn completed_turn_without_experience_does_not_start_memory_work() {
    let (store, _, _, _, agents, world) =
        fixture_mode_on(Generation2Store::memory().await.unwrap(), 1, false).await;
    let definition = store.catalog().await.unwrap().world.unwrap();
    store.save_world(definition).await.unwrap();
    sqlx::query("DELETE FROM agent_experiences WHERE agent_id=?")
        .bind(&agents[0])
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let before = store.resources().world(&world).await.unwrap().unwrap();
    let executions = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert!(store
        .begin_legacy_memory_job_fixture("empty-job", &agents[0], false)
        .await
        .unwrap()
        .is_none());
    let head = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    assert_eq!(
        (head.revision, head.compacted_through, head.summary.as_str()),
        (0, 0, "")
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        executions
    );
    let after = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (before.consumed, before.held));
}

#[tokio::test]
async fn oversized_persisted_sources_fail_before_loading_and_explicit_reevaluation_preserves_them()
{
    use crate::memory::MemoryRecoveryChoice;
    use mederium_domain::budget::ClockReading;
    let (store, signal, clock, _, agents, _) =
        fixture_mode_on(Generation2Store::memory().await.unwrap(), 1, false).await;
    let job = store
        .begin_legacy_memory_job_fixture("oversized-job", &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash) VALUES('oversized-source',?,65536,'Staging',0,CAST(zeroblob(67108865) AS TEXT),'corrupt-fixture')").bind(&job.id).execute(&store.resources().pool).await.unwrap();
    assert!(matches!(
        store.native_catalog().memory_job(&job.id).await,
        Err(Error::GateClosed)
    ));
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    assert!(matches!(
        store
            .prepare_resource_memory_recovery(
                &job.id,
                MemoryRecoveryChoice::Continue { max_steps: 1 },
                signal.permit(),
                &clock,
                now
            )
            .await,
        Err(Error::GateClosed)
    ));
    let prepared = store
        .prepare_resource_memory_recovery(
            &job.id,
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
    assert_ne!(approved.receipt.job_id, job.id);
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT status FROM memory_jobs WHERE id=?")
            .bind(&job.id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        "Superseded"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT length(CAST(text AS BLOB)) FROM memory_sources WHERE id='oversized-source'"
        )
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        67108865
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
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_executions WHERE purpose='Summary'"
        )
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        0
    );
}

#[test]
fn memory_options_accept_only_the_current_native_count_contract() {
    let valid = crate::memory::MemoryJobOptions {
        token_pressure: false,
        mode: "Native".into(),
        context_limit: 4096,
        target_tokens: 512,
        output_limit: 512,
        measurement_method: "OpenAIExactInputTokens".into(),
        max_depth: 16,
        max_steps: 128,
    };
    assert!(valid.validate().is_ok());
    for (mode, method) in [
        ("Mock", "MockScalars-v1"),
        ("Native", "UnverifiedUtf8Bytes"),
        ("Native", "MockScalars-v1"),
        ("Mock", "OpenAIExactInputTokens"),
    ] {
        let mut retired = valid.clone();
        retired.mode = mode.into();
        retired.measurement_method = method.into();
        assert_eq!(retired.validate(), Err(Error::InvalidInput));
    }
}

#[tokio::test]
async fn retired_mock_or_prompt_context_cannot_reenter_the_planner() {
    for legacy_mock in [true, false] {
        let (store, _, _, _, agents, _) =
            fixture_mode_on(Generation2Store::memory().await.unwrap(), 1, false).await;
        let job = store
            .begin_legacy_memory_job_fixture("foreign-context", &agents[0], true)
            .await
            .unwrap()
            .unwrap();
        let mut context = serde_json::to_value(&job.context).unwrap();
        context["prompt_revision"] = serde_json::json!("summary-v2");
        if legacy_mock {
            context["options"]["mode"] = serde_json::json!("Mock");
            context["options"]["measurementMethod"] = serde_json::json!("MockScalars-v1");
            sqlx::query("UPDATE inference_mode SET mode='Disabled'")
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        sqlx::query("UPDATE memory_jobs SET context_json=? WHERE id=?")
            .bind(context.to_string())
            .bind(&job.id)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            run_memory_job(store.native_catalog(), &mut NoModelWork, &job.id).await,
            Err(Error::Conflict)
        ));
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
    }
}

#[tokio::test]
async fn accepted_work_with_missing_frontier_is_preserved_but_never_silently_reconstructed() {
    let (store, signal, clock, _, agents, world) =
        fixture_mode_on(Generation2Store::memory().await.unwrap(), 2, false).await;
    let job = store
        .begin_legacy_memory_job_fixture("missing-frontier", &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    sqlx::query("CREATE TRIGGER preserve_frontier_head BEFORE UPDATE ON memory_heads BEGIN SELECT RAISE(ABORT,'owned missing frontier fixture'); END").execute(&store.resources().pool).await.unwrap();
    let flight = Arc::new(PermitSignal::new());
    flight.activate();
    let (_keep, receive) = watch::channel(false);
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
    assert!(matches!(
        run_with_network(
            &store,
            &mut network,
            std::slice::from_ref(&job.id),
            signal.permit(),
            &flight.permit(),
            receive
        )
        .await,
        Err(Error::Storage)
    ));
    assert_eq!(network.generated, 1);
    let before = store.resources().world(&world).await.unwrap().unwrap();
    let removed = sqlx::query("DELETE FROM memory_frontiers WHERE job_id=?")
        .bind(&job.id)
        .execute(&store.resources().pool)
        .await
        .unwrap()
        .rows_affected();
    assert_eq!(removed, 1);
    assert!(matches!(
        store.native_catalog().memory_frontier(&job.id).await,
        Err(Error::Conflict)
    ));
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
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM memory_steps WHERE job_id=? AND status='Accepted'"
        )
        .bind(&job.id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_candidates")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_frontiers WHERE job_id=?")
            .bind(&job.id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    let after = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (before.consumed, before.held));
}

#[tokio::test]
async fn context_pressure_uses_the_decision_wire_and_freezes_the_minimum_owned_prefix() {
    let (store, signal, _, _, agents, _) = fixture_mode(1, false).await;
    let agent = &agents[0];
    crate::resource_binding::tests::set_test_short_capacity(&store, agent, 16_000).await;
    sqlx::query("UPDATE memberships SET present=1 WHERE agent_id=?")
        .bind(agent)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    for (number, bytes) in [(2, 8000), (3, 8000), (4, 7000)] {
        let turn = format!("pressure-{number}");
        let event = format!("{turn}-experience");
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')")
            .bind(&turn).bind(number).execute(&store.resources().pool).await.unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
            .bind(agent)
            .bind(&turn)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Self','SpeakingIntentDeclared',?)")
            .bind(&event).bind(&turn).bind(agent).bind(serde_json::json!({"wantsToSpeak":false,"reason":"z".repeat(bytes)}).to_string()).execute(&store.resources().pool).await.unwrap();
        sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
            .bind(agent)
            .bind(&event)
            .execute(&store.resources().pool)
            .await
            .unwrap();
    }
    assert!(store
        .begin_legacy_memory_job_fixture("no-normal-job", agent, false)
        .await
        .unwrap()
        .is_none());
    let prep = store
        .prepare_turn(&uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let drafts = store
        .prepare_decision_drafts(&prep, signal.permit())
        .await
        .unwrap();
    let draft = drafts
        .iter()
        .find(|draft| draft.agent_id() == agent)
        .unwrap();
    let context = prep
        .contexts()
        .iter()
        .find(|context| &context.agent_id == agent)
        .unwrap();
    let boundaries = prep.decision_memory_boundaries(agent).unwrap();
    assert!(!draft.postpaid_context_fits().unwrap());
    let through = draft
        .pressure_compact_through(
            context,
            boundaries.turn_ends,
            boundaries.pending_publications,
        )
        .unwrap();
    assert_eq!(through, 3);
    let job = store
        .begin_memory_job_with_compaction("context-pressure", agent, true, Some(through))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((job.source_turn_count, job.compacted_through), (3, 3));
    assert_eq!(job.sources.last().unwrap().turn_number, 3);
    assert!(job.sources.iter().all(|source| source.turn_number <= 3));
    assert_eq!(job.context.capacity.as_ref().unwrap().short, 16000);
}
