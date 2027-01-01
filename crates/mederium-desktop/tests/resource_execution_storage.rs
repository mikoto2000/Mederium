#[path = "support/world_retirement_migration.rs"]
mod world_retirement_migration;

use mederium_desktop::resource_ledger::{
    NativeRequestFacts, PreparedResourceRequest, RequestIdentity, ResourceClockSession,
    ResourceLedger, TokenPurpose, WorldConfiguration,
};
use mederium_domain::{
    budget::ClockReading,
    resources::{
        usage::{BoundEvidence, ReservationBound},
        world::{Cycle, Policy},
    },
    Error,
};
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const AGENT: &str = "33333333-3333-4333-8333-333333333333";
const TURN: &str = "44444444-4444-4444-8444-444444444444";
const X1: &str = "77777777-7777-4777-8777-777777777771";
const X2: &str = "77777777-7777-4777-8777-777777777772";
const X3: &str = "77777777-7777-4777-8777-777777777773";
const X4: &str = "77777777-7777-4777-8777-777777777774";
#[tokio::test]
async fn zero_energy_rolls_back_a_whole_cohort_and_care_preserves_unknown_usage() {
    let path = std::env::temp_dir().join(format!(
        "mederium-energy-cohort-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=0 WHERE agent_id=?")
        .bind(AGENT)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        ledger
            .reserve_cohort(
                WORLD,
                1,
                vec![
                    request(X1, 30),
                    purpose_request(X2, 40, TokenPurpose::Utterance)
                ],
                &clock,
                1000
            )
            .await,
        Err(Error::GateClosed)
    ));
    assert!(ledger.execution(X1).await.unwrap().is_none());
    assert!(ledger.execution(X2).await.unwrap().is_none());
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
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
    sqlx::query("UPDATE resident_energy SET raw=50 WHERE agent_id=?")
        .bind(AGENT)
        .execute(&pool)
        .await
        .unwrap();
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    assert!(ledger.settle_energy(X1).await.is_err());
    ledger.accept_care(X3, WORLD).await.unwrap();
    ledger.apply_care_at_boundary(X3).await.unwrap();
    let e = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((e.raw(), e.held()), (25050, 0));
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 1)], &clock, 1000)
        .await
        .unwrap();
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn legacy_postpaid_energy_clamps_at_zero_and_late_quantity_correction_preserves_history() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let path = std::env::temp_dir().join(format!(
        "mederium-legacy-energy-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let c = claim(&ledger, &clock, X1, 40).await;
    seed_legacy_energy_account(&pool, X1).await;
    ledger
        .record_outcome(&c, outcome(Some(100007), true))
        .await
        .unwrap();
    assert_eq!(ledger.settle_world(X1).await.unwrap().target, 100007);
    assert_eq!(ledger.settle_energy(X1).await.unwrap().target, 100007);
    let e = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((e.raw(), e.held()), (0, 0));
    ledger.accept_care(X2, WORLD).await.unwrap();
    ledger.apply_care_at_boundary(X2).await.unwrap();
    assert_eq!(
        ledger
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap()
            .raw(),
        25000
    );
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let q = ledger
        .prepare_usage_review(
            X1,
            reported(0),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            t,
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(X4, &q.review_id, &clock, t)
        .await
        .unwrap();
    let correction = ledger.settle_energy(X1).await.unwrap();
    assert_eq!(
        (
            correction.target,
            correction.delta,
            correction.discarded_credit
        ),
        (0, -100007, 25000)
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
        100000
    );
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 100007);
    assert_eq!(ledger.settle_world(X1).await.unwrap().delta, -100007);
    assert_eq!(
        ledger
            .usage_history(X1)
            .await
            .unwrap()
            .iter()
            .map(|v| v.total)
            .collect::<Vec<_>>(),
        vec![Some(100007), Some(0)]
    );
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X3, 1)], &clock, 1000)
        .await
        .unwrap();
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn failed_energy_settlement_keeps_facts_and_recovery_finishes_only_missing_accounts() {
    let path = std::env::temp_dir().join(format!(
        "mederium-energy-settle-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(Some(7), true))
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    seed_legacy_energy_account(&pool, X1).await;
    sqlx::raw_sql("CREATE TRIGGER fail_energy_receipt BEFORE INSERT ON resource_account_receipts WHEN NEW.account='Energy' BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&pool).await.unwrap();
    assert!(ledger.settle_energy(X1).await.is_err());
    let e = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((e.raw(), e.held()), (100000, 0));
    sqlx::raw_sql("DROP TRIGGER fail_energy_receipt;")
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        ledger.repair_known_execution(X1, 2).await,
        Err(Error::Conflict)
    ));
    ledger.repair_known_execution(X1, 1).await.unwrap();
    ledger.repair_known_execution(X1, 1).await.unwrap();
    let e = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((e.raw(), e.held()), (99993, 0));
    assert_eq!(ledger.settle_energy(X1).await.unwrap().delta, 7);
    assert_eq!(ledger.usage_history(X1).await.unwrap().len(), 1);
    let unknown = claim(&ledger, &clock, X2, 40).await;
    ledger
        .record_outcome(&unknown, outcome(None, false))
        .await
        .unwrap();
    assert!(matches!(
        ledger.repair_known_execution(X2, 1).await,
        Err(Error::AccountingReviewRequired)
    ));
    assert_eq!(
        ledger
            .usage_history(X2)
            .await
            .unwrap()
            .last()
            .unwrap()
            .total,
        None
    );
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
use mederium_desktop::resource_ledger::{
    CommunicationFact, NativeOutcome, ResourceUsage, ResultFact,
};
use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
fn outcome(total: Option<i64>, valid: bool) -> NativeOutcome {
    NativeOutcome {
        communication: CommunicationFact::Response,
        result: if valid {
            ResultFact::Valid
        } else {
            ResultFact::Invalid
        },
        usage: ResourceUsage::Normalized(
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
        ),
    }
}
fn reported(total: i64) -> NormalizedUsage {
    NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(0), Some(total), None, None, Some(total)).unwrap()),
        None,
        None,
    )
    .unwrap()
}
fn probe_identity() -> RequestIdentity {
    let mut f = facts();
    f.prompt_version = "connection-test-v2".into();
    f.agent_revision = None;
    f.memory_revision = None;
    RequestIdentity::from_native_facts(f).unwrap()
}
#[tokio::test]
async fn probe_approval_and_settlement_failures_cannot_leak_partial_reservations_or_lose_facts() {
    let path = std::env::temp_dir().join(format!(
        "mederium-token-probe-failure-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let bound = ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    let q = ledger
        .review_token_probe(WORLD, X1, bound, &probe_identity(), &clock, t)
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
    sqlx::raw_sql("CREATE TRIGGER fail_probe_approval BEFORE INSERT ON resource_commands WHEN NEW.operation='ApproveTokenProbe' BEGIN SELECT RAISE(ABORT,'fixture-probe'); END;").execute(&pool).await.unwrap();
    assert!(ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .is_err());
    assert!(ledger.execution(X1).await.unwrap().is_none());
    sqlx::raw_sql("DROP TRIGGER fail_probe_approval;")
        .execute(&pool)
        .await
        .unwrap();
    let r = ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap()
        .request
        .unwrap();
    let other = ResourceLedger::open(&path).await.unwrap();
    assert!(matches!(
        other
            .claim_token_probe(&r, &probe_identity(), &clock, t)
            .await,
        Err(Error::GateClosed)
    ));
    other.close().await;
    let c = ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(&c, outcome(Some(25), true))
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER fail_probe_settle BEFORE INSERT ON resource_account_receipts WHEN NEW.account='ConnectionTest' BEGIN SELECT RAISE(ABORT,'fixture-probe'); END;").execute(&pool).await.unwrap();
    assert!(ledger.settle_token_probe(X1).await.is_err());
    let q = ledger
        .review_token_probe(WORLD, X2, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert_eq!(q.retained_holds, "40");
    sqlx::raw_sql("DROP TRIGGER fail_probe_settle;")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(ledger.settle_token_probe(X1).await.unwrap().target, 25);
    assert!(
        sqlx::query("DELETE FROM resource_probe_holds WHERE execution_id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn a_product_prompt_or_memory_snapshot_cannot_be_admitted_as_an_independent_connection_probe()
{
    let (ledger, clock) = fixture(100).await;
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let bound = ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    assert!(matches!(
        ledger
            .review_token_probe(WORLD, X1, bound, &identity(), &clock, t)
            .await,
        Err(Error::GateClosed)
    ));
}
#[tokio::test]
async fn a_finite_connection_probe_is_separate_from_world_confirmation_and_uses_one_new_id() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    ledger.observe_clock(&mut clock, t).await.unwrap();
    let bound = ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    let q = ledger
        .review_token_probe(WORLD, X1, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert_eq!(
        (q.reservation.as_str(), q.retained_holds.as_str()),
        ("40", "0")
    );
    assert!(ledger.execution(X1).await.unwrap().is_none());
    let mut approved = ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert!(approved.request.is_some());
    let replay = ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert!(replay.request.is_none());
    let r = approved.request.take().unwrap();
    let c = ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert!(matches!(
        ledger
            .claim_token_probe(&r, &probe_identity(), &clock, t)
            .await,
        Err(Error::AlreadySent)
    ));
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(&c, outcome(Some(25), true))
        .await
        .unwrap();
    let s = ledger.settle_token_probe(X1).await.unwrap();
    assert_eq!((s.target, s.delta, s.released), (25, 25, 40));
    assert_eq!(ledger.settle_token_probe(X1).await.unwrap(), s);
    assert!(ledger.world(WORLD).await.unwrap().is_none());
    assert!(ledger
        .execution(X1)
        .await
        .unwrap()
        .unwrap()
        .period_id
        .is_none());
}
#[tokio::test]
async fn abandoned_probes_release_only_proven_unsent_holds_and_settle_saved_usage_without_http() {
    use mederium_desktop::resource_ledger::AbandonedResource;
    let (ledger, clock) = fixture(100).await;
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let bound = ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    let q = ledger
        .review_token_probe(WORLD, X1, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    let r = ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap()
        .request
        .unwrap();
    assert_eq!(
        ledger.recover_abandoned_execution(X1).await.unwrap(),
        AbandonedResource::CancelledUnsent
    );
    assert!(ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .is_err());
    let q = ledger
        .review_token_probe(WORLD, X2, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert_eq!(q.retained_holds, "0");
    let r = ledger
        .approve_token_probe(X3, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap()
        .request
        .unwrap();
    let c = ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(&c, outcome(Some(25), false))
        .await
        .unwrap();
    assert!(matches!(
        ledger.recover_abandoned_execution(X2).await.unwrap(),
        AbandonedResource::Settled(_)
    ));
    assert_eq!(ledger.settle_token_probe(X2).await.unwrap().target, 25);
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 0);
}
#[tokio::test]
async fn probe_usage_overrun_does_not_gate_world_accounting_or_a_new_probe() {
    let (ledger, clock) = fixture(100).await;
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let bound = ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    let q = ledger
        .review_token_probe(WORLD, X1, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    let r = ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap()
        .request
        .unwrap();
    let c = ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(&c, outcome(Some(120), true))
        .await
        .unwrap();
    let s = ledger.settle_token_probe(X1).await.unwrap();
    assert_eq!(s.target, 120);
    assert!(s.overrun);
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X3, 1)], &clock, 1000)
        .await
        .unwrap();
    assert!(ledger
        .review_token_probe(WORLD, X2, bound, &probe_identity(), &clock, t)
        .await
        .is_ok());
}
#[tokio::test]
async fn unknown_probe_usage_keeps_its_hold_and_the_next_probe_needs_another_finite_approval() {
    let (ledger, clock) = fixture(100).await;
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let bound = ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    let q = ledger
        .review_token_probe(WORLD, X1, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    let r = ledger
        .approve_token_probe(X4, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap()
        .request
        .unwrap();
    let c = ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .unwrap();
    ledger.record_headers(&c, 500).await.unwrap();
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    assert!(ledger.settle_token_probe(X1).await.is_err());
    let q = ledger
        .review_token_probe(WORLD, X2, bound, &probe_identity(), &clock, t)
        .await
        .unwrap();
    assert_eq!(q.retained_holds, "40");
    let restarted = ledger.clock_session().await.unwrap();
    assert!(ledger
        .approve_token_probe(X3, &q.review_id, &probe_identity(), &restarted, t)
        .await
        .is_err());
    assert!(ledger
        .approve_token_probe(
            X3,
            &q.review_id,
            &probe_identity(),
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 300000
            }
        )
        .await
        .is_err());
    let r = ledger
        .approve_token_probe(X3, &q.review_id, &probe_identity(), &clock, t)
        .await
        .unwrap()
        .request
        .unwrap();
    ledger
        .claim_token_probe(&r, &probe_identity(), &clock, t)
        .await
        .unwrap();
    let w = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((w.consumed, w.held), (0, 0));
}
#[tokio::test]
async fn usage_above_an_old_component_bound_does_not_block_new_work() {
    let (ledger, clock) = fixture(200).await;
    let prepared = PreparedResourceRequest::from_native_snapshot(
        X1,
        Some(AGENT),
        Some(TURN),
        TokenPurpose::Decision,
        ReservationBound::new(20, 80, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap();
    let mut r = ledger
        .reserve_cohort(WORLD, 1, vec![prepared], &clock, 1000)
        .await
        .unwrap();
    let r = r.remove(0);
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    let usage = NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(60), Some(0), None, None, Some(60)).unwrap()),
        None,
        None,
    )
    .unwrap();
    ledger
        .record_outcome(
            &c,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: ResourceUsage::Normalized(usage),
            },
        )
        .await
        .unwrap();
    assert!(!ledger.settle_world(X1).await.unwrap().overrun);
    ledger.settle_energy(X1).await.unwrap();
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 1)], &clock, 1000)
        .await
        .unwrap();
}
#[tokio::test]
async fn correcting_one_execution_does_not_clear_another_unknown() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let (ledger, clock) = fixture(200).await;
    let r = ledger
        .reserve_cohort(
            WORLD,
            1,
            vec![request(X1, 40), request(X2, 40)],
            &clock,
            1000,
        )
        .await
        .unwrap();
    for item in &r {
        ledger.record_send_intent(item, &clock, 1000).await.unwrap();
    }
    let c1 = ledger
        .claim_dispatch(&r[0], &identity(), &clock, 1000)
        .await
        .unwrap();
    let c2 = ledger
        .claim_dispatch(&r[1], &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c1, 200).await.unwrap();
    ledger.record_headers(&c2, 200).await.unwrap();
    ledger
        .record_outcome(&c1, outcome(Some(120), true))
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    ledger
        .record_outcome(&c2, outcome(None, false))
        .await
        .unwrap();
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let q = ledger
        .prepare_usage_review(
            X1,
            reported(25),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            t,
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(X4, &q.review_id, &clock, t)
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    assert_eq!(
        ledger
            .usage_history(X2)
            .await
            .unwrap()
            .last()
            .unwrap()
            .total,
        None
    );
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X3, 1)], &clock, 1000)
        .await
        .unwrap();
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
}
#[tokio::test]
async fn confirmed_quantity_evidence_is_appended_and_unknown_is_settled_without_overwriting_it() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let (ledger, clock) = fixture(100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    let review = ledger
        .prepare_usage_review(
            X1,
            reported(25),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    assert_eq!(review.total, "25");
    assert_eq!(ledger.usage_history(X1).await.unwrap().len(), 1);
    let approved = ledger
        .approve_usage_review(
            X4,
            &review.review_id,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 100,
            },
        )
        .await
        .unwrap();
    assert_eq!(approved.usage_revision, 2);
    let history = ledger.usage_history(X1).await.unwrap();
    assert_eq!(
        history
            .iter()
            .map(|h| (h.revision, h.total))
            .collect::<Vec<_>>(),
        vec![(1, None), (2, Some(25))]
    );
    let s = ledger.settle_world(X1).await.unwrap();
    ledger.settle_energy(X1).await.unwrap();
    assert_eq!((s.target, s.delta, s.released), (25, 25, 0));
    assert_eq!(ledger.settle_world(X1).await.unwrap(), s);
    assert_eq!(
        ledger
            .approve_usage_review(
                X4,
                &review.review_id,
                &clock,
                ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 300001
                }
            )
            .await
            .unwrap(),
        approved
    );
    assert!(ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 75)], &clock, 1000)
        .await
        .is_ok());
}
#[tokio::test]
async fn later_reported_evidence_changes_only_the_account_delta_and_keeps_prior_receipts() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let (ledger, clock) = fixture(200).await;
    let c = claim(&ledger, &clock, X1, 100).await;
    let estimate = NormalizedUsage::resolve(
        Report::Missing,
        None,
        Some(
            mederium_domain::resources::usage::LocalCounts::new(Some(0), Some(70), true, true)
                .unwrap(),
        ),
    )
    .unwrap();
    ledger
        .record_outcome(
            &c,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: ResourceUsage::Normalized(estimate),
            },
        )
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    let q = ledger
        .prepare_usage_review(
            X1,
            reported(45),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(
            X4,
            &q.review_id,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 1,
            },
        )
        .await
        .unwrap();
    let s = ledger.settle_world(X1).await.unwrap();
    assert_eq!((s.target, s.delta, s.released), (45, -25, 0));
    let q = ledger
        .prepare_usage_review(
            X1,
            reported(80),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 2,
            },
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(
            X3,
            &q.review_id,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 3,
            },
        )
        .await
        .unwrap();
    let s = ledger.settle_world(X1).await.unwrap();
    assert_eq!((s.target, s.delta, s.released), (80, 35, 0));
    let w = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((w.consumed, w.held), (80, 0));
    assert_eq!(ledger.usage_history(X1).await.unwrap().len(), 3);
}
#[tokio::test]
async fn usage_confirmation_is_finite_session_bound_and_rejects_unknown_as_new_evidence() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let (ledger, clock) = fixture(100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let unknown = NormalizedUsage::resolve(Report::Missing, None, None).unwrap();
    assert!(ledger
        .prepare_usage_review(
            X1,
            unknown,
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            reading
        )
        .await
        .is_err());
    let q = ledger
        .prepare_usage_review(
            X1,
            reported(25),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            reading,
        )
        .await
        .unwrap();
    let fresh_session = ledger.clock_session().await.unwrap();
    assert!(ledger
        .approve_usage_review(X4, &q.review_id, &fresh_session, reading)
        .await
        .is_err());
    assert!(ledger
        .approve_usage_review(
            X4,
            &q.review_id,
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 300000
            }
        )
        .await
        .is_err());
    assert_eq!(ledger.usage_history(X1).await.unwrap().len(), 1);
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
}
#[tokio::test]
async fn concurrent_usage_quotes_cannot_overwrite_newer_evidence_or_downgrade_reported_counts() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let (ledger, clock) = fixture(100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let first = ledger
        .prepare_usage_review(
            X1,
            reported(25),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            t,
        )
        .await
        .unwrap();
    let stale = ledger
        .prepare_usage_review(
            X1,
            reported(30),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            t,
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(X4, &first.review_id, &clock, t)
        .await
        .unwrap();
    assert!(matches!(
        ledger
            .approve_usage_review(X3, &stale.review_id, &clock, t)
            .await,
        Err(Error::StaleBudgetSnapshot)
    ));
    let estimate = NormalizedUsage::resolve(
        Report::Missing,
        None,
        Some(
            mederium_domain::resources::usage::LocalCounts::new(Some(0), Some(10), true, true)
                .unwrap(),
        ),
    )
    .unwrap();
    assert!(ledger
        .prepare_usage_review(
            X1,
            estimate,
            QuantityEvidenceSource::VerifiedAdapterRecount,
            &clock,
            t
        )
        .await
        .is_err());
    assert_eq!(
        ledger
            .usage_history(X1)
            .await
            .unwrap()
            .last()
            .unwrap()
            .total,
        Some(25)
    );
}
#[tokio::test]
async fn usage_approval_receipt_failure_cannot_publish_a_partial_revision() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-usage-review-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    let t = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let q = ledger
        .prepare_usage_review(
            X1,
            reported(25),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            t,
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
    sqlx::raw_sql("CREATE TRIGGER fail_usage_approval BEFORE INSERT ON resource_commands WHEN NEW.operation='ApproveUsage' BEGIN SELECT RAISE(ABORT,'fixture-review'); END;").execute(&pool).await.unwrap();
    assert!(ledger
        .approve_usage_review(X4, &q.review_id, &clock, t)
        .await
        .is_err());
    assert_eq!(ledger.usage_history(X1).await.unwrap().len(), 1);
    assert!(ledger.settle_world(X1).await.is_err());
    sqlx::raw_sql("DROP TRIGGER fail_usage_approval;")
        .execute(&pool)
        .await
        .unwrap();
    ledger
        .approve_usage_review(X4, &q.review_id, &clock, t)
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    assert!(
        sqlx::query("DELETE FROM resource_usage_revisions WHERE execution_id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE resource_account_adjustments SET delta=0 WHERE execution_id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
// Prior versions registered an Energy obligation when creating a world execution.
// Recovery must still honor those durable obligations after upgrading.
async fn seed_legacy_energy_account(pool: &sqlx::SqlitePool, id: &str) {
    sqlx::query("INSERT INTO resource_required_accounts(execution_id,account) VALUES(?,'Energy')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
}
async fn claim(
    ledger: &ResourceLedger,
    clock: &ResourceClockSession,
    id: &str,
    amount: i64,
) -> mederium_desktop::resource_ledger::ResourceDispatchClaim {
    let mut r = ledger
        .reserve_cohort(WORLD, 1, vec![request(id, amount)], clock, 1000)
        .await
        .unwrap();
    let r = r.remove(0);
    ledger.record_send_intent(&r, clock, 1000).await.unwrap();
    let claim = ledger
        .claim_dispatch(&r, &identity(), clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    claim
}
#[tokio::test]
async fn facts_are_durable_before_idempotent_settlement_and_invalid_result_still_costs() {
    let (ledger, clock) = fixture(100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(Some(120), false))
        .await
        .unwrap();
    let before = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((before.consumed, before.held), (0, 0));
    let receipt = ledger.settle_world(X1).await.unwrap();
    assert_eq!(
        (
            receipt.target,
            receipt.delta,
            receipt.released,
            receipt.overrun
        ),
        (120, 120, 0, false)
    );
    assert_eq!(ledger.settle_world(X1).await.unwrap(), receipt);
    ledger
        .record_outcome(&c, outcome(Some(120), false))
        .await
        .unwrap();
    assert!(matches!(
        ledger.record_outcome(&c, outcome(Some(0), true)).await,
        Err(Error::Conflict)
    ));
    let after = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (120, 0));
    // Issue #340: a spent cap no longer blocks the next request.
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 1)], &clock, 1000)
        .await
        .unwrap();
}
// Issue #340: a world does not ask for a budget configuration before observation.
#[tokio::test]
async fn world_without_budget_configuration_can_reserve_and_record_send_intent() {
    let path = std::env::temp_dir().join(format!("mederium-no-budget-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    // Production-seeded store: open_with_startup(Product) seeds worlds, the
    // resident and clock state. This file has no budget configuration.
    sqlx::query(
        "INSERT INTO worlds VALUES(?,1,1,json_object('id',?,'revision',1,'name','fixture'))",
    )
    .bind(WORLD)
    .bind(WORLD)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO agents VALUES(?,1,?,NULL,json_object('id',?,'revision',1,'worldId',?,'name','resident','markdown','soul'))")
        .bind(AGENT)
        .bind(WORLD)
        .bind(AGENT)
        .bind(WORLD)
        .execute(&pool)
        .await
        .unwrap();
    ledger
        .register_resource_resident(WORLD, AGENT, "")
        .await
        .unwrap();
    // Assessment provenance kept by the schema: the resident was assessed by an
    // imported world set. The world still has no budget settings.
    sqlx::query("INSERT INTO world_set_receipts VALUES('op-1','pkg-1',?,?,?,0)")
        .bind("a".repeat(64))
        .bind(WORLD)
        .bind("00000000-0000-4000-8000-000000000001")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO world_set_profile_origins VALUES(?,?,?,?,1,0)")
        .bind(AGENT)
        .bind("op-1")
        .bind(WORLD)
        .bind("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resident_assessments VALUES(?,NULL,3,100,1,NULL)")
        .bind(AGENT)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resident_energy VALUES(?,100,100,0,1)")
        .bind(AGENT)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE resource_residents SET state='Assessed',revision=revision+1 WHERE agent_id=? AND world_id=?")
        .bind(AGENT)
        .bind(WORLD)
        .execute(&pool)
        .await
        .unwrap();
    let settings: i64 = sqlx::query_scalar("SELECT count(*) FROM world_token_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(settings, 0, "fixture starts without a budget configuration");
    let (mut clock, _) = configured_clock(&ledger).await;
    // The store has no budget configuration; the request must still be
    // admitted and recorded.
    let reserved = ledger
        .reserve_cohort(
            WORLD,
            1,
            vec![purpose_request(X1, 40, TokenPurpose::Summary)],
            &clock,
            1000,
        )
        .await
        .expect("reserve without budget configuration");
    ledger
        .record_send_intent(&reserved[0], &clock, 1000)
        .await
        .unwrap();
    assert!(ledger.execution(X1).await.unwrap().unwrap().has_send_intent);
    let (mode, period_cycle): (String, String) = sqlx::query_as(
        "SELECT s.mode, p.cycle FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period WHERE s.world_id=?",
    )
    .bind(WORLD)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (mode.as_str(), period_cycle.as_str()),
        ("Uncapped", "Manual")
    );
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}

// Issue #340: a spent cap no longer blocks a new request, and the old admission
// snapshot columns are no longer filled with budget numbers.
#[tokio::test]
async fn spent_cap_does_not_block_new_reservation_or_dispatch_claim() {
    let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("resources.db");
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 200).await;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    // Model a period that was already fully spent under the old budget rules.
    sqlx::query("UPDATE world_token_periods SET consumed=capacity WHERE world_id=?")
        .bind(WORLD)
        .execute(&pool)
        .await
        .unwrap();
    let revision = ledger.world(WORLD).await.unwrap().unwrap().revision;
    let reserved = ledger
        .reserve_cohort(WORLD, revision, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap();
    ledger
        .record_send_intent(&reserved[0], &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved[0], &identity(), &clock, 1000)
        .await
        .unwrap();
    assert_eq!(claim.execution_id(), X1);
    let recorded: (Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT world_usage_before,world_cap_before FROM resource_dispatch_claims WHERE execution_id=?",
    )
    .bind(X1)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(recorded, (None, None));
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&directory).unwrap();
}

#[tokio::test]
async fn an_opaque_claim_from_another_store_cannot_attach_facts_even_with_the_same_execution_id() {
    let (first, clock1) = fixture(100).await;
    let (second, clock2) = fixture(100).await;
    let claim1 = claim(&first, &clock1, X1, 40).await;
    let _claim2 = claim(&second, &clock2, X1, 40).await;
    assert!(matches!(
        second
            .record_outcome(&claim1, outcome(Some(25), true))
            .await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        second.record_headers(&claim1, 200).await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        second.settle_world(X1).await,
        Err(Error::AccountingReviewRequired)
    ));
}
#[tokio::test]
async fn a_clock_session_cannot_authorize_reservations_in_another_store() {
    let (_first, clock1) = fixture(100).await;
    let (second, _clock2) = fixture(100).await;
    assert!(matches!(
        second
            .reserve_cohort(WORLD, 1, vec![request(X1, 1)], &clock1, 1000)
            .await,
        Err(Error::GateClosed)
    ));
}
#[tokio::test]
async fn late_usage_is_settled_against_the_original_period_after_manual_renewal() {
    let (ledger, mut clock) = fixture(100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    let original = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    ledger
        .renew_manual(
            X4,
            WORLD,
            1,
            &mut clock,
            ClockReading {
                utc_ms: 2000,
                monotonic_ms: 1000,
            },
        )
        .await
        .unwrap();
    ledger
        .record_outcome(&c, outcome(Some(25), true))
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    ledger.settle_energy(X1).await.unwrap();
    let w = ledger.world(WORLD).await.unwrap().unwrap();
    assert_ne!(w.period_id, original);
    assert_eq!((w.consumed, w.held), (0, 0));
    assert_eq!(
        ledger.execution(X1).await.unwrap().unwrap().period_id,
        Some(original)
    );
    // The old hold is fully settled; ordinary new work can now use the new period.
    assert!(ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 100)], &clock, 2000)
        .await
        .is_ok());
}
#[tokio::test]
async fn unknown_is_not_zero_and_does_not_create_a_world_hold() {
    let (ledger, clock) = fixture(100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(None, false))
        .await
        .unwrap();
    assert!(matches!(
        ledger.settle_world(X1).await,
        Err(Error::AccountingReviewRequired)
    ));
    let after = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (0, 0));
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 1)], &clock, 1000)
        .await
        .unwrap();
}
#[tokio::test]
async fn known_pending_settlement_blocks_admission_but_not_an_already_reserved_peer() {
    let (ledger, clock) = fixture(100).await;
    let r = ledger
        .reserve_cohort(
            WORLD,
            1,
            vec![request(X1, 40), request(X2, 40)],
            &clock,
            1000,
        )
        .await
        .unwrap();
    ledger
        .record_send_intent(&r[0], &clock, 1000)
        .await
        .unwrap();
    let c = ledger
        .claim_dispatch(&r[0], &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_outcome(&c, outcome(Some(20), true))
        .await
        .unwrap();
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X3, 1)], &clock, 1000)
            .await,
        Err(Error::AccountingReviewRequired)
    ));
    ledger
        .record_send_intent(&r[1], &clock, 1000)
        .await
        .unwrap();
    ledger
        .claim_dispatch(&r[1], &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    let after = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((after.consumed, after.held), (20, 0));
}
#[tokio::test]
async fn an_unclaimed_execution_can_be_cancelled_once_but_can_never_be_sent_or_reused() {
    let (ledger, clock) = fixture(100).await;
    let mut r = ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap();
    let r = r.remove(0);
    ledger.record_send_intent(&r, &clock, 1000).await.unwrap();
    ledger.cancel_unclaimed(X1).await.unwrap();
    ledger.cancel_unclaimed(X1).await.unwrap();
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
    assert!(ledger
        .claim_dispatch(&r, &identity(), &clock, 1000)
        .await
        .is_err());
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 1)], &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    let c = claim(&ledger, &clock, X2, 40).await;
    assert!(ledger.cancel_unclaimed(c.execution_id()).await.is_err());
}
fn facts() -> NativeRequestFacts {
    NativeRequestFacts {
        connection_id: "55555555-5555-4555-8555-555555555555".into(),
        connection_name: "offline fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "offline-fixture".into(),
        model_name: "offline fixture model".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision: Some(1),
        memory_revision: Some(0),
        prompt_version: "decision-v4".into(),
        payload_sha256: "a".repeat(64),
        safety_sha256: "b".repeat(64),
    }
}
fn identity() -> RequestIdentity {
    RequestIdentity::from_native_facts(facts()).unwrap()
}
fn request(id: &str, amount: i64) -> PreparedResourceRequest {
    purpose_request(id, amount, TokenPurpose::Decision)
}
fn purpose_request(id: &str, amount: i64, purpose: TokenPurpose) -> PreparedResourceRequest {
    PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        Some(TURN),
        purpose,
        ReservationBound::new(0, amount, amount, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap()
}

async fn assess_fixture(ledger: &ResourceLedger, clock: &ResourceClockSession) {
    use mederium_desktop::resource_ledger::StaminaPreparation;
    if ledger.resource_resident(AGENT).await.unwrap().is_some() {
        return;
    }
    ledger
        .register_resource_resident(WORLD, AGENT, "")
        .await
        .unwrap();
    let mut f = facts();
    f.prompt_version = "stamina-v1".into();
    f.memory_revision = None;
    let identity = RequestIdentity::from_native_facts(f).unwrap();
    let id = "99999999-9999-4999-8999-999999999999";
    let request = PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 1, 1, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity.clone(),
    )
    .unwrap();
    let r = ledger
        .begin_stamina(
            StaminaPreparation::from_native_snapshot(WORLD, 1, 1, "", request).unwrap(),
            clock,
            1000,
        )
        .await
        .unwrap();
    ledger.record_send_intent(&r, clock, 1000).await.unwrap();
    let c = ledger
        .claim_dispatch(&r, &identity, clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c, 200).await.unwrap();
    ledger
        .record_stamina_observation(
            &c,
            CommunicationFact::Response,
            ResourceUsage::Normalized(reported(0)),
            Some(r#"{"staminaLevel":3,"reason":"offline fixture"}"#),
            &[],
        )
        .await
        .unwrap();
    ledger.finish_stamina(id).await.unwrap();
    ledger.settle_world(id).await.unwrap();
}

async fn fixture(cap: i64) -> (ResourceLedger, ResourceClockSession) {
    let ledger = ResourceLedger::memory().await.unwrap();
    configured(ledger, cap).await
}
async fn configured_clock(ledger: &ResourceLedger) -> (ResourceClockSession, ()) {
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
    (clock, ())
}
async fn configured(ledger: ResourceLedger, cap: i64) -> (ResourceLedger, ResourceClockSession) {
    ledger
        .configure(
            "22222222-2222-4222-8222-222222222222",
            WORLD,
            0,
            WorldConfiguration {
                policy: Policy::capped(cap, Cycle::Manual).unwrap(),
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
    assess_fixture(&ledger, &clock).await;
    (ledger, clock)
}
#[tokio::test]
async fn spent_cap_does_not_block_a_waiting_claim() {
    let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("resources.db");
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 200).await;
    let requests = ledger
        .reserve_cohort(
            WORLD,
            1,
            vec![request(X1, 40), request(X2, 40)],
            &clock,
            1000,
        )
        .await
        .unwrap();
    for request in &requests {
        ledger
            .record_send_intent(request, &clock, 1000)
            .await
            .unwrap();
    }
    let in_flight = ledger
        .claim_dispatch(&requests[0], &identity(), &clock, 1000)
        .await
        .unwrap();

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let recorded: (Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT world_usage_before,world_cap_before FROM resource_dispatch_claims WHERE execution_id=?",
    )
    .bind(X1)
    .fetch_one(&pool)
    .await
    .unwrap();
    // Issue #340: the claim no longer records a budget admission snapshot.
    assert_eq!(recorded, (None, None));

    // Model committed usage arriving while the next request waits for I/O; a
    // spent cap no longer blocks the waiting claim.
    sqlx::query("UPDATE world_token_periods SET consumed=capacity WHERE world_id=?")
        .bind(WORLD)
        .execute(&pool)
        .await
        .unwrap();
    let claim2 = ledger
        .claim_dispatch(&requests[1], &identity(), &clock, 1000)
        .await
        .unwrap();
    assert_eq!(claim2.execution_id(), X2);
    assert!(
        ledger
            .execution(X2)
            .await
            .unwrap()
            .unwrap()
            .has_dispatch_claim
    );
    ledger.record_headers(&in_flight, 200).await.unwrap();
    ledger
        .record_outcome(&in_flight, outcome(Some(25), true))
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&directory).unwrap();
}

#[tokio::test]
async fn restart_recovers_facts_and_accounts_without_resending_or_losing_unknown_usage() {
    use mederium_desktop::resource_ledger::AbandonedResource;
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-recovery-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 200).await;
    let r = ledger
        .reserve_cohort(
            WORLD,
            1,
            vec![request(X1, 40), request(X2, 40), request(X3, 40)],
            &clock,
            1000,
        )
        .await
        .unwrap();
    for item in &r {
        ledger.record_send_intent(item, &clock, 1000).await.unwrap();
    }
    let c1 = ledger
        .claim_dispatch(&r[0], &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c1, 200).await.unwrap();
    let c2 = ledger
        .claim_dispatch(&r[1], &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&c2, 200).await.unwrap();
    ledger
        .record_outcome(&c2, outcome(Some(25), true))
        .await
        .unwrap();
    ledger.close().await;
    let ledger = ResourceLedger::open(&path).await.unwrap();
    assert_eq!(
        ledger.recover_abandoned_execution(X1).await.unwrap(),
        AbandonedResource::Unknown
    );
    assert!(matches!(
        ledger.recover_abandoned_execution(X2).await.unwrap(),
        AbandonedResource::Settled(_)
    ));
    assert_eq!(
        ledger.recover_abandoned_execution(X3).await.unwrap(),
        AbandonedResource::CancelledUnsent
    );
    assert_eq!(
        ledger.recover_abandoned_execution(X1).await.unwrap(),
        AbandonedResource::Unknown
    );
    let w = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((w.consumed, w.held), (25, 0));
    // No previous execution becomes a new dispatchable object on restart.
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
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X4, 1)], &clock, 1000)
        .await
        .unwrap();
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn a_failed_settlement_preserves_the_original_facts_and_can_be_retried_without_http() {
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-settle-failure-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let c = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&c, outcome(Some(25), false))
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
    sqlx::raw_sql("CREATE TRIGGER fail_resource_settle BEFORE INSERT ON resource_account_receipts BEGIN SELECT RAISE(ABORT,'fixture-settle'); END;").execute(&pool).await.unwrap();
    assert!(matches!(ledger.settle_world(X1).await, Err(Error::Storage)));
    let w = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((w.consumed, w.held), (0, 0));
    assert!(
        sqlx::query("UPDATE resource_usage_facts SET total=0 WHERE execution_id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM resource_usage_facts WHERE execution_id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    sqlx::raw_sql("DROP TRIGGER fail_resource_settle;")
        .execute(&pool)
        .await
        .unwrap();
    let settled = ledger.settle_world(X1).await.unwrap();
    assert_eq!(
        (settled.target, settled.delta, settled.released),
        (25, 25, 0)
    );
    assert_eq!(ledger.settle_world(X1).await.unwrap(), settled);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn cohort_registration_is_atomic_when_one_execution_id_is_already_registered() {
    let (ledger, clock) = fixture(100).await;
    let reserved = ledger
        .reserve_cohort(
            WORLD,
            1,
            vec![request(X1, 30), request(X2, 40)],
            &clock,
            1000,
        )
        .await
        .unwrap();
    assert_eq!(reserved.len(), 2);
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
    assert_eq!(
        ledger
            .execution(X1)
            .await
            .unwrap()
            .unwrap()
            .reservation_total,
        Some(30)
    );
    assert!(matches!(
        ledger
            .reserve_cohort(
                WORLD,
                1,
                vec![request(X3, 20), request(X1, 20)],
                &clock,
                1000
            )
            .await,
        Err(Error::AlreadySent)
    ));
    assert!(ledger.execution(X3).await.unwrap().is_none());
    assert!(ledger.execution(X4).await.unwrap().is_none());
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 1)], &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
}
#[tokio::test]
async fn concurrent_cohorts_cannot_register_the_same_execution() {
    let (ledger, clock) = fixture(100).await;
    let (first, second) = tokio::join!(
        ledger.reserve_cohort(WORLD, 1, vec![request(X1, 60)], &clock, 1000),
        ledger.reserve_cohort(WORLD, 1, vec![request(X1, 60)], &clock, 1000),
    );
    assert_eq!(usize::from(first.is_ok()) + usize::from(second.is_ok()), 1);
    assert!(matches!(
        (&first, &second),
        (Ok(_), Err(Error::AlreadySent)) | (Err(Error::AlreadySent), Ok(_))
    ));
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
}
#[tokio::test]
async fn send_intent_and_native_fact_check_precede_exactly_one_dispatch_claim() {
    let (ledger, clock) = fixture(100).await;
    let reserved = ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap()
        .remove(0);
    assert!(matches!(
        ledger
            .claim_dispatch(&reserved, &identity(), &clock, 1000)
            .await,
        Err(Error::GateClosed)
    ));
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    assert_eq!(claim.execution_id(), X1);
    assert!(matches!(
        ledger
            .claim_dispatch(&reserved, &identity(), &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    let view = ledger.execution(X1).await.unwrap().unwrap();
    assert!(view.has_send_intent && view.has_dispatch_claim);
}

#[tokio::test]
async fn changed_native_facts_and_budget_revision_cannot_claim_an_old_request() {
    let (ledger, clock) = fixture(100).await;
    let reserved = ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap()
        .remove(0);
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let mut changed = facts();
    changed.route_revision = 2;
    let changed = RequestIdentity::from_native_facts(changed).unwrap();
    assert!(matches!(
        ledger
            .claim_dispatch(&reserved, &changed, &clock, 1000)
            .await,
        Err(Error::StaleBudgetSnapshot)
    ));
    assert!(
        !ledger
            .execution(X1)
            .await
            .unwrap()
            .unwrap()
            .has_dispatch_claim
    );
    ledger
        .configure(
            "22222222-2222-4222-8222-222222222223",
            WORLD,
            1,
            WorldConfiguration {
                policy: Policy::capped(200, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    // Issue #340: a budget configuration change no longer invalidates an
    // already prepared request. The native facts check above still applies.
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    assert_eq!(claim.execution_id(), X1);
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
}
#[tokio::test]
async fn persisted_clock_status_without_a_fresh_native_observation_is_not_admission_authority() {
    let (ledger, clock) = fixture(100).await;
    let restored = ledger.clock_session().await.unwrap();
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 10)], &restored, 1000)
            .await,
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 10)], &clock, 1001)
            .await,
        Err(Error::StaleBudgetSnapshot)
    ));
    assert!(ledger.execution(X1).await.unwrap().is_none());
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
}
#[tokio::test]
async fn independent_sqlite_pools_cannot_register_the_same_execution() {
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-concurrent-{}.db",
        uuid::Uuid::new_v4()
    ));
    let first = ResourceLedger::open(&path).await.unwrap();
    first
        .configure(
            "22222222-2222-4222-8222-222222222222",
            WORLD,
            0,
            WorldConfiguration {
                policy: Policy::capped(100, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let second = ResourceLedger::open(&path).await.unwrap();
    let mut clock = first.clock_session().await.unwrap();
    first
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    assess_fixture(&first, &clock).await;
    let (a, b) = tokio::join!(
        first.reserve_cohort(WORLD, 1, vec![request(X1, 60)], &clock, 1000),
        second.reserve_cohort(WORLD, 1, vec![request(X1, 60)], &clock, 1000)
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert!(matches!(
        (&a, &b),
        (Ok(_), Err(Error::AlreadySent)) | (Err(Error::AlreadySent), Ok(_))
    ));
    assert_eq!(first.world(WORLD).await.unwrap().unwrap().held, 0);
    first.close().await;
    second.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn cohort_failure_cannot_leave_a_registered_prefix() {
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-reserve-atomic-{}.db",
        uuid::Uuid::new_v4()
    ));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    ledger
        .configure(
            "22222222-2222-4222-8222-222222222222",
            WORLD,
            0,
            WorldConfiguration {
                policy: Policy::capped(100, Cycle::Manual).unwrap(),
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
    assess_fixture(&ledger, &clock).await;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER stop_second_execution BEFORE INSERT ON resource_executions WHEN NEW.id='77777777-7777-4777-8777-777777777772' BEGIN SELECT RAISE(ABORT,'fixture-hold'); END").execute(&pool).await.unwrap();
    assert!(matches!(
        ledger
            .reserve_cohort(
                WORLD,
                1,
                vec![request(X1, 30), request(X2, 40)],
                &clock,
                1000
            )
            .await,
        Err(Error::Storage)
    ));
    assert!(
        ledger.execution(X1).await.unwrap().is_none()
            && ledger.execution(X2).await.unwrap().is_none()
    );
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}

#[test]
fn native_request_metadata_is_bounded_and_connection_test_requires_its_own_approval() {
    let mut invalid = facts();
    invalid.payload_sha256 = "not a hash".into();
    assert!(RequestIdentity::from_native_facts(invalid).is_err());
    let mut invalid = facts();
    invalid.credential_revision = Some(0);
    assert!(RequestIdentity::from_native_facts(invalid).is_err());
    let bound = ReservationBound::new(0, 10, 10, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    assert!(matches!(
        PreparedResourceRequest::from_native_snapshot(
            X1,
            None,
            None,
            TokenPurpose::ConnectionTest,
            bound,
            identity()
        ),
        Err(Error::GateClosed)
    ));
    assert!(PreparedResourceRequest::from_native_snapshot(
        X1,
        Some(AGENT),
        None,
        TokenPurpose::Decision,
        bound,
        identity()
    )
    .is_err());
}
#[tokio::test]
async fn registered_request_snapshot_cannot_be_rewritten_or_deleted() {
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-immutable-{}.db",
        uuid::Uuid::new_v4()
    ));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    ledger
        .configure(
            "22222222-2222-4222-8222-222222222222",
            WORLD,
            0,
            WorldConfiguration {
                policy: Policy::capped(100, Cycle::Manual).unwrap(),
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
    assess_fixture(&ledger, &clock).await;
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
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
    assert!(
        sqlx::query("UPDATE resource_executions SET identity='{}' WHERE id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("DELETE FROM resource_executions WHERE id=?")
        .bind(X1)
        .execute(&pool)
        .await
        .is_err());
    assert_eq!(
        ledger
            .execution(X1)
            .await
            .unwrap()
            .unwrap()
            .reservation_total,
        Some(40)
    );
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}

#[test]
fn request_snapshot_requires_a_bounded_frozen_model_display_name() {
    let mut original = facts();
    original.model_name = "評価用モデル".into();
    let frozen = RequestIdentity::from_native_facts(original.clone()).unwrap();
    original.model_name = "変更後のモデル".into();
    assert!(frozen != RequestIdentity::from_native_facts(original.clone()).unwrap());
    for invalid in [
        "".to_owned(),
        " hidden ".into(),
        "name\ncontrol".into(),
        "あ".repeat(501),
    ] {
        original.model_name = invalid;
        assert!(RequestIdentity::from_native_facts(original.clone()).is_err());
    }
}

#[tokio::test]
async fn native_no_dispatch_releases_both_holds_without_usage_and_cannot_revive_the_claim() {
    use mederium_desktop::resource_ledger::AbandonedResource;
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    let path = std::env::temp_dir().join(format!(
        "mederium-native-no-send-{}.db",
        uuid::Uuid::new_v4()
    ));
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 200).await;
    let mut reservations = ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap();
    let reserved = reservations.remove(0);
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    let failure = TransportError {
        kind: TransportFailure::Cancelled,
        evidence: RequestEvidence::NotDispatched,
    };
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    seed_legacy_energy_account(&pool, X1).await;
    sqlx::raw_sql("CREATE TRIGGER fail_native_cancel BEFORE UPDATE OF held ON resident_energy WHEN NEW.held=0 BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&pool).await.unwrap();
    assert!(ledger
        .record_transport_failure(&claim, &failure)
        .await
        .is_err());
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 0);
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
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM resource_transport_failures WHERE execution_id=?"
        )
        .bind(X1)
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
    sqlx::raw_sql("DROP TRIGGER fail_native_cancel;")
        .execute(&pool)
        .await
        .unwrap();
    ledger
        .record_transport_failure(&claim, &failure)
        .await
        .unwrap();
    ledger
        .record_transport_failure(&claim, &failure)
        .await
        .unwrap();
    let world = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((world.consumed, world.held), (0, 0));
    let energy = ledger
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap()
        .energy
        .unwrap();
    assert_eq!((energy.raw(), energy.held()), (100000, 0));
    assert_eq!(
        ledger.recover_abandoned_execution(X1).await.unwrap(),
        AbandonedResource::CancelledUnsent
    );
    assert!(ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .is_err());
    assert!(ledger.record_headers(&claim, 200).await.is_err());
    assert!(ledger
        .record_outcome(&claim, outcome(Some(0), false))
        .await
        .is_err());
    for query in [
        "SELECT count(*) FROM resource_usage_versions WHERE execution_id=?",
        "SELECT count(*) FROM resource_communication_facts WHERE execution_id=?",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .bind(X1)
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn response_headers_or_unknown_send_never_become_proven_unsent() {
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    for observed_headers in [false, true] {
        let (ledger, clock) = fixture(200).await;
        let claim = if observed_headers {
            claim(&ledger, &clock, X1, 40).await
        } else {
            let mut reservations = ledger
                .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
                .await
                .unwrap();
            let reserved = reservations.remove(0);
            ledger
                .record_send_intent(&reserved, &clock, 1000)
                .await
                .unwrap();
            ledger
                .claim_dispatch(&reserved, &identity(), &clock, 1000)
                .await
                .unwrap()
        };

        let no_send = TransportError {
            kind: TransportFailure::Cancelled,
            evidence: RequestEvidence::NotDispatched,
        };
        if observed_headers {
            assert!(ledger
                .record_transport_failure(&claim, &no_send)
                .await
                .is_err());
        }
        let failure = TransportError {
            kind: TransportFailure::BodyIdleTimeout,
            evidence: if observed_headers {
                RequestEvidence::ResponseHeaders { status: 200 }
            } else {
                RequestEvidence::Unknown
            },
        };
        ledger
            .record_transport_failure(&claim, &failure)
            .await
            .unwrap();
        ledger
            .record_transport_failure(&claim, &failure)
            .await
            .unwrap();
        assert!(ledger
            .record_transport_failure(&claim, &no_send)
            .await
            .is_err());
        let world = ledger.world(WORLD).await.unwrap().unwrap();
        assert_eq!((world.consumed, world.held), (0, 0));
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
        assert!(ledger.settle_world(X1).await.is_err());
        assert!(ledger.settle_energy(X1).await.is_err());
        ledger.close().await;
    }
}

#[tokio::test]
async fn excluded_decision_retains_usage_without_spending_world_tokens_or_energy() {
    let (ledger, clock) = fixture(20).await;
    let mut snapshot = serde_json::to_value(facts()).unwrap();
    snapshot["countTowardsWorldBudget"] = false.into();
    let identity =
        RequestIdentity::from_native_facts(serde_json::from_value(snapshot).unwrap()).unwrap();
    let request = PreparedResourceRequest::from_native_snapshot(
        X1,
        Some(AGENT),
        Some(TURN),
        TokenPurpose::Decision,
        ReservationBound::new(0, 40, 40, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity.clone(),
    )
    .unwrap();
    let mut requests = ledger
        .reserve_cohort(WORLD, 1, vec![request], &clock, 1000)
        .await
        .unwrap();
    let reserved = requests.pop().unwrap();
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity, &clock, 1000)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_outcome(&claim, outcome(Some(25), true))
        .await
        .unwrap();
    assert_eq!(ledger.settle_world(X1).await.unwrap().target, 0);
    assert_eq!(ledger.settle_energy(X1).await.unwrap().target, 0);
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 0);
    let query = mederium_desktop::resource_ledger::usage_report::UsageQuery {
        world_id: WORLD.into(),
        from_ms: "1000".into(),
        to_ms: "1001".into(),
        connection_id: None,
        model_id: None,
        page: 0,
        page_size: 20,
    };
    let report = serde_json::to_value(ledger.usage_report(&query).await.unwrap()).unwrap();
    let entry = report["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["requestId"] == X1)
        .unwrap();
    assert_eq!(entry["countTowardsWorldBudget"], false);
    assert_eq!(entry["budgetCharged"], "0");
    assert_eq!(entry["total"], "25");
    assert_eq!(report["knownTotal"], "25");
    assert_eq!(report["budgetCharged"], "0");
    assert_eq!(report["budgetExcluded"], "25");
    let csv = String::from_utf8(ledger.usage_csv(&query).await.unwrap()).unwrap();
    assert!(csv.lines().next().unwrap().contains("budgetCharged"));
}

#[tokio::test]
async fn storage_requires_no_fabricated_token_bound_for_a_world_execution() {
    let path = std::env::temp_dir().join(format!("mederium-postpaid-{}.db", uuid::Uuid::new_v4()));
    let (ledger, _) = configured(ResourceLedger::open(&path).await.unwrap(), 40).await;
    let period = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let identity = serde_json::to_string(&facts()).unwrap();
    sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,created_ms) VALUES(?,?,?,?,'World',?,?,'Decision',1,?,1000)")
        .bind(X1).bind(X1).bind(WORLD).bind(period).bind(AGENT).bind(TURN).bind(identity)
        .execute(&pool).await.unwrap();
    let bounds: (Option<i64>, Option<i64>, Option<i64>, Option<String>) = sqlx::query_as(
        "SELECT input_upper,output_upper,reservation_total,bound_evidence FROM resource_executions WHERE id=?",
    ).bind(X1).fetch_one(&pool).await.unwrap();
    assert_eq!(bounds, (None, None, None, None));
    assert!(
        sqlx::query("UPDATE resource_executions SET reservation_total=1 WHERE id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    let violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(violations.is_empty());
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn obsolete_approvals_are_archived_outside_active_storage() {
    let root = std::env::temp_dir().join(format!(
        "mederium-approval-migration-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("mederium.db");
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let claim = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&claim, outcome(Some(50), true))
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    ledger.close().await;

    let connection = sqlx::sqlite::SqliteConnectOptions::new().filename(&path);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(connection.clone())
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("../schema/resources_0009.sql"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("../schema/resources_0011.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let definitions = include_str!("../schema/resources_0015.sql");
    let start = definitions
        .find("CREATE TRIGGER immutable_world_markdown_update")
        .unwrap();
    let (definition_triggers, _) = definitions[start..]
        .split_once("CREATE TABLE current_activity_kinds")
        .unwrap();
    {
        let mut migration_fixture = pool.acquire().await.unwrap();
        world_retirement_migration::rewind_world_retirement(&mut migration_fixture).await;
    }
    sqlx::raw_sql(definition_triggers)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(
        "DROP TRIGGER resource_resident_identity_immutable;
         CREATE TRIGGER resource_resident_source_immutable BEFORE UPDATE OF agent_id,world_id,soul_sha256,empty_soul ON resource_residents
         BEGIN SELECT RAISE(ABORT,'ResidentSourceImmutable'); END;",
    ).execute(&pool).await.unwrap();
    sqlx::raw_sql(
        "DROP VIEW resource_energy_account_state;
         DROP VIEW resource_world_account_state;
         CREATE TABLE resource_world_holds (
             execution_id TEXT PRIMARY KEY, world_id TEXT NOT NULL, period_id TEXT NOT NULL,
             held INTEGER NOT NULL, accounted INTEGER NOT NULL, revision INTEGER NOT NULL
         ) STRICT;
         CREATE TABLE resource_energy_holds (
             execution_id TEXT PRIMARY KEY, agent_id TEXT NOT NULL,
             held INTEGER NOT NULL, accounted INTEGER NOT NULL, revision INTEGER NOT NULL
         ) STRICT;
         ALTER TABLE resource_stamina_retry_reviews ADD COLUMN max_tokens INTEGER NOT NULL DEFAULT 1 CHECK(max_tokens>0);
         CREATE TABLE resource_stamina_retry_metadata (
             scope_id TEXT PRIMARY KEY REFERENCES resource_stamina_retry_scope_approvals(review_id),
             count_id TEXT NOT NULL UNIQUE REFERENCES resource_metadata_counts(id)
         ) STRICT;
         DROP TABLE resource_memory_trait_failures; DROP TABLE resource_decision_output_limits; DROP TABLE resource_decision_corrections; DROP TABLE resource_decision_failures;
         DROP TABLE resource_generation_timings; DROP TABLE resource_generation_timeouts;
         DROP VIEW active_model_profiles;
         DROP TABLE speech_energy_debits; DROP TABLE retired_model_profiles;
         DROP TABLE memory_capacity_retries; DROP TABLE memory_capacity_legacy_jobs;
         DROP TABLE resident_memory_traits; DROP TABLE memory_summary_capacity; DROP TABLE memory_turn_capacity;
         DROP TABLE memory_h1_commits; DROP TABLE memory_h1_reset_required; DROP TABLE memory_h1_results;
         DELETE FROM resource_schema WHERE version>=31",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO resource_overrun_reviews
         SELECT ?,id,'historical',0,1,1,1,identity,0,60,60,'VerifiedEnvelope'
         FROM resource_executions WHERE id=?",
    )
    .bind(X2)
    .bind(X1)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO resource_retry_reviews
         SELECT ?,id,?,world_id,'historical',0,1,'{}',agent_id,turn_id,purpose,
                identity,0,60,60,'VerifiedEnvelope'
         FROM resource_executions WHERE id=?",
    )
    .bind(X3)
    .bind(X4)
    .bind(X1)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    let ledger = ResourceLedger::open(&path).await.unwrap();
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 50);
    assert_eq!(ledger.usage_history(X1).await.unwrap()[0].total, Some(50));
    ledger.close().await;

    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(connection)
        .await
        .unwrap();
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sqlite_schema WHERE type='table'
         AND name IN ('resource_overrun_acks','resource_overrun_reviews','resource_retry_approvals','resource_retry_reviews','resource_stamina_retry_metadata')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 0);
    pool.close().await;

    let archive = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|name| name.extension().is_some_and(|ext| ext == "sqlite3"))
        .unwrap();
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&archive)
        .read_only(true);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .unwrap();
    let kept: String =
        sqlx::query_scalar("SELECT execution_id FROM resource_overrun_reviews WHERE id=?")
            .bind(X2)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, X1);
    let old_execution: String =
        sqlx::query_scalar("SELECT old_execution_id FROM resource_retry_reviews WHERE id=?")
            .bind(X3)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(old_execution, X1);
    pool.close().await;
    std::fs::remove_file(archive).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[tokio::test]
async fn world_chart_reads_settlement_time_and_signed_corrections() {
    use mederium_desktop::resource_ledger::QuantityEvidenceSource;
    use std::sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    };

    #[derive(Clone)]
    struct ChartClock(Arc<AtomicI64>);
    impl mederium_engine::Clock for ChartClock {
        fn monotonic_millis(&self) -> u64 {
            0
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            let seconds = self.0.load(Ordering::Relaxed);
            if seconds < 0 {
                Err(Error::Storage)
            } else {
                Ok(seconds)
            }
        }
    }

    let seconds = Arc::new(AtomicI64::new(2));
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("chart.db");
    let ledger = ResourceLedger::open(&path)
        .await
        .unwrap()
        .with_settlement_clock(ChartClock(seconds.clone()));
    let (ledger, mut clock) = configured(ledger, 10_000).await;
    let fixture = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO worlds VALUES(?,1,1,json_object('id',?,'revision',1,'name','fixture'))",
    )
    .bind(WORLD)
    .bind(WORLD)
    .execute(&fixture)
    .await
    .unwrap();

    let period = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    let claim = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&claim, outcome(Some(1250), false))
        .await
        .unwrap();

    let chart = ledger.world_usage_chart(WORLD, &period).await.unwrap();
    assert_eq!(chart.consumed, "0");
    assert!(chart.pending);
    sqlx::raw_sql("CREATE TRIGGER fail_chart_time BEFORE INSERT ON resource_world_settlement_times BEGIN SELECT RAISE(ABORT,'fixture'); END;")
        .execute(&fixture).await.unwrap();
    assert!(ledger.settle_world(X1).await.is_err());
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 0);
    let world_receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_account_receipts WHERE execution_id=? AND account='World'",
    )
    .bind(X1)
    .fetch_one(&fixture)
    .await
    .unwrap();
    assert_eq!(world_receipts, 0);
    sqlx::raw_sql("DROP TRIGGER fail_chart_time")
        .execute(&fixture)
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    seconds.store(3, Ordering::Relaxed);
    ledger.settle_world(X1).await.unwrap();

    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    let review = ledger
        .prepare_usage_review(
            X1,
            reported(950),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            reading,
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(X4, &review.review_id, &clock, reading)
        .await
        .unwrap();

    let chart = ledger.world_usage_chart(WORLD, &period).await.unwrap();
    assert_eq!(chart.consumed, "1250");
    assert!(chart.pending);
    seconds.store(4, Ordering::Relaxed);
    assert_eq!(ledger.settle_world(X1).await.unwrap().delta, -300);
    seconds.store(8, Ordering::Relaxed);
    let chart = ledger.world_usage_chart(WORLD, &period).await.unwrap();
    assert_eq!(chart.consumed, "950");
    assert!(!chart.pending);
    let points: Vec<_> = chart
        .series
        .unwrap()
        .points
        .into_iter()
        .map(|point| (point.at_ms, point.consumed))
        .collect();
    assert_eq!(
        points,
        vec![
            (1000, "0".into()),
            (2000, "1250".into()),
            (4000, "950".into()),
            (8000, "950".into())
        ]
    );
    assert!(ledger.world_usage_chart(AGENT, &period).await.is_err());
    assert!(ledger.world_usage_chart(WORLD, X2).await.is_err());
    let revised = ledger
        .configure(
            X2,
            WORLD,
            1,
            WorldConfiguration {
                policy: Policy::Uncapped,
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            8000,
        )
        .await
        .unwrap();
    assert_eq!(revised.period_id, period);

    let review = ledger
        .prepare_usage_review(
            X1,
            reported(0),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            reading,
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(X3, &review.review_id, &clock, reading)
        .await
        .unwrap();
    seconds.store(9, Ordering::Relaxed);
    assert_eq!(ledger.settle_world(X1).await.unwrap().delta, -950);
    let zero = ledger.world_usage_chart(WORLD, &period).await.unwrap();
    assert_eq!(
        (zero.limit, zero.revision, zero.consumed),
        (None, 2, "0".into())
    );
    let points = zero.series.unwrap().points;
    assert!(points.iter().any(|point| point.consumed == "1250"));
    assert_eq!(points.last().unwrap().consumed, "0");

    let next = ledger
        .renew_manual(
            "77777777-7777-4777-8777-777777777775",
            WORLD,
            2,
            &mut clock,
            ClockReading {
                utc_ms: 10_000,
                monotonic_ms: 9000,
            },
        )
        .await
        .unwrap();
    seconds.store(11, Ordering::Relaxed);
    assert!(ledger.world_usage_chart(WORLD, &period).await.is_err());
    let fresh = ledger
        .world_usage_chart(WORLD, &next.period_id)
        .await
        .unwrap();
    assert_eq!(fresh.consumed, "0");
    let fresh_points = fresh.series.unwrap().points;
    assert_eq!(fresh_points.len(), 2);
    assert_eq!(fresh_points[0].at_ms, 10_000);
    assert_eq!(fresh_points[1].at_ms, 11_000);

    let review = ledger
        .prepare_usage_review(
            X1,
            reported(10),
            QuantityEvidenceSource::ProviderStatement,
            &clock,
            ClockReading {
                utc_ms: 10_000,
                monotonic_ms: 9000,
            },
        )
        .await
        .unwrap();
    ledger
        .approve_usage_review(
            "77777777-7777-4777-8777-777777777776",
            &review.review_id,
            &clock,
            ClockReading {
                utc_ms: 10_000,
                monotonic_ms: 9000,
            },
        )
        .await
        .unwrap();
    seconds.store(-1, Ordering::Relaxed);
    assert_eq!(ledger.settle_world(X1).await.unwrap().delta, 10);
    let late: (Option<i64>, String) = sqlx::query_as("SELECT settled_ms,period_id FROM resource_world_settlement_times WHERE execution_id=? ORDER BY usage_revision DESC LIMIT 1")
        .bind(X1).fetch_one(&fixture).await.unwrap();
    assert_eq!(late, (None, period.clone()));
    seconds.store(12, Ordering::Relaxed);
    let fresh = ledger
        .world_usage_chart(WORLD, &next.period_id)
        .await
        .unwrap();
    assert_eq!(fresh.consumed, "0");
    assert!(fresh.series.is_some());
    fixture.close().await;
    ledger.close().await;
}

#[tokio::test]
async fn period_adjustment_does_not_block_new_reservations_but_same_id_still_does() {
    use mederium_desktop::resource_ledger::period_adjustment::{
        Account, Change, Confirmation, Draft, Scope,
    };
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("dispatch.sqlite3");
    let (ledger, clock) = configured(ResourceLedger::open(&path).await.unwrap(), 1000).await;
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO worlds VALUES(?,1,1,json_object('id',?,'revision',1,'name','fixture'))",
    )
    .bind(WORLD)
    .bind(WORLD)
    .execute(&pool)
    .await
    .unwrap();
    let claimed = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&claimed, outcome(Some(1000), false))
        .await
        .unwrap();
    ledger.settle_world(X1).await.unwrap();
    let claims = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = claims().await;

    let period_id = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    let scope = Scope {
        world_id: WORLD.into(),
        account: Account::World,
        period_id,
    };
    let draft = Draft {
        scope,
        change: Change::Set {
            delta: "-200".into(),
            coverage_confirmed: true,
            reason: String::new(),
        },
    };
    let preview = serde_json::to_value(ledger.preview_adjustment(&draft).await.unwrap()).unwrap();
    assert_eq!(preview["after"], "800");
    ledger
        .confirm_adjustment(&Confirmation {
            draft,
            confirmation: preview["confirmation"].as_str().unwrap().into(),
            operation_id: X4.into(),
        })
        .await
        .unwrap();
    // Issue #340: a period usage adjustment is a reference/history value only
    // and no longer blocks new reservations; same-ID resend is still rejected.
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 10)], &clock, 1000)
        .await
        .unwrap();
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 10)], &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    assert!(ledger.execution(X2).await.unwrap().is_some());
    assert_eq!(claims().await, before);
}

