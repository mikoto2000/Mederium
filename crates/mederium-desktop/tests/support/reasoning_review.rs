use super::{limits, response, FixedNetwork};
use crate::{
    memory::{
        resource_runner::{
            run_resource_memory_jobs, tests::fixture_mode, ResourceMemoryBatchOutcome,
        },
        MemoryFailure,
    },
    resource_driver::run_cycle_with_gateway,
    resource_gateway::{ResourceGateway, ResourceGatewayFailure},
    resource_ledger::usage_report::{UsageQuery, UsageRow},
    resource_model::{PurposeReasoning, ReasoningMode, ReasoningSupport, TokenModelSetting},
    resource_turn_runner::ResourceTurnOutcome,
    response_contract::ResultFailure,
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use mederium_domain::{budget::ClockReading, Error};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use tokio::sync::watch;

const OLD: &str = "私は庭を見た。";
const NEW: &str = "私は庭で雨を見た。";
const DECISION: &str = r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"庭の話","currentActivity":null,"activityKind":null}"#;
const UTTERANCE: &str = "庭で雨を見ました。";

#[derive(Debug, PartialEq, Eq)]
enum Purpose {
    Summary,
    Decision,
    Utterance,
}
#[derive(Clone, Copy, Debug)]
enum Usage {
    Reported(Option<i64>),
    Missing,
}
struct Reply {
    purpose: Purpose,
    off: bool,
    text: &'static str,
    usage: Usage,
}
#[derive(Default)]
struct Wire {
    replies: Mutex<VecDeque<Reply>>,
    inputs: Mutex<Vec<Value>>,
}
impl Wire {
    fn expect(&self, purpose: Purpose, off: bool, text: &'static str, usage: Usage) {
        self.replies.lock().unwrap().push_back(Reply {
            purpose,
            off,
            text,
            usage,
        });
    }
    fn assert_complete(&self, calls: usize) {
        assert!(self.replies.lock().unwrap().is_empty());
        assert_eq!(self.inputs.lock().unwrap().len(), calls);
    }
}
impl RawWire for Wire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert!(matches!(endpoint, ModelEndpoint::Responses));
        let value: Value = serde_json::from_slice(body).unwrap();
        assert_eq!(value["model"], "fixture-2026-01-01");
        let user: Value =
            serde_json::from_str(value["input"][1]["content"].as_str().unwrap()).unwrap();
        let purpose = if user.get("ownMemorySource").is_some() {
            Purpose::Summary
        } else if user["ownDecision"].is_object() {
            Purpose::Utterance
        } else {
            Purpose::Decision
        };
        let reply = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected generation or retry");
        assert_eq!(reply.purpose, purpose);
        if reply.off {
            assert_eq!(value["reasoning"], json!({"effort":"none"}));
        } else {
            assert!(value.get("reasoning").is_none());
        }
        self.inputs.lock().unwrap().push(user);
        let mut value: Value = serde_json::from_slice(&response(reply.text, 16, 4)).unwrap();
        match reply.usage {
            Usage::Reported(Some(n)) => {
                value["usage"]["output_tokens_details"]["reasoning_tokens"] = json!(n)
            }
            Usage::Reported(None) => {
                value["usage"]
                    .as_object_mut()
                    .unwrap()
                    .remove("output_tokens_details");
            }
            Usage::Missing => {
                value.as_object_mut().unwrap().remove("usage");
            }
        }
        Ok((200, serde_json::to_vec(&value).unwrap()))
    }
}

type Fixture = crate::memory::resource_runner::tests::Fixture;
async fn setup(reasoning: PurposeReasoning) -> Fixture {
    let fixture = fixture_mode(20, false).await;
    let store = &fixture.0;
    let pool = &store.resources().pool;
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(pool)
        .await
        .unwrap();
    let connection = store.catalog().await.unwrap().connections.remove(0);
    let route = RouteSnapshot::new(
        &connection.url,
        &["8.8.8.8:443".parse().unwrap()],
        "offline-network",
        Some(7),
    )
    .unwrap();
    let consents = RouteConsentService::new();
    let review = consents
        .review(
            store.native_catalog(),
            &connection.id,
            connection.revision,
            &route,
            2,
        )
        .await
        .unwrap();
    consents
        .approve_generation2(
            store,
            &id(),
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            3,
        )
        .await
        .unwrap();
    let data: String = sqlx::query_scalar(
        "SELECT data FROM resource_token_model_versions ORDER BY revision DESC LIMIT 1",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let mut setting: TokenModelSetting = serde_json::from_str(&data).unwrap();
    setting.input_method = "Unavailable".into();
    setting.total_output_confirmed = false;
    setting.reasoning = reasoning;
    store.save_token_model(&id(), setting).await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT OR REPLACE INTO memberships VALUES(?,1,1)")
        .bind(&fixture.4[0])
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE memberships SET present=0 WHERE agent_id<>?")
        .bind(&fixture.4[0])
        .execute(pool)
        .await
        .unwrap();
    fixture.1.activate();
    fixture
}
fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
fn reading() -> Result<ClockReading, Error> {
    Ok(ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    })
}
fn mode(off: bool) -> ReasoningMode {
    if off {
        ReasoningMode::NonReasoning
    } else {
        ReasoningMode::Default
    }
}
struct Draw;
impl mederium_engine::RandomSource for Draw {
    fn next_u64(&mut self) -> Result<u64, Error> {
        Ok(u64::MAX)
    }
}

