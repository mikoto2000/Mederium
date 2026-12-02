//! Offline current-native accounting fixtures; no HTTP or C5 normal turns.
use crate::{
    generation2::Generation2Store,
    resource_ledger::{
        CommunicationFact, PreparedResourceRequest, ResourceClockSession, ResourceUsage,
        StaminaPreparation, TokenPurpose, WorldConfiguration,
    },
    resource_model::TokenModelSetting,
};
use mederium_domain::{
    budget::ClockReading,
    resources::{
        usage::{BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound},
        world::{Cycle, Policy},
    },
    Error,
};
pub(crate) const EXECUTION: &str = "77777777-7777-4777-8777-777777777777";

pub(crate) async fn fixture() -> (Generation2Store, ResourceClockSession) {
    fixture_with_peer(false).await
}
async fn fixture_with_peer(with_peer: bool) -> (Generation2Store, ResourceClockSession) {
    let (store, draft) = crate::resource_gateway::tests::fixture().await;
    let agent = store.catalog().await.unwrap().agents.remove(0);
    store
        .resources()
        .configure(
            "88888888-8888-4888-8888-888888888888",
            &agent.world_id,
            0,
            WorldConfiguration {
                policy: Policy::Uncapped,
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let mut clock = store.resources().clock_session().await.unwrap();
    store
        .resources()
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    let peer = if with_peer {
        let mut value = agent.clone();
        value.id = "33333333-3333-4333-8333-333333333334".into();
        value.revision = 0;
        store.save_agent(value.clone()).await.unwrap();
        let native = store
            .prepare_stamina_draft(&value.id, draft.signal().clone())
            .await
            .unwrap();
        Some((value, native))
    } else {
        None
    };
    let request = PreparedResourceRequest::from_native_snapshot(
        EXECUTION,
        Some(&agent.id),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        draft.identity().clone(),
    )
    .unwrap();
    let reserved = store
        .resources()
        .begin_stamina(
            StaminaPreparation::from_native_snapshot(
                &agent.world_id,
                1,
                1,
                &agent.markdown,
                request,
            )
            .unwrap(),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let peer = if let Some((agent, native)) = peer {
        let request = PreparedResourceRequest::from_native_snapshot(
            "77777777-7777-4777-8777-777777777778",
            Some(&agent.id),
            None,
            TokenPurpose::Stamina,
            ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            native.identity().clone(),
        )
        .unwrap();
        let reservation = store
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(
                    &agent.world_id,
                    1,
                    1,
                    &agent.markdown,
                    request,
                )
                .unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        Some((native, reservation))
    } else {
        None
    };
    store
        .resources()
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = store
        .resources()
        .claim_dispatch(&reserved, draft.identity(), &clock, 1000)
        .await
        .unwrap();
    if let Some((native, reservation)) = peer {
        store
            .resources()
            .record_send_intent(&reservation, &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .claim_dispatch(&reservation, native.identity(), &clock, 1000)
            .await
            .unwrap();
        // Claim exists, but no response/usage is known. Preserve its full hold.
    }
    store.resources().record_headers(&claim, 200).await.unwrap();
    let usage = ResourceUsage::Normalized(
        NormalizedUsage::resolve(
            Report::Valid(ReportedUsage::new(Some(1), Some(40), None, None, Some(41)).unwrap()),
            None,
            None,
        )
        .unwrap(),
    );
    store
        .resources()
        .record_stamina_observation(&claim, CommunicationFact::Response, usage, None, &[])
        .await
        .unwrap();
    store.resources().finish_stamina(EXECUTION).await.unwrap();
    store.resources().settle_world(EXECUTION).await.unwrap();
    store.resources().recover_connection_issues().await.unwrap();
    (store, clock)
}
pub(crate) async fn revise(store: &Generation2Store, profile_revision: i64) {
    let profile = store.catalog().await.unwrap().profiles.remove(0);
    store
        .save_token_model(
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
            TokenModelSetting {
                profile_id: profile.id,
                profile_revision,
                connection_revision: 1,
                revision: 1,
                model_name: "Corrected fixed model".into(),
                adapter: "OpenAIResponses".into(),
                input_method: "OpenAIExactInputTokens".into(),
                total_output_confirmed: true,
                evidence_source: "offline corrected contract".into(),
            },
        )
        .await
        .unwrap();
}
async fn correction(
    store: &Generation2Store,
) -> Result<crate::resource_overrun::OverrunCorrection, Error> {
    let mut tx = store.resources().pool.begin().await.unwrap();
    let value = crate::resource_overrun::source_in(&mut tx, EXECUTION).await;
    tx.rollback().await.unwrap();
    value
}
#[tokio::test]
async fn pending_stamina_overrun_uses_actual_new_contract_without_a_send_or_quarantine_release() {
    let (store, clock) = fixture().await;
    assert!(matches!(correction(&store).await, Err(Error::GateClosed)));
    revise(&store, 1).await;
    let source = correction(&store).await.unwrap();
    assert_eq!(source.connection_name, "bound connection");
    assert_eq!(source.model_name, "Corrected fixed model");
    assert_eq!(source.fingerprint.len(), 64);
    assert_eq!(source.identity.facts().contract_revision, 2);
    assert_eq!(source.bound.total(), 4096);
    assert_eq!(source.bound.evidence(), BoundEvidence::VerifiedEnvelope);
    let review = store
        .resources()
        .prepare_overrun_review(
            EXECUTION,
            &source.identity,
            source.bound,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    assert_eq!(review.actual, "41");
    assert_eq!(review.corrected_reservation, "4096");
    store
        .resources()
        .approve_overrun_review(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
            &review.review_id,
            &source.identity,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    assert_eq!(
        store
            .resources()
            .resource_resident(&catalog.agents[0].id)
            .await
            .unwrap()
            .unwrap()
            .state,
        crate::resource_ledger::ResidentAssessmentState::Pending
    );
    assert!(
        store
            .resources()
            .resource_connection_hold(&catalog.connections[0].id)
            .await
            .unwrap()
            .unwrap()
            .active
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}
#[tokio::test]
async fn another_fixed_model_cannot_acknowledge_the_old_execution() {
    let (store, _) = fixture().await;
    let mut profile = store.catalog().await.unwrap().profiles.remove(0);
    profile.model_id = "another-2026-01-01".into();
    store.save_profile(profile).await.unwrap();
    revise(&store, 2).await;
    assert!(matches!(correction(&store).await, Err(Error::GateClosed)));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[tokio::test]
async fn native_approval_revalidates_sources_and_receipt_failure_rolls_back_the_ack() {
    let (store, clock) = fixture().await;
    revise(&store, 1).await;
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let old = store
        .prepare_resource_overrun_review(EXECUTION, &clock, reading, || true)
        .await
        .unwrap();
    let profile = store.catalog().await.unwrap().profiles.remove(0);
    store
        .save_token_model(
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaae",
            TokenModelSetting {
                profile_id: profile.id,
                profile_revision: 1,
                connection_revision: 1,
                revision: 2,
                model_name: "Third confirmed contract".into(),
                adapter: "OpenAIResponses".into(),
                input_method: "OpenAIExactInputTokens".into(),
                total_output_confirmed: true,
                evidence_source: "offline next revision".into(),
            },
        )
        .await
        .unwrap();
    let command = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    assert_eq!(
        store
            .approve_resource_overrun_review(command, &old, &clock, reading, || true)
            .await,
        Err(Error::GateClosed)
    );
    let prepared = store
        .prepare_resource_overrun_review(EXECUTION, &clock, reading, || true)
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER fail_overrun_receipt BEFORE INSERT ON resource_commands WHEN NEW.operation='ApproveOverrun' BEGIN SELECT RAISE(ABORT,'owned fixture'); END").execute(&store.resources().pool).await.unwrap();
    assert_eq!(
        store
            .approve_resource_overrun_review(command, &prepared, &clock, reading, || true)
            .await,
        Err(Error::Storage)
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_commands WHERE id=?")
            .bind(command)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    sqlx::query("DROP TRIGGER fail_overrun_receipt")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let receipt = store
        .approve_resource_overrun_review(command, &prepared, &clock, reading, || true)
        .await
        .unwrap();
    assert_eq!(
        store
            .approve_resource_overrun_review(command, &prepared, &clock, reading, || true)
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(prepared.review().actual, "41");
    store.close().await;
}

#[tokio::test]
async fn final_operation_fence_and_a_restarted_clock_cannot_acknowledge_a_review() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (store, clock) = fixture().await;
    revise(&store, 1).await;
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let prepared = store
        .prepare_resource_overrun_review(EXECUTION, &clock, reading, || true)
        .await
        .unwrap();
    let command = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    let calls = AtomicUsize::new(0);
    assert_eq!(
        store
            .approve_resource_overrun_review(command, &prepared, &clock, reading, || calls
                .fetch_add(1, Ordering::SeqCst)
                == 0)
            .await,
        Err(Error::GateClosed)
    );
    assert!(calls.load(Ordering::SeqCst) >= 2);
    let restarted = store.resources().clock_session().await.unwrap();
    assert_eq!(
        store
            .approve_resource_overrun_review(command, &prepared, &restarted, reading, || true)
            .await,
        Err(Error::GateClosed)
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_commands WHERE id=?")
            .bind(command)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[tokio::test]
async fn native_review_keeps_an_unknown_peer_hold_and_refuses_to_create_a_quote() {
    let (store, clock) = fixture_with_peer(true).await;
    revise(&store, 1).await;
    let result = store
        .prepare_resource_overrun_review(
            EXECUTION,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
            || true,
        )
        .await;
    assert!(matches!(result, Err(Error::AccountingReviewRequired)));
    let world = store.catalog().await.unwrap().world.unwrap().id;
    let balance = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!((balance.consumed, balance.held), (41, 40));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_reviews")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[tokio::test]
async fn normal_projection_exposes_only_the_required_overrun_action_and_keeps_spent_tokens() {
    let (store, clock) = fixture().await;
    revise(&store, 1).await;
    let before = store.player_snapshot().await.unwrap();
    let row = before
        .accounting_executions
        .iter()
        .find(|row| row.execution_id == EXECUTION)
        .unwrap();
    assert!(row.overrun_review_required);
    assert_eq!(row.total.as_deref(), Some("41"));
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let prepared = store
        .prepare_resource_overrun_review(EXECUTION, &clock, reading, || true)
        .await
        .unwrap();
    store
        .approve_resource_overrun_review(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
            &prepared,
            &clock,
            reading,
            || true,
        )
        .await
        .unwrap();
    let after = store.player_snapshot().await.unwrap();
    let row = after
        .accounting_executions
        .iter()
        .find(|row| row.execution_id == EXECUTION)
        .unwrap();
    assert!(!row.overrun_review_required);
    assert_eq!(row.total.as_deref(), Some("41"));
    assert_eq!(row.held, "0");
    let encoded = serde_json::to_value(&row).unwrap();
    for private in [
        "identity",
        "payloadSha256",
        "safetySha256",
        "credentialRevision",
        "staminaLevel",
        "reason",
    ] {
        assert!(encoded.get(private).is_none(), "{private}");
    }
    store.close().await;
}

#[tokio::test]
async fn unresolved_peer_usage_is_shown_before_an_overrun_that_it_blocks() {
    let (store, _) = fixture_with_peer(true).await;
    let snapshot = store.player_snapshot().await.unwrap();
    assert_eq!(
        snapshot.accounting_executions[0].execution_id,
        "77777777-7777-4777-8777-777777777778"
    );
    assert_eq!(snapshot.accounting_executions[0].status, "Unknown");
    assert!(snapshot.accounting_executions[1].overrun_review_required);
    store.close().await;
}
