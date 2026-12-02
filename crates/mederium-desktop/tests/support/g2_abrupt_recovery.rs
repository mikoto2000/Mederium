//! Real process exit, with no destructor/pool-close/checkpoint and no HTTP.
//! These ledger fixtures are not normal simulation turns or C5 turn evidence.
use super::*;
use mederium_desktop::resource_ledger::{NativeOutcome, ResultFact};
use mederium_domain::Error;

const TURN: &str = "44444444-4444-4444-8444-444444444444";
const DECISION: &str = "77777777-7777-4777-8777-777777777772";

fn decision(id: &str) -> PreparedResourceRequest {
    PreparedResourceRequest::from_native_snapshot(
        id,
        Some(AGENT),
        Some(TURN),
        TokenPurpose::Decision,
        ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity_for("decision-v4", Some(0)),
    )
    .unwrap()
}

async fn assess(product: &Generation2Store, clock: &ResourceClockSession) {
    let reserved = product
        .resources()
        .begin_stamina(
            StaminaPreparation::from_native_snapshot(WORLD, 1, 1, "soul", request()).unwrap(),
            clock,
            1000,
        )
        .await
        .unwrap();
    product
        .resources()
        .record_send_intent(&reserved, clock, 1000)
        .await
        .unwrap();
    let claim = product
        .resources()
        .claim_dispatch(&reserved, &identity(), clock, 1000)
        .await
        .unwrap();
    product
        .resources()
        .record_headers(&claim, 200)
        .await
        .unwrap();
    product
        .resources()
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            usage(Some(0)),
            Some(r#"{"staminaLevel":3,"reason":"標準"}"#),
            &[],
        )
        .await
        .unwrap();
    product.resources().finish_stamina(EXEC).await.unwrap();
    product.resources().settle_world(EXEC).await.unwrap();
}

#[test]
fn g2_abrupt_exit_worker() {
    let Some(directory) = std::env::var_os("MEDERIUM_G2_CRASH_DIRECTORY") else {
        return;
    };
    let directory = std::path::PathBuf::from(directory);
    assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
    let name = directory.file_name().unwrap().to_str().unwrap();
    uuid::Uuid::parse_str(name.strip_prefix("mederium-g2-abrupt-").unwrap()).unwrap();
    assert!(
        !directory.exists(),
        "worker only creates its own fresh fixture"
    );
    let stage = std::env::var("MEDERIUM_G2_CRASH_STAGE").unwrap();
    assert!(matches!(
        stage.as_str(),
        "reserved" | "intent" | "claimed" | "partial" | "overrun"
    ));
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let (product, clock) = fixture(&directory).await;
        assess(&product, &clock).await;
        let reserved = product
            .resources()
            .reserve_cohort(WORLD, 1, vec![decision(DECISION)], &clock, 1000)
            .await
            .unwrap()
            .pop()
            .unwrap();
        if stage != "reserved" {
            product
                .resources()
                .record_send_intent(&reserved, &clock, 1000)
                .await
                .unwrap();
        }
        if !matches!(stage.as_str(), "reserved" | "intent") {
            let claim = product
                .resources()
                .claim_dispatch(
                    &reserved,
                    &identity_for("decision-v4", Some(0)),
                    &clock,
                    1000,
                )
                .await
                .unwrap();
            if matches!(stage.as_str(), "partial" | "overrun") {
                product
                    .resources()
                    .record_headers(&claim, 200)
                    .await
                    .unwrap();
                product
                    .resources()
                    .record_outcome(
                        &claim,
                        NativeOutcome {
                            communication: CommunicationFact::Response,
                            result: ResultFact::Valid,
                            usage: usage(Some(if stage == "overrun" { 41 } else { 7 })),
                        },
                    )
                    .await
                    .unwrap();
                // World is committed; Energy must be completed after restart.
                product.resources().settle_world(DECISION).await.unwrap();
            }
        }
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(directory.join("generation-2/mederium.db"))
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES(?,1,'{}',?)",
        )
        .bind(TURN)
        .bind(serde_json::json!([AGENT]).to_string())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&pool)
            .await
            .unwrap();
        // Deliberately skip all Rust destructors, including the live pool/lock.
        std::process::exit(71);
    });
}

#[test]
fn g2_abrupt_exit_preserves_claims_unknown_and_independent_account_commits() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    for stage in ["reserved", "intent", "claimed", "partial", "overrun"] {
        let directory =
            std::env::temp_dir().join(format!("mederium-g2-abrupt-{}", uuid::Uuid::new_v4()));
        assert!(!directory.exists());
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "abrupt_recovery::g2_abrupt_exit_worker"])
            .env("MEDERIUM_G2_CRASH_DIRECTORY", &directory)
            .env("MEDERIUM_G2_CRASH_STAGE", stage)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(71), "{stage}");
        runtime.block_on(async {
            // A second reopen must neither repeat accounting nor create claims.
            for _ in 0..2 {
                let product = Generation2Store::open(&directory).await.unwrap();
                assert_eq!(product.lifecycle().await.unwrap(), "Paused");
                let world = product.resources().world(WORLD).await.unwrap().unwrap();
                let energy = product.resources().resource_resident(AGENT).await.unwrap()
                    .unwrap().energy.unwrap();
                let (cost, held) = match stage {
                    "claimed" => (0, 40),
                    "partial" => (7, 0),
                    "overrun" => (41, 0),
                    _ => (0, 0),
                };
                assert_eq!((world.consumed, world.held), (cost, held), "{stage}");
                assert_eq!((energy.raw(), energy.held()), (100000-cost, held), "{stage}");
                let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1)
                    .connect_with(sqlx::sqlite::SqliteConnectOptions::new()
                        .filename(directory.join("generation-2/mederium.db")))
                    .await.unwrap();
                let terminal: (String, bool) = sqlx::query_as(
                    "SELECT t.outcome,c.run_intent FROM simulation_turns t CROSS JOIN checkpoint c WHERE t.id=?")
                    .bind(TURN).fetch_one(&pool).await.unwrap();
                assert_eq!(terminal, ("interrupted".into(), false));
                let count: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
                    .fetch_one(&pool).await.unwrap();
                assert_eq!(count, 2);
                let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?")
                    .bind(DECISION).fetch_one(&pool).await.unwrap();
                assert_eq!(claims, i64::from(!matches!(stage, "reserved" | "intent")));
                let events: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM simulation_events)+(SELECT count(*) FROM experienced_turns)")
                    .fetch_one(&pool).await.unwrap();
                assert_eq!(events, 0);
                if matches!(stage, "partial" | "overrun") {
                    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_account_versions WHERE execution_id=?")
                        .bind(DECISION).fetch_one(&pool).await.unwrap();
                    assert_eq!(accounts, 2);
                }
                let mut clock = product.resources().clock_session().await.unwrap();
                product.resources().observe_clock(&mut clock, ClockReading {
                    utc_ms: 1000, monotonic_ms: 0,
                }).await.unwrap();
                assert!(product.resources().reserve_cohort(WORLD,1,
                    vec![decision(DECISION)],&clock,1000).await.is_err());
                if matches!(stage, "claimed" | "overrun") {
                    let result = product.resources().reserve_cohort(WORLD,1,
                        vec![decision("77777777-7777-4777-8777-777777777773")],&clock,1000).await;
                    assert!(matches!(result, Err(Error::AccountingReviewRequired)), "{stage}");
                }
                pool.close().await;
                product.close().await;
            }
        });
        cleanup(&directory);
    }
}