async fn usage(store: &crate::generation2::Generation2Store, world: &str) -> Vec<UsageRow> {
    store
        .resources()
        .usage_report(&UsageQuery {
            world_id: world.into(),
            from_ms: "0".into(),
            to_ms: "2000".into(),
            connection_id: None,
            model_id: None,
            page: 0,
            page_size: 100,
        })
        .await
        .unwrap()
        .rows
}

async fn assert_accounting(
    store: &crate::generation2::Generation2Store,
    world: &str,
    before: &[UsageRow],
    consumed_before: i64,
    expected: &[Usage],
) {
    let rows = usage(store, world).await;
    let mut new: Vec<_> = rows
        .iter()
        .filter(|row| !before.iter().any(|old| old.request_id == row.request_id))
        .collect();
    new.sort_by_key(|row| row.scope.clone());
    assert_eq!(new.len(), expected.len());
    let mut charge = 0;
    for (row, expected) in new.into_iter().zip(expected) {
        match expected {
            Usage::Reported(n) => {
                assert_eq!(row.reasoning_output, n.map(|n| n.to_string()));
                assert_eq!(row.total.as_deref(), Some("20"));
                assert_eq!(row.budget_charged.as_deref(), Some("20"));
                assert_eq!(row.settlement, "Settled");
                // Reconcile the same recorded execution again without sending.
                let receipt = store
                    .resources()
                    .settle_world(&row.request_id)
                    .await
                    .unwrap();
                assert_eq!(receipt.target, 20);
                charge += 20;
            }
            Usage::Missing => {
                assert_eq!(row.reasoning_output, None);
                assert_eq!(row.total, None);
                assert_eq!(row.budget_charged, None);
                assert_eq!(row.usage_status, "Unknown");
                assert_eq!(row.settlement, "Unresolved");
                assert!(matches!(
                    store.resources().settle_world(&row.request_id).await,
                    Err(Error::AccountingReviewRequired)
                ));
            }
        }
    }
    let balance = store.resources().world(world).await.unwrap().unwrap();
    assert_eq!(
        (balance.consumed, balance.held),
        (consumed_before + charge, 0)
    );
}

