use super::admission::*;
use std::path::PathBuf;
use uuid::Uuid;

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("mederium-budget-{}", Uuid::new_v4()));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

fn quota(cost: i64, tokens: i64, requests: i64) -> Amount {
    Amount {
        cost,
        tokens,
        requests,
    }
}

#[tokio::test]
async fn experiment_admission_reserves_once_and_preserves_hold_after_reopen() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("budget.sqlite");
    let (plan, claim) = fixture();
    let ledger = Ledger::create(&path, &plan).await.unwrap();
    ledger.reserve(&claim, 10).await.unwrap();
    assert_eq!(
        ledger.reserve(&claim, 10).await.unwrap_err(),
        Refusal::Duplicate
    );
    let saved = ledger.totals(&plan.trial).await.unwrap();
    assert_eq!(saved.held, quota(10, 100, 1));
    assert_eq!(saved.spent, quota(0, 0, 0));
    ledger.close().await;
    let reopened = Ledger::open(&path).await.unwrap();
    let mut second = claim.clone();
    second.execution = uuid::Uuid::new_v4();
    assert_eq!(
        reopened.reserve(&second, 11).await.unwrap_err(),
        Refusal::Unresolved
    );
    assert_eq!(reopened.totals(&plan.trial).await.unwrap().held, saved.held);
}

#[tokio::test]
async fn experiment_admission_rejects_mismatches_and_limits_and_settles_idempotently() {
    let directory = TempDir::new().unwrap();
    let (plan, claim) = fixture();
    let ledger = Ledger::create(&directory.path().join("budget.sqlite"), &plan)
        .await
        .unwrap();
    let mut wrong = claim.clone();
    wrong.model = "wrong".into();
    let mut wrong_route = claim.clone();
    wrong_route.route = "https://different.invalid/v1".into();
    let mut wrong_purpose = claim.clone();
    wrong_purpose.purpose = "Decision".into();
    let mut wrong_data = claim.clone();
    wrong_data.data.push("extraScope".into());
    let mut wrong_version = claim.clone();
    wrong_version.approval_version = 2;
    let mut wrong_credential = claim.clone();
    wrong_credential.credential_revision = Some(2);
    for wrong in [
        wrong,
        wrong_route,
        wrong_purpose,
        wrong_data,
        wrong_version,
        wrong_credential,
    ] {
        assert_eq!(
            ledger.reserve(&wrong, 10).await.unwrap_err(),
            Refusal::Unapproved
        );
    }
    assert_eq!(
        ledger.reserve(&claim, 1000).await.unwrap_err(),
        Refusal::Expired
    );
    ledger.reserve(&claim, 10).await.unwrap();
    assert_eq!(
        ledger
            .settle(&claim, Some((1, quota(11, 80, 1))))
            .await
            .unwrap_err(),
        Refusal::MissingEvidence
    );
    assert_eq!(
        ledger.totals(&plan.trial).await.unwrap().held,
        quota(10, 100, 1)
    );
    ledger
        .settle(&claim, Some((1, quota(8, 80, 1))))
        .await
        .unwrap();
    ledger
        .settle(&claim, Some((1, quota(8, 80, 1))))
        .await
        .unwrap();
    assert_eq!(
        ledger.totals(&plan.trial).await.unwrap().spent,
        quota(8, 80, 1)
    );
    let mut another = claim.clone();
    another.execution = uuid::Uuid::new_v4();
    ledger.reserve(&another, 10).await.unwrap();
    ledger
        .settle(&another, Some((1, quota(8, 80, 1))))
        .await
        .unwrap();
    let mut exhausted = another;
    exhausted.execution = uuid::Uuid::new_v4();
    assert_eq!(
        ledger.reserve(&exhausted, 11).await.unwrap_err(),
        Refusal::Limit
    );
}

