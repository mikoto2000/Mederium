use mederium_desktop::resource_ledger::{ResidentAssessmentState, ResourceLedger};
use mederium_domain::Error;
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const AGENT: &str = "33333333-3333-4333-8333-333333333333";
const EXEC: &str = "77777777-7777-4777-8777-777777777771";
use mederium_desktop::resource_ledger::{
    CommunicationFact, NativeRequestFacts, PreparedResourceRequest, RequestIdentity,
    ResourceClockSession, ResourceUsage, StaminaPreparation, TokenPurpose, WorldConfiguration,
};
use mederium_domain::{
    budget::ClockReading,
    resources::{
        usage::{BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound},
        world::{Cycle, Policy},
    },
};
fn identity() -> RequestIdentity {
    identity_with_revision(Some(1))
}
fn identity_with_revision(agent_revision: Option<i64>) -> RequestIdentity {
    RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: "55555555-5555-4555-8555-555555555555".into(),
        connection_name: "offline fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "fixture".into(),
        model_name: "offline fixture model".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision,
        memory_revision: None,
        prompt_version: "stamina-v1".into(),
        payload_sha256: "a".repeat(64),
        safety_sha256: "b".repeat(64),
    })
    .unwrap()
}
fn preparation(id: &str, rev: i64) -> StaminaPreparation {
    StaminaPreparation::from_native_snapshot(
        WORLD,
        1,
        rev,
        "長く歩ける",
        PreparedResourceRequest::from_native_snapshot(
            id,
            Some(AGENT),
            None,
            TokenPurpose::Stamina,
            ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            identity(),
        )
        .unwrap(),
    )
    .unwrap()
}
fn usage(total: Option<i64>) -> ResourceUsage {
    ResourceUsage::Normalized(
        NormalizedUsage::resolve(
            total
                .map(|n| {
                    Report::Valid(
                        ReportedUsage::new(Some(0), Some(n), None, None, Some(n)).unwrap(),
                    )
                })
                .unwrap_or(Report::Missing),
            None,
            None,
        )
        .unwrap(),
    )
}
async fn configured(ledger: &ResourceLedger) -> ResourceClockSession {
    ledger
        .configure(
            "22222222-2222-4222-8222-222222222222",
            WORLD,
            0,
            WorldConfiguration {
                policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    clock
}

#[tokio::test]
async fn assessment_is_durable_once_and_stamina_uses_only_world_tokens() {
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let clock = configured(&ledger).await;
    let reserved = ledger
        .begin_stamina(preparation(EXEC, 1), &clock, 1000)
        .await
        .unwrap();
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .state,
        ResidentAssessmentState::Evaluating
    );
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            usage(Some(7)),
            Some(r#"{"staminaLevel":4,"reason":"長く活動を続ける設定"}"#),
            &[],
        )
        .await
        .unwrap();
    let fixed = ledger.finish_stamina(EXEC).await.unwrap();
    assert_eq!(fixed.state, ResidentAssessmentState::Assessed);
    assert_eq!(fixed.energy.unwrap().capacity(), 120000);
    assert_eq!(fixed.energy.unwrap().raw(), 120000);
    assert_eq!(fixed.energy.unwrap().held(), 0);
    assert_eq!(
        ledger.finish_stamina(EXEC).await.unwrap().revision,
        fixed.revision
    );
    assert!(ledger
        .begin_stamina(
            preparation("77777777-7777-4777-8777-777777777772", fixed.revision),
            &clock,
            1000
        )
        .await
        .is_err());
    assert_eq!(ledger.settle_world(EXEC).await.unwrap().target, 7);
}

#[tokio::test]
async fn unknown_metering_keeps_world_hold_but_does_not_discard_a_valid_assessment() {
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let clock = configured(&ledger).await;
    let reserved = ledger
        .begin_stamina(preparation(EXEC, 1), &clock, 1000)
        .await
        .unwrap();
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            usage(None),
            Some(r#"{"staminaLevel":3,"reason":"標準の持続力"}"#),
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        ledger
            .finish_stamina(EXEC)
            .await
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        100000
    );
    assert!(matches!(
        ledger.settle_world(EXEC).await,
        Err(Error::AccountingReviewRequired)
    ));
}

#[tokio::test]
async fn bare_world_stamina_reservation_cannot_bypass_the_once_only_assessment_gate() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let clock = configured(&ledger).await;
    let request = PreparedResourceRequest::from_native_snapshot(
        EXEC,
        Some(AGENT),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap();
    let mut reserved = ledger
        .reserve_cohort(WORLD, 1, vec![request], &clock, 1000)
        .await
        .unwrap();
    let r = reserved.pop().unwrap();
    assert!(matches!(
        ledger.record_send_intent(&r, &clock, 1000).await,
        Err(Error::GateClosed)
    ));
}

#[tokio::test]
async fn invalid_result_keeps_actual_cost_and_requires_a_new_explicit_attempt() {
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let clock = configured(&ledger).await;
    let reserved = ledger
        .begin_stamina(preparation(EXEC, 1), &clock, 1000)
        .await
        .unwrap();
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            usage(Some(9)),
            Some(r#"{"staminaLevel":0,"reason":"bad"}"#),
            &[],
        )
        .await
        .unwrap();
    let failed = ledger.finish_stamina(EXEC).await.unwrap();
    assert_eq!(failed.state, ResidentAssessmentState::Pending);
    assert!(failed.energy.is_none());
    assert_eq!(ledger.settle_world(EXEC).await.unwrap().target, 9);
    assert!(ledger
        .begin_stamina(preparation(EXEC, failed.revision), &clock, 1000)
        .await
        .is_err());
    let new_id = "77777777-7777-4777-8777-777777777772";
    assert!(ledger
        .begin_stamina(preparation(new_id, failed.revision), &clock, 1000)
        .await
        .is_ok());
}

#[tokio::test]
async fn finalization_failure_and_restart_keep_the_candidate_and_never_refill_twice() {
    let path = std::env::temp_dir().join(format!("mederium-stamina-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let clock = configured(&ledger).await;
    let r = ledger
        .begin_stamina(preparation(EXEC, 1), &clock, 1000)
        .await
        .unwrap();
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let claim = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            usage(Some(7)),
            Some(r#"{"staminaLevel":4,"reason":"長く歩ける"}"#),
            &[],
        )
        .await
        .unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER fail_energy BEFORE INSERT ON resident_energy BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&pool).await.unwrap();
    assert!(ledger.finish_stamina(EXEC).await.is_err());
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .state,
        ResidentAssessmentState::Evaluating
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM resident_assessments")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::raw_sql("DROP TRIGGER fail_energy;")
        .execute(&pool)
        .await
        .unwrap();
    drop(ledger);
    let reopened = ResourceLedger::open(&path).await.unwrap();
    assert_eq!(
        reopened
            .finish_stamina(EXEC)
            .await
            .unwrap()
            .energy
            .unwrap()
            .capacity(),
        120000
    );
    sqlx::query("UPDATE resident_energy SET raw=100000 WHERE agent_id=?")
        .bind(AGENT)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        reopened
            .finish_stamina(EXEC)
            .await
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        100000
    );
    assert_eq!(
        reopened
            .register_resource_resident(WORLD, AGENT, "長く歩ける")
            .await
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        100000
    );
    assert!(
        sqlx::query("UPDATE resident_assessments SET capacity=140000")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("UPDATE resident_energy SET capacity=140000")
        .execute(&pool)
        .await
        .is_err());
    pool.close().await;
    drop(reopened);
    // The fixture path is unique and owned by this test; no user store is used.
    let _ = std::fs::remove_file(path);
}

async fn assess(ledger: &ResourceLedger, clock: &ResourceClockSession) {
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let r = ledger
        .begin_stamina(preparation(EXEC, 1), clock, 1000)
        .await
        .unwrap();
    ledger.record_send_intent(&r, clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &c,
            CommunicationFact::Response,
            usage(Some(0)),
            Some(r#"{"staminaLevel":3,"reason":"標準"}"#),
            &[],
        )
        .await
        .unwrap();
    ledger.finish_stamina(EXEC).await.unwrap();
    ledger.settle_world(EXEC).await.unwrap();
}
fn decision(id: &str, amount: i64) -> PreparedResourceRequest {
    PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        Some("44444444-4444-4444-8444-444444444444"),
        TokenPurpose::Decision,
        ReservationBound::new(0, amount, amount, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap()
}

#[tokio::test]
async fn activity_requires_assessment_and_reserves_both_accounts_atomically() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let clock = configured(&ledger).await;
    let x = "77777777-7777-4777-8777-777777777772";
    assert!(ledger
        .reserve_cohort(WORLD, 1, vec![decision(x, 40)], &clock, 1000)
        .await
        .is_err());
    assert!(ledger.execution(x).await.unwrap().is_none());
    assess(&ledger, &clock).await;
    let r = ledger
        .reserve_cohort(WORLD, 1, vec![decision(x, 40)], &clock, 1000)
        .await
        .unwrap()
        .pop()
        .unwrap();
    let energy = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((energy.raw(), energy.held()), (100000, 40));
    ledger.cancel_unclaimed(r.execution_id()).await.unwrap();
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .held(),
        0
    );
}

#[tokio::test]
async fn usage_is_settled_independently_for_world_and_energy_once() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let clock = configured(&ledger).await;
    assess(&ledger, &clock).await;
    let x = "77777777-7777-4777-8777-777777777772";
    let r = ledger
        .reserve_cohort(WORLD, 1, vec![decision(x, 40)], &clock, 1000)
        .await
        .unwrap()
        .pop()
        .unwrap();
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(
            &c,
            mederium_desktop::resource_ledger::NativeOutcome {
                communication: CommunicationFact::Response,
                result: mederium_desktop::resource_ledger::ResultFact::Invalid,
                usage: usage(Some(7)),
            },
        )
        .await
        .unwrap();
    ledger.settle_world(x).await.unwrap();
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .held(),
        40
    );
    let receipt = ledger.settle_energy(x).await.unwrap();
    assert_eq!(
        (
            receipt.target,
            receipt.delta,
            receipt.released,
            receipt.discarded_credit
        ),
        (7, 7, 40, 0)
    );
    assert_eq!(ledger.settle_energy(x).await.unwrap(), receipt);
    let e = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((e.raw(), e.held()), (99993, 0));
}