#[tokio::test]
async fn summaries_respect_all_reported_and_unreported_reasoning_cases() {
    for (off, report) in [
        (true, Some(0)),
        (true, Some(2)),
        (true, None),
        (false, Some(2)),
        (false, None),
    ] {
        let (store, signal, mut clock, _, agents, world) = setup(PurposeReasoning {
            support: ReasoningSupport::ResponsesNone,
            summary: mode(off),
            ..Default::default()
        })
        .await;
        let agent = &agents[0];
        let pool = &store.resources().pool;
        let before = usage(&store, &world).await;
        let consumed = store
            .resources()
            .world(&world)
            .await
            .unwrap()
            .unwrap()
            .consumed;
        let wire = Arc::new(Wire::default());
        let mut gateway =
            ResourceGateway::new(&store, &FixedNetwork, &FixedNetwork, &reading, limits());
        gateway.test_wire = Some(wire.clone());
        let (_sender, cancel) = watch::channel(false);
        let flight = signal.permit();
        wire.expect(Purpose::Summary, off, OLD, Usage::Reported(Some(0)));
        let job = store
            .begin_resource_memory_job(&id(), agent, true)
            .await
            .unwrap()
            .unwrap();
        let result = run_resource_memory_jobs(
            &store,
            &gateway,
            &[job.id],
            signal.permit(),
            &flight,
            &mut clock,
            cancel.clone(),
        )
        .await
        .unwrap();
        assert!(
            matches!(result, ResourceMemoryBatchOutcome::Committed),
            "{result:?}"
        );
        assert_accounting(
            &store,
            &world,
            &before,
            consumed,
            &[Usage::Reported(Some(0))],
        )
        .await;
        let after_first = usage(&store, &world).await;
        let old = store.native_catalog().memory_head(agent).await.unwrap();
        assert_eq!(
            (&*old.summary, old.revision, old.compacted_through),
            (OLD, 1, 1)
        );

        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('new',2,'{}','[]','silent')").execute(pool).await.unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,'new')")
            .bind(agent)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES('new-event','new',?,'Self','SpeakingIntentDeclared',?)").bind(agent).bind(json!({"wantsToSpeak":false,"reason":"私は庭で雨を眺めていた。".repeat(20)}).to_string()).execute(pool).await.unwrap();
        sqlx::query("INSERT INTO agent_experiences VALUES(?,'new-event')")
            .bind(agent)
            .execute(pool)
            .await
            .unwrap();
        let job = store
            .begin_resource_memory_job(&id(), agent, true)
            .await
            .unwrap()
            .unwrap();
        wire.expect(Purpose::Summary, off, NEW, Usage::Reported(report));
        let result = run_resource_memory_jobs(
            &store,
            &gateway,
            std::slice::from_ref(&job.id),
            signal.permit(),
            &flight,
            &mut clock,
            cancel.clone(),
        )
        .await
        .unwrap();
        let head = store.native_catalog().memory_head(agent).await.unwrap();
        wire.assert_complete(2);
        assert_accounting(
            &store,
            &world,
            &after_first,
            consumed + 20,
            &[Usage::Reported(report)],
        )
        .await;

        if off && report == Some(2) {
            assert!(
                matches!(
                    result,
                    ResourceMemoryBatchOutcome::Blocked(MemoryFailure::SummaryValidationFailed)
                ),
                "{result:?}"
            );
            assert_eq!(
                (&*head.summary, head.revision, head.compacted_through),
                (OLD, 1, 1)
            );
            let retained: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM agent_experiences WHERE agent_id=? AND event_id='new-event'",
            )
            .bind(agent)
            .fetch_one(pool)
            .await
            .unwrap();
            assert_eq!(retained, 1);
            let recovery: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
                .bind(&job.id)
                .fetch_one(pool)
                .await
                .unwrap();
            assert_eq!(recovery, "ResultMissing");
            let prep = store.prepare_turn(&id()).await.unwrap();
            let drafts = store
                .prepare_decision_drafts(&prep, signal.permit())
                .await
                .unwrap();
            let encoded =
                String::from_utf8(drafts[0].payload().generation_body().to_vec()).unwrap();
            assert!(encoded.contains(OLD));
            assert!(!encoded.contains(NEW));
        } else {
            assert!(
                matches!(result, ResourceMemoryBatchOutcome::Committed),
                "{result:?}"
            );
            assert_eq!(
                (&*head.summary, head.revision, head.compacted_through),
                (NEW, 2, 2)
            );
        }
    }
}

#[tokio::test]
async fn non_reasoning_turn_failures_settle_once_without_publication_or_retry() {
    for (decision_off, missing_usage) in [(true, false), (false, false), (true, true)] {
        let (store, signal, mut clock, _, agents, world) = setup(PurposeReasoning {
            support: ReasoningSupport::ResponsesNone,
            decision: mode(decision_off),
            utterance: ReasoningMode::NonReasoning,
            ..Default::default()
        })
        .await;
        let pool = &store.resources().pool;
        let before = usage(&store, &world).await;
        let consumed = store
            .resources()
            .world(&world)
            .await
            .unwrap()
            .unwrap()
            .consumed;
        let energy = sqlx::query_as::<_, (i64, i64)>(
            "SELECT raw,held FROM resident_energy WHERE agent_id=?",
        )
        .bind(&agents[0])
        .fetch_one(pool)
        .await
        .unwrap();
        let wire = Arc::new(Wire::default());
        let mut gateway =
            ResourceGateway::new(&store, &FixedNetwork, &FixedNetwork, &reading, limits());
        gateway.test_wire = Some(wire.clone());
        let report = if missing_usage {
            Usage::Missing
        } else {
            Usage::Reported(Some(2))
        };
        wire.expect(
            Purpose::Decision,
            decision_off,
            if missing_usage { "" } else { DECISION },
            report,
        );
        if !decision_off {
            wire.expect(Purpose::Utterance, true, UTTERANCE, report);
        }
        let (_sender, cancel) = watch::channel(false);
        let result = run_cycle_with_gateway(
            &store,
            &gateway,
            signal.permit(),
            &signal.permit(),
            &mut clock,
            &mut Draw,
            cancel,
        )
        .await
        .unwrap();
        if missing_usage {
            assert!(
                matches!(&result, ResourceTurnOutcome::Completed { receipt, failure: Some(ResourceGatewayFailure::Result(ResultFailure::Empty | ResultFailure::Missing)) } if receipt.outcome == "failed"),
                "{result:?}"
            );
        } else {
            assert!(
                matches!(&result, ResourceTurnOutcome::Completed { receipt, failure: Some(ResourceGatewayFailure::Result(ResultFailure::Unsupported)) } if receipt.outcome=="failed"),
                "decision_off={decision_off}, requests={}, outcome={result:?}",
                wire.inputs.lock().unwrap().len()
            );
        }
        wire.assert_complete(if decision_off { 1 } else { 2 });
        let published: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM simulation_events WHERE kind='UtterancePublished'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(published, 0);
        assert_eq!(
            sqlx::query_as::<_, (i64, i64)>(
                "SELECT raw,held FROM resident_energy WHERE agent_id=?"
            )
            .bind(&agents[0])
            .fetch_one(pool)
            .await
            .unwrap(),
            energy
        );
        let expected = if decision_off {
            vec![report]
        } else {
            vec![report, report]
        };
        assert_accounting(&store, &world, &before, consumed, &expected).await;
    }
}

