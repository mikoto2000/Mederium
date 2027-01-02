//! Native cycle ordering, shared by automatic and developer-driven ticks.
use super::*;
use crate::{
    memory::resource_runner::{run_resource_memory_jobs, ResourceMemoryBatchOutcome},
    network_observation::{NativeNetworkSource, OsAddressResolver},
    resource_gateway::ResourceGateway,
    resource_turn_runner::{run_resource_turn_with_policy, TurnRetryPolicy},
    transport::TransportLimits,
};
use std::time::Duration;
fn memory_block_error(cause: crate::memory::MemoryFailure) -> Error {
    use crate::memory::MemoryFailure;
    match cause {
        MemoryFailure::ProviderContextExceeded => Error::ProviderContextExceeded,
        MemoryFailure::ConfigurationBlocked => Error::MemoryConfigurationBlocked,
        _ => Error::MemoryOrganizationFailed,
    }
}
pub(super) struct NativeCycle<'a, C> {
    pub store: &'a Arc<Generation2Store>,
    pub time: &'a C,
}
impl<C: Clock + Send + Sync> ResourceCycleBackend for NativeCycle<'_, C> {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let now = || {
            Ok(ClockReading {
                utc_ms: self
                    .time
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)?,
                monotonic_ms: self.time.monotonic_millis(),
            })
        };
        let gateway = ResourceGateway::new_product(
            self.store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &now,
            limits(),
        );
        run_cycle_with_gateway(
            self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
            TurnRetryPolicy::Observation,
        )
        .await
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_cycle_with_gateway<R, N, C, F>(
    store: &Arc<Generation2Store>,
    gateway: &ResourceGateway<'_, R, N, C>,
    admission: SignalPermit,
    flight: &F,
    clock: &mut ResourceClockSession,
    random: &mut (dyn RandomSource + Send),
    cancel: watch::Receiver<bool>,
    retry_policy: TurnRetryPolicy,
) -> Result<ResourceTurnOutcome, Error>
where
    R: crate::network_observation::AddressResolver,
    N: crate::network_observation::NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit + Clone + 'static,
{
    crate::profile::measure(
        crate::profile::Operation::Turn,
        crate::profile::Ids::default(),
        run_cycle_profiled(
            store,
            gateway,
            admission,
            flight,
            clock,
            random,
            cancel,
            retry_policy,
        ),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_cycle_profiled<R, N, C, F>(
    store: &Arc<Generation2Store>,
    gateway: &ResourceGateway<'_, R, N, C>,
    admission: SignalPermit,
    flight: &F,
    clock: &mut ResourceClockSession,
    random: &mut (dyn RandomSource + Send),
    cancel: watch::Receiver<bool>,
    retry_policy: TurnRetryPolicy,
) -> Result<ResourceTurnOutcome, Error>
where
    R: crate::network_observation::AddressResolver,
    N: crate::network_observation::NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit + Clone + 'static,
{
    let catalog_scope;
    let scope = if let Some(scope) = flight.observation_scope() {
        scope
    } else {
        catalog_scope = observation_runtime::catalog_scope(&store.catalog().await?)?
            .ok_or(Error::GateClosed)?;
        &catalog_scope
    };
    if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM memory_h1_reset_required WHERE world_id=?)",
    )
    .bind(scope.world_id.as_str())
    .fetch_one(&store.resources().pool)
    .await
    .map_err(storage)?
    {
        return Err(Error::GateClosed);
    }
    let prep = store
        .prepare_turn_for(&uuid::Uuid::new_v4().to_string(), scope)
        .await?;
    let mut jobs = Vec::new();
    for context in prep.contexts() {
        let active:Option<String>=sqlx::query_scalar("SELECT id FROM memory_jobs WHERE agent_id=? AND status NOT IN ('Committed','Superseded')")
                .bind(&context.agent_id).fetch_optional(&store.resources().pool).await.map_err(storage)?;
        if let Some(job) = active {
            jobs.push(job);
        } else if let Some(job) = store
            .begin_resource_memory_job(&uuid::Uuid::new_v4().to_string(), &context.agent_id, false)
            .await?
        {
            jobs.push(job.id);
        }
    }
    if !jobs.is_empty() {
        match run_resource_memory_jobs(
            store,
            gateway,
            &jobs,
            admission.clone(),
            flight,
            clock,
            cancel.clone(),
        )
        .await?
        {
            ResourceMemoryBatchOutcome::Committed
            | ResourceMemoryBatchOutcome::EnergyDelayed { .. } => {}
            ResourceMemoryBatchOutcome::Dormant => return Ok(ResourceTurnOutcome::Dormant),
            ResourceMemoryBatchOutcome::EnergyRequestExceedsCapacity { agent_id } => {
                return Ok(ResourceTurnOutcome::EnergyRequestExceedsCapacity {
                    agent_id,
                    before_dispatch: false,
                })
            }
            ResourceMemoryBatchOutcome::Blocked(cause) => return Err(memory_block_error(cause)),
        }
    }
    let outcome = run_resource_turn_with_policy(
        store,
        gateway,
        admission.clone(),
        flight,
        clock,
        random,
        cancel.clone(),
        retry_policy,
    )
    .await?;
    let pressure = match &outcome {
        ResourceTurnOutcome::NeedsMemory { targets } => targets
            .iter()
            .map(|(id, through)| (id.as_str(), Some(*through)))
            .collect(),
        ResourceTurnOutcome::EnergyRequestExceedsCapacity {
            agent_id,
            before_dispatch: true,
        } => vec![(agent_id.as_str(), None)],
        _ => return Ok(outcome),
    };
    // This is still before every decision reservation/send. Never redo a paid
    // decision after an utterance failure, and never summarize empty background.
    for (agent, _) in &pressure {
        if !store.has_resource_memory_source(agent).await? {
            return Ok(outcome);
        }
    }
    for (agent, through) in pressure {
        let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_jobs WHERE agent_id=? AND status NOT IN ('Committed','Superseded'))").bind(agent).fetch_one(&store.resources().pool).await.map_err(storage)?;
        if !active
            && store
                .begin_memory_job_with_compaction(
                    &uuid::Uuid::new_v4().to_string(),
                    agent,
                    true,
                    through,
                )
                .await?
                .is_none()
        {
            return Ok(outcome);
        }
    }
    let current = store
        .prepare_turn_for(&uuid::Uuid::new_v4().to_string(), scope)
        .await?;
    let mut jobs = Vec::new();
    for context in current.contexts() {
        if let Some(job)=sqlx::query_scalar::<_,String>("SELECT id FROM memory_jobs WHERE agent_id=? AND status NOT IN ('Committed','Superseded')").bind(&context.agent_id).fetch_optional(&store.resources().pool).await.map_err(storage)? {jobs.push(job);}
    }
    match run_resource_memory_jobs(
        store,
        gateway,
        &jobs,
        admission.clone(),
        flight,
        clock,
        cancel.clone(),
    )
    .await?
    {
        ResourceMemoryBatchOutcome::Committed
        | ResourceMemoryBatchOutcome::EnergyDelayed { .. } => {}
        ResourceMemoryBatchOutcome::Dormant => return Ok(ResourceTurnOutcome::Dormant),
        ResourceMemoryBatchOutcome::EnergyRequestExceedsCapacity { agent_id } => {
            return Ok(ResourceTurnOutcome::EnergyRequestExceedsCapacity {
                agent_id,
                before_dispatch: false,
            })
        }
        ResourceMemoryBatchOutcome::Blocked(cause) => return Err(memory_block_error(cause)),
    }
    // At most one finite pressure batch in this cycle. A second failure remains
    // preparation-required; it cannot create an unbounded recovery/generation loop.
    run_resource_turn_with_policy(
        store,
        gateway,
        admission,
        flight,
        clock,
        random,
        cancel,
        retry_policy,
    )
    .await
}

