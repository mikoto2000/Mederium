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
                evidence: RequestEvidence::Unknown,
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
        "UPDATE world_token_periods SET consumed=capacity",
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
    let before = ledger.world(&turn.world).await.unwrap().unwrap().consumed;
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
        ledger.world(&turn.world).await.unwrap().unwrap().consumed,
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