#[derive(Default)]
struct LowSummaryWire(Mutex<Vec<String>>);
impl RawWire for LowSummaryWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        use sha2::{Digest, Sha256};
        assert_eq!(endpoint, ModelEndpoint::Responses);
        let json: Value = serde_json::from_slice(body).unwrap();
        assert_eq!(json["reasoning"], json!({"effort":"low"}));
        let user: Value =
            serde_json::from_str(json["input"][1]["content"].as_str().unwrap()).unwrap();
        assert!(user.get("ownMemorySource").is_some());
        self.0
            .lock()
            .unwrap()
            .push(format!("{:x}", Sha256::digest(body)));
        Ok((200, response(NEW, 16, 4)))
    }
}

#[tokio::test]
async fn confirmed_low_summary_commits_via_frozen_wire_and_one_send_intent() {
    use crate::resource_model::{ConfirmedReasoning, ReasoningEvidenceSource};
    let (store, signal, mut clock, _, agents, world) = setup(PurposeReasoning {
        summary: ReasoningMode::Low,
        confirmed: Some(ConfirmedReasoning {
            source: ReasoningEvidenceSource::UserConfirmed,
            efforts: [ReasoningMode::Low].into_iter().collect(),
        }),
        ..Default::default()
    })
    .await;
    let before = usage(&store, &world).await;
    let consumed = store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap()
        .consumed;
    let wire = Arc::new(LowSummaryWire::default());
    let mut gateway =
        ResourceGateway::new(&store, &FixedNetwork, &FixedNetwork, &reading, limits());
    gateway.test_wire = Some(wire.clone());
    let (_sender, cancel) = watch::channel(false);
    let job = store
        .begin_resource_memory_job(&id(), &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    let outcome = run_resource_memory_jobs(
        &store,
        &gateway,
        &[job.id],
        signal.permit(),
        &signal.permit(),
        &mut clock,
        cancel,
    )
    .await
    .unwrap();
    assert!(
        matches!(outcome, ResourceMemoryBatchOutcome::Committed),
        "{outcome:?}"
    );
    let sha: Vec<String> = sqlx::query_scalar(
        "SELECT json_extract(e.identity,'$.payloadSha256')
         FROM resource_executions e
         JOIN resource_send_intents i ON i.execution_id=e.id
         WHERE e.purpose='Summary'",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(sha.len(), 1);
    assert_eq!(sha, *wire.0.lock().unwrap());
    assert_accounting(
        &store,
        &world,
        &before,
        consumed,
        &[Usage::Reported(Some(0))],
    )
    .await;
    assert_eq!(
        &*store
            .native_catalog()
            .memory_head(&agents[0])
            .await
            .unwrap()
            .summary,
        NEW
    );
}

#[cfg(feature = "experiment-dev")]
#[derive(Default)]
struct FixedInputOnlySummaryWire {
    generation: std::sync::atomic::AtomicUsize,
    candidate_counts: std::sync::atomic::AtomicUsize,
    reject_candidate: bool,
}

#[cfg(feature = "experiment-dev")]
impl RawWire for FixedInputOnlySummaryWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        use std::sync::atomic::Ordering;

        let wire: Value = serde_json::from_slice(body).unwrap();
        let user: Value =
            serde_json::from_str(wire["input"][1]["content"].as_str().unwrap()).unwrap();
        match endpoint {
            ModelEndpoint::ResponseInputTokens => {
                let source: Value =
                    serde_json::from_str(user["ownMemorySource"].as_str().unwrap()).unwrap();
                if source["memoryMeter"] == "memory-meter-v1" && source["text"] == NEW {
                    self.candidate_counts.fetch_add(1, Ordering::Relaxed);
                    if self.reject_candidate {
                        return Err(TransportFailure::GateClosed);
                    }
                }
                let count = if source["text"] == "" { 8 } else { 40 };
                Ok((
                    200,
                    serde_json::to_vec(&json!({
                        "object": "response.input_tokens",
                        "input_tokens": count,
                    }))
                    .unwrap(),
                ))
            }
            ModelEndpoint::Responses => {
                assert!(user.get("ownMemorySource").is_some());
                assert_eq!(wire["reasoning"], json!({"effort": "low"}));
                self.generation.fetch_add(1, Ordering::Relaxed);
                Ok((200, response(NEW, 40, 4)))
            }
            _ => panic!("unexpected endpoint"),
        }
    }
}

