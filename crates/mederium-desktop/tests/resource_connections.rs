//! Offline connection quarantine facts; no OS key or HTTP is used.
use mederium_desktop::{
    catalog::ConnectionDto,
    generation2::Generation2Store,
    resource_ledger::{
        CommunicationFact, NativeOutcome, NativeRequestFacts, RequestIdentity,
        ResourceConnectionIssue, ResourceUsage, ResultFact,
    },
    resource_payload::FrozenResourcePayload,
};
use mederium_domain::{
    budget::ClockReading,
    resources::usage::{BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound},
};
const CONNECTION: &str = "55555555-5555-4555-8555-555555555555";
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
fn facts(payload: &FrozenResourcePayload) -> NativeRequestFacts {
    NativeRequestFacts {
        connection_id: CONNECTION.into(),
        connection_name: "fixture".into(),
        profile_id: "66666666-6666-4666-8666-666666666666".into(),
        model_id: "fixture-model".into(),
        model_name: "fixture".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision: Some(1),
        memory_revision: None,
        prompt_version: payload.version().into(),
        payload_sha256: payload.payload_sha256(),
        safety_sha256: "a".repeat(64),
    }
}
#[tokio::test]
async fn quarantine_survives_configuration_changes_and_only_a_valid_settled_approved_probe_clears_it(
) {
    let store = Generation2Store::memory().await.unwrap();
    store
        .save_connection(ConnectionDto {
            id: CONNECTION.into(),
            name: "fixture".into(),
            url: "https://api.openai.com/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let ledger = store.resources();
    let mut clock = ledger.clock_session().await.unwrap();
    let reading = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    ledger.observe_clock(&mut clock, reading).await.unwrap();
    let payload = FrozenResourcePayload::for_stamina("fixture-model", 16, "soul").unwrap();
    let identity = RequestIdentity::from_native_facts(facts(&payload)).unwrap();
    let reserved = ledger
        .prepare_metadata_count(
            "77777777-7777-4777-8777-777777777771",
            "77777777-7777-4777-8777-777777777772",
            &payload,
            &identity,
            &clock,
            1000,
        )
        .await
        .unwrap();
    ledger
        .quarantine_metadata(&reserved, ResourceConnectionIssue::ProviderRejected)
        .await
        .unwrap();
    ledger
        .quarantine_metadata(&reserved, ResourceConnectionIssue::ProviderRejected)
        .await
        .unwrap();
    let hold = ledger
        .resource_connection_hold(CONNECTION)
        .await
        .unwrap()
        .unwrap();
    assert!(hold.active);
    assert_eq!(hold.revision, 1);
    assert!(ledger
        .finish_connection_probe("77777777-7777-4777-8777-777777777772", 1, &identity)
        .await
        .is_err());
    let mut connection = store.catalog().await.unwrap().connections.remove(0);
    connection.name = "renamed".into();
    store.save_connection(connection).await.unwrap();
    assert!(
        ledger
            .resource_connection_hold(CONNECTION)
            .await
            .unwrap()
            .unwrap()
            .active
    );
    let mut probe = facts(&payload);
    probe.connection_revision = 2;
    probe.agent_revision = None;
    probe.prompt_version = "connection-test-v2".into();
    probe.payload_sha256 = "b".repeat(64);
    let probe = RequestIdentity::from_native_facts(probe).unwrap();
    let execution = "77777777-7777-4777-8777-777777777773";
    let review = ledger
        .review_token_probe(
            WORLD,
            execution,
            ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            &probe,
            &clock,
            reading,
        )
        .await
        .unwrap();
    let approval = ledger
        .approve_token_probe(
            "88888888-8888-4888-8888-888888888888",
            &review.review_id,
            &probe,
            &clock,
            reading,
        )
        .await
        .unwrap();
    let reserved = approval.request.unwrap();
    let claim = ledger
        .claim_token_probe(&reserved, &probe, &clock, reading)
        .await
        .unwrap();
    ledger.record_headers(&claim, 200).await.unwrap();
    ledger
        .record_outcome(
            &claim,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: ResourceUsage::Normalized(
                    NormalizedUsage::resolve(
                        Report::Valid(
                            ReportedUsage::new(Some(0), Some(7), None, None, Some(7)).unwrap(),
                        ),
                        None,
                        None,
                    )
                    .unwrap(),
                ),
            },
        )
        .await
        .unwrap();
    assert!(ledger
        .finish_connection_probe(execution, 1, &probe)
        .await
        .is_err());
    ledger.settle_token_probe(execution).await.unwrap();
    ledger
        .finish_connection_probe(execution, 1, &probe)
        .await
        .unwrap();
    ledger
        .finish_connection_probe(execution, 1, &probe)
        .await
        .unwrap();
    let released = ledger
        .resource_connection_hold(CONNECTION)
        .await
        .unwrap()
        .unwrap();
    assert!(!released.active);
    assert_eq!(released.revision, 2);
    let mut next = facts(&payload);
    next.connection_revision = 2;
    let next = RequestIdentity::from_native_facts(next).unwrap();
    let next = ledger
        .prepare_metadata_count(
            "77777777-7777-4777-8777-777777777774",
            "77777777-7777-4777-8777-777777777775",
            &payload,
            &next,
            &clock,
            1000,
        )
        .await
        .unwrap();
    ledger
        .quarantine_metadata(&next, ResourceConnectionIssue::SecurityRejected)
        .await
        .unwrap();
    ledger
        .finish_connection_probe(execution, 1, &probe)
        .await
        .unwrap();
    let later = ledger
        .resource_connection_hold(CONNECTION)
        .await
        .unwrap()
        .unwrap();
    assert!(later.active);
    assert_eq!(later.revision, 3);
    assert!(ledger.world(WORLD).await.unwrap().is_none());
    store.close().await;
}
