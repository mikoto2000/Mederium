//! Drive the product's normal assessments and turns on an isolated store.
use super::*;
use crate::{
    local_evaluation::selected::RequestBudget,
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
    ) -> Result<(), Error> {
        let admission = Arc::new(crate::dispatch_permit::PermitSignal::new());
        admission.activate();
        for resident in residents {
            self.prepare(driver, &admission, &resident.id, stop).await?;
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
    ) -> Result<(), Error> {
        for purpose in [Assessment::Stamina, Assessment::MemoryTraits] {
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
        if let Some(consent) = self.consent {
            native::execute_memory_traits_with_gateway(
                self.backend.store,
                gateway,
                (self.agent, &consent),
                clock,
                admission,
                flight,
                cancel,
            )
            .await
        } else {
            native::execute_stamina_with_gateway(
                self.backend.store,
                gateway,
                self.agent,
                clock,
                admission,
                flight,
                cancel,
            )
            .await
            .map(|_| ())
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
