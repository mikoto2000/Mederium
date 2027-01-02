//! One resource scheduler and one exclusive operation lease. Runtime locks
//! protect short state/storage work; no lock or transaction spans HTTP.
use crate::{
    dispatch_permit::{DispatchPermit, PermitSignal, SignalPermit},
    generation2::Generation2Store,
    resource_gateway::ResourceGatewayFailure,
    resource_ledger::ResourceClockSession,
    resource_turn_runner::ResourceTurnOutcome,
};
use mederium_domain::configuration::ObservationScope;
use mederium_domain::{
    budget::{ClockReading, ClockStatus},
    resources::world::{Policy, RunState, WorldRun},
    Error,
};
use mederium_engine::{Clock, RandomSource};
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex as SyncMutex,
    },
};
use tokio::sync::{watch, Mutex, Notify};
#[cfg(feature = "experiment-dev")]
mod experiment_boundary;
#[cfg(feature = "experiment-dev")]
mod experiment_offline;
#[cfg(all(test, feature = "experiment-dev"))]
pub(crate) use experiment_offline::OfflineModel;
#[cfg(feature = "experiment-dev")]
pub(crate) use experiment_offline::OfflineSettings;
mod auto_eval;
mod native;
mod observation_runtime;
mod operation_context;
mod operations;
mod scheduler;
#[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
pub(crate) mod selected;
mod stop_notification;
#[cfg(any(
    test,
    all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
))]
mod tray;
pub(crate) use auto_eval::{
    AutoEvaluationItem, AutoEvaluationKind, AutoEvaluationProgress, AutoEvaluationState,
};
#[cfg(test)]
pub(crate) use native::run_cycle_with_gateway;
pub use operation_context::{OperationContext, WorldWriteScope};
pub use operations::{RegistrationReceipt, RegistrationRequest, RegistrationReview};
#[cfg(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev"))))]
pub(crate) use stop_notification::ObservationStopNotice;
#[cfg(all(feature = "app-shell", not(feature = "diagnostic-dev")))]
pub(crate) use stop_notification::ObservationStopTarget;
pub(crate) use stop_notification::StopNotificationSink;
use stop_notification::{DeferredStop, ObservationStopCause};
#[cfg(all(windows, feature = "app-shell", not(feature = "diagnostic-dev")))]
pub(crate) use tray::{TrayPause, TrayProjection, TrayStatus};

#[derive(Clone, Copy)]
pub enum ResourceControl {
    Start,
    Pause,
    Stop,
}
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TurnTiming {
    Waiting {
        remaining_ms: u64,
    },
    RetryWaiting {
        attempt: u8,
        maximum: u8,
        remaining_ms: u64,
    },
    Processing,
}
fn turn_stop_error(failure: Option<ResourceGatewayFailure>, outcome: &str) -> Error {
    use crate::{response_contract::ResultFailure, transport::TransportFailure};
    use ResourceGatewayFailure::{Admission, Result, Transport};
    match failure {
        Some(Admission(error)) => error,
        Some(Transport(TransportFailure::TotalTimeout | TransportFailure::BodyIdleTimeout)) => {
            Error::ConnectionTimedOut
        }
        Some(Transport(TransportFailure::Cancelled)) => Error::TurnInterrupted,
        Some(Transport(
            TransportFailure::Connect
            | TransportFailure::ConnectionInterrupted
            | TransportFailure::BodyRead,
        ))
        | Some(Result(ResultFailure::HttpStatus)) => Error::TurnCommunicationFailed,
        Some(Result(ResultFailure::ContextLengthExceeded)) => Error::ProviderContextExceeded,
        Some(Result(ResultFailure::Truncated | ResultFailure::OutputTokenLimitReached(_))) => {
            Error::TurnResponseIncomplete
        }
        Some(Result(_)) => Error::TurnResponseInvalid,
        _ if outcome == "interrupted" => Error::TurnInterrupted,
        _ => Error::GateClosed,
    }
}

pub struct ResourceDriverStatus {
    pub turn_timing: Option<TurnTiming>,
    pub lifecycle: &'static str,
    pub run_intent: bool,
    pub busy: bool,
    pub last_error: Option<Error>,
    pub observation_generation: i64,
    pub auto_evaluation: Option<auto_eval::AutoEvaluationProgress>,
}
pub struct ResourceNetworkSession {
    permit: SignalPermit,
    #[cfg(windows)]
    _watch: Option<crate::network_watch::NetworkWatch>,
}
impl ResourceNetworkSession {
    fn native() -> Result<Self, Error> {
        #[cfg(all(windows, not(feature = "local-evaluation-fixture")))]
        {
            let watch =
                crate::network_watch::NetworkWatch::start().map_err(|_| Error::GateClosed)?;
            Ok(Self {
                permit: watch.permit(),
                _watch: Some(watch),
            })
        }
        #[cfg(any(not(windows), feature = "local-evaluation-fixture"))]
        {
            Err(Error::GateClosed)
        }
    }
    #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
    fn fixture(permit: SignalPermit) -> Self {
        Self {
            permit,
            #[cfg(windows)]
            _watch: None,
        }
    }
}
type RetryTimingSlot = Arc<SyncMutex<Option<ObservationRetryTiming>>>;
struct ObservationRetryTiming {
    epoch: u64,
    attempt: u8,
    wake: tokio::time::Instant,
}

#[derive(Clone)]
pub(crate) struct ResourceFlight {
    signal: OperationPermit,
    network: SignalPermit,
    observation_scope: Option<ObservationScope>,
    retry_timing: Option<RetryTimingSlot>,
    observation_order: Option<Arc<SyncMutex<()>>>,
}
impl DispatchPermit for ResourceFlight {
    fn observation_scope(&self) -> Option<&ObservationScope> {
        self.observation_scope.as_ref()
    }
    fn is_current(&self) -> bool {
        self.signal.is_current() && self.network.is_current()
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.signal.register_waker(waker);
        self.network.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.signal.clear_waker();
        self.network.clear_waker();
    }
    fn observation_start_order(&self) -> Option<&SyncMutex<()>> {
        self.observation_order.as_deref()
    }
    fn set_observation_retry_wait(&self, wait: Option<(u8, tokio::time::Instant)>) {
        if let Some(slot) = &self.retry_timing {
            *slot.lock().unwrap_or_else(|p| p.into_inner()) =
                wait.map(|(attempt, wake)| ObservationRetryTiming {
                    epoch: self.signal.issued,
                    attempt,
                    wake,
                });
        }
    }
}
pub(crate) trait ResourceCycleBackend: Sync {
    fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> impl Future<Output = Result<ResourceTurnOutcome, Error>> + Send;
}
pub(crate) trait ResourceStoppedBackend: Send {
    type Output: Send;
    fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> impl Future<Output = Result<Self::Output, crate::resource_gateway::ResourceGatewayFailure>> + Send;
}
struct DriverState<D> {
    run: WorldRun,
    clock: Option<ResourceClockSession>,
    random: Option<D>,
    session: Option<ResourceNetworkSession>,
    observed_epoch: u64,
    scope_epoch: u64,
    last_error: Option<Error>,
    dormant_budget: Option<String>,
    observation_stop: Option<ObservationStopCause>,
    observation_world_name: Option<String>,
    observation_place_name: Option<String>,
    observation_scope: Option<ObservationScope>,
    observation_generation: i64,
    #[cfg(any(
        test,
        all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
    ))]
    tray_stop: Option<ObservationStopCause>,
    was_guarded: bool,
    route_review: Option<(String, u64)>,
    probe_review: Option<crate::resource_probe::PreparedResourceProbe>,
    approved_probe: Option<crate::resource_probe::ApprovedResourceProbe>,
    #[cfg(any(feature = "app-shell", test))]
    format_review: Option<crate::resource_probe::PreparedModelFormatCheck>,
    format_candidates: std::collections::VecDeque<crate::resource_probe::ModelFormatCandidate>,
    stamina_retry_review: Option<crate::resource_stamina_retry::PreparedStaminaRetry>,
    approved_stamina_retry: Option<crate::resource_stamina_retry::ApprovedStaminaRetry>,
    memory_recovery_review: Option<crate::memory::PreparedResourceMemoryRecovery>,
    approved_memory_recovery: Option<crate::memory::ApprovedResourceMemoryRecovery>,
    auto_evaluation: Option<auto_eval::StartPreparation>,
}
impl<D> DriverState<D> {
    fn clear_stopped_handles(&mut self) {
        self.route_review = None;
        self.probe_review = None;
        self.approved_probe = None;
        #[cfg(any(feature = "app-shell", test))]
        {
            self.format_review = None;
        }
        self.stamina_retry_review = None;
        self.approved_stamina_retry = None;
        self.memory_recovery_review = None;
        self.approved_memory_recovery = None;
        self.auto_evaluation = None;
    }
}
struct ObservationReadiness {
    members: usize,
    budget_ready: bool,
    fingerprint: String,
    world_name: String,
    place_name: String,
    scope: ObservationScope,
    /// Residents of the applied place that still need initial evaluation.
    auto_evaluation: Vec<auto_eval::AutoEvaluationItem>,
}

