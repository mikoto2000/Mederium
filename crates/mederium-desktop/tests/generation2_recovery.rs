use mederium_desktop::{
    catalog::{AgentDto, WorldDto},
    generation2::Generation2Store,
    resource_ledger::{
        CommunicationFact, NativeRequestFacts, PreparedResourceRequest, RequestIdentity,
        ResidentAssessmentState, ResourceClockSession, ResourceUsage, StaminaPreparation,
        TokenPurpose, WorldConfiguration,
    },
};
use mederium_domain::{
    budget::ClockReading,
    resources::{
        usage::{BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound},
        world::{Cycle, Policy},
    },
};
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const AGENT: &str = "33333333-3333-4333-8333-333333333333";
const EXEC: &str = "77777777-7777-4777-8777-777777777771";

#[path = "support/g2_abrupt_recovery.rs"]
mod abrupt_recovery;
fn identity() -> RequestIdentity {
    identity_for("stamina-v1", None)
}
fn identity_for(version: &str, memory_revision: Option<i64>) -> RequestIdentity {
    RequestIdentity::from_native_facts(facts_for(version, memory_revision)).unwrap()
}
fn facts_for(version: &str, memory_revision: Option<i64>) -> NativeRequestFacts {
    NativeRequestFacts {
        connection_id: "55555555-5555-4555-8555-555555555555".into(),
        connection_name: "offline fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "offline fixture".into(),
        model_name: "offline fixture model".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision: Some(1),
        memory_revision,
        prompt_version: version.into(),
        payload_sha256: "a".repeat(64),
        safety_sha256: "b".repeat(64),
    }
}
fn request() -> PreparedResourceRequest {
    PreparedResourceRequest::from_native_snapshot(
        EXEC,
        Some(AGENT),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity(),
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
async fn fixture(dir: &std::path::Path) -> (Generation2Store, ResourceClockSession) {
    let product = Generation2Store::open(dir).await.unwrap();
    product
        .save_world(WorldDto {
            id: WORLD.into(),
            name: "world".into(),
            markdown: "world".into(),
            revision: 0,
            interval_seconds: 180,
            memory_turns: 100,
            compression_percent: 20,
        })
        .await
        .unwrap();
    product
        .save_agent(AgentDto {
            id: AGENT.into(),
            world_id: WORLD.into(),
            name: "resident".into(),
            markdown: "soul".into(),
            revision: 0,
            model_profile_id: None,
            icon_data_url: None,
        })
        .await
        .unwrap();
    product
        .resources()
        .configure(
            "88888888-8888-4888-8888-888888888888",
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
    let mut clock = product.resources().clock_session().await.unwrap();
    product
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
    (product, clock)
}
fn cleanup(dir: &std::path::Path) {
    std::fs::remove_file(dir.join("generation-2/mederium.db")).unwrap();
    std::fs::remove_file(dir.join("generation-2/mederium.lock")).unwrap();
    std::fs::remove_dir(dir.join("generation-2")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[tokio::test]
async fn restart_interrupts_the_turn_without_normal_recovery_and_applies_accepted_care_after_cost()
{
    for with_care in [false, true] {
        let dir =
            std::env::temp_dir().join(format!("mederium-g2-turn-restart-{}", uuid::Uuid::new_v4()));
        let (product, clock) = fixture(&dir).await;
        let r = product
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(WORLD, 1, 1, "soul", request()).unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        product
            .resources()
            .record_send_intent(&r, &clock, 1000)
            .await
            .unwrap();
        let c = product
            .resources()
            .claim_dispatch(&r, &identity(), &clock, 1000)
            .await
            .unwrap();
        product.resources().record_headers(&c, 200).await.unwrap();
        product
            .resources()
            .record_stamina_observation(
                &c,
                CommunicationFact::Response,
                usage(Some(0)),
                Some(r#"{"staminaLevel":3,"reason":"標準"}"#),
                &[],
            )
            .await
            .unwrap();
        product.resources().finish_stamina(EXEC).await.unwrap();
        product.resources().settle_world(EXEC).await.unwrap();
        let turn = "44444444-4444-4444-8444-444444444444";
        let x = "77777777-7777-4777-8777-777777777772";
        let identity = identity_for("decision-v4", Some(0));
        let request = PreparedResourceRequest::from_native_snapshot(
            x,
            Some(AGENT),
            Some(turn),
            TokenPurpose::Decision,
            ReservationBound::new(0, 40, 200, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            identity.clone(),
        )
        .unwrap();
        let r = product
            .resources()
            .reserve_cohort(WORLD, 1, vec![request], &clock, 1000)
            .await
            .unwrap()
            .pop()
            .unwrap();
        product
            .resources()
            .record_send_intent(&r, &clock, 1000)
            .await
            .unwrap();
        let c = product
            .resources()
            .claim_dispatch(&r, &identity, &clock, 1000)
            .await
            .unwrap();
        product.resources().record_headers(&c, 200).await.unwrap();
        product
            .resources()
            .record_outcome(
                &c,
                mederium_desktop::resource_ledger::NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: mederium_desktop::resource_ledger::ResultFact::Valid,
                    usage: usage(Some(7)),
                },
            )
            .await
            .unwrap();
        let care = "99999999-9999-4999-8999-999999999999";
        if with_care {
            product.resources().accept_care(care, WORLD).await.unwrap();
        }
        let path = dir.join("generation-2/mederium.db");
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(&path)
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES(?,1,?,?)").bind(turn).bind(serde_json::json!({"world":"world","place":"place","agents":[{"id":AGENT,"name":"resident"}]}).to_string()).bind(serde_json::json!([AGENT]).to_string()).execute(&pool).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO management_receipts VALUES('theme','fixture')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO publication_pending(command_id,kind,text) VALUES('theme','ThemeIntroduced','keep theme')").execute(&pool).await.unwrap();
        pool.close().await;
        product.close().await;
        let reopened = Generation2Store::open(&dir).await.unwrap();
        assert_eq!(reopened.lifecycle().await.unwrap(), "Paused");
        let energy = reopened
            .resources()
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        assert_eq!(
            (energy.raw(), energy.held()),
            (if with_care { 100000 } else { 99993 }, 0)
        );
        assert_eq!(
            reopened
                .resources()
                .world(WORLD)
                .await
                .unwrap()
                .unwrap()
                .consumed,
            7
        );
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
        let terminal: String =
            sqlx::query_scalar("SELECT outcome FROM simulation_turns WHERE id=?")
                .bind(turn)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(terminal, "interrupted");
        let intent: bool = sqlx::query_scalar("SELECT run_intent FROM checkpoint")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(!intent);
        let events: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_events")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(events, 0);
        let experienced: i64 = sqlx::query_scalar("SELECT count(*) FROM experienced_turns")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(experienced, 0);
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM publication_pending")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(pending, 1);
        if with_care {
            let credit: (i64, i64) = sqlx::query_as(
                "SELECT requested,applied FROM care_energy_receipts WHERE command_id=?",
            )
            .bind(care)
            .fetch_one(&pool)
            .await
            .unwrap();
            assert_eq!(credit, (25000, 7));
        }
        pool.close().await;
        reopened.close().await;
        let again = Generation2Store::open(&dir).await.unwrap();
        assert_eq!(
            again
                .resources()
                .resource_resident(AGENT)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            if with_care { 100000 } else { 99993 }
        );
        again.close().await;
        cleanup(&dir);
    }
}

#[tokio::test]
async fn restart_recovers_stamina_facts_without_resending_or_converting_unknown_to_zero() {
    for case in ["unclaimed", "unknown", "candidate", "candidate-unknown"] {
        let dir =
            std::env::temp_dir().join(format!("mederium-g2-restart-{}", uuid::Uuid::new_v4()));
        let (product, clock) = fixture(&dir).await;
        let reserved = product
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(WORLD, 1, 1, "soul", request()).unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        if case != "unclaimed" {
            product
                .resources()
                .record_send_intent(&reserved, &clock, 1000)
                .await
                .unwrap();
            let claim = product
                .resources()
                .claim_dispatch(&reserved, &identity(), &clock, 1000)
                .await
                .unwrap();
            if case.starts_with("candidate") {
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
                        usage(if case == "candidate" { Some(7) } else { None }),
                        Some(r#"{"staminaLevel":3,"reason":"標準"}"#),
                        &[],
                    )
                    .await
                    .unwrap();
            }
        }
        product.close().await;
        let reopened = Generation2Store::open(&dir).await.unwrap();
        assert_eq!(reopened.lifecycle().await.unwrap(), "Paused");
        let resident = reopened
            .resources()
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap();
        let world = reopened.resources().world(WORLD).await.unwrap().unwrap();
        let history = reopened.resources().usage_history(EXEC).await.unwrap();
        match case {
            "unclaimed" => {
                assert_eq!(resident.state, ResidentAssessmentState::Pending);
                assert!(resident.energy.is_none());
                assert_eq!((world.consumed, world.held), (0, 0));
                assert!(history.is_empty());
            }
            "unknown" => {
                assert_eq!(resident.state, ResidentAssessmentState::Pending);
                assert!(resident.energy.is_none());
                assert_eq!((world.consumed, world.held), (0, 40));
                assert_eq!(history.len(), 1);
                assert_eq!(history[0].total, None);
            }
            _ => {
                assert_eq!(resident.state, ResidentAssessmentState::Assessed);
                assert_eq!(resident.energy.unwrap().raw(), 100000);
                assert_eq!(
                    (world.consumed, world.held),
                    if case == "candidate" { (7, 0) } else { (0, 40) }
                );
                assert_eq!(
                    history[0].total,
                    if case == "candidate" { Some(7) } else { None }
                );
            }
        }
        let mut new_clock = reopened.resources().clock_session().await.unwrap();
        reopened
            .resources()
            .observe_clock(
                &mut new_clock,
                ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
        assert!(reopened
            .resources()
            .record_send_intent(&reserved, &new_clock, 1000)
            .await
            .is_err());
        let path = dir.join("generation-2/mederium.db");
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        if case.starts_with("candidate") {
            sqlx::query("UPDATE resident_energy SET raw=50000 WHERE agent_id=?")
                .bind(AGENT)
                .execute(&pool)
                .await
                .unwrap();
        }
        pool.close().await;
        reopened.close().await;
        let again = Generation2Store::open(&dir).await.unwrap();
        if case.starts_with("candidate") {
            assert_eq!(
                again
                    .resources()
                    .resource_resident(AGENT)
                    .await
                    .unwrap()
                    .unwrap()
                    .energy
                    .unwrap()
                    .raw(),
                50000
            );
        }
        assert_eq!(
            again.resources().world(WORLD).await.unwrap().unwrap().held,
            if case == "unknown" || case == "candidate-unknown" {
                40
            } else {
                0
            }
        );
        again.close().await;
        cleanup(&dir);
    }
}

#[tokio::test]
async fn restart_closes_only_incomplete_claimed_metadata_without_zero_usage_or_resend() {
    let dir = std::env::temp_dir().join(format!(
        "mederium-g2-count-restart-{}",
        uuid::Uuid::new_v4()
    ));
    let (product, clock) = fixture(&dir).await;
    let payload = mederium_desktop::resource_payload::FrozenResourcePayload::for_stamina(
        "offline-fixture",
        40,
        "soul",
    )
    .unwrap();
    let mut facts = facts_for("stamina-v1", None);
    facts.payload_sha256 = payload.payload_sha256();
    facts.model_id = "offline-fixture".into();
    let identity = RequestIdentity::from_native_facts(facts).unwrap();
    let count = "77777777-7777-4777-8777-777777777772";
    let reserved = product
        .resources()
        .prepare_metadata_count(count, EXEC, &payload, &identity, &clock, 1000)
        .await
        .unwrap();
    let claim = product
        .resources()
        .claim_metadata_count(&reserved, &identity, &clock, 1000)
        .await
        .unwrap();
    product
        .resources()
        .record_metadata_headers(&claim, 200)
        .await
        .unwrap();
    product
        .resources()
        .prepare_metadata_count(
            "77777777-7777-4777-8777-777777777773",
            "77777777-7777-4777-8777-777777777774",
            &payload,
            &identity,
            &clock,
            1000,
        )
        .await
        .unwrap();
    product.close().await;
    for _ in 0..2 {
        let product = Generation2Store::open(&dir).await.unwrap();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(dir.join("generation-2/mederium.db"))
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        let completion: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT status,input_tokens FROM resource_metadata_completions WHERE count_id=?",
        )
        .bind(count)
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert_eq!(completion, Some(("Failed".into(), None)));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_completions")
                .fetch_one(&pool)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
        assert!(product
            .resources()
            .record_metadata_headers(&claim, 200)
            .await
            .is_err());
        let world = product.resources().world(WORLD).await.unwrap().unwrap();
        assert_eq!((world.consumed, world.held), (0, 0));
        pool.close().await;
        product.close().await;
    }
    cleanup(&dir);
}
