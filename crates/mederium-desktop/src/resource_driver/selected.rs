//! Drive the product's normal assessments and turns on an isolated store.
use super::*;
use crate::{
    local_evaluation::selected::{accounting, intake, RequestBudget},
    network_observation::{NativeNetworkSource, OsAddressResolver},
    resource_binding::MemoryTraitConsent,
    resource_gateway::{ResourceGateway, ResourceGatewayFailure},
    resource_management::ResourceChange,
};
use uuid::Uuid;

pub(crate) struct SelectedBackend<'a> {
    pub(crate) store: &'a Arc<Generation2Store>,
    pub(crate) time: &'a (dyn Clock + Sync),
    pub(crate) budget: &'a RequestBudget,
    #[cfg(any(test, feature = "local-evaluation-fixture"))]
    pub(crate) wire: Option<Arc<dyn crate::transport::RawWire>>,
}

impl SelectedBackend<'_> {
    fn clock(&self) -> Result<ClockReading, Error> {
        Ok(ClockReading {
            utc_ms: self
                .time
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?,
            monotonic_ms: self.time.monotonic_millis(),
        })
    }

    fn gateway<'a, R, N, C>(
        &self,
        resolver: &'a R,
        network: &'a N,
        clock: &'a C,
    ) -> ResourceGateway<'a, R, N, C>
    where
        Self: 'a,
        R: crate::network_observation::AddressResolver,
        N: crate::network_observation::NetworkSource,
        C: Fn() -> Result<ClockReading, Error>,
    {
        let mut gateway =
            ResourceGateway::new_product(self.store, resolver, network, clock, native::limits());
        gateway.selected_budget = Some(self.budget);
        #[cfg(any(test, feature = "local-evaluation-fixture"))]
        {
            gateway.test_wire = self.wire.clone();
        }
        gateway
    }

    fn network(
        &self,
        signal: &Arc<crate::dispatch_permit::PermitSignal>,
    ) -> Result<ResourceNetworkSession, Error> {
        #[cfg(any(test, feature = "local-evaluation-fixture"))]
        if self.wire.is_some() {
            return Ok(ResourceNetworkSession::fixture(signal.permit()));
        }
        let _ = signal;
        ResourceNetworkSession::native()
    }

    pub(crate) async fn start<C: Clock + Send + Sync, R: RandomSource + Send>(
        &self,
        driver: &ResourceDriver<C, R>,
        residents: &[crate::catalog::AgentDto],
        stop: &watch::Receiver<bool>,
        resumed: bool,
    ) -> Result<(), Error> {
        let progress = if resumed {
            let (progress, interruption) = preparation_progress(
                self.store,
                residents,
                self.budget.stamina_interruption.is_some(),
            )
            .await?;
            if interruption != self.budget.stamina_interruption {
                return Err(Error::Conflict);
            }
            progress
        } else {
            vec![0; residents.len()]
        };
        let admission = Arc::new(crate::dispatch_permit::PermitSignal::new());
        admission.activate();
        for (resident, completed) in residents.iter().zip(progress) {
            self.prepare(driver, &admission, &resident.id, stop, completed)
                .await?;
        }
        if *stop.borrow() {
            return Err(Error::TurnInterrupted);
        }
        driver
            .start_with_session(self.network(&admission)?, true)
            .await
    }
    async fn prepare<C: Clock + Send + Sync, R: RandomSource + Send>(
        &self,
        driver: &ResourceDriver<C, R>,
        admission: &Arc<crate::dispatch_permit::PermitSignal>,
        agent: &str,
        stop: &watch::Receiver<bool>,
        completed: usize,
    ) -> Result<(), Error> {
        for purpose in [Assessment::Stamina, Assessment::MemoryTraits]
            .into_iter()
            .skip(completed)
        {
            if *stop.borrow() {
                return Err(Error::TurnInterrupted);
            }
            let consent = if matches!(purpose, Assessment::MemoryTraits) {
                let snapshot = self.store.player_snapshot().await?;
                let resident = snapshot
                    .residents
                    .iter()
                    .find(|resident| resident.id == agent)
                    .ok_or(Error::InvariantViolation)?;
                Some(MemoryTraitConsent {
                    assessment_revision: resident
                        .memory_assessment_revision
                        .clone()
                        .ok_or(Error::GateClosed)?,
                    prior_unknown_execution_id: None,
                })
            } else {
                None
            };
            Box::pin(driver.run_stopped(
                AssessmentWork {
                    backend: self,
                    agent,
                    consent,
                },
                self.network(admission)?,
                admission.permit(),
                true,
            ))
            .await
            .map_err(ResourceGatewayFailure::public_error)?;
        }
        if completed == 3 {
            return Ok(());
        }
        if *stop.borrow() {
            return Err(Error::TurnInterrupted);
        }
        driver
            .accept_change(
                &Uuid::new_v4().to_string(),
                ResourceChange::Member {
                    agent_id: agent.into(),
                    present: true,
                    revision: 1,
                },
                1,
                1,
            )
            .await?;
        Ok(())
    }
}