mod companion;

pub struct ResourceDriver<C, D> {
    companion_signal: Arc<PermitSignal>,
    companion_flight: Arc<PermitSignal>,
    companion_work: Mutex<companion::CompanionWork>,
    operation_session: uuid::Uuid,
    store: Arc<Generation2Store>,
    time: C,
    route_consents: crate::route_consents::RouteConsentService,
    state: Mutex<DriverState<D>>,
    busy: AtomicBool,
    admission: Arc<PermitSignal>,
    flight: Arc<PermitSignal>,
    epoch: Arc<AtomicU64>,
    registration_pause_epoch: AtomicU64,
    suspended: AtomicBool,
    closing: AtomicBool,
    stop_notifications: Option<StopNotificationSink>,
    observation_order: Arc<SyncMutex<()>>,
    cancellation: SyncMutex<Option<watch::Sender<bool>>>,
    retry_timing: RetryTimingSlot,
    wake: Notify,
    idle: Arc<Notify>,
}
/// A permission belongs to the operation's original lifecycle epoch. Closing
/// then activating a signal cannot reauthorize a pre-suspend/pre-stop operation.
#[derive(Clone)]
struct OperationPermit {
    signal: SignalPermit,
    epoch: Arc<AtomicU64>,
    issued: u64,
}
impl DispatchPermit for OperationPermit {
    fn is_current(&self) -> bool {
        self.issued != u64::MAX
            && self.epoch.load(Ordering::Acquire) == self.issued
            && self.signal.is_current()
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.signal.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.signal.clear_waker();
    }
}
struct Lease<'a> {
    busy: &'a AtomicBool,
    epoch: Arc<AtomicU64>,
    issued: u64,
    idle: Arc<Notify>,
    // Dropped after Drop publishes the release, and after the caller's state lock.
    stop_notice: DeferredStop<'a>,
}
impl Lease<'_> {
    fn is_current(&self) -> bool {
        self.issued != u64::MAX && self.epoch.load(Ordering::Acquire) == self.issued
    }
    fn permit(&self, signal: SignalPermit) -> OperationPermit {
        OperationPermit {
            signal,
            epoch: self.epoch.clone(),
            issued: self.issued,
        }
    }
}
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.busy.store(false, Ordering::Release);
        self.idle.notify_waiters();
    }
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn new(store: Arc<Generation2Store>, time: C, random: D) -> Result<Arc<Self>, Error> {
        Self::with_stop_notifications(store, time, random, None).await
    }

    pub(crate) async fn with_stop_notifications(
        store: Arc<Generation2Store>,
        time: C,
        random: D,
        stop_notifications: Option<StopNotificationSink>,
    ) -> Result<Arc<Self>, Error> {
        store.apply_resource_management_boundary().await?;
        let catalog = store.catalog().await?;
        let scope = observation_runtime::catalog_scope(&catalog)?;
        let (generation, last_error) = observation_runtime::read(&store, scope.as_ref()).await?;
        let interval = catalog
            .world
            .map(|w| u64::from(w.interval_seconds) * 1000)
            .unwrap_or(180_000);
        let clock = store.resources().clock_session().await?;
        let checkpoint: (String, bool) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(&store.resources().pool)
                .await
                .map_err(storage)?;
        let run = match (checkpoint.0.as_str(), checkpoint.1) {
            ("Stopped", false) => WorldRun::scheduler(interval)?,
            ("Paused", false) => WorldRun::recovered_scheduler(interval)?,
            _ => return Err(Error::InvariantViolation),
        };
        let driver = Arc::new(Self {
            operation_session: uuid::Uuid::new_v4(),
            companion_signal: Arc::new(PermitSignal::new()),
            companion_flight: Arc::new(PermitSignal::new()),
            companion_work: Mutex::new(companion::CompanionWork::default()),
            store,
            time,
            route_consents: crate::route_consents::RouteConsentService::new(),
            state: Mutex::new(DriverState {
                run,
                clock: Some(clock),
                random: Some(random),
                session: None,
                observed_epoch: 0,
                scope_epoch: 0,
                last_error,
                dormant_budget: None,
                observation_stop: None,
                observation_world_name: None,
                #[cfg(any(
                    test,
                    all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
                ))]
                tray_stop: None,
                observation_place_name: None,
                observation_scope: scope,
                observation_generation: generation,
                was_guarded: false,
                route_review: None,
                probe_review: None,
                approved_probe: None,
                #[cfg(any(feature = "app-shell", test))]
                format_review: None,
                format_candidates: Default::default(),
                stamina_retry_review: None,
                approved_stamina_retry: None,
                memory_recovery_review: None,
                approved_memory_recovery: None,
                auto_evaluation: None,
            }),
            busy: AtomicBool::new(false),
            admission: Arc::new(PermitSignal::new()),
            flight: Arc::new(PermitSignal::new()),
            epoch: Arc::new(AtomicU64::new(0)),
            retry_timing: Default::default(),
            registration_pause_epoch: AtomicU64::new(0),
            suspended: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            stop_notifications,
            observation_order: Arc::new(SyncMutex::new(())),
            cancellation: SyncMutex::new(None),
            wake: Notify::new(),
            idle: Arc::new(Notify::new()),
        });
        let state = driver.state.lock().await;
        driver.persist(&state).await?;
        drop(state);
        Ok(driver)
    }
    pub fn store(&self) -> &Arc<Generation2Store> {
        &self.store
    }
    fn reading(&self) -> Result<ClockReading, Error> {
        Ok(ClockReading {
            utc_ms: self
                .time
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?,
            monotonic_ms: self.time.monotonic_millis(),
        })
    }
    fn lease(&self) -> Result<Lease<'_>, Error> {
        self.busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::Conflict)?;
        let issued = self.epoch.load(Ordering::Acquire);
        if issued == u64::MAX {
            self.busy.store(false, Ordering::Release);
            self.idle.notify_waiters();
            return Err(Error::GateClosed);
        }
        Ok(Lease {
            busy: &self.busy,
            epoch: self.epoch.clone(),
            issued,
            idle: self.idle.clone(),
            stop_notice: self.defer_stop(),
        })
    }
    fn cancel(&self) {
        self.admission.close();
        self.flight.close();
        if let Some(sender) = self
            .cancellation
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            sender.send_replace(true);
        }
    }
    /// Called synchronously by native notifications. Resume invalidates again;
    /// it never activates old admission/flight tokens or creates run intent.
    pub fn notify_power(&self, suspended: bool) {
        let _order = self.observation_order();
        self.suspended.store(suspended, Ordering::Release);
        self.companion_signal.close();
        self.companion_flight.close();
        self.invalidate_operation_epoch();
        self.wake.notify_one();
    }
    fn invalidate_operation_epoch(&self) {
        let _ = self
            .epoch
            .try_update(Ordering::AcqRel, Ordering::Acquire, |e| {
                Some(e.saturating_add(1))
            });
        self.cancel();
    }
    pub fn notify_close(&self) {
        self.request_shutdown();
    }
    fn observe_epoch(&self, state: &mut DriverState<D>) {
        let epoch = self.epoch.load(Ordering::Acquire);
        let closing = self.closing.load(Ordering::Acquire);
        if epoch != state.observed_epoch || self.suspended.load(Ordering::Acquire) || closing {
            // Shutdown has already fenced dispatch. Preserve the Stop
            // transition when a late tick or a finishing flight sees the fence.
            if !closing || !matches!(state.run.state(), RunState::Stopping | RunState::Stopped) {
                state.run.sleep();
            }
            state.clear_stopped_handles();
            state.observed_epoch = epoch;
        }
    }
    async fn persist(&self, state: &DriverState<D>) -> Result<(), Error> {
        self.persist_run(
            &state.run,
            state.observation_scope.as_ref(),
            state.last_error,
            false,
        )
        .await
        .map(|_| ())
    }
    async fn persist_run(
        &self,
        run: &WorldRun,
        scope: Option<&ObservationScope>,
        stop_reason: Option<Error>,
        advance: bool,
    ) -> Result<i64, Error> {
        let generation =
            observation_runtime::persist(&self.store, scope, run, stop_reason, advance).await?;
        #[cfg(feature = "diagnostic-dev")]
        self.store.resources().trace(|| {
            Some(crate::diagnostic::Event::Lifecycle {
                state: run.state().into(),
                run_intent: run.run_intent(),
            })
        });
        Ok(generation)
    }
    // Read the same turn and budget prerequisites as Start without advancing
    // the clock, acquiring a network session or starting an observation.
    #[cfg(feature = "app-shell")]
    pub(crate) async fn observation_preparation(&self) -> Result<&'static str, Error> {
        match self.readiness().await {
            Ok(readiness) if readiness.budget_ready => Ok("Ready"),
            Ok(_) => Ok("BudgetWaiting"),
            Err(Error::GateClosed | Error::Conflict) => Ok("Incomplete"),
            Err(Error::AccountingReviewRequired) => Ok("AccountingReview"),
            Err(error) => Err(error),
        }
    }

    /// Explicit-start readiness when the normal-turn scene cannot load yet
    /// because a resident of the applied place still needs its initial
    /// evaluation. Only the frozen evaluation list is admitted; nothing is
    /// dispatched until each item is processed.
    async fn pending_readiness(&self) -> Result<Option<ObservationReadiness>, Error> {
        let catalog = self.store.catalog().await?;
        let Some(scope) = observation_runtime::catalog_scope(&catalog)? else {
            return Ok(None);
        };
        let world = catalog.world.ok_or(Error::GateClosed)?;
        let place = catalog.place.ok_or(Error::GateClosed)?;
        let items = auto_eval::pending_items(&self.store, &scope).await?;
        if items.is_empty() {
            return Ok(None);
        }
        let mut tx = self.store.resources().pool.begin().await.map_err(storage)?;
        crate::resource_ledger::ResourceLedger::postpaid_guard_in(&mut tx, &world.id).await?;
        tx.commit().await.map_err(storage)?;
        let balance = self
            .store
            .resources()
            .world(&world.id)
            .await?
            .ok_or(Error::GateClosed)?;
        let available = match balance.configuration.policy {
            Policy::Uncapped => true,
            Policy::Capped { capacity, .. } => balance.consumed < capacity,
            Policy::Unconfirmed => return Err(Error::GateClosed),
        };
        Ok(Some(ObservationReadiness {
            members: 0,
            budget_ready: available,
            world_name: world.name,
            place_name: place.name,
            scope,
            auto_evaluation: items,
            fingerprint: format!(
                "auto-eval:{}:{}:{}",
                balance.revision, balance.period_id, balance.consumed
            ),
        }))
    }
    /// True when the applied place already has a normal-turn scene. Used to
    /// wait for the next tick after the last frozen evaluation before the
    /// first ordinary turn is allowed to begin.
    async fn scene_ready(&self) -> Result<bool, Error> {
        let catalog = self.store.catalog().await?;
        let Some(scope) = observation_runtime::catalog_scope(&catalog)? else {
            return Ok(false);
        };
        match self
            .store
            .prepare_turn_for(&uuid::Uuid::new_v4().to_string(), &scope)
            .await
        {
            Ok(_) => Ok(true),
            Err(Error::GateClosed | Error::Conflict) => Ok(false),
            Err(error) => Err(error),
        }
    }
    async fn readiness(&self) -> Result<ObservationReadiness, Error> {
        let catalog = self.store.catalog().await?;
        let scope = observation_runtime::catalog_scope(&catalog)?.ok_or(Error::GateClosed)?;
        let prep = self
            .store
            .prepare_turn_for(&uuid::Uuid::new_v4().to_string(), &scope)
            .await?;
        let world = catalog.world.ok_or(Error::GateClosed)?;
        let place = catalog.place.ok_or(Error::GateClosed)?;
        let mut tx = self.store.resources().pool.begin().await.map_err(storage)?;
        crate::resource_ledger::ResourceLedger::postpaid_guard_in(&mut tx, &world.id).await?;
        let memory_pending: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM memberships m
               JOIN agents a ON a.id=m.agent_id JOIN selected_resident_placements p ON p.agent_id=a.id
               WHERE m.present=1 AND a.world_id=?
               AND (SELECT mode FROM inference_mode WHERE singleton=1)='Native'
               AND NOT EXISTS(SELECT 1 FROM resident_memory_traits t WHERE t.agent_id=a.id))",
        )
        .bind(&world.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if memory_pending {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        let balance = self
            .store
            .resources()
            .world(&world.id)
            .await?
            .ok_or(Error::GateClosed)?;
        let available = match balance.configuration.policy {
            Policy::Uncapped => true,
            Policy::Capped { capacity, .. } => balance.consumed < capacity,
            Policy::Unconfirmed => return Err(Error::GateClosed),
        };
        let auto_evaluation = auto_eval::pending_items(&self.store, &scope).await?;
        Ok(ObservationReadiness {
            members: prep.contexts().len(),
            budget_ready: available,
            world_name: world.name,
            place_name: place.name,
            scope,
            auto_evaluation,
            fingerprint: format!(
                "{}:{}:{}:{}:{}",
                balance.revision,
                balance.period_id,
                balance.consumed,
                balance.held,
                prep.readiness_fingerprint()
            ),
        })
    }
    pub async fn status(&self) -> ResourceDriverStatus {
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        let turn_timing = if !state.run.may_dispatch() || state.last_error.is_some() {
            None
        } else if state.run.active() {
            let now = tokio::time::Instant::now();
            let retry = self.retry_timing.lock().unwrap_or_else(|p| p.into_inner());
            retry
                .as_ref()
                .filter(|retry| retry.epoch == state.observed_epoch && retry.wake > now)
                .map(|retry| TurnTiming::RetryWaiting {
                    attempt: retry.attempt,
                    maximum: crate::resource_turn_runner::RETRY_DELAYS.len() as u8,
                    remaining_ms: retry.wake.saturating_duration_since(now).as_millis() as u64,
                })
                .or(Some(TurnTiming::Processing))
        } else {
            Some(TurnTiming::Waiting {
                remaining_ms: state
                    .run
                    .next_due()
                    .saturating_sub(self.time.monotonic_millis()),
            })
        };
        ResourceDriverStatus {
            turn_timing,
            lifecycle: state.run.state().value(),
            run_intent: state.run.run_intent(),
            busy: self.busy.load(Ordering::Acquire),
            last_error: state.last_error,
            observation_generation: state.observation_generation,
            auto_evaluation: state.auto_evaluation.as_ref().map(|prep| {
                let evaluation = if prep.is_done() {
                    auto_eval::AutoEvaluationState::Completed
                } else {
                    auto_eval::AutoEvaluationState::Prepared
                };
                prep.progress(
                    evaluation,
                    state.last_error.map(|error| format!("{error:?}")),
                )
            }),
        }
    }
    pub async fn control(
        &self,
        command: ResourceControl,
        inference_enabled: bool,
    ) -> Result<(), Error> {
        match command {
            ResourceControl::Start => {
                if !inference_enabled {
                    return Err(Error::GateClosed);
                }
                self.start_with_session(ResourceNetworkSession::native()?, inference_enabled)
                    .await
            }
            ResourceControl::Pause | ResourceControl::Stop => {
                self.stop_or_pause(command, false).await
            }
        }
    }

    async fn stop_or_pause(
        &self,
        command: ResourceControl,
        owner_gate_lost: bool,
    ) -> Result<(), Error> {
        if !owner_gate_lost {
            let _order = self.observation_order();
            // Explicit requests keep the existing synchronous admission fence.
            self.admission.close();
            if matches!(command, ResourceControl::Stop) {
                self.invalidate_operation_epoch();
            } else {
                // Pause preserves an already dispatched ordinary flight, but
                // discards any later evaluation from this registration.
                let _ = self.registration_pause_epoch.try_update(
                    Ordering::AcqRel,
                    Ordering::Acquire,
                    |epoch| Some(epoch.saturating_add(1)),
                );
            }
        }
        let mut notice = self.defer_stop();
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        if owner_gate_lost {
            self.transition_observation(&mut state, &mut notice, |state| {
                self.admission.close();
                state.run.pause();
            });
        } else {
            let _order = self.observation_order();
            self.apply_manual_control(&mut state, command);
        }
        self.finish_control(&mut state, command).await
    }

    // Called with both the state and the observation-order fence held.
    fn apply_manual_control(&self, state: &mut DriverState<D>, command: ResourceControl) {
        self.admission.close();
        if matches!(command, ResourceControl::Stop) {
            state.run.stop();
        } else {
            state.run.pause();
        }
        #[cfg(any(
            test,
            all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
        ))]
        {
            state.tray_stop = None;
        }
    }

    async fn finish_control(
        &self,
        state: &mut DriverState<D>,
        _command: ResourceControl,
    ) -> Result<(), Error> {
        if !state.run.active() && !self.busy.load(Ordering::Acquire) {
            state.session = None;
        }
        let result = self.persist(state).await;
        #[cfg(feature = "diagnostic-dev")]
        if result.is_ok() && matches!(_command, ResourceControl::Stop) {
            self.store.resources().trace(|| {
                Some(crate::diagnostic::Event::RunReason {
                    reason: crate::diagnostic::observations::RunReason::ExplicitStop,
                })
            });
        }
        self.wake.notify_one();
        result
    }
    #[cfg(test)]
    pub(crate) async fn start_fixture(&self, network: SignalPermit) -> Result<(), Error> {
        self.start_with_session(ResourceNetworkSession::fixture(network), true)
            .await
    }
    async fn start_with_session(
        &self,
        session: ResourceNetworkSession,
        inference_enabled: bool,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        self.start_leased(session, inference_enabled, lease).await
    }
    async fn start_leased(
        &self,
        session: ResourceNetworkSession,
        inference_enabled: bool,
        lease: Lease<'_>,
    ) -> Result<(), Error> {
        if !inference_enabled
            || !session.permit.is_current()
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
            || self.epoch.load(Ordering::Acquire) == u64::MAX
        {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        let now = self.reading()?;
        let clock = state.clock.as_mut().ok_or(Error::Conflict)?;
        if self.store.resources().observe_clock(clock, now).await? != ClockStatus::Trusted {
            return Err(Error::AccountingReviewRequired);
        }
        let readiness = match self.readiness().await {
            Ok(readiness) => readiness,
            // A place whose residents still need their initial evaluation has no
            // normal-turn scene yet (the scene only contains assessed residents),
            // but an explicit start must still admit the frozen preparation and
            // advance only when every evaluation completes successfully.
            Err(Error::GateClosed) => {
                let Some(pending) = self.pending_readiness().await? else {
                    return Err(Error::GateClosed);
                };
                pending
            }
            Err(error) => return Err(error),
        };
        if !lease.is_current() {
            return Err(Error::GateClosed);
        }
        let was_dormant = state.run.state() == RunState::Dormant;
        let mut started = state.run;
        started.start_at(now.monotonic_ms, true, false)?;
        if !readiness.budget_ready {
            started.dormant();
        }
        // Nothing can dispatch from an explicit Start whose checkpoint failed.
        let generation = self
            .persist_run(&started, Some(&readiness.scope), None, true)
            .await?;
        state.observation_scope = Some(readiness.scope.clone());
        state.observation_generation = generation;
        state.auto_evaluation = if readiness.auto_evaluation.is_empty() {
            None
        } else {
            Some(auto_eval::StartPreparation::new(
                readiness.auto_evaluation.clone(),
            ))
        };
        let admitted = {
            let _order = self.observation_order();
            if lease.is_current() {
                state.run = started;
                if !readiness.budget_ready {
                    state.observation_stop = Some(ObservationStopCause::BudgetDormant);
                } else if !was_dormant {
                    state.observation_stop = None;
                }
                state.observation_world_name = Some(readiness.world_name);
                state.observation_place_name = Some(readiness.place_name);
                #[cfg(any(
                    test,
                    all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
                ))]
                {
                    state.tray_stop = None;
                }
                state.last_error = None;
                state.dormant_budget = None;
                state.session = Some(session);
                self.admission.activate();
                self.flight.activate();
                true
            } else {
                self.observe_epoch(&mut state);
                false
            }
        };
        if !admitted {
            // A Stop or power fence that arrived during SQLite must not leave
            // the provisional Running checkpoint behind.
            self.persist(&state).await?;
            return Err(Error::GateClosed);
        }
        #[cfg(feature = "diagnostic-dev")]
        {
            self.store.resources().trace(|| {
                Some(crate::diagnostic::Event::RunReason {
                    reason: crate::diagnostic::observations::RunReason::ExplicitStart,
                })
            });
            if !readiness.budget_ready {
                self.store.resources().trace(|| {
                    Some(crate::diagnostic::Event::RunReason {
                        reason:
                            crate::diagnostic::observations::RunReason::WorldAdmissionInsufficient,
                    })
                });
            }
        }
        self.wake.notify_one();
        Ok(())
    }
    async fn care_boundary(&self) -> Result<(), Error> {
        self.store.apply_resource_management_boundary().await?;
        if let Some(world) = self.store.catalog().await?.world {
            for command in self
                .store
                .resources()
                .pending_care_commands(&world.id)
                .await?
            {
                self.store
                    .resources()
                    .apply_care_at_boundary(&command)
                    .await?;
            }
        }
        Ok(())
    }
    pub async fn care(
        &self,
        command: &str,
        world: &str,
    ) -> Result<crate::resource_ledger::CareAcceptance, Error> {
        let accepted = self.store.resources().accept_care(command, world).await?;
        self.wake.notify_one();
        if let Ok(_lease) = self.lease() {
            self.care_boundary().await?;
        }
        Ok(accepted)
    }
    pub async fn tick_native(&self) -> Result<Option<ResourceTurnOutcome>, Error> {
        self.tick(&native::NativeCycle {
            store: &self.store,
            time: &self.time,
        })
        .await
    }
    pub(crate) async fn tick<B: ResourceCycleBackend>(
        &self,
        backend: &B,
    ) -> Result<Option<ResourceTurnOutcome>, Error> {
        let lease = self.lease()?;
        self.tick_leased(backend, lease).await
    }

    async fn tick_leased<B: ResourceCycleBackend>(
        &self,
        backend: &B,
        mut lease: Lease<'_>,
    ) -> Result<Option<ResourceTurnOutcome>, Error> {
        let result = self.tick_cycle(backend, &mut lease).await;
        if let Some(error) = result
            .as_ref()
            .err()
            .copied()
            .filter(|error| *error != Error::Conflict)
        {
            let mut state = self.state.lock().await;
            self.observe_epoch(&mut state);
            // A failure that already ended the observation has nothing left
            // to apply. A still-running failure belongs to this lease.
            if state.run.run_intent() {
                self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                    state.run.pause();
                    state.last_error = Some(error);
                    self.cancel();
                });
                let _ = self.persist(&state).await;
            }
        }
        result
    }

    async fn tick_cycle<B: ResourceCycleBackend>(
        &self,
        backend: &B,
        lease: &mut Lease<'_>,
    ) -> Result<Option<ResourceTurnOutcome>, Error> {
        self.care_boundary().await?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        let now = self.reading()?;
        if !self
            .observe_observation_clock(&mut state, now, &mut lease.stop_notice)
            .await?
        {
            return Ok(None);
        }
        let catalog = self.store.catalog().await?;
        let scope = observation_runtime::catalog_scope(&catalog)?;
        if state.run.run_intent() && state.observation_scope != scope {
            return Err(Error::GateClosed);
        }
        if !state.run.run_intent() && state.observation_scope != scope {
            let (generation, last_error) =
                observation_runtime::read(&self.store, scope.as_ref()).await?;
            state.observation_generation = generation;
            state.last_error = last_error;
            state.observation_scope = scope;
        }
        state.observation_place_name = catalog.place.map(|place| place.name);
        if let Some(world) = catalog.world {
            state.observation_world_name = Some(world.name);
            let changed =
                self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                    let result = state
                        .run
                        .set_interval(u64::from(world.interval_seconds) * 1000, now.monotonic_ms);
                    if let Err(error) = result {
                        state.last_error = Some(error);
                    }
                    result
                });
            if let Err(error) = changed {
                if !state.run.run_intent() {
                    let _ = self.persist(&state).await;
                }
                return Err(error);
            }
        } else {
            state.observation_world_name = None;
        }
        // Clock/period observation continues while waiting, without generation.
        if matches!(state.run.state(), RunState::Running | RunState::Dormant) {
            match self.readiness().await {
                Ok(readiness) => {
                    let was_dormant = state.run.state() == RunState::Dormant;
                    let changed = !was_dormant
                        || state.was_guarded
                        || state.dormant_budget.as_ref() != Some(&readiness.fingerprint);
                    self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                        state.run.reconsider(
                            now.monotonic_ms,
                            readiness.members,
                            readiness.budget_ready && changed,
                            false,
                        )
                    })?;
                    if was_dormant && state.run.state() == RunState::Running {
                        state.last_error = None;
                        #[cfg(feature = "diagnostic-dev")]
                        self.store.resources().trace(||Some(crate::diagnostic::Event::RunReason{reason:crate::diagnostic::observations::RunReason::ReadinessReconsidered}));
                    }
                    state.was_guarded = false;
                }
                Err(error) => {
                    self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                        state.run.reconsider(now.monotonic_ms, 1, false, true)?;
                        state.last_error = Some(error);
                        state.was_guarded = true;
                        Ok::<_, Error>(())
                    })?;
                    #[cfg(feature = "diagnostic-dev")]
                    self.store.resources().trace(|| {
                        Some(crate::diagnostic::Event::RunReason {
                            reason:
                                crate::diagnostic::observations::RunReason::AccountingOrSourceGuard,
                        })
                    });
                    self.persist(&state).await?;
                    return Ok(None);
                }
            }
        }
        // Explicit starts with residents that still need their initial
        // evaluation run those first; the normal turn only begins once every
        // frozen item completed successfully.
        if state.run.run_intent() && state.auto_evaluation.is_some() {
            let pending = state.auto_evaluation.as_ref().is_some_and(|p| !p.is_done());
            if pending {
                drop(state);
                let advanced = self.advance_auto_evaluation(&lease).await;
                state = self.state.lock().await;
                self.observe_epoch(&mut state);
                self.observe_observation_clock(&mut state, now, &mut lease.stop_notice)
                    .await?;
                match advanced {
                    Ok(()) => {
                        let still_pending = {
                            let prep = state
                                .auto_evaluation
                                .as_mut()
                                .ok_or(Error::InvariantViolation)?;
                            let item = prep.current().cloned();
                            let ready = match item {
                                Some(item) => auto_eval::evaluated(&self.store, &item).await?,
                                None => true,
                            };
                            if ready {
                                prep.advance();
                            } else {
                                return Err(Error::GateClosed);
                            }
                            !prep.is_done()
                        };
                        if still_pending || !self.scene_ready().await? {
                            self.persist(&state).await?;
                            return Ok(None);
                        }
                    }
                    Err(error) => {
                        self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                            state.run.pause();
                            state.last_error = Some(error);
                        });
                        self.persist(&state).await?;
                        return Err(error);
                    }
                }
            } else {
                state.auto_evaluation = None;
                if !self.scene_ready().await? {
                    self.persist(&state).await?;
                    return Ok(None);
                }
            }
        }
        // Active is a live Backend obligation, not part of the saved checkpoint.
        // Publish it only once no fallible pre-dispatch work remains.
        let mut begun = state.run;
        if !begun.begin(now.monotonic_ms)? {
            state.run = begun;
            self.persist(&state).await?;
            return Ok(None);
        }
        let session = state.session.as_ref().ok_or(Error::GateClosed)?;
        let flight = ResourceFlight {
            signal: lease.permit(self.flight.permit()),
            network: session.permit.clone(),
            observation_scope: state.observation_scope.clone(),
            retry_timing: Some(self.retry_timing.clone()),
            observation_order: Some(self.observation_order.clone()),
        };
        if !flight.is_current() {
            #[cfg(feature = "diagnostic-dev")]
            self.store.resources().trace(|| {
                Some(crate::diagnostic::Event::RunReason {
                    reason: crate::diagnostic::observations::RunReason::NetworkInvalidated,
                })
            });
            self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                state.run.sleep();
                state.last_error = None;
            });
            self.persist(&state).await?;
            return Ok(None);
        }
        self.persist(&state).await?;
        if state.clock.is_none() || state.random.is_none() {
            self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
                state.run.fail();
                self.cancel();
                state.last_error = Some(Error::InvariantViolation);
            });
            self.persist(&state).await?;
            return Err(Error::InvariantViolation);
        }
        let mut clock = state.clock.take().ok_or(Error::InvariantViolation)?;
        let mut random = state.random.take().ok_or(Error::InvariantViolation)?;
        let (cancel, receive) = watch::channel(false);
        *self.cancellation.lock().unwrap_or_else(|p| p.into_inner()) = Some(cancel);
        state.run = begun;
        drop(state);
        // No driver mutex, SQLite transaction or key lease spans this await.
        let result = backend
            .execute(
                &mut clock,
                &mut random,
                self.admission.permit(),
                flight.clone(),
                receive,
            )
            .await;
        let boundary = self.care_boundary().await;
        let mut state = self.state.lock().await;
        state.clock = Some(clock);
        state.random = Some(random);
        self.cancellation
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        self.observe_epoch(&mut state);
        #[cfg(feature = "diagnostic-dev")]
        self.store.resources().trace(|| {
            use crate::diagnostic::{observations::RunReason, Event};
            let reason = match &result {
                Ok(ResourceTurnOutcome::Dormant) => RunReason::WorldAdmissionInsufficient,
                Ok(
                    ResourceTurnOutcome::NeedsMemory { .. }
                    | ResourceTurnOutcome::EnergyRequestExceedsCapacity { .. },
                ) => RunReason::MemoryOrCapacityBlocked,
                Ok(ResourceTurnOutcome::Completed { receipt, failure })
                    if failure.is_some()
                        || matches!(receipt.outcome.as_str(), "failed" | "interrupted") =>
                {
                    RunReason::FailedOrInterrupted
                }
                Err(_) => RunReason::FailedOrInterrupted,
                _ => RunReason::NormalCycleCompleted,
            };
            Some(Event::RunReason { reason })
        });
        if matches!(result, Ok(ResourceTurnOutcome::Dormant)) {
            state.dormant_budget = self.readiness().await.ok().map(|ready| ready.fingerprint);
        }
        let reading = self.reading();
        self.transition_observation(&mut state, &mut lease.stop_notice, |state| {
            if !flight.is_current()
                && !matches!(state.run.state(), RunState::Stopping | RunState::Stopped)
            {
                state.run.sleep();
            }
            let normal = match &result {
                Ok(ResourceTurnOutcome::Dormant) => {
                    state.run.dormant();
                    false
                }
                Ok(ResourceTurnOutcome::NeedsMemory { .. }) => {
                    state.run.pause();
                    state.last_error = Some(Error::MemoryContextStillTooLarge);
                    false
                }
                Ok(ResourceTurnOutcome::EnergyRequestExceedsCapacity { .. }) => {
                    state.run.pause();
                    state.last_error = Some(Error::InvalidInput);
                    false
                }
                Ok(ResourceTurnOutcome::Completed { receipt, failure })
                    if failure.is_some()
                        || matches!(receipt.outcome.as_str(), "failed" | "interrupted") =>
                {
                    state.run.pause();
                    state.last_error = Some(turn_stop_error(*failure, &receipt.outcome));
                    false
                }
                Err(error) => {
                    state.run.pause();
                    state.last_error = Some(*error);
                    false
                }
                Ok(ResourceTurnOutcome::Completed { receipt, .. }) => {
                    matches!(receipt.outcome.as_str(), "spoken" | "silent")
                }
            };
            if let Err(error) = boundary {
                state.run.fail();
                state.last_error = Some(error);
            }
            let finished = match reading {
                Ok(reading) => state.run.finish(reading.monotonic_ms),
                Err(error) => {
                    let _ = state.run.finish(state.run.last_observed_millis());
                    Err(error)
                }
            };
            if let Err(error) = finished {
                state.run.fail();
                state.last_error = Some(error);
            }
            if normal && state.run.may_dispatch() && self.admission.permit().is_current() {
                state.observation_stop = None;
            }
            if !matches!(state.run.state(), RunState::Running | RunState::Dormant) {
                self.admission.close();
                self.flight.close();
                state.session = None;
            }
        });
        self.persist(&state).await?;
        result.map(Some)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    mod accounting_owner;
    mod budget_port_contracts;
    #[cfg(any(feature = "diagnostic-dev", feature = "experiment-dev"))]
    #[path = "../../../tests/support/resource_c5.rs"]
    mod c5_contracts;
    mod clock_contracts;
    mod context_contracts;
    mod garden_management;
    mod memory_recovery_contracts;
    mod model_list_contracts;
    mod observation_retry_boundary;
    mod registration_contracts;
    mod route_contracts;
    mod scheduler_contracts;
    mod stop_notification;
    mod tray_contracts;
    struct Time(AtomicU64);
    impl mederium_engine::Clock for Time {
        fn monotonic_millis(&self) -> u64 {
            self.0.load(Ordering::Acquire)
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(1 + i64::try_from(self.0.load(Ordering::Acquire) / 1000).unwrap())
        }
    }
    struct Random;
    impl mederium_engine::RandomSource for Random {
        fn next_u64(&mut self) -> Result<u64, Error> {
            panic!("controller makes no extra draws")
        }
    }
    struct Blocking {
        entered: tokio::sync::Notify,
        release: tokio::sync::Notify,
        pause_is_graceful: bool,
    }
    impl ResourceCycleBackend for Blocking {
        async fn execute(
            &self,
            _: &mut ResourceClockSession,
            _: &mut (dyn mederium_engine::RandomSource + Send),
            admission: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<ResourceTurnOutcome, Error> {
            self.entered.notify_one();
            self.release.notified().await;
            assert!(!admission.is_current());
            assert_eq!(flight.is_current(), self.pause_is_graceful);
            assert_eq!(*cancel.borrow(), !self.pause_is_graceful);
            Ok(ResourceTurnOutcome::Completed {
                receipt: crate::generation2::TurnReceipt {
                    turn_id: "fixture-only".into(),
                    number: 1,
                    outcome: "interrupted".into(),
                },
                failure: None,
            })
        }
    }
    async fn fixture() -> Arc<ResourceDriver<Time, Random>> {
        let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
        ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
            .await
            .unwrap()
    }
    #[tokio::test]
    async fn known_usage_repair_requires_stopped_exclusive_current_native_work() {
        let driver = fixture().await;
        let id = "77777777-7777-4777-8777-777777777777";
        let lease = driver.lease().unwrap();
        assert!(matches!(
            driver.repair_known_usage(id, 1).await,
            Err(Error::Conflict)
        ));
        drop(lease);
        let network = Arc::new(PermitSignal::new());
        network.activate();
        driver
            .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
            .await
            .unwrap();
        assert!(matches!(
            driver.repair_known_usage(id, 1).await,
            Err(Error::GateClosed)
        ));
        driver.control(ResourceControl::Stop, false).await.unwrap();
        driver.notify_power(true);
        assert!(matches!(
            driver.repair_known_usage(id, 1).await,
            Err(Error::GateClosed)
        ));
        driver.notify_power(false);
        assert!(matches!(
            driver.repair_known_usage(id, 1).await,
            Err(Error::InvalidInput)
        ));
        let known: String = sqlx::query_scalar(
            "SELECT execution_id FROM resource_effective_usage WHERE total IS NOT NULL LIMIT 1",
        )
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
        let before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
        driver.repair_known_usage(&known, 1).await.unwrap();
        driver.repair_known_usage(&known, 1).await.unwrap();
        let after: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
        assert_eq!(before, after);
        assert_eq!(
            driver
                .store
                .resources()
                .usage_history(&known)
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(!driver.status().await.run_intent);
    }
    #[tokio::test]
    async fn pause_closes_admission_but_stop_cancels_flight_and_neither_releases_the_busy_lease() {
        for pause in [true, false] {
            let driver = fixture().await;
            assert_eq!(driver.status().await.lifecycle, "Paused");
            let network = Arc::new(PermitSignal::new());
            network.activate();
            driver
                .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
                .await
                .unwrap();
            let backend = Arc::new(Blocking {
                entered: tokio::sync::Notify::new(),
                release: tokio::sync::Notify::new(),
                pause_is_graceful: pause,
            });
            let task = {
                let driver = driver.clone();
                let backend = backend.clone();
                tokio::spawn(async move { driver.tick(&*backend).await })
            };
            backend.entered.notified().await;
            driver
                .accept_change(
                    "queued-theme",
                    crate::resource_management::ResourceChange::Theme {
                        text: "休憩の手紙".into(),
                    },
                    0,
                    0,
                )
                .await
                .unwrap();
            assert_eq!(
                driver
                    .store
                    .player_snapshot()
                    .await
                    .unwrap()
                    .pending
                    .into_iter()
                    .find(|entry| entry.id == "queued-theme")
                    .unwrap()
                    .status,
                "Accepted"
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM selected_publication_pending")
                    .fetch_one(&driver.store.resources().pool)
                    .await
                    .unwrap(),
                0
            );
            driver
                .control(
                    if pause {
                        ResourceControl::Pause
                    } else {
                        ResourceControl::Stop
                    },
                    true,
                )
                .await
                .unwrap();
            assert!(matches!(
                driver
                    .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
                    .await,
                Err(Error::Conflict)
            ));
            assert!(driver.status().await.busy);
            backend.release.notify_one();
            task.await.unwrap().unwrap();
            assert_eq!(
                driver
                    .store
                    .player_snapshot()
                    .await
                    .unwrap()
                    .pending
                    .into_iter()
                    .find(|entry| entry.id == "queued-theme")
                    .unwrap()
                    .status,
                "Applied"
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM selected_publication_pending")
                    .fetch_one(&driver.store.resources().pool)
                    .await
                    .unwrap(),
                1
            );
            let state = driver.status().await;
            assert!(!state.busy && !state.run_intent);
            assert_eq!(state.lifecycle, if pause { "Paused" } else { "Stopped" });
        }
    }
    #[tokio::test]
    async fn power_resume_never_revives_old_work_or_run_intent() {
        let driver = fixture().await;
        let network = Arc::new(PermitSignal::new());
        network.activate();
        driver
            .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
            .await
            .unwrap();
        let backend = Arc::new(Blocking {
            entered: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
            pause_is_graceful: false,
        });
        let task = {
            let driver = driver.clone();
            let backend = backend.clone();
            tokio::spawn(async move { driver.tick(&*backend).await })
        };
        backend.entered.notified().await;
        driver.notify_power(true);
        driver.notify_power(false);
        backend.release.notify_one();
        task.await.unwrap().unwrap();
        let state = driver.status().await;
        assert_eq!(state.lifecycle, "Paused");
        assert!(!state.busy && !state.run_intent);
        assert_eq!(driver.store.lifecycle().await.unwrap(), "Paused");
    }
    #[tokio::test]
    async fn care_is_accepted_during_work_but_applied_once_after_the_cancelled_work_joins() {
        let driver = fixture().await;
        let agent = driver.store.catalog().await.unwrap().agents.remove(0);
        let network = Arc::new(PermitSignal::new());
        network.activate();
        driver
            .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
            .await
            .unwrap();
        let backend = Arc::new(Blocking {
            entered: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
            pause_is_graceful: false,
        });
        let task = {
            let driver = driver.clone();
            let backend = backend.clone();
            tokio::spawn(async move { driver.tick(&*backend).await })
        };
        backend.entered.notified().await;
        // Conditional known-cost fixture; this test makes no generation claim.
        sqlx::query("UPDATE resident_energy SET raw=60000,revision=revision+1 WHERE agent_id=?")
            .bind(&agent.id)
            .execute(&driver.store.resources().pool)
            .await
            .unwrap();
        let command = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaae";
        driver.care(command, &agent.world_id).await.unwrap();
        assert_eq!(
            driver
                .store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            60000
        );
        driver.control(ResourceControl::Stop, true).await.unwrap();
        assert!(driver.status().await.busy);
        backend.release.notify_one();
        task.await.unwrap().unwrap();
        assert_eq!(
            driver
                .store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            85000
        );
        driver.care(command, &agent.world_id).await.unwrap();
        assert_eq!(
            driver
                .store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            85000
        );
    }
    struct Immediate {
        calls: AtomicU64,
        dormant: bool,
    }
    impl ResourceCycleBackend for Immediate {
        async fn execute(
            &self,
            _: &mut ResourceClockSession,
            _: &mut (dyn RandomSource + Send),
            _: SignalPermit,
            _: ResourceFlight,
            _: watch::Receiver<bool>,
        ) -> Result<ResourceTurnOutcome, Error> {
            self.calls.fetch_add(1, Ordering::AcqRel);
            Ok(if self.dormant {
                ResourceTurnOutcome::Dormant
            } else {
                ResourceTurnOutcome::Completed {
                    receipt: crate::generation2::TurnReceipt {
                        turn_id: "controller-fixture".into(),
                        number: 1,
                        outcome: "silent".into(),
                    },
                    failure: None,
                }
            })
        }
    }
    #[tokio::test]
    async fn waiting_observes_the_clock_without_extra_work_and_dormant_wakes_only_after_budget_change(
    ) {
        for dormant in [false, true] {
            let driver = fixture().await;
            let network = Arc::new(PermitSignal::new());
            network.activate();
            driver
                .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
                .await
                .unwrap();
            let backend = Immediate {
                calls: AtomicU64::new(0),
                dormant,
            };
            driver.tick(&backend).await.unwrap();
            for at in (15000..180000).step_by(15000) {
                driver.time.0.store(at, Ordering::Release);
                assert!(driver.tick(&backend).await.unwrap().is_none());
            }
            assert_eq!(backend.calls.load(Ordering::Acquire), 1);
            if dormant {
                let world = driver.store.catalog().await.unwrap().world.unwrap();
                let balance = driver
                    .store
                    .resources()
                    .world(&world.id)
                    .await
                    .unwrap()
                    .unwrap();
                let mut config = balance.configuration;
                config.policy =
                    Policy::capped(10000, mederium_domain::resources::world::Cycle::Manual)
                        .unwrap();
                driver
                    .store
                    .resources()
                    .configure(
                        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbc",
                        &world.id,
                        balance.revision,
                        config,
                        166000,
                    )
                    .await
                    .unwrap();
                driver.tick(&backend).await.unwrap();
            } else {
                driver.time.0.store(180000, Ordering::Release);
                driver.tick(&backend).await.unwrap();
            }
            assert_eq!(backend.calls.load(Ordering::Acquire), 2);
            driver.control(ResourceControl::Pause, true).await.unwrap();
            driver.tick(&backend).await.unwrap();
            assert_eq!(backend.calls.load(Ordering::Acquire), 2);
            assert!(!driver.status().await.run_intent);
        }
    }
    struct HeldStopped {
        entered: Arc<tokio::sync::Notify>,
        release: Arc<tokio::sync::Notify>,
    }
    impl ResourceStoppedBackend for HeldStopped {
        type Output = ();
        async fn execute(
            self,
            _: &Arc<Generation2Store>,
            _: &mut ResourceClockSession,
            admission: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<(), crate::resource_gateway::ResourceGatewayFailure> {
            assert!(admission.is_current() && flight.is_current());
            self.entered.notify_one();
            self.release.notified().await;
            assert!(!admission.is_current() && !flight.is_current() && *cancel.borrow());
            Ok(())
        }
    }
    #[tokio::test]
    async fn stopped_operations_share_the_same_lease_without_starting_the_world_or_releasing_clock_early(
    ) {
        let driver = fixture().await;
        let network = Arc::new(PermitSignal::new());
        network.activate();
        driver.admission.activate();
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let task = {
            let driver = driver.clone();
            let entered = entered.clone();
            let release = release.clone();
            let session = ResourceNetworkSession::fixture(network.permit());
            tokio::spawn(async move {
                let admission = driver.admission.permit();
                driver
                    .run_stopped(HeldStopped { entered, release }, session, admission, true)
                    .await
            })
        };
        entered.notified().await;
        assert_eq!(driver.store.lifecycle().await.unwrap(), "Paused");
        assert!(driver.status().await.busy);
        assert!(driver.state.lock().await.clock.is_none());
        assert!(matches!(
            driver
                .start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
                .await,
            Err(Error::Conflict)
        ));
        driver.control(ResourceControl::Stop, true).await.unwrap();
        assert!(driver.state.lock().await.session.is_some());
        assert!(driver.status().await.busy);
        release.notify_one();
        task.await.unwrap().unwrap();
        assert!(driver.state.lock().await.clock.is_some());
        assert!(driver.state.lock().await.session.is_none());
        let status = driver.status().await;
        assert_eq!(status.lifecycle, "Stopped");
        assert!(!status.busy && !status.run_intent);
    }
    #[tokio::test]
    async fn probe_review_and_approval_do_not_send_and_restart_replay_does_not_rehydrate_the_handle(
    ) {
        let driver = fixture().await;
        let profile = driver.store.catalog().await.unwrap().profiles.remove(0);
        let baseline: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            driver
                .review_connection_probe(&profile.id, 1000, false)
                .await,
            Err(Error::GateClosed)
        ));
        let review = driver
            .review_connection_probe(&profile.id, 1000, true)
            .await
            .unwrap();
        #[cfg(feature = "app-shell")]
        assert_eq!(
            driver.active_probe_review_id().await.unwrap().as_deref(),
            Some(review.budget.review_id.as_str())
        );
        let command = "cccccccc-cccc-4ccc-8ccc-cccccccccccd";
        let receipt = driver
            .approve_connection_probe(command, &review.budget.review_id, true)
            .await
            .unwrap();
        assert_eq!(
            driver
                .approve_connection_probe(command, &review.budget.review_id, true)
                .await
                .unwrap(),
            receipt
        );
        #[cfg(feature = "app-shell")]
        assert_eq!(driver.active_probe_review_id().await.unwrap(), None);
        assert!(driver.state.lock().await.approved_probe.is_some());
        assert!(!driver.status().await.run_intent);
        assert_eq!(driver.status().await.lifecycle, "Paused");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            baseline
        );
        let store = driver.store.clone();
        drop(driver);
        let recovered = ResourceDriver::new(store, Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        assert_eq!(
            recovered
                .approve_connection_probe(command, &review.budget.review_id, true)
                .await
                .unwrap(),
            receipt
        );
        assert!(recovered.state.lock().await.approved_probe.is_none());
        assert!(matches!(
            recovered
                .execute_approved_connection_probe(&review.budget.review_id, true)
                .await,
            Err(crate::resource_gateway::ResourceGatewayFailure::Admission(
                Error::InvalidInput
            ))
        ));
        assert!(!recovered.status().await.busy);
    }
    #[tokio::test]
    async fn stamina_retry_approval_is_finite_stopped_and_restart_never_rehydrates_dispatch() {
        let (store, old, _, _) = crate::resource_stamina_retry::tests::failed_fixture().await;
        let agent = store.catalog().await.unwrap().agents.remove(0).id;
        let driver = ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        assert!(matches!(
            driver
                .review_stamina_retry(&agent, old.generation_id(), false)
                .await,
            Err(Error::GateClosed)
        ));
        let review = driver
            .review_stamina_retry(&agent, old.generation_id(), true)
            .await
            .unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        let receipt = driver
            .approve_stamina_retry(&command, &review.review_id, true)
            .await
            .unwrap();
        assert_eq!(
            driver
                .approve_stamina_retry(&command, &review.review_id, true)
                .await
                .unwrap(),
            receipt
        );
        assert!(driver.state.lock().await.approved_stamina_retry.is_some());
        assert!(!driver.status().await.run_intent);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let store = driver.store.clone();
        drop(driver);
        let recovered = ResourceDriver::new(store, Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        assert_eq!(
            recovered
                .approve_stamina_retry(&command, &review.review_id, true)
                .await
                .unwrap(),
            receipt
        );
        assert!(matches!(
            recovered
                .execute_approved_stamina_retry(&review.review_id, true)
                .await,
            Err(crate::resource_gateway::ResourceGatewayFailure::Admission(
                Error::InvalidInput
            ))
        ));
        assert_eq!(
            recovered
                .store
                .resources()
                .world(old.world_id())
                .await
                .unwrap()
                .unwrap()
                .held,
            0
        );
        assert!(!recovered.status().await.busy);
    }

    struct AdvancingClock(AtomicU64);
    impl Clock for AdvancingClock {
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(1 + self.0.fetch_add(1, Ordering::AcqRel) as i64)
        }
        fn monotonic_millis(&self) -> u64 {
            self.0.load(Ordering::Acquire).saturating_sub(1) * 1000
        }
    }
    #[tokio::test]
    async fn memory_recovery_uses_one_coherent_clock_observation_per_review_or_approval() {
        use crate::memory::MemoryRecoveryChoice;
        let (store, _, _, jobs, _, _) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        // The fixture prepared the job during an observation. The review
        // starts after the observation has reached its paused boundary.
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let driver = ResourceDriver::new(store, AdvancingClock(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        let review = driver
            .review_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 1 },
                true,
            )
            .await
            .unwrap();
        assert_eq!(driver.time.0.load(Ordering::Acquire), 1);
        let receipt = driver
            .approve_memory_recovery(&uuid::Uuid::new_v4().to_string(), &review.review_id, true)
            .await
            .unwrap();
        assert_eq!(receipt.generation, 2);
        assert_eq!(driver.time.0.load(Ordering::Acquire), 2);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    #[tokio::test]
    async fn memory_recovery_review_and_approval_share_the_lease_and_restart_returns_only_a_receipt(
    ) {
        use crate::memory::MemoryRecoveryChoice;
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
            &store, &agents[0], &world, &clock,
        )
        .await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await;
        let driver = ResourceDriver::new(store, Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        assert!(matches!(
            driver
                .review_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 2 },
                    false
                )
                .await,
            Err(Error::GateClosed)
        ));
        let lease = driver.lease().unwrap();
        assert!(matches!(
            driver
                .review_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 2 },
                    true
                )
                .await,
            Err(Error::Conflict)
        ));
        drop(lease);
        let review = driver
            .review_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                true,
            )
            .await
            .unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        let receipt = driver
            .approve_memory_recovery(&command, &review.review_id, true)
            .await
            .unwrap();
        assert_eq!(
            driver
                .approve_memory_recovery(&command, &review.review_id, true)
                .await
                .unwrap(),
            receipt
        );
        assert!(driver.state.lock().await.approved_memory_recovery.is_some());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert!(!driver.status().await.run_intent);
        let store = driver.store.clone();
        drop(driver);
        let recovered = ResourceDriver::new(store, Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        assert_eq!(
            recovered
                .approve_memory_recovery(&command, &review.review_id, true)
                .await
                .unwrap(),
            receipt
        );
        assert!(recovered
            .state
            .lock()
            .await
            .approved_memory_recovery
            .is_none());
        assert!(matches!(
            recovered
                .execute_approved_memory_recovery(&review.review_id, true)
                .await,
            Err(crate::resource_gateway::ResourceGatewayFailure::Admission(
                Error::InvalidInput
            ))
        ));
        assert_eq!(
            recovered
                .store
                .resources()
                .world(&world)
                .await
                .unwrap()
                .unwrap()
                .held,
            0
        );
        assert_eq!(
            recovered
                .store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
        assert!(!recovered.status().await.busy);
    }
    #[tokio::test]
    async fn recovered_driver_applies_durable_management_before_any_new_operation() {
        let driver = fixture().await;
        driver
            .store
            .accept_resource_change(
                "accepted-before-crash",
                crate::resource_management::ResourceChange::Theme {
                    text: "再起動を待つ手紙".into(),
                },
                0,
                0,
            )
            .await
            .unwrap();
        let store = driver.store.clone();
        drop(driver);
        let recovered = ResourceDriver::new(store, Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        assert_eq!(
            recovered
                .store
                .player_snapshot()
                .await
                .unwrap()
                .pending
                .into_iter()
                .find(|entry| entry.id == "accepted-before-crash")
                .unwrap()
                .status,
            "Applied"
        );
        assert_eq!(recovered.status().await.lifecycle, "Paused");
        assert!(!recovered.status().await.run_intent);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&recovered.store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
}
