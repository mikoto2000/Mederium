//! Finite offline count receipts. No HTTP, credentials or generated response.
use mederium_desktop::{
    input_token_count::parse_input_count,
    resource_ledger::{NativeRequestFacts, RequestIdentity, ResourceLedger},
    resource_payload::FrozenResourcePayload,
};
use mederium_domain::{
    budget::ClockReading,
    resources::model::{ModelTokenContract, OutputCoverage},
};
const GENERATION: &str = "77777777-7777-4777-8777-777777777771";
const COUNT: &str = "77777777-7777-4777-8777-777777777772";
fn identity(payload: &FrozenResourcePayload) -> RequestIdentity {
    RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: "55555555-5555-4555-8555-555555555555".into(),
        connection_name: "fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "fixture-model".into(),
        model_name: "fixture model".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 3,
        route_revision: 1,
        credential_revision: None,
        agent_revision: Some(1),
        memory_revision: None,
        prompt_version: payload.version().into(),
        payload_sha256: payload.payload_sha256(),
        safety_sha256: "b".repeat(64),
    })
    .unwrap()
}
#[tokio::test]
async fn one_metadata_claim_binds_the_whole_payload_without_creating_llm_usage_or_world_credit() {
    let ledger = ResourceLedger::memory().await.unwrap();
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
    let payload = FrozenResourcePayload::for_stamina("fixture-model", 512, "SOUL").unwrap();
    let reservation = ledger
        .prepare_metadata_count(
            COUNT,
            GENERATION,
            &payload,
            &identity(&payload),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let claim = ledger
        .claim_metadata_count(&reservation, &identity(&payload), &clock, 1000)
        .await
        .unwrap();
    assert!(ledger
        .claim_metadata_count(&reservation, &identity(&payload), &clock, 1000)
        .await
        .is_err());
    assert!(ledger
        .complete_metadata_count(
            &claim,
            &parse_input_count(br#"{"object":"response.input_tokens","input_tokens":55}"#).unwrap()
        )
        .await
        .is_err());
    ledger.record_metadata_headers(&claim, 200).await.unwrap();
    let counted = ledger
        .complete_metadata_count(
            &claim,
            &parse_input_count(br#"{"object":"response.input_tokens","input_tokens":55}"#).unwrap(),
        )
        .await
        .unwrap();
    let contract =
        ModelTokenContract::new(3, 4096, 1024, true, OutputCoverage::TotalIncludingReasoning)
            .unwrap();
    assert_eq!(
        counted.reservation(&payload, &contract).unwrap().total(),
        567
    );
    let prepared = |bound| {
        mederium_desktop::resource_ledger::PreparedResourceRequest::from_native_snapshot(
            GENERATION,
            Some("33333333-3333-4333-8333-333333333333"),
            None,
            mederium_desktop::resource_ledger::TokenPurpose::Stamina,
            bound,
            identity(&payload),
        )
        .unwrap()
    };
    ledger
        .validate_counted_request(
            &prepared(counted.reservation(&payload, &contract).unwrap()),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let too_small = mederium_domain::resources::usage::ReservationBound::new(
        54,
        512,
        4096,
        Some(mederium_domain::resources::usage::BoundEvidence::VerifiedRemoteCount),
    )
    .unwrap();
    assert!(ledger
        .validate_counted_request(&prepared(too_small), &clock, 1000)
        .await
        .is_err());
    assert!(ledger
        .prepare_metadata_count(
            "77777777-7777-4777-8777-777777777773",
            COUNT,
            &payload,
            &identity(&payload),
            &clock,
            1000
        )
        .await
        .is_err());
    let changed = FrozenResourcePayload::for_stamina("fixture-model", 512, "other SOUL").unwrap();
    assert!(counted.reservation(&changed, &contract).is_err());
    let changed =
        ModelTokenContract::new(4, 4096, 1024, true, OutputCoverage::TotalIncludingReasoning)
            .unwrap();
    assert!(counted.reservation(&payload, &changed).is_err());
    assert!(ledger.execution(COUNT).await.unwrap().is_none());
    assert!(ledger.execution(GENERATION).await.unwrap().is_none());
    assert!(ledger
        .prepare_metadata_count(
            "77777777-7777-4777-8777-777777777773",
            GENERATION,
            &payload,
            &identity(&payload),
            &clock,
            1000
        )
        .await
        .is_err());
    for tick in [50_000, 100_000, 150_000] {
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 1000 + tick as i64,
                    monotonic_ms: tick,
                },
            )
            .await
            .unwrap();
    }
    assert!(ledger
        .validate_counted_request(
            &prepared(counted.reservation(&payload, &contract).unwrap()),
            &clock,
            151_000
        )
        .await
        .is_err());
    ledger.close().await;
}
#[tokio::test]
async fn stale_source_or_clock_cannot_claim_and_invalid_count_never_becomes_zero() {
    let ledger = ResourceLedger::memory().await.unwrap();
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
    let payload = FrozenResourcePayload::for_stamina("fixture-model", 512, "SOUL").unwrap();
    let mismatched = FrozenResourcePayload::for_stamina("another-model", 512, "SOUL").unwrap();
    assert!(ledger
        .prepare_metadata_count(
            COUNT,
            GENERATION,
            &mismatched,
            &identity(&mismatched),
            &clock,
            1000
        )
        .await
        .is_err());
    let reservation = ledger
        .prepare_metadata_count(
            COUNT,
            GENERATION,
            &payload,
            &identity(&payload),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let other = FrozenResourcePayload::for_stamina("fixture-model", 512, "new SOUL").unwrap();
    assert!(ledger
        .claim_metadata_count(&reservation, &identity(&other), &clock, 1000)
        .await
        .is_err());
    let other = ledger.clock_session().await.unwrap();
    assert!(ledger
        .claim_metadata_count(&reservation, &identity(&payload), &other, 1000)
        .await
        .is_err());
    let claim = ledger
        .claim_metadata_count(&reservation, &identity(&payload), &clock, 1000)
        .await
        .unwrap();
    ledger.record_metadata_headers(&claim, 500).await.unwrap();
    assert!(ledger
        .complete_metadata_count(
            &claim,
            &parse_input_count(br#"{"object":"response.input_tokens","input_tokens":0}"#).unwrap()
        )
        .await
        .is_err());
    ledger.fail_metadata_count(&claim).await.unwrap();
    assert!(ledger
        .complete_metadata_count(
            &claim,
            &parse_input_count(br#"{"object":"response.input_tokens","input_tokens":0}"#).unwrap()
        )
        .await
        .is_err());
    ledger.close().await;
}

#[tokio::test]
async fn transport_proven_unsent_metadata_is_distinct_from_an_unknown_failed_http_attempt() {
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    let ledger = ResourceLedger::memory().await.unwrap();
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
    let payload = FrozenResourcePayload::for_stamina("fixture-model", 512, "SOUL").unwrap();
    let reserved = ledger
        .prepare_metadata_count(
            COUNT,
            GENERATION,
            &payload,
            &identity(&payload),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let claim = ledger
        .claim_metadata_count(&reserved, &identity(&payload), &clock, 1000)
        .await
        .unwrap();
    let failure = TransportError {
        kind: TransportFailure::DispatchInvalidated,
        evidence: RequestEvidence::NotDispatched,
    };
    ledger
        .record_metadata_transport_failure(&claim, &failure)
        .await
        .unwrap();
    ledger
        .record_metadata_transport_failure(&claim, &failure)
        .await
        .unwrap();
    assert!(ledger.record_metadata_headers(&claim, 200).await.is_err());
    assert!(ledger
        .complete_metadata_count(
            &claim,
            &parse_input_count(br#"{"object":"response.input_tokens","input_tokens":0}"#).unwrap()
        )
        .await
        .is_err());
    assert!(ledger
        .record_metadata_transport_failure(
            &claim,
            &TransportError {
                kind: TransportFailure::Connect,
                evidence: RequestEvidence::Unknown
            }
        )
        .await
        .is_err());
    assert!(ledger
        .claim_metadata_count(&reserved, &identity(&payload), &clock, 1000)
        .await
        .is_err());
    ledger.close().await;
}