// Issue #340 acceptance 5: with the world budget retired, the send-safety
// contracts remain: same-ID resend is rejected, an unknown communication is
// retained without automatic resend, and known-but-unsettled usage still
// blocks admission until a durable account update exists.
#[tokio::test]
async fn budget_retirement_keeps_same_id_and_unknown_no_resend_contracts() {
    let (ledger, clock) = fixture(100).await;
    let reserved = ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap()
        .remove(0);
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    // Same-ID reservation is rejected while the first execution exists.
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    // Same-ID claim is rejected after the one-time dispatch claim.
    assert!(matches!(
        ledger
            .claim_dispatch(&reserved, &identity(), &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    // Unknown usage stays Unknown and no automatic resend happens.
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_outcome(&claim, outcome(None, false))
        .await
        .unwrap();
    let history = ledger.usage_history(X1).await.unwrap();
    assert_eq!(history[0].total, None);
    assert!(matches!(
        ledger.settle_world(X1).await,
        Err(Error::AccountingReviewRequired)
    ));
    // Re-recording the same facts is idempotent; a different fact conflicts.
    ledger
        .record_outcome(&claim, outcome(None, false))
        .await
        .unwrap();
    assert!(matches!(
        ledger
            .record_outcome(&claim, outcome(Some(25), false))
            .await,
        Err(Error::Conflict)
    ));
    // Same-ID reserve still rejected after the unknown terminal fact.
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
}

// Issue #340 acceptance 5: known usage awaiting its durable settlement still
// blocks admission; after settlement the spent cap no longer blocks.
#[tokio::test]
async fn budget_retirement_keeps_known_usage_settlement_guard() {
    let (ledger, clock) = fixture(100).await;
    let claim = claim(&ledger, &clock, X1, 40).await;
    ledger
        .record_outcome(&claim, outcome(Some(25), true))
        .await
        .unwrap();
    // Known usage not yet settled blocks a new admission.
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X2, 10)], &clock, 1000)
            .await,
        Err(Error::AccountingReviewRequired)
    ));
    ledger.settle_world(X1).await.unwrap();
    // Settled known usage is recorded exactly once and no longer blocks.
    ledger
        .reserve_cohort(WORLD, 1, vec![request(X2, 10)], &clock, 1000)
        .await
        .unwrap();
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().consumed, 25);
}