pub(super) struct ProbeWork<'a, C> {
    #[cfg(feature = "experiment-dev")]
    pub budget: Option<crate::experiment::admission::DispatchBudget>,
    pub probe: crate::resource_probe::ApprovedResourceProbe,
    pub time: &'a C,
}
pub(super) struct StaminaWork<'a, C> {
    pub agent: String,
    pub time: &'a C,
}
fn now<C: Clock>(time: &C) -> Result<ClockReading, Error> {
    Ok(ClockReading {
        utc_ms: time
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?,
        monotonic_ms: time.monotonic_millis(),
    })
}
pub(super) fn limits() -> TransportLimits {
    TransportLimits {
        connect: Duration::from_secs(10),
        body_idle: Duration::from_secs(30),
        total: Duration::from_secs(120),
        max_body: crate::transport::NATIVE_RESPONSE_BODY_LIMIT,
    }
}
pub(super) async fn execute_probe_work<C: Clock + Send + Sync>(
    store: &Arc<Generation2Store>,
    probe: crate::resource_probe::ApprovedResourceProbe,
    time: &C,
    clock: &mut ResourceClockSession,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
    #[cfg(feature = "experiment-dev")] budget: Option<crate::experiment::admission::DispatchBudget>,
) -> Result<(), crate::resource_gateway::ResourceGatewayFailure> {
    let time = || now(time);
    let gateway = ResourceGateway::new_product(
        store,
        &OsAddressResolver,
        &NativeNetworkSource,
        &time,
        limits(),
    );
    #[cfg(feature = "experiment-dev")]
    let gateway = {
        let mut gateway = gateway;
        gateway.experiment_budget = budget;
        gateway
    };
    gateway.execute_probe(probe, &flight, clock, cancel).await
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn execute_stamina_work<C: Clock + Send + Sync>(
    store: &Arc<Generation2Store>,
    agent: &str,
    time: &C,
    clock: &mut ResourceClockSession,
    admission: SignalPermit,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<
    crate::resource_ledger::ResourceResidentView,
    crate::resource_gateway::ResourceGatewayFailure,
> {
    let time = || now(time);
    let gateway = ResourceGateway::new_product(
        store,
        &OsAddressResolver,
        &NativeNetworkSource,
        &time,
        limits(),
    );
    execute_stamina_with_gateway(store, &gateway, agent, clock, admission, flight, cancel).await
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn execute_stamina_with_gateway<R, N, F>(
    store: &Arc<Generation2Store>,
    gateway: &ResourceGateway<'_, R, N, F>,
    agent: &str,
    clock: &mut ResourceClockSession,
    admission: SignalPermit,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<
    crate::resource_ledger::ResourceResidentView,
    crate::resource_gateway::ResourceGatewayFailure,
>
where
    R: crate::network_observation::AddressResolver,
    N: crate::network_observation::NetworkSource,
    F: Fn() -> Result<ClockReading, Error>,
{
    let draft = store
        .prepare_initial_stamina_draft(agent, admission)
        .await?;
    execute_stamina_draft(store, gateway, draft, clock, flight, cancel).await?;
    store
        .resources()
        .resource_resident(agent)
        .await?
        .ok_or(Error::InvariantViolation.into())
}

async fn execute_stamina_draft<R, N, F>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, F>,
    draft: crate::resource_binding::NativeResourceDraft,
    clock: &mut ResourceClockSession,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<(), crate::resource_gateway::ResourceGatewayFailure>
where
    R: crate::network_observation::AddressResolver,
    N: crate::network_observation::NetworkSource,
    F: Fn() -> Result<ClockReading, Error>,
{
    gateway.refresh(clock).await?;
    let world = store
        .resources()
        .world(draft.world_id())
        .await?
        .ok_or(Error::GateClosed)?;
    let utc = clock.observed_reading().ok_or(Error::GateClosed)?.utc_ms;
    draft.validate_source(store).await?;
    let preparation = draft.postpaid_stamina_preparation(world.revision)?;
    let reserved = store
        .resources()
        .begin_stamina(preparation, clock, utc)
        .await?;
    gateway
        .execute_stamina(draft, &reserved, &flight, clock, cancel)
        .await
}

pub(super) struct MemoryTraitWork<'a, C> {
    pub agent: String,
    pub consent: crate::resource_binding::MemoryTraitConsent,
    pub time: &'a C,
}

impl<C: Clock + Send + Sync> MemoryTraitWork<'_, C> {
    /// Start-linked evaluation reuses the existing approved single-assessment
    /// path. The consent is derived natively from the displayed snapshot.
    pub(super) async fn execute_start_preparation(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), crate::resource_gateway::ResourceGatewayFailure> {
        self.execute_with_native(store, clock, admission, flight, cancel)
            .await
    }
    pub(super) async fn execute_with_native(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), crate::resource_gateway::ResourceGatewayFailure> {
        let time = || now(self.time);
        let gateway = ResourceGateway::new_product(
            store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &time,
            limits(),
        );
        execute_memory_traits_with_gateway(
            store,
            &gateway,
            (&self.agent, &self.consent),
            clock,
            admission,
            flight,
            cancel,
        )
        .await
    }
}

pub(super) async fn execute_memory_traits_with_gateway<R, N, F>(
    store: &Arc<Generation2Store>,
    gateway: &ResourceGateway<'_, R, N, F>,
    (agent, consent): (&str, &crate::resource_binding::MemoryTraitConsent),
    clock: &mut ResourceClockSession,
    admission: SignalPermit,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<(), crate::resource_gateway::ResourceGatewayFailure>
where
    R: crate::network_observation::AddressResolver,
    N: crate::network_observation::NetworkSource,
    F: Fn() -> Result<ClockReading, Error>,
{
    let draft = store.prepare_memory_trait_draft(agent, admission).await?;
    execute_memory_trait_draft(store, gateway, &draft, consent, clock, flight, cancel).await
}

async fn execute_memory_trait_draft<R, N, F>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, F>,
    draft: &crate::resource_binding::NativeResourceDraft,
    consent: &crate::resource_binding::MemoryTraitConsent,
    clock: &mut ResourceClockSession,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<(), crate::resource_gateway::ResourceGatewayFailure>
where
    R: crate::network_observation::AddressResolver,
    N: crate::network_observation::NetworkSource,
    F: Fn() -> Result<ClockReading, Error>,
{
    gateway.refresh(clock).await?;
    let utc = clock.observed_reading().ok_or(Error::GateClosed)?.utc_ms;
    let reserved = draft
        .reserve_memory_traits(store, clock, utc, consent)
        .await?;
    gateway
        .execute_memory_traits(draft, &reserved, &flight, clock, cancel)
        .await
}

pub(super) struct RegistrationEvaluationWork<'a, C> {
    pub draft: crate::resource_binding::NativeResourceDraft,
    pub memory_consent: Option<crate::resource_binding::MemoryTraitConsent>,
    pub time: &'a C,
}

impl<C: Clock + Send + Sync> ResourceStoppedBackend for RegistrationEvaluationWork<'_, C> {
    type Output = ();

    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), crate::resource_gateway::ResourceGatewayFailure> {
        let time = || now(self.time);
        let gateway = ResourceGateway::new_product(
            store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &time,
            limits(),
        );
        match self.memory_consent {
            Some(consent) => {
                execute_memory_trait_draft(
                    store,
                    &gateway,
                    &self.draft,
                    &consent,
                    clock,
                    flight,
                    cancel,
                )
                .await
            }
            None => execute_stamina_draft(store, &gateway, self.draft, clock, flight, cancel).await,
        }
    }
}

