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
fn facts() -> NativeRequestFacts {
    NativeRequestFacts {
        connection_id: "55555555-5555-4555-8555-555555555555".into(),
        connection_name: "offline fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "offline-fixture".into(),
        connection_revision: 1,
        profile_revision: 1,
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
    PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        Some(TURN),
        TokenPurpose::Decision,
        ReservationBound::new(0, amount, amount, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
    )
    .unwrap()
}
async fn fixture(cap: i64) -> (ResourceLedger, ResourceClockSession) {
    let ledger = ResourceLedger::memory().await.unwrap();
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
    (ledger, clock)
}
#[tokio::test]
async fn reservation_is_all_or_nothing_and_an_execution_id_cannot_be_registered_twice() {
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
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 70);
    assert_eq!(
        ledger
            .execution(X1)
            .await
            .unwrap()
            .unwrap()
            .reservation_total,
        30
    );
    assert!(matches!(
        ledger
            .reserve_cohort(
                WORLD,
                1,
                vec![request(X3, 20), request(X4, 20)],
                &clock,
                1000
            )
            .await,
        Err(Error::BudgetInsufficient)
    ));
    assert!(ledger.execution(X3).await.unwrap().is_none());
    assert!(ledger.execution(X4).await.unwrap().is_none());
    assert!(matches!(
        ledger
            .reserve_cohort(WORLD, 1, vec![request(X1, 1)], &clock, 1000)
            .await,
        Err(Error::AlreadySent)
    ));
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 70);
}
#[tokio::test]
async fn concurrent_cohorts_cannot_spend_the_same_available_tokens() {
    let (ledger, clock) = fixture(100).await;
    let (first, second) = tokio::join!(
        ledger.reserve_cohort(WORLD, 1, vec![request(X1, 60)], &clock, 1000),
        ledger.reserve_cohort(WORLD, 1, vec![request(X2, 60)], &clock, 1000),
    );
    assert_eq!(usize::from(first.is_ok()) + usize::from(second.is_ok()), 1);
    assert!(matches!(
        (&first, &second),
        (Ok(_), Err(Error::BudgetInsufficient)) | (Err(Error::BudgetInsufficient), Ok(_))
    ));
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 60);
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
    assert!(matches!(
        ledger
            .claim_dispatch(&reserved, &identity(), &clock, 1000)
            .await,
        Err(Error::StaleBudgetSnapshot)
    ));
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 40);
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
async fn independent_sqlite_pools_cannot_reserve_the_same_remaining_budget() {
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
    let (a, b) = tokio::join!(
        first.reserve_cohort(WORLD, 1, vec![request(X1, 60)], &clock, 1000),
        second.reserve_cohort(WORLD, 1, vec![request(X2, 60)], &clock, 1000)
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert!(matches!(
        (&a, &b),
        (Ok(_), Err(Error::BudgetInsufficient)) | (Err(Error::BudgetInsufficient), Ok(_))
    ));
    assert_eq!(first.world(WORLD).await.unwrap().unwrap().held, 60);
    first.close().await;
    second.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn cohort_failure_cannot_leave_a_registered_prefix_or_partial_hold() {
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
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER stop_second_resource_hold BEFORE INSERT ON resource_world_holds WHEN NEW.execution_id='77777777-7777-4777-8777-777777777772' BEGIN SELECT RAISE(ABORT,'fixture-hold'); END").execute(&pool).await.unwrap();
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
async fn registered_request_snapshot_and_hold_history_cannot_be_rewritten_or_deleted() {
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
        sqlx::query("UPDATE resource_executions SET reservation_total=1 WHERE id=?")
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
    assert!(
        sqlx::query("DELETE FROM resource_world_holds WHERE execution_id=?")
            .bind(X1)
            .execute(&pool)
            .await
            .is_err()
    );
    assert_eq!(
        ledger
            .execution(X1)
            .await
            .unwrap()
            .unwrap()
            .reservation_total,
        40
    );
    assert_eq!(ledger.world(WORLD).await.unwrap().unwrap().held, 40);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