// Issue #340 acceptance 5: a late response is attributed to the original
// execution period after a manual period renewal and is not double-recorded.
#[tokio::test]
async fn budget_retirement_keeps_late_usage_attribution_after_period_renewal() {
    let path =
        std::env::temp_dir().join(format!("mederium-late-usage-{}.db", uuid::Uuid::new_v4()));
    let (ledger, mut clock) = configured(ResourceLedger::open(&path).await.unwrap(), 100).await;
    let reserved = ledger
        .reserve_cohort(WORLD, 1, vec![request(X1, 40)], &clock, 1000)
        .await
        .unwrap()
        .remove(0);
    let old_period = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    ledger
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = ledger
        .claim_dispatch(&reserved, &identity(), &clock, 1000)
        .await
        .unwrap();
    ledger
        .renew_manual(
            &uuid::Uuid::new_v4().to_string(),
            WORLD,
            1,
            &mut clock,
            ClockReading {
                utc_ms: 2000,
                monotonic_ms: 1000,
            },
        )
        .await
        .unwrap();
    let new_period = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    assert_ne!(old_period, new_period);
    // The late response settles against the original period, once.
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_outcome(&claim, outcome(Some(25), true))
        .await
        .unwrap();
    let receipt = ledger.settle_world(X1).await.unwrap();
    assert_eq!((receipt.target, receipt.delta), (25, 25));
    assert_eq!(ledger.settle_world(X1).await.unwrap(), receipt);
    let history = ledger.usage_history(X1).await.unwrap();
    assert_eq!(history[0].total, Some(25));
    assert_eq!(history.len(), 1);
    ledger.close().await;
    let _ = std::fs::remove_file(path);
}

