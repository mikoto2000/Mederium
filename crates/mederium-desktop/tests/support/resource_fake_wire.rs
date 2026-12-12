//! Test-only raw wire DI: real source/count/parser/ledger code, no real HTTP.
use crate::{
    network_observation::{AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork},
    resource_gateway::ResourceGateway,
    resource_ledger::{ResidentAssessmentState, WorldConfiguration},
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    transport::{ModelEndpoint, RawWire, TransportFailure, TransportLimits},
};
use mederium_domain::{
    budget::ClockReading,
    resources::world::{Cycle, Policy},
};
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
pub(crate) struct FixedNetwork;
impl AddressResolver for FixedNetwork {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        assert_eq!((host, port), ("api.openai.com", 443));
        Ok(vec!["8.8.8.8:443".parse().unwrap()])
    }
}
impl NetworkSource for FixedNetwork {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        Ok("offline-epoch".into())
    }
    async fn observe(
        &self,
        _: &[SocketAddr],
        interface: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        assert_eq!(interface, Some(7));
        Ok(ObservedNetwork {
            identity: "offline-network".into(),
            epoch: "offline-epoch".into(),
            interface: Some(7),
            prefixes: vec![],
        })
    }
}
pub(crate) fn limits() -> TransportLimits {
    TransportLimits {
        connect: Duration::from_secs(1),
        body_idle: Duration::from_secs(1),
        total: Duration::from_secs(2),
        max_body: 1024 * 1024,
    }
}
pub(crate) fn response(text: &str, input: i64, output: i64) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"status":"completed","service_tier":"default",
      "output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":text}]}],
      "usage":{"input_tokens":input,"input_tokens_details":{"cached_tokens":0,"cache_write_tokens":0},"output_tokens":output,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":input+output}})).unwrap()
}
#[derive(Clone, Copy)]
enum StaminaReply {
    Original,
    OfficialWrite,
    UnknownTtl,
    Contradiction,
    RejectedBody,
}

struct StaminaWire {
    calls: AtomicUsize,
    reply: StaminaReply,
}
impl RawWire for StaminaWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let value: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert_eq!(value["model"], "fixture-2026-01-01");
        self.calls.fetch_add(1, Ordering::AcqRel);
        match endpoint {
            ModelEndpoint::ResponseInputTokens => Ok((
                200,
                br#"{"object":"response.input_tokens","input_tokens":37}"#.to_vec(),
            )),
            ModelEndpoint::Responses => {
                let text = if matches!(self.reply, StaminaReply::RejectedBody) {
                    "Invalid assessment body"
                } else {
                    r#"{"staminaLevel":3,"reason":"設定に基づく標準"}"#
                };
                let mut body: serde_json::Value =
                    serde_json::from_slice(&response(text, 37, 3)).unwrap();
                if !matches!(self.reply, StaminaReply::Original) {
                    body["usage"]["input_tokens_details"] = serde_json::json!({
                        "cached_tokens":3, "cache_write_tokens":15,
                        "cache_write_tokens_details":{"ttl_30m_tokens":10,"ttl_12h_tokens":5}
                    });
                }
                match self.reply {
                    StaminaReply::UnknownTtl => {
                        body["usage"]["input_tokens_details"]["cache_write_tokens_details"] =
                            serde_json::json!({"ttl_30m_tokens":15});
                    }
                    StaminaReply::Contradiction => body["usage"]["total_tokens"] = 41.into(),
                    _ => (),
                }
                Ok((200, serde_json::to_vec(&body).unwrap()))
            }
            _ => panic!("no other wire operation is permitted"),
        }
    }
}
#[tokio::test]
async fn responses_stamina_records_usage_in_postpaid_and_legacy_execution() {
    for counted in [false, true] {
        run_responses_assessment(counted, StaminaReply::Original).await;
    }
}

#[tokio::test]
async fn official_cache_usage_reaches_world_ledger_once_and_never_promotes_a_bad_report() {
    for counted in [false, true] {
        for reply in [
            StaminaReply::OfficialWrite,
            StaminaReply::UnknownTtl,
            StaminaReply::Contradiction,
            StaminaReply::RejectedBody,
        ] {
            run_responses_assessment(counted, reply).await;
        }
    }
}