#[tokio::test]
async fn care_freezes_eligibility_and_applies_once_to_current_energy_at_the_boundary() {
    let path = std::env::temp_dir().join(format!("mederium-care-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let clock = configured(&ledger).await;
    assess(&ledger, &clock).await;
    let pending = "33333333-3333-4333-8333-333333333334";
    ledger
        .register_resource_resident(WORLD, pending, "")
        .await
        .unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=40000 WHERE agent_id=?")
        .bind(AGENT)
        .execute(&pool)
        .await
        .unwrap();
    let x = "77777777-7777-4777-8777-777777777772";
    let r = ledger
        .reserve_cohort(WORLD, 1, vec![decision(x, 40)], &clock, 1000)
        .await
        .unwrap()
        .pop()
        .unwrap();
    let command = "88888888-8888-4888-8888-888888888888";
    let accepted = ledger.accept_care(command, WORLD).await.unwrap();
    assert_eq!((accepted.eligible, accepted.excluded), (1, 1));
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        40000
    );
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(
            &c,
            mederium_desktop::resource_ledger::NativeOutcome {
                communication: CommunicationFact::Response,
                result: mederium_desktop::resource_ledger::ResultFact::Invalid,
                usage: usage(Some(7)),
            },
        )
        .await
        .unwrap();
    ledger.settle_world(x).await.unwrap();
    ledger.settle_energy(x).await.unwrap();
    let p = "77777777-7777-4777-8777-777777777773";
    let request = PreparedResourceRequest::from_native_snapshot(
        p,
        Some(pending),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 40, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap();
    let r = ledger
        .begin_stamina(
            StaminaPreparation::from_native_snapshot(WORLD, 1, 1, "", request).unwrap(),
            &clock,
            1000,
        )
        .await
        .unwrap();
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &c,
            CommunicationFact::Response,
            usage(Some(0)),
            Some(r#"{"staminaLevel":3,"reason":"標準"}"#),
            &[],
        )
        .await
        .unwrap();
    ledger.finish_stamina(p).await.unwrap();
    ledger.settle_world(p).await.unwrap();
    sqlx::query("UPDATE resident_energy SET raw=10000 WHERE agent_id=?")
        .bind(pending)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(ledger.accept_care(command, WORLD).await.unwrap(), accepted);
    sqlx::raw_sql("CREATE TRIGGER fail_care_receipt BEFORE INSERT ON care_completions BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&pool).await.unwrap();
    assert!(ledger.apply_care_at_boundary(command).await.is_err());
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        39993
    );
    sqlx::raw_sql("DROP TRIGGER fail_care_receipt;")
        .execute(&pool)
        .await
        .unwrap();
    let receipt = ledger.apply_care_at_boundary(command).await.unwrap();
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        64993
    );
    assert_eq!(
        ledger
            .resource_resident(pending)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        10000
    );
    assert_eq!(
        ledger.apply_care_at_boundary(command).await.unwrap(),
        receipt
    );
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        64993
    );
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn vigor_defaults_to_moderate_and_changes_do_not_grant_energy() {
    use mederium_domain::resources::recovery::Vigor;
    let ledger = ResourceLedger::memory().await.unwrap();
    assert_eq!(ledger.world_vigor(WORLD).await.unwrap(), Vigor::Moderate);
    let clock = configured(&ledger).await;
    assess(&ledger, &clock).await;
    for vigor in [Vigor::Calm, Vigor::Moderate, Vigor::Lively] {
        ledger.set_world_vigor(WORLD, vigor).await.unwrap();
        assert_eq!(ledger.world_vigor(WORLD).await.unwrap(), vigor);
        assert_eq!(
            ledger
                .resource_resident(AGENT)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            100000
        );
    }
}

#[tokio::test]
async fn a_failed_unknown_assessment_requires_a_finite_new_id_retry_and_retains_the_old_hold() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let clock = configured(&ledger).await;
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let r = ledger
        .begin_stamina(preparation(EXEC, 1), &clock, 1000)
        .await
        .unwrap();
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger
        .record_stamina_observation(&c, CommunicationFact::Interrupted, usage(None), None, &[])
        .await
        .unwrap();
    let failed = ledger.finish_stamina(EXEC).await.unwrap();
    assert_eq!(failed.state, ResidentAssessmentState::Pending);
    let id = "77777777-7777-4777-8777-777777777772";
    assert!(ledger
        .begin_stamina(preparation(id, failed.revision), &clock, 1000)
        .await
        .is_err());
    let request = PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 40, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap();
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let q = ledger
        .review_world_retry(EXEC, request, &clock, reading)
        .await
        .unwrap();
    let approved = ledger
        .approve_world_retry(
            "88888888-8888-4888-8888-888888888888",
            &q.review_id,
            &identity(),
            &clock,
            reading,
        )
        .await
        .unwrap()
        .request
        .unwrap();
    let r = ledger
        .attach_stamina_retry(approved, failed.revision, "長く歩ける", &clock, 1000)
        .await
        .unwrap();
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    assert!(ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .is_ok());
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 80);
    assert!(ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .is_none());
}