// Completed preparation is a prefix in resident order. A reserved or
// attempted assessment with no authoritative completion requires recovery.
pub(crate) async fn preparation_progress(
    store: &Generation2Store,
    residents: &[crate::catalog::AgentDto],
    comparison: bool,
) -> Result<(Vec<usize>, Option<accounting::StaminaInterruption>), Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let mut found_unstarted = false;
    let mut interruption = None;
    let mut progress = Vec::with_capacity(residents.len());
    for resident in residents {
        let (stamina, traits, member, stamina_attempted, traits_attempted):
            (Option<String>, Option<String>, bool, bool, bool) = sqlx::query_as(
            "SELECT (SELECT execution_id FROM resident_assessments WHERE agent_id=?1),
             (SELECT execution_id FROM resident_memory_traits WHERE agent_id=?1 AND origin='Assessed'),
             COALESCE((SELECT present FROM memberships WHERE agent_id=?1),0),
             EXISTS(SELECT 1 FROM resource_executions WHERE agent_id=?1 AND purpose='Stamina'),
             EXISTS(SELECT 1 FROM resource_executions WHERE agent_id=?1 AND purpose='MemoryTraits')",
        ).bind(&resident.id).fetch_one(&mut *tx).await.map_err(|_| Error::Storage)?;
        let mut complete = 0;
        for (step, (finished, attempted)) in [
            (stamina.is_some(), stamina_attempted),
            (traits.is_some(), traits_attempted),
            (member, false),
        ]
        .into_iter()
        .enumerate()
        {
            if finished {
                if found_unstarted {
                    return Err(Error::InvariantViolation);
                }
                complete += 1;
            } else {
                if comparison && step == 0 && !found_unstarted {
                    interruption =
                        accounting::stamina_interruption_in(&mut tx, &resident.id).await?;
                    if attempted != interruption.is_some() {
                        return Err(Error::AccountingReviewRequired);
                    }
                } else if attempted {
                    return Err(Error::AccountingReviewRequired);
                }
                found_unstarted = true;
            }
        }
        progress.push(complete);
    }
    tx.commit().await.map_err(|_| Error::Storage)?;
    Ok((progress, interruption))
}

enum Assessment {
    Stamina,
    MemoryTraits,
}

impl ResourceCycleBackend for SelectedBackend<'_> {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let read = || self.clock();
        #[cfg(any(test, feature = "local-evaluation-fixture"))]
        if self.wire.is_some() {
            let gateway = self.gateway(&test_port::Network, &test_port::Network, &read);
            return Box::pin(native::run_cycle_with_gateway(
                self.store,
                &gateway,
                admission,
                &flight,
                clock,
                random,
                cancel,
                crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections,
            ))
            .await;
        }
        let gateway = self.gateway(&OsAddressResolver, &NativeNetworkSource, &read);
        Box::pin(native::run_cycle_with_gateway(
            self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
            crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections,
        ))
        .await
    }
}

struct AssessmentWork<'a> {
    backend: &'a SelectedBackend<'a>,
    agent: &'a str,
    consent: Option<MemoryTraitConsent>,
}

