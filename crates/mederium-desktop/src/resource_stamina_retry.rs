//! Explicit fixed-SOUL retry preparation. Existing Unknown and all normal world
//! guards remain unchanged; this opaque scope grants one metadata count only.
use crate::{
    dispatch_permit::SignalPermit,
    generation2::Generation2Store,
    resource_binding::NativeResourceDraft,
    resource_ledger::{
        ResourceClockSession, StaminaRetryScope, StaminaRetryScopeReceipt, StaminaRetryScopeReview,
    },
};
use mederium_domain::{budget::ClockReading, Error};
pub struct PreparedStaminaRetry {
    draft: NativeResourceDraft,
    review: StaminaRetryScopeReview,
}
pub struct ApprovedStaminaRetry {
    pub(crate) draft: NativeResourceDraft,
    scope: StaminaRetryScope,
    receipt: StaminaRetryScopeReceipt,
}
impl PreparedStaminaRetry {
    pub fn review(&self) -> &StaminaRetryScopeReview {
        &self.review
    }
    pub async fn approve(
        self,
        store: &Generation2Store,
        command: &str,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(StaminaRetryScopeReceipt, Option<ApprovedStaminaRetry>), Error> {
        self.draft.validate_source(store).await?;
        let approved = store
            .resources()
            .approve_stamina_retry_scope(
                command,
                &self.review.review_id,
                self.draft.identity(),
                clock,
                reading,
            )
            .await?;
        let receipt = approved.receipt;
        let retry = approved.scope.map(|scope| ApprovedStaminaRetry {
            draft: self.draft,
            scope,
            receipt: receipt.clone(),
        });
        Ok((receipt, retry))
    }
}
impl ApprovedStaminaRetry {
    pub fn draft(&self) -> &NativeResourceDraft {
        &self.draft
    }
    pub fn scope(&self) -> &StaminaRetryScope {
        &self.scope
    }
    pub fn receipt(&self) -> &StaminaRetryScopeReceipt {
        &self.receipt
    }
    pub async fn validate_source(&self, store: &Generation2Store) -> Result<(), Error> {
        self.draft.validate_source(store).await
    }
    pub async fn validate_scope(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        self.validate_source(store).await?;
        store
            .resources()
            .validate_stamina_retry_scope(&self.scope, self.draft.identity(), clock, reading)
            .await
    }
}
impl Generation2Store {
    pub async fn prepare_stamina_retry(
        &self,
        agent: &str,
        old_execution: &str,
        max_tokens: i64,
        signal: SignalPermit,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<PreparedStaminaRetry, Error> {
        let draft = self.prepare_stamina_draft(agent, signal).await?;
        let review = self
            .resources()
            .review_stamina_retry_scope(
                agent,
                old_execution,
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                max_tokens,
                clock,
                reading,
            )
            .await?;
        Ok(PreparedStaminaRetry { draft, review })
    }
}
#[cfg(test)]
pub(crate) mod tests {
    use crate::resource_ledger::*;
    use mederium_domain::{
        budget::ClockReading,
        resources::{
            usage::{BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound},
            world::{Cycle, Policy},
        },
        Error,
    };
    pub(crate) async fn failed_fixture() -> (
        crate::generation2::Generation2Store,
        crate::resource_binding::NativeResourceDraft,
        ResourceClockSession,
        ClockReading,
    ) {
        let (store, old) = crate::resource_gateway::tests::fixture().await;
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let agent = &catalog.agents[0];
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                0,
                WorldConfiguration {
                    policy: Policy::capped(10000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let mut clock = store.resources().clock_session().await.unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        store
            .resources()
            .observe_clock(&mut clock, now)
            .await
            .unwrap();
        let request = PreparedResourceRequest::from_native_snapshot(
            old.generation_id(),
            Some(&agent.id),
            None,
            TokenPurpose::Stamina,
            ReservationBound::new(37, 512, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            old.identity().clone(),
        )
        .unwrap();
        let reserved = store
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(&world.id, 1, 1, &agent.markdown, request)
                    .unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        store
            .resources()
            .record_send_intent(&reserved, &clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&reserved, old.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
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
        assert_eq!(
            store
                .resources()
                .settle_world(old.generation_id())
                .await
                .err(),
            Some(Error::AccountingReviewRequired)
        );
        store
            .resources()
            .finish_stamina(old.generation_id())
            .await
            .unwrap();
        assert!(matches!(
            store
                .prepare_stamina_retry(
                    &agent.id,
                    old.generation_id(),
                    1000,
                    old.signal().clone(),
                    &clock,
                    now
                )
                .await,
            Err(Error::GateClosed)
        ));
        confirm_connection_fixture(&store, old.signal().clone(), &clock, now).await;
        (store, old, clock, now)
    }
    pub(crate) async fn confirm_connection_fixture(
        store: &crate::generation2::Generation2Store,
        signal: crate::dispatch_permit::SignalPermit,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) {
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.clone().unwrap();
        // Conditional C1 storage fixture: a separate finite approved probe is
        // known and settled. Actual full-wire probe HTTP is covered by TLS tests.
        let prepared = store
            .prepare_resource_probe(&catalog.profiles[0].id, 1000, signal.clone(), clock, now)
            .await
            .unwrap();
        let identity = prepared.identity().clone();
        let probe_id = prepared.review().budget.execution_id.clone();
        let guard = store
            .resources()
            .resource_connection_hold(&identity.facts().connection_id)
            .await
            .unwrap()
            .unwrap()
            .revision;
        let review = store
            .resources()
            .review_token_probe(
                &world.id,
                &probe_id,
                ReservationBound::new(37, 16, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
                &identity,
                clock,
                now,
            )
            .await
            .unwrap();
        let approved = store
            .resources()
            .approve_token_probe(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                &identity,
                clock,
                now,
            )
            .await
            .unwrap()
            .request
            .unwrap();
        let claim = store
            .resources()
            .claim_token_probe(&approved, &identity, clock, now)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        store
            .resources()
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
        store
            .resources()
            .settle_token_probe(&probe_id)
            .await
            .unwrap();
        store
            .resources()
            .finish_connection_probe(&probe_id, guard, &identity)
            .await
            .unwrap();
    }
    #[tokio::test]
    async fn stamina_retry_preview_and_approval_keep_old_unknown_and_never_start_an_evaluation() {
        let (store, old, clock, now) = failed_fixture().await;
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let agent = &catalog.agents[0];
        let preview = store
            .prepare_stamina_retry(
                &agent.id,
                old.generation_id(),
                1000,
                old.signal().clone(),
                &clock,
                now,
            )
            .await
            .unwrap();
        assert_eq!(preview.review().old_execution_id, old.generation_id());
        assert_ne!(preview.review().execution_id, old.generation_id());
        assert_eq!(preview.review().retained_holds, "549");
        let review_id = preview.review().review_id.clone();
        let command = uuid::Uuid::new_v4().to_string();
        let (_, approved) = preview
            .approve(&store, &command, &clock, now)
            .await
            .unwrap();
        let approved = approved.unwrap();
        approved.validate_source(&store).await.unwrap();
        approved.validate_scope(&store, &clock, now).await.unwrap();
        assert!(store
            .resources()
            .approve_stamina_retry_scope(
                &command,
                &review_id,
                approved.draft().identity(),
                &clock,
                now
            )
            .await
            .unwrap()
            .scope
            .is_none());
        let restarted = store.resources().clock_session().await.unwrap();
        assert!(matches!(
            approved.validate_scope(&store, &restarted, now).await,
            Err(Error::GateClosed)
        ));
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (0, 549));
        assert_eq!(
            store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .state,
            ResidentAssessmentState::Pending
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM resource_executions WHERE scope='World'"
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_counts")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        let mut config = balance.configuration;
        config.policy = Policy::capped(11000, Cycle::Manual).unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                balance.revision,
                config,
                1000,
            )
            .await
            .unwrap();
        assert!(matches!(
            approved.validate_scope(&store, &clock, now).await,
            Err(Error::StaleBudgetSnapshot)
        ));
        store.close().await;
    }
    #[tokio::test]
    async fn postpaid_stamina_retry_spends_only_the_new_approval_and_preserves_original_usage() {
        let (store, old, clock, now) = failed_fixture().await;
        let preview = store
            .prepare_stamina_retry(
                old.agent_id(),
                old.generation_id(),
                1000,
                old.signal().clone(),
                &clock,
                now,
            )
            .await
            .unwrap();
        let (_, approved) = preview
            .approve(&store, &uuid::Uuid::new_v4().to_string(), &clock, now)
            .await
            .unwrap();
        let approved = approved.unwrap();
        let draft = approved.draft();
        let world = store
            .resources()
            .world(draft.world_id())
            .await
            .unwrap()
            .unwrap();
        let attempt = store
            .resources()
            .begin_postpaid_stamina_retry(
                draft.postpaid_stamina_preparation(world.revision).unwrap(),
                approved.scope(),
                &clock,
                now,
            )
            .await
            .unwrap();
        assert_ne!(attempt.execution_id(), old.generation_id());
        store
            .resources()
            .record_send_intent(&attempt, &clock, now.utc_ms)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&attempt, draft.identity(), &clock, now.utc_ms)
            .await
            .unwrap();
        assert!(matches!(
            store
                .resources()
                .claim_dispatch(&attempt, draft.identity(), &clock, now.utc_ms)
                .await,
            Err(Error::AlreadySent)
        ));
        let data: Vec<(String, Option<i64>)> = sqlx::query_as(
            "SELECT e.id,u.total FROM resource_executions e
             LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
             WHERE e.agent_id=(SELECT agent_id FROM resource_executions WHERE id=?) ORDER BY e.id",
        )
        .bind(old.generation_id())
        .fetch_all(&store.resources().pool)
        .await
        .unwrap();
        assert!(data.contains(&(old.generation_id().to_owned(), None)));
        assert!(data.contains(&(claim.execution_id().to_owned(), None)));
        assert_eq!(data.len(), 2);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