#[cfg(feature = "experiment-dev")]
#[tokio::test]
async fn strict_summary_cannot_commit_when_candidate_is_excluded_from_egress() {
    strict_summary_count_scenario(true).await;
}

#[cfg(feature = "experiment-dev")]
#[tokio::test]
async fn strict_summary_commits_once_after_the_candidate_is_counted() {
    strict_summary_count_scenario(false).await;
}

#[cfg(feature = "experiment-dev")]
async fn strict_summary_count_scenario(reject_candidate: bool) {
    use crate::resource_model::{ConfirmedReasoning, ReasoningEvidenceSource};
    use std::sync::atomic::Ordering;

    let (store, signal, mut clock, _, agents, _) = setup(PurposeReasoning {
        summary: ReasoningMode::Low,
        confirmed: Some(ConfirmedReasoning {
            source: ReasoningEvidenceSource::OfficialSpecification,
            efforts: [ReasoningMode::Low].into_iter().collect(),
        }),
        ..Default::default()
    })
    .await;
    let pool = &store.resources().pool;
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(pool)
        .await
        .unwrap();
    let stored: String = sqlx::query_scalar(
        "SELECT data FROM resource_token_model_versions ORDER BY revision DESC LIMIT 1",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let mut setting: TokenModelSetting = serde_json::from_str(&stored).unwrap();
    setting.input_method = "OpenAIExactInputTokens".into();
    setting.total_output_confirmed = true;
    store.save_token_model(&id(), setting).await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(pool)
        .await
        .unwrap();

    let original = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    let job = store
        .begin_resource_memory_job(&id(), &agents[0], true)
        .await
        .unwrap()
        .unwrap();
    let wire = Arc::new(FixedInputOnlySummaryWire {
        reject_candidate,
        ..Default::default()
    });
    let mut gateway =
        ResourceGateway::new(&store, &FixedNetwork, &FixedNetwork, &reading, limits());
    gateway.test_wire = Some(wire.clone());
    let (_sender, cancel) = watch::channel(false);
    let outcome = run_resource_memory_jobs(
        &store,
        &gateway,
        &[job.id],
        signal.permit(),
        &signal.permit(),
        &mut clock,
        cancel,
    )
    .await
    .unwrap();
    assert_eq!(
        matches!(outcome, ResourceMemoryBatchOutcome::Blocked(_)),
        reject_candidate
    );
    if !reject_candidate {
        assert!(
            matches!(outcome, ResourceMemoryBatchOutcome::Committed),
            "{outcome:?}"
        );
    }
    assert_eq!(wire.generation.load(Ordering::Relaxed), 1);
    assert_eq!(wire.candidate_counts.load(Ordering::Relaxed), 1);
    let after = store
        .native_catalog()
        .memory_head(&agents[0])
        .await
        .unwrap();
    if reject_candidate {
        assert_eq!(after.revision, original.revision);
        assert_eq!(&*after.summary, &*original.summary);
    } else {
        assert_eq!(after.revision, original.revision + 1);
        assert_eq!(&*after.summary, NEW);
    }
    let sends: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_send_intents i JOIN resource_executions e ON e.id=i.execution_id WHERE e.purpose='Summary'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(sends, 1);
    let settled: Vec<i64> = sqlx::query_scalar(
        "SELECT u.total FROM resource_effective_usage u
         JOIN resource_executions e ON e.id=u.execution_id WHERE e.purpose='Summary' AND u.status='Known'",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(settled, vec![44]);
}