#[tokio::test]
async fn a_retry_without_the_native_resident_revision_cannot_bind_a_stamina_attempt() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let clock = configured(&ledger).await;
    ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    let r = ledger
        .begin_stamina(preparation(EXEC, 1), &clock, 1000)
        .await
        .unwrap();
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger
        .record_stamina_observation(&c, CommunicationFact::Interrupted, usage(None), None, &[])
        .await
        .unwrap();
    let failed = ledger.finish_stamina(EXEC).await.unwrap();
    assert_eq!(failed.state, ResidentAssessmentState::Pending);
    let id = "77777777-7777-4777-8777-777777777772";
    assert!(ledger
        .begin_stamina(preparation(id, failed.revision), &clock, 1000)
        .await
        .is_err());
    let request = PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 40, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity_with_revision(None),
    )
    .unwrap();
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let q = ledger
        .review_world_retry(EXEC, request, &clock, reading)
        .await
        .unwrap();
    let approved = ledger
        .approve_world_retry(
            "88888888-8888-4888-8888-888888888888",
            &q.review_id,
            &identity_with_revision(None),
            &clock,
            reading,
        )
        .await
        .unwrap()
        .request
        .unwrap();
    assert!(matches!(
        ledger
            .attach_stamina_retry(approved, failed.revision, "長く歩ける", &clock, 1000)
            .await,
        Err(Error::GateClosed)
    ));
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .state,
        ResidentAssessmentState::Pending
    );
    ledger.cancel_unclaimed(id).await.unwrap();
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 40);
}

#[tokio::test]
async fn pending_registration_needs_no_budget_and_never_changes_its_soul_or_owner() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let first = ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    assert_eq!(first.state, ResidentAssessmentState::Pending);
    assert_eq!(first.revision, 1);
    assert!(first.energy.is_none());
    let same = ledger
        .register_resource_resident(WORLD, AGENT, "長く歩ける")
        .await
        .unwrap();
    assert_eq!(same.revision, 1);
    assert!(matches!(
        ledger
            .register_resource_resident(WORLD, AGENT, "別の本文")
            .await,
        Err(Error::Conflict)
    ));
    assert!(matches!(
        ledger
            .register_resource_resident("22222222-2222-4222-8222-222222222222", AGENT, "長く歩ける")
            .await,
        Err(Error::Conflict)
    ));
    assert!(ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .is_none());
}