impl AssessmentWork<'_> {
    async fn reserve<R, N, C>(
        &self,
        gateway: &ResourceGateway<'_, R, N, C>,
        clock: &mut ResourceClockSession,
        admission: &SignalPermit,
        retry: Option<intake::RetryLink<'_>>,
    ) -> Result<
        (
            crate::resource_binding::NativeResourceDraft,
            crate::resource_ledger::ReservedResourceRequest,
        ),
        ResourceGatewayFailure,
    >
    where
        R: crate::network_observation::AddressResolver,
        N: crate::network_observation::NetworkSource,
        C: Fn() -> Result<ClockReading, Error>,
    {
        let store = self.backend.store;
        let recovered = self
            .backend
            .budget
            .stamina_interruption
            .as_ref()
            .filter(|proof| proof.agent() == self.agent);
        let draft = match (&self.consent, retry.is_some(), recovered) {
            (Some(_), _, _) => {
                Box::pin(store.prepare_memory_trait_draft(self.agent, admission.clone())).await?
            }
            (None, false, Some(proof)) => {
                let mut tx = store
                    .resources()
                    .pool
                    .begin()
                    .await
                    .map_err(|_| Error::Storage)?;
                proof.verify_in(&mut tx).await?;
                tx.commit().await.map_err(|_| Error::Storage)?;
                Box::pin(store.prepare_pending_stamina_draft(self.agent, admission.clone())).await?
            }
            (None, false, None) => {
                Box::pin(store.prepare_initial_stamina_draft(self.agent, admission.clone())).await?
            }
            (None, true, _) => {
                Box::pin(store.prepare_stamina_draft(self.agent, admission.clone())).await?
            }
        };
        gateway.refresh(clock).await?;
        let utc = clock.observed_reading().ok_or(Error::GateClosed)?.utc_ms;
        let reserved = if let Some(retry) = retry {
            draft
                .reserve_evaluation_preparation_retry(store, clock, utc, &retry)
                .await?
        } else if let Some(consent) = &self.consent {
            draft
                .reserve_memory_traits(store, clock, utc, consent)
                .await?
        } else {
            let world = store
                .resources()
                .world(draft.world_id())
                .await?
                .ok_or(Error::GateClosed)?;
            draft.validate_source(store).await?;
            let preparation = draft.postpaid_stamina_preparation(world.revision)?;
            if let Some(proof) = recovered {
                self.backend
                    .budget
                    .reserve_recovered_stamina(store, proof, preparation, clock, utc)
                    .await?
            } else {
                store
                    .resources()
                    .begin_stamina(preparation, clock, utc)
                    .await?
            }
        };
        Ok((draft, reserved))
    }

    async fn evaluate<R, N, C>(
        self,
        gateway: &ResourceGateway<'_, R, N, C>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure>
    where
        R: crate::network_observation::AddressResolver,
        N: crate::network_observation::NetworkSource,
        C: Fn() -> Result<ClockReading, Error>,
    {
        let store = self.backend.store;
        let mut root = String::new();
        let mut previous = String::new();
        let mut next = None;
        let mut slots = intake::RETRY_DELAYS.into_iter().enumerate();
        loop {
            if !admission.is_current() || !flight.is_current() || *cancel.borrow() {
                return Err(Error::TurnInterrupted.into());
            }
            let retry = next.map(|(ordinal, wait_ms, elapsed_ms)| intake::RetryLink {
                root: &root,
                previous: &previous,
                ordinal,
                wait_ms,
                elapsed_ms,
            });
            // Reservation and generation have separate async state. In Debug,
            // retaining both inline in the poll chain exhausts the Windows stack.
            let (draft, reserved) =
                Box::pin(self.reserve(gateway, clock, &admission, retry)).await?;
            if next.is_none() {
                root = reserved.execution_id().to_owned();
            }
            #[cfg(test)]
            if self.consent.is_none() {
                test_port::pause_before_intake(store, reserved.execution_id()).await;
            }
            let outcome = if self.consent.is_some() {
                Box::pin(gateway.execute_memory_traits(
                    &draft,
                    &reserved,
                    &flight,
                    clock,
                    cancel.clone(),
                ))
                .await
            } else {
                Box::pin(gateway.execute_stamina(draft, &reserved, &flight, clock, cancel.clone()))
                    .await
            };
            let Err(error) = outcome else {
                return Ok(());
            };
            let confirmed = tokio::time::Instant::now();
            let Some((index, seconds)) = slots.next() else {
                return Err(error);
            };
            if !matches!(
                error,
                ResourceGatewayFailure::Result(_) | ResourceGatewayFailure::Transport(_)
            ) || !accounting::has_retryable_attempt(store, reserved.execution_id()).await?
            {
                return Err(error);
            }
            let elapsed_ms = self
                .backend
                .budget
                .wait_before_retry(confirmed, seconds, &cancel)
                .await?;
            self.backend.budget.revalidate().await?;
            previous = reserved.execution_id().to_owned();
            next = Some(((index + 1) as u8, seconds * 1000, elapsed_ms));
        }
    }
}

