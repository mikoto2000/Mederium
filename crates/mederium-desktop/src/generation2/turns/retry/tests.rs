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
    let (store, signal, clock) = crate::resource_binding::tests::assessed_fixture().await;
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
    store.recover_runtime().await.unwrap();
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
