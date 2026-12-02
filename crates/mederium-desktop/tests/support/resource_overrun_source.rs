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
const EXECUTION: &str = "77777777-7777-4777-8777-777777777777";

async fn fixture() -> (Generation2Store, ResourceClockSession) {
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
async fn revise(store: &Generation2Store, profile_revision: i64) {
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