pub(crate) fn fixture() -> (Grant, Claim) {
    let experiment = uuid::Uuid::new_v4();
    let trial = uuid::Uuid::new_v4();
    let id = uuid::Uuid::new_v4();
    let plan = Grant {
        id,
        version: 1,
        experiment,
        trial,
        phase: 0,
        route: "https://fixture.invalid/v1".into(),
        model: "fixture".into(),
        connection_id: Uuid::new_v4(),
        profile_id: Uuid::new_v4(),
        connection_revision: 1,
        route_revision: 1,
        profile_revision: 1,
        contract_revision: 1,
        credential_revision: None,
        purposes: vec!["Summary".into()],
        data: vec!["ownMemorySource".into()],
        not_before_ms: 1,
        expires_ms: 1000,
        experiment_limit: quota(20, 200, 2),
        trial_limit: quota(20, 200, 2),
        max_wire_bytes: 1024,
        max_output_tokens: 30,
        ceiling: quota(10, 100, 1),
        resource: ResourceCondition::Unrestricted { lease: None },
        pricing: None,
        configuration_sha256: None,
        provider_api: None,
        issuer_public_key: None,
        transport: TransportClass::Fake,
    };
    let claim = Claim {
        approval: id,
        approval_version: 1,
        experiment,
        trial,
        phase: 0,
        execution: uuid::Uuid::new_v4(),
        route: plan.route.clone(),
        model: plan.model.clone(),
        connection_id: plan.connection_id,
        profile_id: plan.profile_id,
        connection_revision: 1,
        route_revision: 1,
        profile_revision: 1,
        contract_revision: 1,
        credential_revision: None,
        purpose: "Summary".into(),
        data: vec!["ownMemorySource".into()],
        wire_bytes: 100,
        output_tokens: 30,
        wire_digest: "a".repeat(64),
        transport: TransportClass::Fake,
    };
    (plan, claim)
}

#[tokio::test]
async fn experiment_admission_parallel_calls_cannot_spend_the_same_capacity() {
    let directory = TempDir::new().unwrap();
    let (plan, claim) = fixture();
    let ledger = Ledger::create(&directory.path().join("budget.sqlite"), &plan)
        .await
        .unwrap();
    let mut second = claim.clone();
    second.execution = Uuid::new_v4();
    let (a, b) = tokio::join!(ledger.reserve(&claim, 10), ledger.reserve(&second, 10));
    assert!(matches!(
        (&a, &b),
        (Ok(()), Err(Refusal::Unresolved)) | (Err(Refusal::Unresolved), Ok(()))
    ));
    let mut fork_grant = plan.clone();
    fork_grant.id = Uuid::new_v4();
    fork_grant.trial = Uuid::new_v4();
    ledger.authorize(&fork_grant).await.unwrap();
    let fork = Claim {
        execution: Uuid::new_v4(),
        trial: fork_grant.trial,
        approval: fork_grant.id,
        ..claim.clone()
    };
    assert_eq!(
        ledger.reserve(&fork, 11).await.unwrap_err(),
        Refusal::Unresolved
    );
    assert_eq!(
        ledger.totals(&fork_grant.trial).await.unwrap().held,
        Amount::default()
    );
}

#[tokio::test]
async fn experiment_admission_resource_modes_require_rights_and_respect_exclusive_overlap() {
    let directory = TempDir::new().unwrap();
    let (mut plan, claim) = fixture();
    let lease_id = Uuid::new_v4();
    plan.resource = ResourceCondition::Exclusive { lease: lease_id };
    let ledger = Ledger::create(&directory.path().join("budget.sqlite"), &plan)
        .await
        .unwrap();
    assert_eq!(
        ledger.reserve(&claim, 10).await.unwrap_err(),
        Refusal::ResourceUnavailable
    );
    let mut exclusive = Lease {
        id: lease_id,
        experiment: plan.experiment,
        trial: plan.trial,
        keys: vec!["gpu:fixture".into(), "service:fixture".into()],
        allocation: Allocation::DedicatedEnforced,
        allocation_proof_sha256: "c".repeat(64),
        valid_until_ms: 50,
        observation: None,
    };
    ledger.record_lease(&exclusive).await.unwrap();
    let mut shared = Lease {
        id: Uuid::new_v4(),
        trial: Uuid::new_v4(),
        allocation: Allocation::SharedAuthorized,
        ..exclusive.clone()
    };
    assert_eq!(
        ledger.record_lease(&shared).await.unwrap_err(),
        Refusal::ResourceUnavailable
    );
    assert_eq!(
        ledger.reserve(&claim, 50).await.unwrap_err(),
        Refusal::ResourceUnavailable
    );
    exclusive.valid_until_ms = 80;
    ledger.record_lease(&exclusive).await.unwrap();
    ledger.reserve(&claim, 55).await.unwrap();
    ledger
        .settle(&claim, Some((1, quota(1, 30, 1))))
        .await
        .unwrap();
    shared.keys = vec!["gpu:fixture-2".into()];
    shared.valid_until_ms = 80;
    shared.observation = Some(Observation::Missing {
        observed_ms: 50,
        reason: "NoTelemetry".into(),
    });
    ledger.record_lease(&shared).await.unwrap();
    let grant = Grant {
        id: Uuid::new_v4(),
        trial: shared.trial,
        resource: ResourceCondition::MonitoredShared {
            lease: shared.id,
            allow_monitoring_gap: false,
        },
        ..plan
    };
    ledger.authorize(&grant).await.unwrap();
    let shared_claim = Claim {
        approval: grant.id,
        trial: grant.trial,
        execution: Uuid::new_v4(),
        ..claim
    };
    assert_eq!(
        ledger.reserve(&shared_claim, 55).await.unwrap_err(),
        Refusal::ResourceUnavailable
    );
    shared.observation = Some(Observation::Current {
        observed_ms: 54,
        valid_until_ms: 60,
        competition: true,
    });
    ledger.record_lease(&shared).await.unwrap();
    ledger.reserve(&shared_claim, 55).await.unwrap();
}

