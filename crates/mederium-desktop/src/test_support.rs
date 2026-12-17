//! Owned G2 ledger fixtures only; these cannot authorize a real HTTP source.
use crate::{generation2::Generation2Store, resource_ledger::*};
use mederium_domain::{
    budget::ClockReading,
    resources::usage::{BoundEvidence, NormalizedUsage, Report, ReservationBound},
};

pub(crate) struct PendingProbe {
    request: ReservedTokenProbe,
    identity: RequestIdentity,
    clock: ResourceClockSession,
    now: ClockReading,
}
impl PendingProbe {
    pub(crate) fn execution_id(&self) -> &str {
        self.request.execution_id()
    }
    pub(crate) async fn claim(&self, product: &Generation2Store) -> ResourceDispatchClaim {
        product
            .resources()
            .claim_token_probe(&self.request, &self.identity, &self.clock, self.now)
            .await
            .unwrap()
    }
    pub(crate) async fn interrupt(&self, product: &Generation2Store) {
        let ledger = product.resources();
        let claim = self.claim(product).await;
        ledger
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Interrupted,
                    result: ResultFact::Missing,
                    usage: ResourceUsage::Normalized(
                        NormalizedUsage::resolve(Report::Missing, None, None).unwrap(),
                    ),
                },
            )
            .await
            .unwrap();
    }
}

pub(crate) async fn pending_probe(product: &Generation2Store, connection: &str) -> PendingProbe {
    pending_probe_for_world(product, connection, &uuid::Uuid::new_v4().to_string()).await
}

pub(crate) async fn pending_probe_for_world(
    product: &Generation2Store,
    connection: &str,
    world: &str,
) -> PendingProbe {
    let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: connection.into(),
        connection_name: "fixture".into(),
        profile_id: uuid::Uuid::new_v4().to_string(),
        model_id: "fixed-2026-01-01".into(),
        model_name: "Fixed".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision: None,
        memory_revision: None,
        prompt_version: "connection-test-v2".into(),
        payload_sha256: "a".repeat(64),
        safety_sha256: "b".repeat(64),
    })
    .unwrap();
    let ledger = product.resources();
    let mut clock = ledger.clock_session().await.unwrap();
    let now = ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    ledger.observe_clock(&mut clock, now).await.unwrap();
    let review = ledger
        .review_token_probe(
            world,
            &uuid::Uuid::new_v4().to_string(),
            ReservationBound::new(37, 16, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            &identity,
            &clock,
            now,
        )
        .await
        .unwrap();
    let approved = ledger
        .approve_token_probe(
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            &identity,
            &clock,
            now,
        )
        .await
        .unwrap();
    PendingProbe {
        request: approved.request.unwrap(),
        identity,
        clock,
        now,
    }
}
