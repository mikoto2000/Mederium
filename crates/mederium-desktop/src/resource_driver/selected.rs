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
    #[cfg(test)]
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
        #[cfg(test)]
        {
            gateway.test_wire = self.wire.clone();
        }
        gateway
    }

    fn network(
        &self,
        signal: &Arc<crate::dispatch_permit::PermitSignal>,
    ) -> Result<ResourceNetworkSession, Error> {
        #[cfg(test)]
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
            preparation_progress(self.store, residents).await?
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
) -> Result<Vec<usize>, Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let mut found_unstarted = false;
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
        for (finished, attempted) in [
            (stamina.is_some(), stamina_attempted),
            (traits.is_some(), traits_attempted),
            (member, false),
        ] {
            if finished {
                if found_unstarted {
                    return Err(Error::InvariantViolation);
                }
                complete += 1;
            } else {
                if attempted {
                    return Err(Error::AccountingReviewRequired);
                }
                found_unstarted = true;
            }
        }
        progress.push(complete);
    }
    tx.commit().await.map_err(|_| Error::Storage)?;
    Ok(progress)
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
        #[cfg(test)]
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
            let draft = match (&self.consent, next) {
                (Some(_), _) => {
                    store
                        .prepare_memory_trait_draft(self.agent, admission.clone())
                        .await?
                }
                (None, None) => {
                    store
                        .prepare_initial_stamina_draft(self.agent, admission.clone())
                        .await?
                }
                (None, Some(_)) => {
                    store
                        .prepare_stamina_draft(self.agent, admission.clone())
                        .await?
                }
            };
            gateway.refresh(clock).await?;
            let utc = clock.observed_reading().ok_or(Error::GateClosed)?.utc_ms;
            let reserved = if let Some((ordinal, wait_ms, elapsed_ms)) = next {
                draft
                    .reserve_evaluation_preparation_retry(
                        store,
                        clock,
                        utc,
                        &intake::RetryLink {
                            root: &root,
                            previous: &previous,
                            ordinal,
                            wait_ms,
                            elapsed_ms,
                        },
                    )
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
                store
                    .resources()
                    .begin_stamina(
                        draft.postpaid_stamina_preparation(world.revision)?,
                        clock,
                        utc,
                    )
                    .await?
            };
            if next.is_none() {
                root = reserved.execution_id().to_owned();
            }
            let outcome = if self.consent.is_some() {
                gateway
                    .execute_memory_traits(&draft, &reserved, &flight, clock, cancel.clone())
                    .await
            } else {
                gateway
                    .execute_stamina(draft, &reserved, &flight, clock, cancel.clone())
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
        #[cfg(test)]
        if backend.wire.is_some() {
            let gateway = backend.gateway(&test_port::Network, &test_port::Network, &read);
            return self
                .evaluate(&gateway, clock, admission, flight, cancel)
                .await;
        }
        let gateway = backend.gateway(&OsAddressResolver, &NativeNetworkSource, &read);
        self.evaluate(&gateway, clock, admission, flight, cancel)
            .await
    }
}

#[cfg(test)]
pub(crate) mod test_port {
    use crate::network_observation::{
        AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork,
    };
    use std::net::SocketAddr;

    pub(crate) struct Network;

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