#[tokio::test]
async fn experiment_admission_owner_loss_revocation_and_drain_order() {
    use serde_json::{json, to_vec};
    use sha2::{Digest, Sha256};
    for before in [true, false] {
        for action in ["revoke", "owner-lost", "release"] {
            let directory = TempDir::new().unwrap();
            let (mut plan, claim) = fixture();
            let lease = Lease {
                id: Uuid::new_v4(),
                experiment: plan.experiment,
                trial: plan.trial,
                keys: vec!["fixture:accelerator".into()],
                allocation: Allocation::DedicatedEnforced,
                allocation_proof_sha256: "b".repeat(64),
                valid_until_ms: i64::MAX,
                observation: None,
            };
            plan.resource = ResourceCondition::Exclusive { lease: lease.id };
            let ledger = Ledger::create(&directory.path().join("budget.sqlite"), &plan)
                .await
                .unwrap();
            ledger.fixture_allocation(&plan, &lease).await.unwrap();
            let owner = Uuid::new_v4();
            let event = |action: &str, rev: i64| {
                let mut terms = json!({"experiment":plan.experiment,"trial":plan.trial,"lease":lease.id,
                    "issuer":"fixture","expectedRevision":rev,"action":action,"sourceSha256":format!("{:x}",Sha256::digest(b"operator"))});
                if action.ends_with("release") {
                    terms["externalDrained"] = json!(true);
                }
                serde_json::from_value(json!({"approvedTermsSha256":format!("{:x}",Sha256::digest(to_vec(&terms).unwrap())),
                    "terms":terms,"sourceText":"operator"})).unwrap()
            };
            if before {
                ledger
                    .reserve_with_owner(&claim, Some(owner), || Ok(22))
                    .await
                    .unwrap();
                if action == "release" {
                    assert!(ledger
                        .transition(Uuid::new_v4(), event(action, 1))
                        .await
                        .is_err());
                    ledger
                        .settle(&claim, Some((1, quota(1, 20, 1))))
                        .await
                        .unwrap();
                    ledger.release_owner(&plan, owner).await.unwrap();
                    ledger
                        .transition(Uuid::new_v4(), event(action, 1))
                        .await
                        .unwrap();
                } else {
                    if action == "owner-lost" {
                        ledger
                            .observe_owner_loss(plan.trial, Uuid::new_v4())
                            .await
                            .unwrap();
                    } else {
                        ledger
                            .transition(Uuid::new_v4(), event(action, 1))
                            .await
                            .unwrap();
                    }
                    assert_eq!(
                        ledger
                            .transition(Uuid::new_v4(), event("reconcile-release", 2))
                            .await
                            .unwrap_err(),
                        Refusal::Unresolved
                    );
                    let peer = Lease {
                        id: Uuid::new_v4(),
                        trial: Uuid::new_v4(),
                        ..lease.clone()
                    };
                    assert_eq!(
                        ledger.record_lease(&peer).await.unwrap_err(),
                        Refusal::ResourceUnavailable
                    );
                    ledger
                        .settle(&claim, Some((1, quota(1, 20, 1))))
                        .await
                        .unwrap();
                    ledger
                        .transition(Uuid::new_v4(), event("reconcile-release", 2))
                        .await
                        .unwrap();
                    ledger.record_lease(&peer).await.unwrap();
                }
            } else {
                ledger
                    .transition(Uuid::new_v4(), event(action, 1))
                    .await
                    .unwrap();
                assert_eq!(
                    ledger
                        .reserve_with_owner(&claim, Some(owner), || Ok(22))
                        .await
                        .unwrap_err(),
                    Refusal::ResourceUnavailable
                );
                assert_eq!(ledger.totals(&plan.trial).await.unwrap().held.requests, 0);
            }
        }
    }
}