// Issue #340 acceptance 5: concurrent reservations of the same execution ID
// admit exactly one execution, and no new automatic retry is enabled.
#[tokio::test]
async fn budget_retirement_keeps_concurrent_same_id_admission_atomic() {
    let (ledger, clock) = fixture(100).await;
    let (first, second) = tokio::join!(
        ledger.reserve_cohort(WORLD, 1, vec![request(X1, 10)], &clock, 1000),
        ledger.reserve_cohort(WORLD, 1, vec![request(X1, 10)], &clock, 1000),
    );
    let successes = usize::from(first.is_ok()) + usize::from(second.is_ok());
    assert_eq!(successes, 1);
    let failure = if first.is_err() { first } else { second };
    assert!(matches!(failure, Err(Error::AlreadySent)));
    assert!(ledger.execution(X1).await.unwrap().is_some());
}

// Issue #340 acceptance 6: two worlds without any budget configuration keep
// independent usage records and both admit new work.
#[tokio::test]
async fn budget_retirement_keeps_worlds_independent_without_budget_configuration() {
    use mederium_desktop::generation2::Generation2Store;
    let root = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(root.path()).await.unwrap();
    store
        .register_samples(mederium_desktop::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let world_id = world.id.clone();
    store.close().await;

    // A second independent world with no budget configuration.
    let store = Generation2Store::open(root.path()).await.unwrap();
    let second_world = "11111111-1111-4111-8111-111111111112";
    store
        .save_world(mederium_desktop::catalog::WorldDto {
            id: second_world.into(),
            name: "second".into(),
            markdown: "second".into(),
            revision: 0,
            interval_seconds: 180,
        })
        .await
        .unwrap();
    store
        .save_place(mederium_desktop::catalog::PlaceDto {
            id: "22222222-2222-4222-8222-222222222223".into(),
            world_id: second_world.into(),
            name: "second place".into(),
            markdown: "second place".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(root.path().join("generation-2").join("mederium.db")),
        )
        .await
        .unwrap();
    let settings: i64 = sqlx::query_scalar("SELECT count(*) FROM world_token_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(settings, 0);
    let worlds: Vec<String> = sqlx::query_scalar("SELECT id FROM worlds ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(worlds.contains(&world_id));
    assert!(worlds.contains(&second_world.to_owned()));
    let places: Vec<String> = sqlx::query_scalar("SELECT id FROM places ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    pool.close().await;
    assert!(places.contains(&"22222222-2222-4222-8222-222222222223".to_owned()));
    let catalog = store.catalog().await.unwrap();
    assert_eq!(catalog.world.unwrap().id, world_id);
    store.close().await;
}
