use super::{admission::*, admission_contract::fixture};
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[tokio::test]
async fn managed_stop_serializes_both_commit_orders_and_preserves_drain() {
    for reserve_first in [false, true] {
        let (mut g, claim) = fixture();
        let key = Ed25519KeyPair::from_seed_unchecked(&[71; 32]).unwrap();
        let public = STANDARD.encode(key.public_key().as_ref());
        let now = utc_ms().unwrap();
        let deadline = now + 120_000;
        let lease = Uuid::new_v4();
        g.not_before_ms = now - 1000;
        g.expires_ms = deadline;
        g.resource = ResourceCondition::MonitoredShared {
            lease,
            allow_monitoring_gap: false,
        };
        g.issuer_public_key = Some(public.clone());
        let dir = std::env::temp_dir().join(format!("monitor-contract-{}", Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("budget.sqlite");
        let ledger = Ledger::create(&path, &g).await.unwrap();
        let peer = Ledger::open(&path).await.unwrap();
        let source = "synthetic issuer";
        let terms = json!({"issuer":"test","route":g.route,"nonCooperativeExcluded":false,
            "managed":{"issuerPublicKey":public,"startMs":g.not_before_ms,"deadlineMs":deadline,"limit":g.trial_limit},
            "lease":{"id":lease,"trial":g.trial,"experiment":g.experiment,"keys":["test:shared"],
                     "allocation":"shared-authorized","allocationProofSha256":sha(source.as_bytes()),
                     "validUntilMs":deadline-30_000,"observation":null}});
        let allocation = sha(terms.to_string().as_bytes());
        ledger
            .register_allocation(
                &serde_json::from_value(
                    json!({"terms":terms,"sourceText":source,"approvedTermsSha256":allocation}),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let packet = |action: &str, revision: i64, extra: Value, evidence: Value| {
            let op = Uuid::new_v4();
            let mut t = json!({"action":action,"experiment":g.experiment,"trial":g.trial,"lease":lease,"issuer":"test","expectedRevision":revision});
            t.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            let message = json!({"allocationDigest":allocation,"operationId":op,"terms":t,"evidence":evidence});
            let source=json!({"signature":STANDARD.encode(key.sign(message.to_string().as_bytes()).as_ref()),"evidence":evidence}).to_string();
            t["sourceSha256"] = json!(sha(source.as_bytes()));
            let ev=serde_json::from_value(json!({"terms":t,"sourceText":source,"approvedTermsSha256":sha(t.to_string().as_bytes())})).unwrap();
            (op, ev)
        };
        let sample = |at, until| json!({"observation":{"status":"current","observed_ms":at,"valid_until_ms":until,"competition":true}});
        let good = json!({"withinSharedLimits":true,"queue":0,"inFlight":0});
        for (at, until, valid) in [(now, deadline + 1, false), (now, deadline, true)] {
            let (op, ev) = packet("observe", 1, sample(at, until), good.clone());
            assert_eq!(
                ledger
                    .transition_with_clock(op, ev, || Ok(now))
                    .await
                    .is_ok(),
                valid
            );
        }
        for (until, valid) in [(deadline + 1, false), (deadline, true)] {
            let (op, ev) = packet("renew", 2, json!({"validUntilMs":until}), good.clone());
            assert_eq!(
                ledger
                    .transition_with_clock(op, ev, || Ok(now))
                    .await
                    .is_ok(),
                valid
            );
        }
        let (op, ev) = packet("observe", 3, sample(deadline - 1, deadline), good.clone());
        ledger
            .transition_with_clock(op, ev, || Ok(deadline - 1))
            .await
            .unwrap();
        for when in [deadline, deadline + 1] {
            assert_eq!(
                peer.reserve(&claim, when).await.unwrap_err(),
                Refusal::Expired
            );
        }
        // Simulate a ledger stop write failure. The independent presence marker denies admission.
        let emergency = dir.join(format!("monitor-stop-{}-{}", g.experiment, g.trial));
        std::fs::write(&emergency, b"IssuerUnavailable").unwrap();
        let faults = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(&path),
        )
        .await
        .unwrap();
        sqlx::query("CREATE TRIGGER fail_stop BEFORE INSERT ON managed_monitor_stops BEGIN SELECT RAISE(ABORT,'synthetic failure'); END").execute(&faults).await.unwrap();
        assert_eq!(
            ledger
                .monitor_stop(g.experiment, g.trial, lease, "IssuerUnavailable")
                .await
                .unwrap_err(),
            Refusal::Storage
        );
        assert_eq!(
            peer.reserve(&claim, deadline - 1).await.unwrap_err(),
            Refusal::ResourceUnavailable
        );
        sqlx::query("DROP TRIGGER fail_stop")
            .execute(&faults)
            .await
            .unwrap();
        // Independent scenario starts with a healthy fixture.
        std::fs::remove_file(emergency).unwrap();
        assert!(peer
            .monitor_stop(g.experiment, Uuid::new_v4(), lease, "WrongScope")
            .await
            .is_err());
        let (owner, (done, wait)) = (Uuid::new_v4(), tokio::sync::oneshot::channel::<()>());
        let reserve = || ledger.reserve_with_owner(&claim, Some(owner), || Ok(deadline - 1));
        let stop = || peer.monitor_stop(g.experiment, g.trial, lease, "RenewalRejected");
        if reserve_first {
            let ((), ()) = tokio::join!(
                async {
                    reserve().await.unwrap();
                    done.send(()).unwrap();
                },
                async {
                    wait.await.unwrap();
                    stop().await.unwrap();
                }
            );
        } else {
            let ((), ()) = tokio::join!(
                async {
                    stop().await.unwrap();
                    done.send(()).unwrap();
                },
                async {
                    wait.await.unwrap();
                    assert_eq!(reserve().await.unwrap_err(), Refusal::ResourceUnavailable);
                }
            );
        }
        let reopened = Ledger::open(&path).await.unwrap();
        let receipt = reopened
            .monitor_stop(g.experiment, g.trial, lease, "SecondFailure")
            .await
            .unwrap();
        assert_eq!(receipt["stopReason"], "RenewalRejected");
        let status = reopened
            .lease_status(g.experiment, g.trial, lease)
            .await
            .unwrap();
        assert_eq!(status["state"], "Revoked");
        assert_eq!(status["revision"], 5);
        let (op, ev) = packet("observe", 5, sample(deadline - 1, deadline), good.clone());
        assert!(reopened
            .transition_with_clock(op, ev, || Ok(deadline - 1))
            .await
            .is_err());
        assert_eq!(
            reopened
                .reserve(
                    &Claim {
                        execution: Uuid::new_v4(),
                        ..claim.clone()
                    },
                    deadline - 1
                )
                .await
                .unwrap_err(),
            Refusal::ResourceUnavailable
        );
        assert_eq!(
            ledger.totals(&g.trial).await.unwrap().held.requests,
            i64::from(reserve_first)
        );
        let drain = json!({"withinSharedLimits":true,"inFlight":0,"queue":0,"drainedAtMs":deadline+1,
            "lastExecutionId":reserve_first.then_some(claim.execution)});
        if reserve_first {
            let (op, ev) = packet(
                "reconcile-release",
                5,
                json!({"externalDrained":true}),
                drain.clone(),
            );
            assert_eq!(
                peer.transition_with_clock(op, ev, || Ok(deadline + 1))
                    .await
                    .unwrap_err(),
                Refusal::Unresolved
            );
            ledger
                .settle(
                    &claim,
                    Some((
                        1,
                        Amount {
                            cost: 1,
                            tokens: 40,
                            requests: 1,
                        },
                    )),
                )
                .await
                .unwrap();
        }
        let (op, ev) = packet(
            "reconcile-release",
            5,
            json!({"externalDrained":true}),
            drain,
        );
        assert_eq!(
            peer.transition_with_clock(op, ev, || Ok(deadline + 1))
                .await
                .unwrap()["state"],
            "Released"
        );
        faults.close().await;
        reopened.close().await;
        peer.close().await;
        ledger.close().await;
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