#[tokio::test]
async fn experiment_usage_release_needs_native_unsent_fact_and_preserves_execution_id() {
    use crate::{
        generation2::Generation2Store,
        resource_driver::ResourceDriver,
        runtime::{SystemClock, SystemRandom},
    };
    use serde_json::{json, value::to_raw_value};
    use sha2::{Digest, Sha256};
    let store = std::sync::Arc::new(Generation2Store::memory().await.unwrap());
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    let (mut plan, mut claim) = fixture();
    claim.purpose = "Count:Summary".into();
    claim.output_tokens = 0;
    plan.purposes = vec![claim.purpose.clone()];
    let dir = TempDir::new().unwrap();
    let ledger = Ledger::create(&dir.path().join("ledger.sqlite"), &plan)
        .await
        .unwrap();
    ledger.reserve(&claim, 10).await.unwrap();
    let terms = json!({"experiment":plan.experiment,"trial":plan.trial,"execution":claim.execution,"expectedG2Revision":0,
        "action":"g2-unsent","reason":"inspect durable native receipt","sourceSha256":format!("{:x}",Sha256::digest(b"review"))});
    let params = to_raw_value(
        &json!({"approvedTermsSha256":format!("{:x}",Sha256::digest(terms.to_string().as_bytes())),
        "sourceText":"review","terms":terms}),
    )
    .unwrap();
    let req = super::Request {
        protocol_version: 1,
        trial_id: plan.trial,
        operation_id: Uuid::new_v4(),
        expected_revision: None,
        method: "usageReconcile",
        params: &params,
    };
    assert_eq!(
        ledger
            .usage_operation(&driver, plan.experiment, plan.trial, &req)
            .await
            .unwrap_err(),
        "MissingG2Evidence"
    );
    assert_eq!(ledger.totals(&plan.trial).await.unwrap().held, plan.ceiling);
    let id = claim.execution.to_string();
    let pool = &store.resources().pool;
    sqlx::query(
        "INSERT INTO resource_metadata_counts VALUES(?,?,?, ?,?,100,'session',0,1002,0,1000)",
    )
    .bind(&id)
    .bind(Uuid::new_v4().to_string())
    .bind("{}")
    .bind("a".repeat(64))
    .bind("b".repeat(64))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resource_metadata_claims VALUES(?,1002)")
        .bind(&id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_metadata_completions VALUES(?,'NotDispatched',NULL)")
        .bind(&id)
        .execute(pool)
        .await
        .unwrap();
    let receipt = ledger
        .usage_operation(&driver, plan.experiment, plan.trial, &req)
        .await
        .unwrap();
    assert_eq!(receipt["current"]["unsentReleased"], true);
    assert_eq!(
        ledger
            .usage_operation(&driver, plan.experiment, plan.trial, &req)
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(ledger.totals(&plan.trial).await.unwrap().held.requests, 0);
    assert_eq!(ledger.totals(&plan.trial).await.unwrap().spent.requests, 0);
    assert_eq!(
        ledger.reserve(&claim, 11).await.unwrap_err(),
        Refusal::Duplicate
    );
}

#[tokio::test]
async fn approval_expiring_under_the_external_writer_lock_cannot_reserve() {
    use std::{
        cell::Cell,
        future::{poll_fn, Future},
        task::Poll,
    };
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ledger.sqlite");
    let (plan, claim) = fixture();
    let ledger = Ledger::create(&path, &plan).await.unwrap();
    let lock =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    let writer = lock.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let now = Cell::new(plan.expires_ms - 1);
    let mut reservation = std::pin::pin!(ledger.reserve_with_owner(&claim, None, || Ok(now.get())));
    poll_fn(|cx| {
        assert!(reservation.as_mut().poll(cx).is_pending());
        Poll::Ready(())
    })
    .await;
    now.set(plan.expires_ms);
    writer.commit().await.unwrap();
    assert_eq!(reservation.await.unwrap_err(), Refusal::Expired);
    assert_eq!(ledger.totals(&plan.trial).await.unwrap().held.requests, 0);
}

#[tokio::test]
async fn monitored_allocation_needs_a_fresh_sample_or_an_explicit_approved_gap() {
    use serde_json::json;
    use sha2::{Digest, Sha256};
    let (mut plan, claim) = fixture();
    let lease_id = Uuid::new_v4();
    let now = utc_ms().unwrap();
    plan.expires_ms = now + 60000;
    plan.resource = ResourceCondition::MonitoredShared {
        lease: lease_id,
        allow_monitoring_gap: false,
    };
    let dir = TempDir::new().unwrap();
    let ledger = Ledger::create(&dir.path().join("monitor.sqlite"), &plan)
        .await
        .unwrap();
    let lease = Lease {
        id: lease_id,
        experiment: plan.experiment,
        trial: plan.trial,
        keys: vec!["gpu:test".into()],
        allocation: Allocation::SharedAuthorized,
        allocation_proof_sha256: "a".repeat(64),
        valid_until_ms: plan.expires_ms,
        observation: Some(Observation::Current {
            observed_ms: now - 20,
            valid_until_ms: now - 10,
            competition: false,
        }),
    };
    ledger.fixture_allocation(&plan, &lease).await.unwrap();
    assert_eq!(
        ledger.preflight(&plan, now).await.unwrap_err(),
        Refusal::ResourceUnavailable
    );
    let event = |obs: serde_json::Value, revision: i64| {
        let terms = json!({"experiment":plan.experiment,"trial":plan.trial,"lease":lease_id,"action":"observe",
            "issuer":"fixture","expectedRevision":revision,"sourceSha256":format!("{:x}",Sha256::digest(b"monitor")),"observation":obs});
        serde_json::from_value(json!({"terms":terms,"sourceText":"monitor",
            "approvedTermsSha256":format!("{:x}",Sha256::digest(terms.to_string().as_bytes()))}))
        .unwrap()
    };
    ledger.transition(Uuid::new_v4(),event(json!({"status":"current","observed_ms":now-5,"valid_until_ms":now+60000,"competition":true}),1)).await.unwrap();
    ledger.preflight(&plan, now).await.unwrap();
    assert!(ledger
        .transition(
            Uuid::new_v4(),
            event(
                json!({"status":"missing","observed_ms":now+60000,"reason":"NoTelemetry"}),
                2
            )
        )
        .await
        .is_err());
    ledger
        .transition(
            Uuid::new_v4(),
            event(
                json!({"status":"missing","observed_ms":now,"reason":"NoTelemetry"}),
                2,
            ),
        )
        .await
        .unwrap();
    assert_eq!(
        ledger.reserve(&claim, now).await.unwrap_err(),
        Refusal::ResourceUnavailable
    );
    plan.id = Uuid::new_v4();
    plan.resource = ResourceCondition::MonitoredShared {
        lease: lease_id,
        allow_monitoring_gap: true,
    };
    ledger.authorize(&plan).await.unwrap();
    let allowed = Claim {
        approval: plan.id,
        ..claim
    };
    ledger.reserve(&allowed, now).await.unwrap();
}

#[test]
fn admission_v8_canonical_vectors_include_source_line_endings_and_native_types() {
    use sha2::{Digest, Sha256};
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../scripts/experiment_harness/examples/admission-v8-contract.json"
    ))
    .unwrap();
    for example in fixture["examples"].as_array().unwrap() {
        let terms = &example["terms"];
        assert_eq!(
            terms["sourceSha256"],
            format!(
                "{:x}",
                Sha256::digest(fixture["sourceText"].as_str().unwrap().as_bytes())
            )
        );
        assert_eq!(
            example["approvedTermsSha256"],
            format!("{:x}", Sha256::digest(terms.to_string().as_bytes()))
        );
    }
}