impl ResourceStoppedBackend for AssessmentWork<'_> {
    type Output = ();

    async fn execute(
        self,
        _: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        let backend = self.backend;
        let read = || backend.clock();
        #[cfg(any(test, feature = "local-evaluation-fixture"))]
        if backend.wire.is_some() {
            let gateway = backend.gateway(&test_port::Network, &test_port::Network, &read);
            return Box::pin(self.evaluate(&gateway, clock, admission, flight, cancel)).await;
        }
        let gateway = backend.gateway(&OsAddressResolver, &NativeNetworkSource, &read);
        Box::pin(self.evaluate(&gateway, clock, admission, flight, cancel)).await
    }
}

#[cfg(any(test, feature = "local-evaluation-fixture"))]
pub(crate) mod test_port {
    use crate::network_observation::{
        AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork,
    };
    use std::net::SocketAddr;

    pub(crate) struct Network;

    #[cfg(test)]
    pub(super) async fn pause_before_intake(
        store: &crate::generation2::Generation2Store,
        id: &str,
    ) {
        if std::env::var_os("MEDERIUM_COMPARISON_CRASH_FIXTURE").is_some()
            && std::env::var("MEDERIUM_COMPARISON_CRASH_STAGE").as_deref() == Ok("hotJournal")
        {
            let mut tx = store
                .resources()
                .pool
                .begin_with("BEGIN IMMEDIATE")
                .await
                .unwrap();
            sqlx::raw_sql(
                "PRAGMA cache_size=1;
                CREATE TABLE test_hot_rollback(body BLOB);
                INSERT INTO test_hot_rollback VALUES(zeroblob(1048576))",
            )
            .execute(&mut *tx)
            .await
            .unwrap();
            pause_for_process_exit("hotJournal", id).await;
            tx.rollback().await.unwrap();
        }
        pause_for_process_exit("reserved", id).await;
    }

    #[cfg(test)]
    pub(crate) async fn pause_for_process_exit(stage: &str, id: &str) {
        if let Some(path) = std::env::var_os("MEDERIUM_COMPARISON_CRASH_FIXTURE") {
            if std::env::var("MEDERIUM_COMPARISON_CRASH_STAGE").as_deref() == Ok(stage) {
                let path = std::path::PathBuf::from(path);
                std::fs::write(path.join("execution-ready"), id).unwrap();
                std::future::pending::<()>().await;
            }
        }
    }

    impl AddressResolver for Network {
        async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
            panic!("selected fixture must not reach DNS")
        }
    }

    impl NetworkSource for Network {
        async fn epoch(&self) -> Result<String, ObservationFailure> {
            Ok("selected-fixture".into())
        }

        async fn observe(
            &self,
            _: &[SocketAddr],
            _: Option<u32>,
        ) -> Result<ObservedNetwork, ObservationFailure> {
            Ok(ObservedNetwork {
                identity: "selected-fixture".into(),
                epoch: "selected-fixture".into(),
                interface: Some(1),
                prefixes: vec![],
            })
        }
    }
}
