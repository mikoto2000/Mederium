use super::*;
use crate::{
    dispatch_permit::PermitSignal,
    resource_ledger::{QuantityEvidenceSource, ResourceConnectionIssue},
    transport::{RequestEvidence, TransportError, TransportFailure},
};
use mederium_domain::{
    budget::ClockReading,
    resources::usage::{NormalizedUsage, Report, ReportedUsage},
};
use std::sync::Arc;

const READING: ClockReading = ClockReading {
    utc_ms: 1000,
    monotonic_ms: 0,
};

struct InterruptedDecision {
    store: Generation2Store,
    signal: Arc<PermitSignal>,
    clock: ResourceClockSession,
    turn: Box<ActiveTurn>,
    draft: NativeResourceDraft,
}

async fn interrupted_decision() -> InterruptedDecision {
    interrupted_decision_on(Generation2Store::memory().await.unwrap()).await
}

async fn interrupted_decision_on(store: Generation2Store) -> InterruptedDecision {
    initial_transport_failure(store, RequestEvidence::Unknown).await
}

async fn initial_transport_failure(
    store: Generation2Store,
    evidence: RequestEvidence,
) -> InterruptedDecision {
    let (store, signal, clock) = crate::resource_binding::tests::assessed_fixture_on(store).await;
    let ledger = store.resources();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(&ledger.pool)
        .await
        .unwrap();
    let preparation = store
        .prepare_turn(&uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let draft = store
        .prepare_decision_drafts(&preparation, signal.permit())
        .await
        .unwrap()
        .pop()
        .unwrap();
    let TurnStart::Active(turn) = store
        .begin_turn(
            preparation,
            vec![draft.postpaid_turn_request().unwrap()],
            &clock,
            READING.utc_ms,
        )
        .await
        .unwrap()
    else {
        panic!("expected an active turn")
    };
    let reserved = &turn.requests()[0];
    ledger
        .record_send_intent(reserved, &clock, READING.utc_ms)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(reserved, draft.identity(), &clock, READING.utc_ms)
        .await
        .unwrap();
    ledger
        .record_transport_failure(
            &claim,
            &TransportError {
                kind: TransportFailure::TotalTimeout,
                evidence,
            },
        )
        .await
        .unwrap();
    ledger
        .quarantine_generation(reserved, ResourceConnectionIssue::Transport)
        .await
        .unwrap();
    InterruptedDecision {
        store,
        signal,
        clock,
        turn,
        draft,
    }
}

#[tokio::test]
async fn a_retry_link_cannot_authorize_an_unrelated_hold_and_restart_closes_its_slot() {
    let InterruptedDecision {
        store,
        clock,
        turn,
        draft,
        ..
    } = interrupted_decision().await;
    let ledger = store.resources();
    let original = draft.generation_id().to_owned();
    let connection = draft.identity().facts().connection_id.clone();
    assert_eq!(draft.validate_source(&store).await, Err(Error::GateClosed));
    let retry = store
        .register_turn_retry(&turn, draft, &clock, READING.utc_ms)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(retry.draft.generation_id(), original);
    retry.draft.validate_dispatch_source(&store).await.unwrap();
    assert!(
        ledger
            .resource_connection_hold(&connection)
            .await
            .unwrap()
            .unwrap()
            .active
    );

    sqlx::query(
        "INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason)
                 VALUES(?,'Generation',?,'SecurityRejected')",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&connection)
    .execute(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(
        retry.draft.validate_dispatch_source(&store).await,
        Err(Error::GateClosed)
    );
    store
        .recover_runtime(StartupLifecycle::Product)
        .await
        .unwrap();
    let (outcome, lifecycle): (String, String) = sqlx::query_as(
        "SELECT t.outcome,c.lifecycle FROM simulation_turns t CROSS JOIN checkpoint c WHERE t.id=?",
    )
    .bind(turn.turn_id())
    .fetch_one(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(
        (outcome.as_str(), lifecycle.as_str()),
        ("interrupted", "Paused")
    );
    let id = retry.draft.generation_id();
    assert!(
        !ledger
            .execution(id)
            .await
            .unwrap()
            .unwrap()
            .has_dispatch_claim
    );
    assert!(ledger.usage_history(id).await.unwrap().is_empty());
    assert_eq!(
        ledger.usage_history(&original).await.unwrap()[0].total,
        None
    );
    let links: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_turn_retries WHERE original_execution_id=? AND execution_id=?")
        .bind(original).bind(id).fetch_one(&ledger.pool).await.unwrap();
    assert_eq!(links, 1);
}

#[tokio::test]
async fn retry_claim_rechecks_stop_sending_consent_connection_and_model_after_intent() {
    for change in [
        "UPDATE checkpoint SET lifecycle='Paused',run_intent=0",
        "UPDATE inference_mode SET mode='Disabled',revision=revision+1",
        "UPDATE connections SET revision=revision+1,data=json_set(data,'$.revision',revision+1)",
        "UPDATE model_profiles SET revision=revision+1,data=json_set(data,'$.revision',revision+1)",
        // Issue #340: a spent world cap is no longer a send gate.
        "",
    ] {
        let InterruptedDecision {
            store,
            signal,
            clock,
            turn,
            draft,
        } = interrupted_decision().await;
        let ledger = store.resources();
        let retry = store
            .register_turn_retry(&turn, draft, &clock, READING.utc_ms)
            .await
            .unwrap()
            .unwrap();
        ledger
            .record_send_intent(&retry.reservation, &clock, READING.utc_ms)
            .await
            .unwrap();
        if change.is_empty() {
            signal.invalidate();
        } else {
            sqlx::query(change).execute(&ledger.pool).await.unwrap();
        }
        let attempt = ledger
            .claim_dispatch_checked(
                &retry.reservation,
                retry.draft.identity(),
                &clock,
                READING.utc_ms,
                Some((&store, &retry.draft)),
            )
            .await;
        assert!(attempt.is_err(), "{change}");
        assert!(
            !ledger
                .execution(retry.draft.generation_id())
                .await
                .unwrap()
                .unwrap()
                .has_dispatch_claim
        );
    }
}

#[tokio::test]
async fn retry_rechecks_known_unsettled_usage_and_preserves_late_accounting_by_execution() {
    let InterruptedDecision {
        store,
        clock,
        turn,
        draft,
        ..
    } = interrupted_decision().await;
    let ledger = store.resources();
    let original = draft.generation_id().to_owned();
    let retry = store
        .register_turn_retry(&turn, draft, &clock, READING.utc_ms)
        .await
        .unwrap()
        .unwrap();
    ledger
        .record_send_intent(&retry.reservation, &clock, READING.utc_ms)
        .await
        .unwrap();
    let usage = NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(8), Some(2), None, None, Some(10)).unwrap()),
        None,
        None,
    )
    .unwrap();
    let review = ledger
        .prepare_usage_review(
            &original,
            usage,
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            READING,
        )
        .await
        .unwrap();
    let approval = uuid::Uuid::new_v4().to_string();
    let receipt = ledger
        .approve_usage_review(&approval, &review.review_id, &clock, READING)
        .await
        .unwrap();
    assert_eq!(receipt.execution_id, original);
    let result = ledger
        .claim_dispatch_checked(
            &retry.reservation,
            retry.draft.identity(),
            &clock,
            READING.utc_ms,
            Some((&store, &retry.draft)),
        )
        .await;
    assert!(matches!(result, Err(Error::AccountingReviewRequired)));
    let before = ledger
        .world(turn.scope.world_id.as_str())
        .await
        .unwrap()
        .unwrap()
        .consumed;
    for _ in 0..2 {
        ledger.settle_world(&original).await.unwrap();
        ledger.settle_energy(&original).await.unwrap();
        assert_eq!(
            ledger
                .approve_usage_review(&approval, &review.review_id, &clock, READING)
                .await
                .unwrap(),
            receipt
        );
    }
    assert_eq!(
        ledger
            .world(turn.scope.world_id.as_str())
            .await
            .unwrap()
            .unwrap()
            .consumed,
        before + 10
    );
    let usage = ledger.usage_history(&original).await.unwrap();
    assert_eq!(
        usage.iter().map(|v| v.total).collect::<Vec<_>>(),
        vec![None, Some(10)]
    );
    let retry_id = retry.draft.generation_id();
    assert!(ledger.usage_history(retry_id).await.unwrap().is_empty());
    assert!(
        !ledger
            .execution(retry_id)
            .await
            .unwrap()
            .unwrap()
            .has_dispatch_claim
    );
}

#[tokio::test]
async fn successful_retry_allows_the_next_turn_and_explicit_start_after_restart() {
    use crate::resource_driver::ResourceDriver;
    use crate::resource_ledger::{CommunicationFact, NativeOutcome, ResourceUsage, ResultFact};

    let root =
        std::env::temp_dir().join(format!("mederium-retry-restart-{}", uuid::Uuid::new_v4()));
    let InterruptedDecision {
        store,
        signal,
        clock,
        mut turn,
        draft,
    } = interrupted_decision_on(Generation2Store::open(&root).await.unwrap()).await;
    let ledger = store.resources();
    let original = draft.generation_id().to_owned();
    let connection = draft.identity().facts().connection_id.clone();
    let agent = draft.agent_id().to_owned();
    let retry = store
        .register_turn_retry(&turn, draft, &clock, READING.utc_ms)
        .await
        .unwrap()
        .unwrap();
    ledger
        .record_send_intent(&retry.reservation, &clock, READING.utc_ms)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch_checked(
            &retry.reservation,
            retry.draft.identity(),
            &clock,
            READING.utc_ms,
            Some((&store, &retry.draft)),
        )
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    let usage = NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(8), Some(2), None, None, Some(10)).unwrap()),
        None,
        None,
    )
    .unwrap();
    ledger
        .record_outcome(
            &claim,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: ResourceUsage::Normalized(usage),
            },
        )
        .await
        .unwrap();
    // A valid response alone gives no release before its known usage is settled.
    assert_eq!(
        store
            .release_turn_retry_issue(&turn, &retry.draft, || true)
            .await,
        Err(Error::AccountingReviewRequired),
    );
    ledger
        .settle_world(retry.draft.generation_id())
        .await
        .unwrap();
    ledger
        .settle_energy(retry.draft.generation_id())
        .await
        .unwrap();
    store
        .release_turn_retry_issue(&turn, &retry.draft, || true)
        .await
        .unwrap();

    let decision = retry.draft.parse_decision(
        r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":null,"activityKind":null}"#,
    ).unwrap();
    let energy = ledger
        .resource_resident(&agent)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    turn.machine_mut()
        .record_decision(&agent, Ok(decision), energy, true)
        .unwrap();
    turn.machine_mut().arbitrate(0).unwrap();
    assert_eq!(
        store
            .commit_turn_checked(&mut turn, || true)
            .await
            .unwrap()
            .outcome,
        "silent"
    );
    let next = store
        .prepare_turn(&uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    assert_eq!(
        store
            .prepare_decision_drafts(&next, signal.permit())
            .await
            .unwrap()
            .len(),
        1
    );
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    store.close().await;

    struct FixtureTime;
    impl mederium_engine::Clock for FixtureTime {
        fn monotonic_millis(&self) -> u64 {
            READING.monotonic_ms
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(READING.utc_ms / 1000)
        }
    }
    struct NoDraw;
    impl mederium_engine::RandomSource for NoDraw {
        fn next_u64(&mut self) -> Result<u64, Error> {
            panic!("no lottery during startup")
        }
    }

    let reopened = Arc::new(Generation2Store::open(&root).await.unwrap());
    let ledger = reopened.resources();
    assert_eq!(reopened.lifecycle().await.unwrap(), "Paused");
    assert_eq!(
        ledger.usage_history(&original).await.unwrap()[0].total,
        None
    );
    assert!(
        !ledger
            .resource_connection_hold(&connection)
            .await
            .unwrap()
            .unwrap()
            .active
    );
    let new_signal = Arc::new(PermitSignal::new());
    new_signal.activate();
    let driver = ResourceDriver::new(reopened.clone(), FixtureTime, NoDraw)
        .await
        .unwrap();
    driver.start_fixture(new_signal.permit()).await.unwrap();
    let subsequent = reopened
        .prepare_turn(&uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    assert_eq!(
        reopened
            .prepare_decision_drafts(&subsequent, new_signal.permit())
            .await
            .unwrap()
            .len(),
        1
    );
    let after_start: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(after_start, claims);
    drop(driver);
    Arc::try_unwrap(reopened).ok().unwrap().close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn a_retry_cannot_survive_a_new_run_or_follow_the_selection_to_b() {
    use crate::{
        catalog::{PlaceDto, WorldDto},
        resident_transfer::DestinationGuard,
    };
    let root = std::env::temp_dir().join(format!(
        "mederium-retry-across-scopes-{}",
        uuid::Uuid::new_v4()
    ));
    let InterruptedDecision {
        store,
        clock,
        mut turn,
        draft,
        ..
    } = interrupted_decision_on(Generation2Store::open(&root).await.unwrap()).await;
    let original = draft.generation_id().to_owned();
    let world_a = turn.scope.world_id.as_str();
    let place_a = turn.scope.place_id.as_str();
    let retry = store
        .register_turn_retry(&turn, draft, &clock, READING.utc_ms)
        .await
        .unwrap()
        .unwrap();
    let retry_id = retry.draft.generation_id().to_owned();
    assert_ne!(retry_id, original);
    let ledger = store.resources();
    ledger
        .record_send_intent(&retry.reservation, &clock, READING.utc_ms)
        .await
        .unwrap();
    retry.draft.validate_dispatch_source(&store).await.unwrap();
    let world_of_retry: String =
        sqlx::query_scalar("SELECT world_id FROM resource_executions WHERE id=?")
            .bind(&retry_id)
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(world_of_retry, world_a);

    sqlx::query(
        "INSERT INTO observation_runtime_details(place_id,run_generation) VALUES(?,1)
        ON CONFLICT(place_id) DO UPDATE SET run_generation=run_generation+1",
    )
    .bind(place_a)
    .execute(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(
        retry.draft.validate_dispatch_source(&store).await,
        Err(Error::StaleBudgetSnapshot)
    );
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&ledger.pool)
        .await
        .unwrap();
    assert!(retry.draft.validate_dispatch_source(&store).await.is_err());

    let b = WorldDto {
        id: uuid::Uuid::new_v4().to_string(),
        revision: 0,
        name: "世界B".into(),
        markdown: "世界B".into(),
        interval_seconds: 180,
    };
    let place_b = PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: b.id.clone(),
        revision: 0,
        name: "場B".into(),
        markdown: "場B".into(),
    };
    assert_eq!(
        store
            .create_observation_world(b.clone(), place_b.clone(), || Ok(()))
            .await,
        Err(Error::Conflict)
    );
    turn.machine_mut().interrupt_unpublished();
    assert_eq!(
        store
            .commit_turn_checked(&mut turn, || false)
            .await
            .unwrap()
            .outcome,
        "interrupted"
    );
    store
        .create_observation_world(b.clone(), place_b.clone(), || Ok(()))
        .await
        .unwrap();
    store
        .select_observation_scope(
            &DestinationGuard {
                world_id: b.id.clone(),
                world_revision: 1,
                place_id: place_b.id,
                place_revision: 1,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(ledger
        .claim_dispatch_checked(
            &retry.reservation,
            retry.draft.identity(),
            &clock,
            READING.utc_ms,
            Some((&store, &retry.draft))
        )
        .await
        .is_err());
    assert_eq!(
        ledger.usage_history(&original).await.unwrap()[0].total,
        None
    );
    assert!(ledger.usage_history(&retry_id).await.unwrap().is_empty());
    store.close().await;

    let reopened = Generation2Store::open(&root).await.unwrap();
    assert_eq!(reopened.catalog().await.unwrap().world.unwrap().id, b.id);
    assert_eq!(reopened.lifecycle().await.unwrap(), "Stopped");
    assert!(retry
        .draft
        .validate_dispatch_source(&reopened)
        .await
        .is_err());
    let ledger = reopened.resources();
    assert_eq!(
        ledger.usage_history(&original).await.unwrap()[0].total,
        None
    );
    assert!(
        !ledger
            .execution(&retry_id)
            .await
            .unwrap()
            .unwrap()
            .has_dispatch_claim
    );
    let b_requests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resource_executions WHERE world_id=?")
            .bind(b.id)
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(b_requests, 0);
    reopened.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn committed_purge_preserves_retry_audit_under_original_owners() {
    use crate::{
        catalog::{AgentDto, PlaceDto, WorldDto},
        resource_ledger::WorldConfiguration,
    };
    use mederium_domain::resources::world::{Cycle, Policy};
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let a = store.catalog().await.unwrap();
    let a_world = a.world.unwrap();
    let a_place = a.place.unwrap();
    let a_agent = &a.agents[0];
    let b_world = WorldDto {
        id: uuid::Uuid::new_v4().to_string(),
        revision: 0,
        name: "世界B".into(),
        markdown: "世界B".into(),
        interval_seconds: 180,
    };
    let b_place = PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: b_world.id.clone(),
        revision: 0,
        name: "場B".into(),
        markdown: "場B".into(),
    };
    let ledger = store.resources();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&ledger.pool)
        .await
        .unwrap();
    store
        .create_observation_world(b_world.clone(), b_place.clone(), || Ok(()))
        .await
        .unwrap();
    let b_agent = AgentDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: b_world.id.clone(),
        revision: 0,
        name: "本人B".into(),
        markdown: "本人B".into(),
        model_profile_id: None,
        icon_data_url: None,
    };
    let mut tx = ledger.pool.begin().await.unwrap();
    crate::catalog::write_record(&mut tx, crate::catalog::Table::Agent, &b_agent)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    ledger
        .configure(
            &uuid::Uuid::new_v4().to_string(),
            &b_world.id,
            0,
            WorldConfiguration {
                policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            READING.utc_ms,
        )
        .await
        .unwrap();
    let connection = &a.connections[0].id;
    let seed = |label: &'static str, w: String, p: String, agent: String, number: i64| {
        let pool = &ledger.pool;
        async move {
            let original = format!("{label}-original");
            let retry = format!("{label}-retry");
            let turn = format!("{label}-turn");
            sqlx::query("INSERT INTO simulation_turns VALUES(?,?,json_object('worldId',?,'placeId',?),'[]','silent',NULL)")
                .bind(&turn).bind(number).bind(&w).bind(&p).execute(pool).await.unwrap();
            for id in [&original, &retry] {
                sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,
                        turn_id,purpose,configuration_revision,identity,created_ms)
                    SELECT ?,?,world_id,current_period,'World',?,?,'Decision',revision,
                        json_object('connectionId',?),1 FROM world_token_settings WHERE world_id=?")
                    .bind(id).bind(&turn).bind(&agent).bind(&turn).bind(connection).bind(&w).execute(pool).await.unwrap();
                sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'World')")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO resource_send_intents VALUES(?,1)")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO resource_dispatch_claims VALUES(?,1,0,1000)")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO resource_header_facts VALUES(?,200)")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Response')")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Known',7,'{}')")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO resource_account_receipts VALUES(?,'World',7,7,0,0)")
                    .bind(id)
                    .execute(pool)
                    .await
                    .unwrap();
            }
            sqlx::query("INSERT INTO generation2_turn_executions VALUES(?,?,?,'Decision')")
                .bind(&original)
                .bind(turn)
                .bind(agent)
                .execute(pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO resource_turn_retries VALUES(?,?,'Transport')")
                .bind(&original)
                .bind(&retry)
                .execute(pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason)
                VALUES(?,'Generation',?,'Transport')",
            )
            .bind(&original)
            .bind(connection)
            .execute(pool)
            .await
            .unwrap();
            sqlx::query("INSERT INTO resource_turn_retry_releases VALUES(?,?)")
                .bind(original)
                .bind(retry)
                .execute(pool)
                .await
                .unwrap();
        }
    };
    seed("a", a_world.id.clone(), a_place.id, a_agent.id.clone(), 1).await;
    seed("b", b_world.id.clone(), b_place.id, b_agent.id, 2).await;
    store
        .delete_world(&a_world.id, a_world.revision, || Ok(()))
        .await
        .unwrap();

    let links: Vec<(String, String)> =
        sqlx::query_as("SELECT original_execution_id,execution_id FROM resource_turn_retries ORDER BY original_execution_id")
            .fetch_all(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(
        links,
        [
            ("a-original".into(), "a-retry".into()),
            ("b-original".into(), "b-retry".into()),
        ]
    );
    let preserved: (i64,i64,i64) = sqlx::query_as("SELECT
        (SELECT count(*) FROM resource_turn_retry_releases WHERE original_execution_id IN ('a-original','b-original')),
        (SELECT count(*) FROM resource_connection_issues WHERE source_id IN ('a-original','b-original')),
        (SELECT sum(target) FROM resource_account_versions WHERE execution_id IN ('a-original','a-retry','b-original','b-retry'))")
        .fetch_one(&ledger.pool).await.unwrap();
    assert_eq!(preserved, (2, 2, 28));
    assert_eq!(ledger.world(&b_world.id).await.unwrap().unwrap().held, 0);
}

#[tokio::test]
async fn observation_resolves_only_the_proven_unsent_issues_in_its_chain() {
    use crate::resource_ledger::{CommunicationFact, NativeOutcome, ResourceUsage, ResultFact};

    let InterruptedDecision {
        store,
        clock,
        mut turn,
        mut draft,
        ..
    } = initial_transport_failure(
        Generation2Store::memory().await.unwrap(),
        RequestEvidence::NotDispatched,
    )
    .await;
    let ledger = store.resources();
    let connection = draft.identity().facts().connection_id.clone();
    let root = draft.generation_id().to_owned();
    let agent = draft.agent_id().to_owned();
    for ordinal in 1..=3 {
        assert!(
            store
                .observation_retry_evidence(&turn, draft.generation_id())
                .await
                .unwrap()
                == ObservationRetryEvidence::Eligible
        );
        let retry = store
            .register_observation_retry(
                &turn,
                &root,
                draft,
                ordinal,
                &clock,
                READING.utc_ms,
                || true,
            )
            .await
            .unwrap();
        if ordinal == 1 {
            let mut tx = ledger.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
            sqlx::query(
                "INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason)
                 VALUES(?,'Generation',?,'SecurityRejected')",
            )
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(&connection)
            .execute(&mut *tx)
            .await
            .unwrap();
            assert_eq!(
                retry
                    .draft
                    .validate_dispatch_source_in(&store, &mut tx)
                    .await,
                Err(Error::GateClosed),
            );
            tx.rollback().await.unwrap();
        }
        ledger
            .record_send_intent(&retry.reservation, &clock, READING.utc_ms)
            .await
            .unwrap();
        let claim = ledger
            .claim_dispatch_checked(
                &retry.reservation,
                retry.draft.identity(),
                &clock,
                READING.utc_ms,
                Some((&store, &retry.draft)),
            )
            .await
            .unwrap();
        draft = retry.draft;
        if ordinal < 3 {
            ledger
                .record_transport_failure(
                    &claim,
                    &TransportError {
                        kind: TransportFailure::TotalTimeout,
                        evidence: RequestEvidence::NotDispatched,
                    },
                )
                .await
                .unwrap();
            ledger
                .quarantine_generation(&retry.reservation, ResourceConnectionIssue::Transport)
                .await
                .unwrap();
            assert!(ledger
                .usage_history(draft.generation_id())
                .await
                .unwrap()
                .is_empty());
        } else {
            ledger.record_headers(&claim, 200).await.unwrap();
            let usage = NormalizedUsage::resolve(
                Report::Valid(ReportedUsage::new(Some(8), Some(2), None, None, Some(10)).unwrap()),
                None,
                None,
            )
            .unwrap();
            ledger
                .record_outcome(
                    &claim,
                    NativeOutcome {
                        communication: CommunicationFact::Response,
                        result: ResultFact::Valid,
                        usage: ResourceUsage::Normalized(usage),
                    },
                )
                .await
                .unwrap();
        }
    }
    assert!(
        ledger
            .resource_connection_hold(&connection)
            .await
            .unwrap()
            .unwrap()
            .active
    );
    assert_eq!(
        store
            .release_observation_retry_issues(&turn, &draft, || true)
            .await,
        Err(Error::AccountingReviewRequired)
    );
    ledger.settle_world(draft.generation_id()).await.unwrap();
    ledger.settle_energy(draft.generation_id()).await.unwrap();
    assert_eq!(
        store
            .release_observation_retry_issues(&turn, &draft, || false)
            .await,
        Err(Error::GateClosed)
    );
    store
        .release_observation_retry_issues(&turn, &draft, || true)
        .await
        .unwrap();
    let resolved: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_retry_issue_releases WHERE successful_execution_id=?",
    )
    .bind(draft.generation_id())
    .fetch_one(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(resolved, 3);
    assert!(
        !ledger
            .resource_connection_hold(&connection)
            .await
            .unwrap()
            .unwrap()
            .active
    );
    let decision = draft.parse_decision(
        r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":null,"activityKind":null}"#,
    ).unwrap();
    let energy = ledger
        .resource_resident(&agent)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    turn.machine_mut()
        .record_decision(&agent, Ok(decision), energy, true)
        .unwrap();
    turn.machine_mut().arbitrate(0).unwrap();
    let receipt = store.commit_turn_checked(&mut turn, || true).await.unwrap();
    assert_eq!(receipt.outcome, "silent");
    assert!(ledger.usage_history(&root).await.unwrap().is_empty());
    assert_eq!(
        ledger.usage_history(draft.generation_id()).await.unwrap()[0].total,
        Some(10)
    );
    let world = store.catalog().await.unwrap().world.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&ledger.pool)
        .await
        .unwrap();
    store
        .delete_world(&world.id, world.revision, || Ok(()))
        .await
        .unwrap();
    let chain_and_release_counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM observation_generation_retries),
                (SELECT count(*) FROM observation_retry_issue_releases WHERE successful_execution_id=?)",
    ).bind(draft.generation_id()).fetch_one(&ledger.pool).await.unwrap();
    assert_eq!(chain_and_release_counts, (3, 3));
    assert_eq!(
        ledger.usage_history(draft.generation_id()).await.unwrap()[0].total,
        Some(10)
    );
}