async fn run_responses_assessment(counted: bool, reply: StaminaReply) {
    let (store, original) = crate::resource_gateway::tests::fixture().await;
    let catalog = store.catalog().await.unwrap();
    let agent = &catalog.agents[0];
    store
        .resources()
        .configure(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbd",
            &agent.world_id,
            0,
            WorldConfiguration {
                policy: Policy::capped(100000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let route = RouteSnapshot::new(
        "https://api.openai.com/v1",
        &["8.8.8.8:443".parse().unwrap()],
        "offline-network",
        Some(7),
    )
    .unwrap();
    let consent = RouteConsentService::new();
    let review = consent
        .review(
            store.native_catalog(),
            &catalog.connections[0].id,
            1,
            &route,
            0,
        )
        .await
        .unwrap();
    consent
        .approve_generation2(
            &store,
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbe",
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            1,
        )
        .await
        .unwrap();
    let draft = store
        .prepare_stamina_draft(&agent.id, original.signal().clone())
        .await
        .unwrap();
    let mut clock = store.resources().clock_session().await.unwrap();
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    store
        .resources()
        .observe_clock(&mut clock, reading)
        .await
        .unwrap();
    let time = || Ok(reading);
    let wire = Arc::new(StaminaWire {
        calls: AtomicUsize::new(0),
        reply,
    });
    let mut gateway = ResourceGateway::new(&store, &FixedNetwork, &FixedNetwork, &time, limits());
    gateway.test_wire = Some(wire.clone());
    let (_sender, receive) = tokio::sync::watch::channel(false);
    let flight = draft.signal().clone();
    let preparation = if counted {
        let result = gateway
            .count(&draft, &flight, &mut clock, receive.clone())
            .await
            .unwrap();
        draft.stamina_preparation(result, 1).unwrap()
    } else {
        draft.postpaid_stamina_preparation(1).unwrap()
    };
    let reserved = store
        .resources()
        .begin_stamina(preparation, &clock, 1000)
        .await
        .unwrap();
    let result = gateway
        .execute_stamina(draft, &reserved, &flight, &mut clock, receive)
        .await;
    let known = matches!(
        reply,
        StaminaReply::Original | StaminaReply::OfficialWrite | StaminaReply::RejectedBody
    );
    let valid_result = !matches!(reply, StaminaReply::RejectedBody);
    assert_eq!(result.is_ok(), known && valid_result);
    let resident = store
        .resources()
        .resource_resident(&agent.id)
        .await
        .unwrap()
        .unwrap();
    if known && valid_result {
        assert_eq!(resident.state, ResidentAssessmentState::Assessed);
        assert_eq!(resident.energy.unwrap().capacity(), 100000);
    }
    let execution = reserved.execution_id();
    let row: (String, Option<i64>) =
        sqlx::query_as("SELECT status,total FROM resource_effective_usage WHERE execution_id=?")
            .bind(execution)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(
        row.0,
        match reply {
            StaminaReply::UnknownTtl => "Unknown",
            StaminaReply::Contradiction => "Invalid",
            _ => "Known",
        }
    );
    assert_eq!(row.1, known.then_some(40));
    let settlement = store.resources().settle_world(execution).await;
    if known {
        assert_eq!(settlement.unwrap().target, 40);
    } else {
        assert!(matches!(
            settlement,
            Err(mederium_domain::Error::AccountingReviewRequired)
        ));
    }
    assert_eq!(
        store
            .resources()
            .world(&agent.world_id)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        if known { 40 } else { 0 }
    );
    if !counted && matches!(reply, StaminaReply::UnknownTtl) {
        use crate::resource_ledger::QuantityEvidenceSource;
        use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
        let corrected_usage = NormalizedUsage::resolve(
            Report::Valid(ReportedUsage::new(Some(37), Some(3), None, None, Some(40)).unwrap()),
            None,
            None,
        )
        .unwrap();
        let review = store
            .resources()
            .prepare_usage_review(
                execution,
                corrected_usage,
                QuantityEvidenceSource::ProviderStatement,
                &clock,
                reading,
            )
            .await
            .unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        let first = store
            .resources()
            .approve_usage_review(&command, &review.review_id, &clock, reading)
            .await
            .unwrap();
        let second = store
            .resources()
            .approve_usage_review(&command, &review.review_id, &clock, reading)
            .await
            .unwrap();
        assert_eq!(first, second);
        let history = store.resources().usage_history(execution).await.unwrap();
        assert_eq!(
            history.iter().map(|v| v.total).collect::<Vec<_>>(),
            [None, Some(40)]
        );
        assert_eq!(
            store
                .resources()
                .settle_world(execution)
                .await
                .unwrap()
                .target,
            40
        );
        assert_eq!(
            store
                .resources()
                .world(&agent.world_id)
                .await
                .unwrap()
                .unwrap()
                .consumed,
            40
        );
    }
    assert_eq!(
        wire.calls.load(Ordering::Acquire),
        if counted { 2 } else { 1 }
    );
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!((claims, counts), (1, i64::from(counted)));
    store.close().await;
}

#[path = "reasoning_review.rs"]
mod reasoning_review;