pub(super) struct StaminaRetryWork<'a, C> {
    pub retry: crate::resource_stamina_retry::ApprovedStaminaRetry,
    pub time: &'a C,
}
pub(super) async fn execute_stamina_retry_work<C: Clock + Send + Sync>(
    store: &Arc<Generation2Store>,
    retry: crate::resource_stamina_retry::ApprovedStaminaRetry,
    time: &C,
    clock: &mut ResourceClockSession,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<(), crate::resource_gateway::ResourceGatewayFailure> {
    let time = || now(time);
    let gateway = ResourceGateway::new_product(
        store,
        &OsAddressResolver,
        &NativeNetworkSource,
        &time,
        limits(),
    );
    gateway
        .execute_stamina_retry(retry, &flight, clock, cancel)
        .await
}

pub(super) struct MemoryRecoveryWork<'a, C> {
    pub grant: crate::memory::ResourceMemoryRecoveryGrant,
    pub time: &'a C,
}
pub(super) async fn execute_memory_recovery_work<C: Clock + Send + Sync>(
    store: &Arc<Generation2Store>,
    grant: crate::memory::ResourceMemoryRecoveryGrant,
    time: &C,
    clock: &mut ResourceClockSession,
    flight: ResourceFlight,
    cancel: watch::Receiver<bool>,
) -> Result<crate::memory::MemoryRunOutcome, crate::resource_gateway::ResourceGatewayFailure> {
    let active = grant
        .activate(
            store,
            clock,
            clock.observed_reading().ok_or(Error::GateClosed)?,
        )
        .await?;
    let time = || now(time);
    let gateway = ResourceGateway::new_product(
        store,
        &OsAddressResolver,
        &NativeNetworkSource,
        &time,
        limits(),
    );
    crate::memory::resource_runner::run_resource_memory_recovery(
        store, &gateway, active, &flight, clock, cancel,
    )
    .await
    .map_err(crate::resource_gateway::ResourceGatewayFailure::Admission)
}
