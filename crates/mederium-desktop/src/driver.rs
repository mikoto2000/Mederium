//! A single native world driver. Locks cover state/DB steps, never LLM waits.
mod connection_tests;
mod contracts;
mod live;
pub use connection_tests::ConnectionTestReceipt;
mod operations;
use operations::OperationSlot;
mod demo;
#[cfg(all(test, windows))]
mod hardware;
mod memory;
mod memory_recovery;
#[cfg(test)]
mod memory_scenario;
mod model_catalog;
mod play_setup;
mod routes;
use crate::{
    budget_calendar_storage::{
        BudgetCalendarSession, CalendarApprovalOutcome, CalendarRefillPreview,
    },
    budget_management::{ActivityBudgetDto, GlobalBudgetDto},
    budget_overview::BudgetOverview,
    catalog::Catalog,
    dispatch_permit::{DispatchPermit, PermitSignal, SignalPermit},
    management::{Change, PendingView, TargetView},
    purpose_contract::parse_decision,
    storage::SqliteStore,
    turns::{Membership, PublishedEvent},
};
pub use demo::DemoGateway;
use mederium_domain::{
    budget::{ClockReading, ClockStatus},
    energy,
    turn::{Lifecycle, Scheduler},
    Error,
};
use mederium_engine::{
    gateway::{self, ExecutionStore, LlmGateway, Purpose, Request, Response},
    turn::{AgentContext, AgentInput, TurnMachine, TurnSnapshot},
    Clock, RandomSource,
};
pub use play_setup::PlaySetupIssue;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use tokio::sync::{watch, Mutex};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Control {
    Start,
    Resume,
    Pause,
    Stop,
    Step,
}
#[derive(Clone, Copy)]
pub enum PowerEvent {
    Suspend,
    Resume,
}
#[derive(Clone, Copy)]
struct PowerState {
    epoch: u64,
    suspended: bool,
    closing: bool,
    #[cfg(test)]
    suspend_events: u64,
    #[cfg(test)]
    resume_events: u64,
}
/// Native metadata fence, never serialized or exposed through IPC. Holding it
/// does not keep the driver/datastore alive or allow a later epoch to revive it.
pub struct LifecycleStamp {
    source: watch::Receiver<PowerState>,
    epoch: u64,
}
impl LifecycleStamp {
    pub fn is_current(&self) -> bool {
        let power = *self.source.borrow();
        self.source.has_changed().is_ok()
            && self.epoch != u64::MAX
            && power.epoch == self.epoch
            && !power.suspended
            && !power.closing
    }
}
struct Active {
    id: String,
    number: i64,
    agent: Option<String>,
    stage: &'static str,
}
struct State {
    pause_reason: Option<PauseReason>,
    native_session: Option<live::NativeSession>,
    store: SqliteStore,
    calendar: BudgetCalendarSession,
    scheduler: Scheduler,
    random: Box<dyn RandomSource + Send>,
    active: Option<Active>,
    manual_step: bool,
    continuous_verified: bool,
    observed_power: u64,
}
pub struct Driver {
    _datastore_lock: Option<crate::process_lock::DatastoreLock>,
    state: Mutex<State>,
    clock: Box<dyn Clock + Send + Sync>,
    power: watch::Sender<PowerState>,
    permit_epoch: AtomicU64,
    dispatch_signal: Arc<PermitSignal>,
    flight_signal: Arc<PermitSignal>,
    route_consents: crate::route_consents::RouteConsentService,
    operations: Arc<OperationSlot>,
    connection_test_reviews:
        Mutex<std::collections::BTreeMap<String, connection_tests::PendingConnectionReview>>,
    memory_recovery_reviews:
        Mutex<std::collections::BTreeMap<String, memory_recovery::PendingMemoryReview>>,
}
/// Captures one lifecycle generation. Resume can issue a fresh permit but can
/// never make an older one valid again. Power state is checked on every poll.
pub struct DriverPermit {
    driver: Arc<Driver>,
    signal: SignalPermit,
}
impl DispatchPermit for DriverPermit {
    fn is_current(&self) -> bool {
        self.signal.is_current() && self.driver.authorized()
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.signal.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.signal.clear_waker();
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentView {
    pub current_activity: Option<String>,
    pub icon_data_url: Option<String>,
    #[serde(skip_serializing)]
    pub native_activity: Option<crate::budget_overview::BudgetAccountView>,
    pub id: String,
    pub name: String,
    pub energy: u8,
    #[serde(skip_serializing)]
    pub remaining_requests: i64,
    #[serde(skip_serializing)]
    pub granted_requests: i64,
    #[serde(skip_serializing)]
    pub consumed_requests: i64,
    #[serde(skip_serializing)]
    pub held_requests: i64,
    #[serde(skip_serializing)]
    pub unknown_requests: i64,
    #[serde(skip_serializing)]
    pub activity: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCredentialState {
    pub connection_id: String,
    #[serde(flatten)]
    pub metadata: crate::credential_commands::CredentialState,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverSnapshot {
    pub play_setup: Vec<PlaySetupIssue>,
    pub play_blocker: Option<&'static str>,
    #[serde(skip_serializing)]
    pub memory_statuses: Vec<crate::memory::MemoryStatus>,
    pub memory_notices: Vec<crate::memory::player::MemoryNotice>,
    pub pause_reason: Option<PauseReason>,
    pub accounting_executions: Vec<crate::reconciliation::AccountingExecutionView>,
    pub credential_states: Vec<ConnectionCredentialState>,
    #[serde(skip_serializing)]
    pub inference_mode: crate::inference_mode::InferenceModeSetting,
    pub connection_operation_active: bool,
    pub model_contracts: Vec<crate::model_contract_storage::ModelContractSettingDto>,
    pub editing_budget_timezone: Option<crate::budget_timezone::BudgetTimezoneDto>,
    pub budget_calendar: BudgetCalendarView,
    pub budgets: BudgetOverview,
    pub editing_global_budget: Option<GlobalBudgetDto>,
    pub editing_activity_budgets: Vec<ActivityBudgetDto>,
    pub editing_connection_test_budgets: Vec<ActivityBudgetDto>,
    pub catalog: Catalog,
    pub editing_catalog: Catalog,
    pub memberships: Vec<Membership>,
    pub editing_memberships: Vec<Membership>,
    pub targets: Vec<TargetView>,
    pub pending: Vec<PendingView>,
    pub lifecycle: String,
    pub run_intent: bool,
    pub turn_number: i64,
    pub waiting_millis: Option<u64>,
    pub agents: Vec<AgentView>,
    pub timeline: Vec<PublishedEvent>,
    pub theme_notices: Vec<crate::turns::ThemeNotice>,
    pub continuous_enabled: bool,
    pub allowed_controls: Vec<Control>,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum PauseReason {
    NativePreflightUnavailable,
    NativeInferenceFailed,
    NativeAllDecisionsFailed,
    NativeBudgetChanged,
    NetworkChanged,
    PowerInterrupted,
    ClockReview,
    AccountingFailure,
    MemoryReviewRequired,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetCalendarView {
    pub review: Option<String>,
    pub high_water_ms: Option<i64>,
    pub revision: i64,
    pub observed_utc_ms: i64,
    pub can_confirm: bool,
    pub cannot_confirm: Option<String>,
    pub grants: Vec<CalendarRefillPreview>,
}
#[derive(Default)]
struct Budget {
    ready: bool,
    energy: u8,
    remaining: i64,
    granted: i64,
    consumed: i64,
    held: i64,
    unknown: i64,
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn error_name(e: Error) -> &'static str {
    match e {
        Error::GateClosed => "GateClosed",
        Error::Conflict => "Conflict",
        Error::StaleBudgetSnapshot => "StaleBudgetSnapshot",
        Error::InvariantViolation => "InvariantViolation",
        Error::BudgetInsufficient => "BudgetInsufficient",
        Error::AccountingReviewRequired => "AccountingReviewRequired",
        Error::InvalidInput => "InvalidInput",
        _ => "Storage",
    }
}
fn receipt_result(value: &str) -> Result<(), Error> {
    match value {
        "Ok" => Ok(()),
        "GateClosed" => Err(Error::GateClosed),
        "Conflict" => Err(Error::Conflict),
        "StaleBudgetSnapshot" => Err(Error::StaleBudgetSnapshot),
        "InvariantViolation" => Err(Error::InvariantViolation),
        "BudgetInsufficient" => Err(Error::BudgetInsufficient),
        "AccountingReviewRequired" => Err(Error::AccountingReviewRequired),
        "InvalidInput" => Err(Error::InvalidInput),
        _ => Err(Error::Storage),
    }
}
impl Driver {
    async fn new(
        store: SqliteStore,
        clock: Box<dyn Clock + Send + Sync>,
        random: Box<dyn RandomSource + Send>,
    ) -> Result<Self, Error> {
        store.recover().await?;
        let utc_ms = clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        store.apply_management_boundary_at(Some(utc_ms)).await?;
        let mut calendar = store.budget_calendar_session().await?;
        store
            .observe_budget_calendar(
                &mut calendar,
                ClockReading {
                    utc_ms,
                    monotonic_ms: clock.monotonic_millis(),
                },
            )
            .await?;
        let interval = u64::from(
            store
                .catalog()
                .await?
                .world
                .map(|w| w.interval_seconds)
                .unwrap_or(180),
        ) * 1000;
        let scheduler = if store.lifecycle().await?.0 == "Stopped" {
            Scheduler::new(interval)?
        } else {
            Scheduler::recovered(interval)?
        };
        let (power, _) = watch::channel(PowerState {
            epoch: 0,
            suspended: false,
            closing: false,
            #[cfg(test)]
            suspend_events: 0,
            #[cfg(test)]
            resume_events: 0,
        });
        Ok(Self {
            _datastore_lock: None,
            state: Mutex::new(State {
                pause_reason: None,
                native_session: None,
                store,
                calendar,
                scheduler,
                random,
                active: None,
                manual_step: false,
                continuous_verified: false,
                observed_power: 0,
            }),
            clock,
            power,
            permit_epoch: AtomicU64::new(0),
            dispatch_signal: Arc::new(PermitSignal::new()),
            flight_signal: Arc::new(PermitSignal::new()),
            route_consents: crate::route_consents::RouteConsentService::new(),
            operations: Arc::new(OperationSlot::new()),
            connection_test_reviews: Mutex::new(Default::default()),
            memory_recovery_reviews: Mutex::new(Default::default()),
        })
    }
    pub async fn with_datastore_lock(
        store: SqliteStore,
        clock: Box<dyn Clock + Send + Sync>,
        random: Box<dyn RandomSource + Send>,
        lock: crate::process_lock::DatastoreLock,
    ) -> Result<Self, Error> {
        let mut driver = Self::new(store, clock, random).await?;
        driver._datastore_lock = Some(lock);
        Ok(driver)
    }
    /// Native composition calls this only after the owned-window power adapter
    /// has registered successfully. G2's Windows x64/S3 matrix is recorded in
    /// docs/verification/phase-2. Native HTTP additionally requires the public
    /// G1/G3 gate and each model/route/budget contract; this flag never starts it.
    #[cfg(all(test, feature = "app-shell", windows, target_arch = "x86_64"))]
    pub(crate) async fn enable_verified_windows_continuous(&self) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        state.continuous_verified = true;
        // No scheduler transition, run intent or dispatch permission is changed.
        Ok(())
    }
    async fn eligibility(&self, store: &SqliteStore) -> Result<Eligibility, Error> {
        let c = store.catalog().await?;
        let mut has_budget = false;
        for member in store.memberships().await?.into_iter().filter(|m| m.present) {
            has_budget |= self.budget_for_agent(store, &member.agent_id).await?.ready;
        }
        Ok(Eligibility {
            ready: c.world.is_some() && c.place.is_some() && has_budget,
            guarded: store.has_guard().await?,
            suspended: {
                let p = *self.power.borrow();
                p.suspended || p.closing
            },
        })
    }
    /// Native power adapter only; there is no IPC command for this signal.
    pub fn notify_power(&self, event: PowerEvent) {
        self.flight_signal.close();
        self.power.send_modify(|p| {
            p.epoch = p.epoch.saturating_add(1);
            p.suspended = matches!(event, PowerEvent::Suspend);
            #[cfg(test)]
            match event {
                PowerEvent::Suspend => p.suspend_events = p.suspend_events.saturating_add(1),
                PowerEvent::Resume => p.resume_events = p.resume_events.saturating_add(1),
            }
        });
        self.revoke_dispatch();
    }
    pub fn request_shutdown(&self) -> bool {
        self.flight_signal.close();
        let mut fresh = false;
        self.power.send_modify(|p| {
            if !p.closing {
                fresh = true;
                p.closing = true;
                p.epoch = p.epoch.saturating_add(1);
            }
        });
        if fresh {
            self.revoke_dispatch();
        }
        fresh
    }
    pub fn is_closing(&self) -> bool {
        self.power.borrow().closing
    }
    pub fn lifecycle_stamp(&self) -> LifecycleStamp {
        let source = self.power.subscribe();
        let epoch = source.borrow().epoch;
        LifecycleStamp { source, epoch }
    }
    pub async fn wait_idle(&self) {
        while self.state.lock().await.active.is_some() || self.operations.is_busy() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }
    pub async fn run_background(self: Arc<Self>) {
        let mut gateway = DemoGateway::new(self.clone());
        while !self.is_closing() {
            let mode = self.state.lock().await.store.inference_mode().await;
            let result = match mode {
                Ok(mode) if mode.mode == crate::inference_mode::InferenceMode::Native => {
                    self.run_one_native().await
                }
                Ok(_) => self.run_one(&mut gateway).await,
                Err(error) => {
                    self.fail_closed().await;
                    Err(error)
                }
            };
            if result.is_err() {
                break;
            }
            if matches!(result, Ok(true)) {
                let _ = crate::profile::measure(
                    crate::profile::Operation::TurnWait,
                    crate::profile::Ids::default(),
                    async {
                        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                        Ok::<_, ()>(())
                    },
                )
                .await;
            } else {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        }
    }
    fn authorized(&self) -> bool {
        let p = *self.power.borrow();
        !p.suspended
            && !p.closing
            && p.epoch.checked_add(1) == Some(self.permit_epoch.load(Ordering::SeqCst))
    }
    pub fn dispatch_permit(self: &Arc<Self>) -> DriverPermit {
        DriverPermit {
            driver: self.clone(),
            signal: self.dispatch_signal.permit(),
        }
    }
    fn revoke_dispatch(&self) {
        self.operations.cancel();
        self.permit_epoch.store(0, Ordering::SeqCst);
        self.dispatch_signal.close();
    }
    async fn observe_power(&self, state: &mut State) -> Result<(), Error> {
        let p = *self.power.borrow();
        if p.epoch != state.observed_power || p.suspended || p.closing {
            state.pause_reason = Some(PauseReason::PowerInterrupted);
            self.route_consents.clear_pending().await;
            self.connection_test_reviews.lock().await.clear();
            if p.closing {
                state.scheduler.stop();
            } else {
                state.scheduler.sleep();
            }
            state.manual_step = false;
            self.revoke_dispatch();
            state
                .store
                .save_lifecycle(state.scheduler.lifecycle(), false)
                .await?;
            state.observed_power = p.epoch;
        }
        Ok(())
    }
    async fn boundary(&self, state: &mut State) -> Result<(), Error> {
        self.observe_native_network(state).await?;
        let reading = ClockReading {
            utc_ms: self
                .clock
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?,
            monotonic_ms: self.clock.monotonic_millis(),
        };
        let status = {
            let State {
                store, calendar, ..
            } = state;
            store.observe_budget_calendar(calendar, reading).await?
        };
        if matches!(status, ClockStatus::Review(_)) {
            state.pause_reason = Some(PauseReason::ClockReview);
            state.scheduler.pause();
            state.manual_step = false;
            self.revoke_dispatch();
            state
                .store
                .save_lifecycle(state.scheduler.lifecycle(), false)
                .await?;
        } else if state.pause_reason == Some(PauseReason::ClockReview) {
            state.pause_reason = None;
        }
        if state.active.is_some()
            || self.operations.is_busy()
            || state.scheduler.lifecycle() == Lifecycle::Error
        {
            return Ok(());
        }
        let pending: i64 =
            sqlx::query_scalar("SELECT count(*) FROM pending_commands WHERE status='Accepted'")
                .fetch_one(&state.store.pool)
                .await
                .map_err(storage)?;
        if pending == 0 && !state.scheduler.run_intent() {
            return Ok(());
        }
        let utc_ms = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        state
            .store
            .apply_management_boundary_at(Some(utc_ms))
            .await?;
        let c = state.store.catalog().await?;
        let now = self.clock.monotonic_millis();
        state.scheduler.set_interval(
            u64::from(c.world.as_ref().map(|w| w.interval_seconds).unwrap_or(180)) * 1000,
            now,
        )?;
        let members = state.store.memberships().await?;
        let present: Vec<_> = members.iter().filter(|m| m.present).collect();
        let mut ready = false;
        for member in &present {
            ready |= self
                .budget_for_agent(&state.store, &member.agent_id)
                .await?
                .ready;
        }
        if state.store.has_guard().await? {
            state.scheduler.pause();
            self.revoke_dispatch();
        } else {
            let was_waiting = state.scheduler.lifecycle() == Lifecycle::BudgetWaiting;
            state
                .scheduler
                .reconsider(now, present.len(), ready, false)?;
            if was_waiting && state.scheduler.may_dispatch() {
                let power = *self.power.borrow();
                let native = state.store.inference_mode().await?.mode
                    == crate::inference_mode::InferenceMode::Native;
                if native
                    && !state
                        .native_session
                        .as_ref()
                        .is_some_and(|session| session.is_current())
                {
                    state.pause_reason = Some(PauseReason::NetworkChanged);
                    state.scheduler.pause();
                    self.revoke_dispatch();
                } else if power.epoch == state.observed_power && !power.suspended && !power.closing
                {
                    let permit = power.epoch.checked_add(1).ok_or(Error::Overflow)?;
                    self.permit_epoch.store(permit, Ordering::SeqCst);
                    self.dispatch_signal.activate();
                }
            }
        }
        state
            .store
            .save_lifecycle(state.scheduler.lifecycle(), state.scheduler.run_intent())
            .await
    }
    pub async fn accept_change(
        &self,
        id: &str,
        change: Change,
        accepted: i64,
        applied: i64,
    ) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        if self.operations.is_busy() {
            return Err(Error::Conflict);
        }
        state
            .store
            .accept_management(id, change, accepted, applied)
            .await?;
        self.boundary(&mut state).await
    }
    pub async fn load_samples(&self) -> Result<(), Error> {
        self.register_samples(crate::catalog::sample_draft()).await
    }
    pub async fn register_samples(&self, draft: crate::catalog::SampleDraft) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        if state.active.is_some() || self.operations.is_busy() {
            return Err(Error::Conflict);
        }
        state.store.register_samples(draft).await?;
        self.boundary(&mut state).await
    }
    pub async fn control(&self, id: &str, action: Control) -> Result<(), Error> {
        self.control_with_native_gate(id, action, true).await
    }
    /// The public application service supplies its verified native safety gate.
    /// This value is never an IPC argument supplied by the renderer.
    pub async fn control_with_native_gate(
        &self,
        id: &str,
        action: Control,
        native_allowed: bool,
    ) -> Result<(), Error> {
        let result = self.control_inner(id, action, native_allowed, false).await;
        if result == Err(Error::Storage) {
            self.fail_closed().await;
        }
        result
    }
    async fn control_inner(
        &self,
        id: &str,
        action: Control,
        native_allowed: bool,
        player: bool,
    ) -> Result<(), Error> {
        if id.is_empty() || id.len() > 100 {
            return Err(Error::InvalidInput);
        }
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        let action_name = format!("{action:?}");
        if let Some((saved_action, result)) = state.store.control_receipt(id).await? {
            return if saved_action == action_name {
                receipt_result(&result)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.operations.is_busy() {
            state
                .store
                .save_control(id, &action_name, Err(Error::Conflict), &state.scheduler)
                .await?;
            return Err(Error::Conflict);
        }
        if player && matches!(action, Control::Start | Control::Resume) {
            if !native_allowed {
                state
                    .store
                    .save_control(id, &action_name, Err(Error::GateClosed), &state.scheduler)
                    .await?;
                return Err(Error::GateClosed);
            }
            let setting = state.store.inference_mode().await?;
            if setting.mode == crate::inference_mode::InferenceMode::Mock {
                if state.active.is_some() || state.scheduler.run_intent() {
                    return Err(Error::Conflict);
                }
                state
                    .store
                    .set_inference_mode(
                        &uuid::Uuid::new_v4().to_string(),
                        setting.revision,
                        crate::inference_mode::InferenceMode::Native,
                    )
                    .await?;
                self.revoke_dispatch();
            }
        }
        if !native_allowed
            && matches!(action, Control::Start | Control::Resume | Control::Step)
            && state.store.inference_mode().await?.mode
                == crate::inference_mode::InferenceMode::Native
        {
            state
                .store
                .save_control(id, &action_name, Err(Error::GateClosed), &state.scheduler)
                .await?;
            return Err(Error::GateClosed);
        }
        if matches!(action, Control::Pause | Control::Stop) {
            self.revoke_dispatch();
        }
        self.boundary(&mut state).await?;
        let eligibility = self.eligibility(&state.store).await?;
        let plan = plan_control(&state, action, eligibility, self.clock.monotonic_millis());
        let mut result = plan.as_ref().map(|_| ()).map_err(|e| *e);
        let mut session = None;
        if result.is_ok() {
            match self.prepare_native_control(&mut state, action).await {
                Ok(prepared) => session = prepared,
                Err(error) => result = Err(error),
            }
        }
        let (next, manual) = if result.is_ok() {
            plan?
        } else {
            (state.scheduler.clone(), state.manual_step)
        };
        state
            .store
            .save_control(id, &action_name, result, &next)
            .await?;
        if result.is_ok() {
            if let Some(session) = session {
                state.native_session = Some(session);
                self.flight_signal.activate();
            }
            state.scheduler = next;
            state.pause_reason = None;
            state.manual_step = manual;
            let permit = if state.scheduler.may_dispatch() {
                state.observed_power.checked_add(1).unwrap_or(0)
            } else {
                0
            };
            self.permit_epoch.store(permit, Ordering::SeqCst);
            if permit != 0 {
                self.dispatch_signal.activate();
            } else {
                self.dispatch_signal.close();
            }
        }
        result
    }
    pub async fn confirm_budget_calendar(
        &self,
        command: &str,
        expected_revision: i64,
        approved_utc_ms: i64,
    ) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        if self.operations.is_busy() {
            return Err(Error::Conflict);
        }
        let p = *self.power.borrow();
        if p.suspended || p.closing {
            return Err(Error::GateClosed);
        }
        let reading = ClockReading {
            utc_ms: self
                .clock
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?,
            monotonic_ms: self.clock.monotonic_millis(),
        };
        let outcome = {
            let State {
                store, calendar, ..
            } = &mut *state;
            store
                .confirm_budget_calendar(
                    calendar,
                    command,
                    expected_revision,
                    approved_utc_ms,
                    reading,
                )
                .await?
        };
        if outcome == CalendarApprovalOutcome::Replayed {
            return Ok(());
        }
        if state.pause_reason == Some(PauseReason::ClockReview) {
            state.pause_reason = None;
        }
        if state.scheduler.lifecycle() != Lifecycle::Stopped {
            state.scheduler.pause();
        }
        state.manual_step = false;
        self.revoke_dispatch();
        state
            .store
            .save_lifecycle(state.scheduler.lifecycle(), false)
            .await
    }
    pub async fn snapshot(&self) -> Result<DriverSnapshot, Error> {
        self.snapshot_with_policy(None).await
    }
    async fn snapshot_with_policy(&self, player: Option<bool>) -> Result<DriverSnapshot, Error> {
        crate::profile::measure(
            crate::profile::Operation::Snapshot,
            crate::profile::Ids::default(),
            self.project_snapshot(player),
        )
        .await
    }
    async fn project_snapshot(&self, player: Option<bool>) -> Result<DriverSnapshot, Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.boundary(&mut state).await?;
        let catalog = state.store.catalog().await?;
        let mut credential_states = vec![];
        for connection in &catalog.connections {
            credential_states.push(ConnectionCredentialState {
                connection_id: connection.id.clone(),
                metadata: state.store.credential_state(&connection.id).await?,
            });
        }
        let mut model_contracts = vec![];
        for profile in &catalog.profiles {
            if let Some(setting) = state.store.model_contract_setting(&profile.id).await? {
                model_contracts.push(setting);
            }
        }
        let targets = state.store.management_targets().await?;
        let mut budgets = state.store.budget_overview().await?;
        let budget_power = *self.power.borrow();
        if budget_power.suspended || budget_power.closing || self.operations.is_busy() {
            budgets.can_configure = false;
        }
        let mut editing_global_budget = budgets.global.clone();
        let mut editing_activity_budgets = budgets.activities.clone();
        let mut editing_connection_test_budgets = budgets.connection_tests.clone();
        let mut editing_budget_timezone = budgets.timezone.clone();
        for target in &targets {
            match &target.preview {
                Some(Change::BudgetTimezone(value)) => {
                    editing_budget_timezone = Some(value.clone())
                }
                Some(Change::GlobalBudget(value)) => {
                    let mut value = value.clone();
                    value.apply_current = false;
                    editing_global_budget = Some(value);
                }
                Some(Change::ActivityBudget(value)) => {
                    let mut value = value.clone();
                    value.new_account = false;
                    if let Some(existing) = editing_activity_budgets
                        .iter_mut()
                        .find(|v| v.id == value.id)
                    {
                        *existing = value;
                    } else {
                        editing_activity_budgets.push(value);
                    }
                }
                Some(Change::ConnectionTestBudget(value)) => {
                    let mut value = value.clone();
                    value.new_account = false;
                    if let Some(existing) = editing_connection_test_budgets
                        .iter_mut()
                        .find(|v| v.id == value.id)
                    {
                        *existing = value;
                    } else {
                        editing_connection_test_budgets.push(value);
                    }
                }
                _ => {}
            }
        }
        if let Some(zone) = &budgets.timezone {
            if let Some(value) = &mut editing_global_budget {
                value.timezone = zone.timezone.clone();
            }
            for value in editing_activity_budgets
                .iter_mut()
                .chain(editing_connection_test_budgets.iter_mut())
            {
                value.timezone = zone.timezone.clone();
            }
        }
        let mut editing_catalog = catalog.clone();
        for target in &targets {
            if let Some(change) = &target.preview {
                project_edit(&mut editing_catalog, change);
            }
        }
        let memberships = state.store.memberships().await?;
        let mut editing_memberships = memberships.clone();
        for target in &targets {
            if let Some(Change::Member {
                agent_id,
                present,
                revision,
            }) = &target.preview
            {
                if !catalog.agents.iter().any(|a| a.id == *agent_id) {
                    continue;
                }
                let value = Membership {
                    agent_id: agent_id.clone(),
                    present: *present,
                    revision: *revision,
                };
                if let Some(old) = editing_memberships
                    .iter_mut()
                    .find(|m| m.agent_id == *agent_id)
                {
                    *old = value;
                } else {
                    editing_memberships.push(value);
                }
            }
        }
        let mut agents = vec![];
        let inference_mode = state.store.inference_mode().await?;
        let native =
            player.is_some() || inference_mode.mode == crate::inference_mode::InferenceMode::Native;
        for member in state
            .store
            .memberships()
            .await?
            .into_iter()
            .filter(|m| m.present)
        {
            let a = catalog
                .agents
                .iter()
                .find(|a| a.id == member.agent_id)
                .ok_or(Error::Storage)?;
            let budget = self.budget_for_agent(&state.store, &a.id).await?;
            let native_activity = if native {
                budgets
                    .accounts
                    .iter()
                    .find(|account| {
                        account.active
                            && account.agent_id.as_deref() == Some(&a.id)
                            && account.scope == "activity"
                    })
                    .cloned()
            } else {
                None
            };
            let activity = match &state.active {
                Some(active) if active.agent.as_deref() == Some(&a.id) => active.stage,
                Some(_) => "傾聴",
                None if !budget.ready => "予算待ち",
                _ => "待機",
            };
            agents.push(AgentView {
                current_activity: state.store.current_activity(&a.id).await?,
                icon_data_url: a.icon_data_url.clone(),
                energy: if player.is_some() {
                    native_activity.as_ref().map(|a| a.energy).unwrap_or(0)
                } else {
                    native_activity
                        .as_ref()
                        .map(|a| a.energy)
                        .unwrap_or(budget.energy)
                },
                native_activity,
                id: a.id.clone(),
                name: a.name.clone(),
                remaining_requests: if native { 0 } else { budget.remaining },
                granted_requests: if native { 0 } else { budget.granted },
                consumed_requests: if native { 0 } else { budget.consumed },
                held_requests: if native { 0 } else { budget.held },
                unknown_requests: if native { 0 } else { budget.unknown },
                activity: activity.into(),
            });
        }
        let turn_number = state
            .active
            .as_ref()
            .map(|a| a.number)
            .unwrap_or(state.store.last_turn_number().await?);
        let eligibility = if let Some(native_allowed) = player {
            self.play_eligibility(&state.store, native_allowed).await?
        } else {
            self.eligibility(&state.store).await?
        };
        let allowed_controls: Vec<_> = [
            Control::Start,
            Control::Resume,
            Control::Pause,
            Control::Stop,
            Control::Step,
        ]
        .into_iter()
        .filter(|action| {
            !(self.operations.is_busy() || player.is_some() && *action == Control::Step)
                && plan_control(&state, *action, eligibility, self.clock.monotonic_millis()).is_ok()
        })
        .collect();
        // Explain the same plan that enables the primary button, under the same lock.
        // This is guidance only: dispatch continues to recheck every canonical gate.
        let primary = match state.scheduler.lifecycle() {
            Lifecycle::Running | Lifecycle::BudgetWaiting => Control::Pause,
            Lifecycle::Stopped => Control::Start,
            _ => Control::Resume,
        };
        let calendar = state.store.budget_calendar_status().await?;
        let play_blocker = if allowed_controls.contains(&primary) {
            None
        } else if self.operations.is_busy() {
            Some("OperationInProgress")
        } else if player == Some(false) {
            Some("EnvironmentUnavailable")
        } else {
            match plan_control(&state, primary, eligibility, self.clock.monotonic_millis()) {
                Err(Error::GateClosed) if !state.continuous_verified => {
                    Some("ContinuousUnavailable")
                }
                Err(Error::GateClosed) if eligibility.suspended => Some("PowerUnavailable"),
                Err(Error::AccountingReviewRequired) if calendar.review.is_some() => {
                    Some("ClockReview")
                }
                Err(Error::AccountingReviewRequired) => Some("AccountingReviewRequired"),
                Err(Error::BudgetInsufficient) => Some("PreparationRequired"),
                Err(Error::Conflict) if state.scheduler.lifecycle() == Lifecycle::Error => {
                    Some("RestartRequired")
                }
                Err(Error::Conflict) => Some("Transitioning"),
                Err(Error::InvalidInput) => Some("ClockReview"),
                _ => Some("Unavailable"),
            }
        };
        let observed_utc_ms = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        let p = *self.power.borrow();
        let (grants, preview_error) = if calendar.review.is_some() {
            match state.store.budget_calendar_preview(observed_utc_ms).await {
                Ok(grants) => (grants, None),
                Err(Error::Conflict) => (vec![], Some("ClockBeforePeriod")),
                Err(Error::InvalidInput) => (vec![], Some("InvalidClock")),
                Err(Error::Overflow) => (vec![], Some("QuantityOverflow")),
                Err(error) => return Err(error),
            }
        } else {
            (vec![], None)
        };
        let cannot_confirm = if p.suspended || p.closing {
            Some("PowerUnavailable")
        } else if state.active.is_some() {
            Some("TurnActive")
        } else if calendar
            .high_water_ms
            .is_some_and(|water| observed_utc_ms < water)
        {
            Some("ClockBeforeHighWater")
        } else {
            preview_error
        };
        let can_confirm =
            calendar.review.is_some() && cannot_confirm.is_none() && !self.operations.is_busy();
        let play_setup = self
            .play_setup(&state.store, &catalog, &memberships, observed_utc_ms)
            .await?;
        let memory_statuses = state.store.memory_statuses().await?;
        let (timeline, theme_notices) = state.store.observer_timeline(200).await?;
        Ok(DriverSnapshot {
            play_setup,
            play_blocker,
            memory_notices: state.store.player_memory_notices(&memory_statuses).await?,
            memory_statuses,
            pause_reason: state.pause_reason,
            accounting_executions: state.store.accounting_executions().await?,
            credential_states,
            inference_mode,
            connection_operation_active: self.operations.is_busy(),
            model_contracts,
            editing_budget_timezone,
            budget_calendar: BudgetCalendarView {
                review: calendar.review,
                high_water_ms: calendar.high_water_ms,
                revision: calendar.revision,
                observed_utc_ms,
                can_confirm,
                cannot_confirm: cannot_confirm.map(str::to_owned),
                grants,
            },
            budgets,
            editing_global_budget,
            editing_activity_budgets,
            editing_connection_test_budgets,
            catalog,
            editing_catalog,
            memberships,
            editing_memberships,
            targets,
            pending: state.store.pending_management().await?,
            lifecycle: format!("{:?}", state.scheduler.lifecycle()),
            run_intent: state.scheduler.run_intent(),
            turn_number,
            waiting_millis: if state.scheduler.may_dispatch() && state.active.is_none() {
                Some(
                    state
                        .scheduler
                        .next_due()
                        .saturating_sub(self.clock.monotonic_millis()),
                )
            } else {
                None
            },
            agents,
            timeline,
            theme_notices,
            continuous_enabled: state.continuous_verified,
            allowed_controls,
        })
    }

    pub async fn run_one<G: LlmGateway>(self: &Arc<Self>, gateway: &mut G) -> Result<bool, Error> {
        if self.state.lock().await.store.inference_mode().await?.mode
            != crate::inference_mode::InferenceMode::Mock
        {
            return Err(Error::GateClosed);
        }
        self.run_backend(&mut live::RunBackend::Mock(gateway)).await
    }
    async fn run_backend<G: LlmGateway>(
        self: &Arc<Self>,
        backend: &mut live::RunBackend<'_, G>,
    ) -> Result<bool, Error> {
        match self.run_one_inner(backend).await {
            Ok(result) => Ok(result),
            Err(error) => {
                self.fail_closed().await;
                Err(error)
            }
        }
    }

    async fn fail_closed(&self) {
        self.flight_signal.close();
        self.revoke_dispatch();
        let mut state = self.state.lock().await;
        state.pause_reason = Some(PauseReason::AccountingFailure);
        state.scheduler.fail();
        state.manual_step = false;
        let executions:Result<Vec<String>,_>=sqlx::query_scalar("SELECT x.execution_id FROM simulation_executions x JOIN simulation_turns t ON t.id=x.turn_id WHERE t.outcome IS NULL").fetch_all(&state.store.pool).await;
        if let Ok(executions) = executions {
            for id in executions {
                let _ = state.store.interrupt_execution(&id).await;
            }
        }
        let _=sqlx::query("UPDATE simulation_turns SET outcome='interrupted',terminal_result='driver-failure' WHERE outcome IS NULL").execute(&state.store.pool).await;
        state.active = None;
        let _ = state.store.save_lifecycle(Lifecycle::Error, false).await;
    }
    async fn run_one_inner<G: LlmGateway>(
        self: &Arc<Self>,
        backend: &mut live::RunBackend<'_, G>,
    ) -> Result<bool, Error> {
        let (id, turn_epoch, snapshot) = {
            let mut state = self.state.lock().await;
            if (state.store.inference_mode().await?.mode
                == crate::inference_mode::InferenceMode::Native)
                != backend.is_native()
            {
                return Ok(false);
            }
            self.observe_power(&mut state).await?;
            self.boundary(&mut state).await?;
            if !self.authorized()
                || self.operations.is_busy()
                || state.active.is_some()
                || !state.scheduler.begin(self.clock.monotonic_millis())?
            {
                return Ok(false);
            }
            let c = state.store.catalog().await?;
            let world = c.world.ok_or(Error::InvalidInput)?;
            let place = c.place.ok_or(Error::InvalidInput)?;
            let members: Vec<_> = state
                .store
                .memberships()
                .await?
                .into_iter()
                .filter(|m| m.present)
                .map(|m| m.agent_id)
                .collect();
            let mut agents = vec![];
            for a in c.agents.into_iter().filter(|a| members.contains(&a.id)) {
                let b = self.budget_for_agent(&state.store, &a.id).await?;
                agents.push(AgentInput {
                    current_activity: state.store.current_activity(&a.id).await?,
                    id: a.id,
                    name: a.name,
                    soul: a.markdown,
                    energy: b.energy,
                    can_decide: b.ready,
                    can_speak: true,
                    experiences: vec![],
                });
            }
            agents.sort_by(|a, b| a.id.cmp(&b.id));
            let snapshot = TurnSnapshot {
                world: world.markdown,
                place: place.markdown,
                agents,
            };
            let id = uuid::Uuid::new_v4().to_string();
            let number = state.store.begin_simulation_turn(&id, &snapshot).await?;
            state.active = Some(Active {
                id: id.clone(),
                number,
                agent: None,
                stage: "準備",
            });
            (id, state.observed_power, snapshot)
        };
        crate::profile::measure(
            crate::profile::Operation::Turn,
            crate::profile::Ids::turn(&id),
            self.run_started_turn(backend, &id, turn_epoch, snapshot),
        )
        .await
    }
    async fn run_started_turn<G: LlmGateway>(
        self: &Arc<Self>,
        backend: &mut live::RunBackend<'_, G>,
        id: &str,
        turn_epoch: u64,
        mut snapshot: TurnSnapshot,
    ) -> Result<bool, Error> {
        let mut memory_blocked = std::collections::BTreeSet::new();
        let member_count = snapshot.agents.len();
        let mut memory_budget_waiting = std::collections::BTreeSet::new();
        for agent in &snapshot.agents {
            if !self.can_continue(id).await? {
                break;
            }
            match self.maintain_memory(id, &agent.id, backend, false).await {
                Ok(None) => {}
                Ok(Some(
                    crate::memory::MemoryFailure::BudgetWaiting
                    | crate::memory::MemoryFailure::InputCountUnavailable,
                )) => {
                    memory_budget_waiting.insert(agent.id.clone());
                    memory_blocked.insert(agent.id.clone());
                }
                Ok(Some(_)) | Err(Error::GateClosed) => {
                    memory_blocked.insert(agent.id.clone());
                }
                Err(error) => return Err(error),
            }
        }
        for pass in 0..128 {
            self.reload_memory_inputs(&mut snapshot, &memory_blocked)
                .await?;
            if !self.can_continue(id).await? {
                break;
            }
            let oversized = backend.prepare_decisions(self, id, &mut snapshot).await?;
            if oversized.is_empty() {
                break;
            }
            for agent in oversized {
                if pass == 127 {
                    memory_blocked.insert(agent);
                    continue;
                }
                let before = {
                    let state = self.state.lock().await;
                    state.store.memory_head(&agent).await?.revision
                };
                match self.maintain_memory(id, &agent, backend, true).await {
                    Ok(None) => {
                        let after = {
                            let state = self.state.lock().await;
                            state.store.memory_head(&agent).await?.revision
                        };
                        if before == after {
                            memory_blocked.insert(agent);
                        }
                    }
                    Ok(Some(
                        crate::memory::MemoryFailure::BudgetWaiting
                        | crate::memory::MemoryFailure::InputCountUnavailable,
                    )) => {
                        memory_budget_waiting.insert(agent.clone());
                        memory_blocked.insert(agent);
                    }
                    Ok(Some(_)) | Err(Error::GateClosed) => {
                        memory_blocked.insert(agent);
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        let can_continue = self.can_continue(id).await?;
        let (mut machine, preflight_blocked, memory_all_blocked, memory_budget_only) = {
            let mut state = self.state.lock().await;
            let mut any_budget_ready = false;
            for agent in &mut snapshot.agents {
                let budget = self.budget_for_agent(&state.store, &agent.id).await?;
                any_budget_ready |= budget.ready && !memory_blocked.contains(&agent.id);
                agent.can_decide &= budget.ready && !memory_blocked.contains(&agent.id);
                agent.energy = budget.energy;
            }
            let now = self
                .clock
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?;
            if can_continue {
                backend
                    .preflight(&state.store, id, &mut snapshot, now)
                    .await?;
            }
            let mut draws = vec![];
            for agent in &snapshot.agents {
                draws.push(if can_continue && agent.can_decide {
                    mederium_engine::random::uniform_below(&mut *state.random, 100)? as u8
                } else {
                    0
                });
            }
            let memory_all_blocked =
                !memory_blocked.is_empty() && !snapshot.agents.iter().any(|a| a.can_decide);
            let preflight_blocked =
                backend.is_native() && !snapshot.agents.iter().any(|agent| agent.can_decide);
            let mut machine = crate::profile::measure_sync(
                crate::profile::Operation::ParticipationLottery,
                crate::profile::Ids::turn(id),
                || TurnMachine::new(snapshot, &draws),
            )?;
            if preflight_blocked || memory_all_blocked || !can_continue {
                machine.interrupt();
            }
            let memory_budget_only = memory_all_blocked
                && !any_budget_ready
                && memory_blocked
                    .iter()
                    .all(|agent| memory_budget_waiting.contains(agent));
            (
                machine,
                preflight_blocked,
                memory_all_blocked,
                memory_budget_only,
            )
        };
        let mut fatal = None;
        let mut stale_budget = false;
        let mut candidate_preparation_blocked = false;
        let mut evaluated = vec![];
        for context in machine.decision_contexts() {
            if !self.stage(id, &context.agent_id, "判断中").await? {
                machine.interrupt();
                break;
            }
            let response = backend.execute(self, id, &context, Purpose::Decision).await;
            let decision = match response {
                Ok(response) => parse_decision(&response),
                Err(error) => {
                    if matches!(error, Error::Storage | Error::InvariantViolation) {
                        fatal = Some(error);
                    }
                    stale_budget |= error == Error::StaleBudgetSnapshot;
                    Err(error)
                }
            };
            let (budget, can_speak) = {
                let state = self.state.lock().await;
                let budget = self
                    .budget_for_agent(&state.store, &context.agent_id)
                    .await?;
                let now = self
                    .clock
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)?;
                let can_speak = budget.ready
                    && backend
                        .can_speak(&state.store, id, &context, &decision, budget.energy, now)
                        .await?;
                (budget, can_speak)
            };
            evaluated.push((context.clone(), decision.clone()));
            machine.record_decision(&context.agent_id, decision, budget.energy, can_speak)?;
            if fatal.is_some() || stale_budget || !self.can_continue(id).await? {
                machine.interrupt();
                break;
            }
        }
        if machine.outcome().is_none() {
            if let Err(error) = backend.prepare_candidates(self, id, &mut machine).await {
                candidate_preparation_blocked = self.can_continue(id).await?;
                stale_budget |= error == Error::StaleBudgetSnapshot;
                if matches!(
                    error,
                    Error::Storage | Error::InvariantViolation | Error::Overflow
                ) {
                    fatal = Some(error);
                }
                machine.interrupt();
            }
        }
        if machine.outcome().is_none() && backend.is_native() {
            let state = self.state.lock().await;
            let now = self
                .clock
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?;
            for (context, decision) in &evaluated {
                let budget = self
                    .budget_for_agent(&state.store, &context.agent_id)
                    .await?;
                // All candidate inputs are already prepared. A depleted
                // auxiliary count budget must not invalidate these proofs.
                let ready = {
                    match backend
                        .can_speak(&state.store, id, context, decision, budget.energy, now)
                        .await
                    {
                        Ok(ready) => ready,
                        Err(error) => {
                            candidate_preparation_blocked = true;
                            stale_budget |= error == Error::StaleBudgetSnapshot;
                            if matches!(
                                error,
                                Error::Storage | Error::InvariantViolation | Error::Overflow
                            ) {
                                fatal = Some(error);
                            }
                            machine.interrupt();
                            break;
                        }
                    }
                };
                machine.refresh_candidate_budget(&context.agent_id, budget.energy, ready)?;
            }
        }
        if machine.outcome().is_none() {
            let weight = machine.total_weight()?;
            let draw = {
                let mut state = self.state.lock().await;
                if weight == 0 {
                    0
                } else {
                    mederium_engine::random::uniform_below(&mut *state.random, weight)?
                }
            };
            crate::profile::measure_sync(
                crate::profile::Operation::SpeakerLottery,
                crate::profile::Ids::turn(id),
                || machine.arbitrate(draw),
            )?;
            if machine.outcome().is_none() {
                let context = machine.take_utterance()?.ok_or(Error::Conflict)?;
                if self.stage(id, &context.agent_id, "発話中").await? {
                    let response = backend
                        .execute(self, id, &context, Purpose::Utterance)
                        .await;
                    match response {
                        Ok(response) => {
                            machine.finish_utterance(Ok(response))?;
                        }
                        Err(error) => {
                            machine.finish_utterance(Err(error))?;
                            if matches!(error, Error::Storage | Error::InvariantViolation) {
                                fatal = Some(error);
                            }
                            stale_budget |= error == Error::StaleBudgetSnapshot;
                            if fatal.is_some() || stale_budget {
                                machine.interrupt_unpublished();
                            }
                        }
                    }
                } else {
                    machine.interrupt();
                }
            }
        }
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        if state.active.as_ref().map(|a| a.id.as_str()) != Some(id) {
            return Err(Error::Conflict);
        }
        let network = if backend.is_native() {
            state.native_session.as_ref().map(|s| s.network.clone())
        } else {
            None
        };
        let native = backend.is_native();
        state
            .store
            .commit_simulation_turn_checked(id, &mut machine, || {
                self.power.borrow().epoch == turn_epoch
                    && (!native || network.as_ref().is_some_and(|n| n.is_current()))
            })
            .await?;
        self.observe_power(&mut state).await?;
        state.scheduler.finish(self.clock.monotonic_millis())?;
        state.active = None;
        if fatal.is_some() {
            state.pause_reason = Some(PauseReason::AccountingFailure);
            state.scheduler.fail();
        } else if memory_budget_only
            && !state.manual_step
            && state.scheduler.run_intent()
            && !stale_budget
        {
            state.scheduler.reconsider(
                self.clock.monotonic_millis(),
                member_count,
                false,
                false,
            )?;
        } else if memory_all_blocked
            || preflight_blocked
            || candidate_preparation_blocked
            || state.manual_step
            || stale_budget
            || machine.all_decisions_failed()
        {
            if state.pause_reason.is_none() {
                if memory_all_blocked {
                    state.pause_reason = Some(PauseReason::MemoryReviewRequired);
                } else if preflight_blocked || candidate_preparation_blocked {
                    state.pause_reason = Some(if stale_budget {
                        PauseReason::NativeBudgetChanged
                    } else {
                        PauseReason::NativePreflightUnavailable
                    });
                } else if stale_budget {
                    state.pause_reason = Some(PauseReason::NativeBudgetChanged);
                } else if native && machine.all_decisions_failed() {
                    state.pause_reason = Some(PauseReason::NativeAllDecisionsFailed);
                }
            }
            state.scheduler.pause();
        }
        state.manual_step = false;
        if !state.scheduler.may_dispatch() {
            self.revoke_dispatch();
        }
        state
            .store
            .save_lifecycle(state.scheduler.lifecycle(), state.scheduler.run_intent())
            .await?;
        self.boundary(&mut state).await?;
        fatal.map_or(Ok(true), Err)
    }

    async fn stage(&self, id: &str, agent: &str, stage: &'static str) -> Result<bool, Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.observe_native_network(&mut state).await?;
        if !self.authorized() || !state.scheduler.may_dispatch() {
            return Ok(false);
        }
        let active = state.active.as_mut().ok_or(Error::Conflict)?;
        if active.id != id {
            return Err(Error::Conflict);
        }
        active.agent = Some(agent.into());
        active.stage = stage;
        Ok(true)
    }
    async fn can_continue(&self, id: &str) -> Result<bool, Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.observe_native_network(&mut state).await?;
        Ok(self.authorized()
            && state.scheduler.may_dispatch()
            && state.active.as_ref().is_some_and(|a| a.id == id))
    }
}
#[derive(Clone, Copy)]
struct Eligibility {
    ready: bool,
    guarded: bool,
    suspended: bool,
}
fn plan_control(
    state: &State,
    action: Control,
    eligibility: Eligibility,
    now: u64,
) -> Result<(Scheduler, bool), Error> {
    let mut next = state.scheduler.clone();
    let manual;
    match action {
        Control::Start | Control::Resume | Control::Step => {
            let expected = if action == Control::Start {
                Lifecycle::Stopped
            } else {
                Lifecycle::Paused
            };
            if action != Control::Step && !state.continuous_verified {
                return Err(Error::GateClosed);
            }
            if action != Control::Step && next.lifecycle() != expected {
                return Err(Error::Conflict);
            }
            if eligibility.suspended {
                return Err(Error::GateClosed);
            }
            manual = action == Control::Step;
            next.start(now, eligibility.ready, eligibility.guarded)?;
        }
        Control::Pause => {
            if !matches!(
                next.lifecycle(),
                Lifecycle::Running | Lifecycle::BudgetWaiting | Lifecycle::Pausing
            ) {
                return Err(Error::Conflict);
            }
            next.pause();
            manual = false;
        }
        Control::Stop => {
            next.stop();
            manual = false;
        }
    }
    Ok((next, manual))
}

fn project_edit(c: &mut Catalog, change: &Change) {
    macro_rules! replace {
        ($items:expr,$v:expr) => {
            if let Some(old) = $items.iter_mut().find(|old| old.id == $v.id) {
                *old = $v.clone();
            } else {
                $items.push($v.clone());
            }
        };
    }
    match change {
        Change::World(v) => c.world = Some(v.clone()),
        Change::Place(v) => c.place = Some(v.clone()),
        Change::Agent(v) => {
            replace!(c.agents, v)
        }
        Change::Connection(v) => {
            replace!(c.connections, v)
        }
        Change::Profile(v) => {
            replace!(c.profiles, v)
        }
        _ => {}
    }
}
fn request(context: &AgentContext, purpose: Purpose) -> Result<Request, Error> {
    crate::profile::measure_sync(
        crate::profile::Operation::PromptBuild,
        crate::profile::Ids::agent(&context.agent_id),
        || {
            let experiences: Vec<_> = context
                .experiences
                .iter()
                .map(|e| crate::turns::experience_payload(e).1)
                .collect();
            let decision = context
        .own_decision
        .as_ref()
        .map(|d| json!({"wantsToSpeak":d.wants,"speakingDesire":d.desire,"reason":d.reason,"currentActivity":d.current_activity}));
            let system = crate::inference_binding::prompt(&purpose).1;
            let input=json!({"system":system,"data":{"name":context.name,"soul":context.soul,"world":context.world,"place":context.place,"currentActivity":context.current_activity,"participants":context.participants.iter().map(|(name,activity)|json!({"name":name,"currentActivity":activity})).collect::<Vec<_>>(),"energy":context.energy,"experiences":experiences,"ownDecision":decision}}).to_string();
            Ok(Request {
                execution_id: uuid::Uuid::new_v4().to_string(),
                purpose,
                input,
                max_output: 1024,
            })
        },
    )
}
struct ActorStore {
    driver: Arc<Driver>,
    turn_id: String,
}
impl ExecutionStore for ActorStore {
    async fn reserve(&self, id: &str, amounts: &[(String, i64)]) -> Result<(), Error> {
        let mut state = self.driver.state.lock().await;
        self.driver.observe_power(&mut state).await?;
        if !self.driver.authorized()
            || !state.scheduler.may_dispatch()
            || !state.active.as_ref().is_some_and(|a| a.id == self.turn_id)
        {
            return Err(Error::GateClosed);
        }
        let amounts: Vec<_> = amounts.iter().map(|(a, v)| (a.as_str(), *v)).collect();
        state
            .store
            .reserve_for_turn(id, &amounts, &self.turn_id)
            .await
    }
    async fn record_send_intent(&self, id: &str) -> Result<(), Error> {
        let mut state = self.driver.state.lock().await;
        self.driver.observe_power(&mut state).await?;
        if !self.driver.authorized() || !state.scheduler.may_dispatch() {
            return Err(Error::GateClosed);
        }
        state.store.record_send_intent(id).await
    }
    async fn authorize_dispatch(&self, id: &str) -> Result<(), Error> {
        let mut state = self.driver.state.lock().await;
        self.driver.observe_power(&mut state).await?;
        if !self.driver.authorized() || !state.scheduler.may_dispatch() {
            return Err(Error::GateClosed);
        }
        ExecutionStore::authorize_dispatch(&state.store, id).await
    }
    async fn record_response(&self, id: &str, response: &Response) -> Result<(), Error> {
        let state = self.driver.state.lock().await;
        ExecutionStore::record_response(&state.store, id, response).await
    }
}
impl ActorStore {
    async fn result_status(&self, id: &str, text: &str, valid: bool) -> Result<(), Error> {
        let state = self.driver.state.lock().await;
        let mut tx = state
            .store
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let validation = if valid { "Valid" } else { "Invalid" };
        sqlx::query("INSERT INTO execution_results VALUES(?,?,?)")
            .bind(id)
            .bind(text)
            .bind(validation)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "UPDATE executions SET result_status=? WHERE id=? AND transport_status='Responded'",
        )
        .bind(validation)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    async fn interrupt(&self, id: &str) -> Result<(), Error> {
        let state = self.driver.state.lock().await;
        state.store.interrupt_execution(id).await
    }
}
impl SqliteStore {
    async fn has_guard(&self) -> Result<bool, Error> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM accounting_guards")
            .fetch_one(&self.pool)
            .await
            .map_err(storage)?;
        Ok(count > 0)
    }
    async fn mock_budget(&self, agent: &str) -> Result<Budget, Error> {
        let row=sqlx::query("SELECT a.base_capacity,a.grant_total,a.consumed,a.held,COALESCE((SELECT sum(r.held_remaining) FROM reservations r WHERE r.account_id=a.id AND r.state='Unknown'),0) FROM budget_accounts a WHERE a.id=?").bind(format!("mock:{agent}")).fetch_optional(&self.pool).await.map_err(storage)?;
        let Some(row) = row else {
            return Ok(Budget::default());
        };
        let (base, grant, consumed, held): (i64, i64, i64, i64) =
            (row.get(0), row.get(1), row.get(2), row.get(3));
        let remaining = i128::from(grant) - i128::from(consumed) - i128::from(held);
        Ok(Budget {
            ready: remaining >= 1,
            energy: energy(base, grant, consumed, held, 0)?,
            remaining: i64::try_from(remaining).unwrap_or(i64::MIN),
            granted: grant,
            consumed,
            held,
            unknown: row.get(4),
        })
    }
    async fn last_turn_number(&self) -> Result<i64, Error> {
        sqlx::query_scalar("SELECT COALESCE(max(number),0) FROM simulation_turns")
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
    async fn control_receipt(&self, id: &str) -> Result<Option<(String, String)>, Error> {
        sqlx::query_as("SELECT action,result FROM control_receipts WHERE id=?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage)
    }
    async fn save_control(
        &self,
        id: &str,
        action: &str,
        result: Result<(), Error>,
        next: &Scheduler,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if result.is_ok() {
            if next.run_intent() {
                Self::check_guard(&mut tx).await?;
            }
            sqlx::query("UPDATE checkpoint SET lifecycle=?,run_intent=? WHERE singleton=1")
                .bind(format!("{:?}", next.lifecycle()))
                .bind(next.run_intent())
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("INSERT INTO control_receipts VALUES(?,?,?)")
            .bind(id)
            .bind(action)
            .bind(result.err().map(error_name).unwrap_or("Ok"))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    async fn interrupt_execution(&self, id: &str) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let status: Option<String> =
            sqlx::query_scalar("SELECT transport_status FROM executions WHERE id=?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if status.as_deref() == Some("NotSent") {
            Self::release_unsent_in(&mut tx, Some(id)).await?;
            sqlx::query("UPDATE executions SET transport_status='CancelledBeforeSend',result_status='Missing' WHERE id=?").bind(id).execute(&mut *tx).await.map_err(storage)?;
        } else if status.is_some() {
            sqlx::query(
                "UPDATE reservations SET state='Unknown' WHERE execution_id=? AND state='Held'",
            )
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            sqlx::query("UPDATE executions SET transport_status=CASE WHEN transport_status='SendIntentRecorded' THEN 'Interrupted' ELSE transport_status END,result_status=CASE WHEN result_status='Pending' THEN 'Missing' ELSE result_status END WHERE id=?").bind(id).execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn disabled_player_control_explains_the_canonical_gate_without_dispatch() {
        let (driver, _) = fixture().await;
        let closed = driver.snapshot_for_play(true).await.unwrap();
        assert_eq!(closed.play_blocker, Some("ContinuousUnavailable"));
        driver.state.lock().await.continuous_verified = true;
        let setup = driver.snapshot_for_play(true).await.unwrap();
        assert_eq!(setup.play_blocker, Some("PreparationRequired"));
        assert_eq!(
            driver.snapshot_for_play(false).await.unwrap().play_blocker,
            Some("EnvironmentUnavailable")
        );
        let operation = driver.begin_connection_operation().await.unwrap();
        assert_eq!(
            driver.snapshot_for_play(true).await.unwrap().play_blocker,
            Some("OperationInProgress")
        );
        drop(operation);
        {
            let mut state = driver.state.lock().await;
            state.scheduler.start(0, true, false).unwrap();
            state.scheduler.begin(0).unwrap();
            state.scheduler.pause();
        }
        assert_eq!(
            driver.snapshot_for_play(true).await.unwrap().play_blocker,
            Some("Transitioning")
        );
        driver.state.lock().await.scheduler.fail();
        assert_eq!(
            driver.snapshot_for_play(true).await.unwrap().play_blocker,
            Some("RestartRequired")
        );
        assert!(!driver.snapshot_for_play(true).await.unwrap().run_intent);
        assert!(driver
            .snapshot()
            .await
            .unwrap()
            .accounting_executions
            .is_empty());
    }
    #[tokio::test]
    async fn play_setup_explains_registration_membership_and_model_without_sending() {
        let store = SqliteStore::memory().await.unwrap();
        let driver = Driver::new(
            store,
            Box::new(FixedClock(Arc::new(AtomicU64::new(0)))),
            Box::new(FixedRandom),
        )
        .await
        .unwrap();
        let initial = driver.snapshot().await.unwrap();
        assert!(initial
            .play_setup
            .iter()
            .any(|item| item.code == "WorldMissing"));
        driver.load_samples().await.unwrap();
        let loaded = driver.snapshot().await.unwrap();
        assert!(!loaded
            .play_setup
            .iter()
            .any(|item| item.code == "WorldMissing"));
        assert!(loaded
            .play_setup
            .iter()
            .any(|item| item.code == "ResidentsMissing"));
        let agent = &loaded.catalog.agents[0];
        driver
            .state
            .lock()
            .await
            .store
            .set_member("play-join", &agent.id, true, 0)
            .await
            .unwrap();
        let joined = driver.snapshot().await.unwrap();
        assert!(!joined
            .play_setup
            .iter()
            .any(|item| item.code == "ResidentsMissing"));
        assert!(joined
            .play_setup
            .iter()
            .any(|item| item.code == "ModelMissing"
                && item.agent_name.as_deref() == Some(agent.name.as_str())));
        assert!(joined.accounting_executions.is_empty());
        let missing = joined
            .play_setup
            .iter()
            .find(|item| item.code == "ModelMissing")
            .unwrap();
        assert_eq!(missing.target_id.as_deref(), Some(agent.id.as_str()));
        assert!(joined
            .play_setup
            .iter()
            .any(|item| item.code == "MoneyPolicyMissing"));
        assert_eq!(joined.turn_number, 0);
        assert!(!joined.run_intent);
        let text = serde_json::to_string(&joined.play_setup).unwrap();
        assert!(!text.contains(&agent.markdown));
        assert!(driver
            .control_play("player-step", Control::Step, true)
            .await
            .is_err());
        assert_eq!(
            driver
                .control_play("player-gate", Control::Start, false)
                .await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            driver
                .control_play("player-gate", Control::Start, true)
                .await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .inference_mode()
                .await
                .unwrap()
                .mode,
            crate::inference_mode::InferenceMode::Mock
        );
        assert!(!driver
            .snapshot_for_play(true)
            .await
            .unwrap()
            .allowed_controls
            .iter()
            .any(|control| matches!(control, Control::Start | Control::Resume | Control::Step)));
        assert!(driver
            .control_play("player-missing", Control::Start, true)
            .await
            .is_err());
        let stopped = driver.snapshot_for_play(true).await.unwrap();
        assert!(!stopped.run_intent);
        assert!(stopped.accounting_executions.is_empty());
        let json = serde_json::to_value(stopped).unwrap();
        assert!(json.get("memoryStatuses").is_none());
        assert_eq!(json["memoryNotices"], serde_json::json!([]));
    }
    #[test]
    fn public_agent_view_exposes_world_energy_but_never_candidate_processing_stage() {
        let value = serde_json::to_value(super::AgentView {
            current_activity: None,
            icon_data_url: None,
            native_activity: None,
            id: "fixture".into(),
            name: "fixture".into(),
            energy: 42,
            remaining_requests: 3,
            granted_requests: 5,
            consumed_requests: 1,
            held_requests: 1,
            unknown_requests: 0,
            activity: "private candidate stage".into(),
        })
        .unwrap();
        assert_eq!(value["energy"], 42);
        assert!(value.get("activity").is_none());
        assert!(value.get("heldRequests").is_none());
    }
    #[test]
    fn decision_request_uses_the_current_conversation_policy_without_artwork() {
        let context = mederium_engine::turn::AgentContext {
            current_activity: Some("本を読んでいる".into()),
            participants: vec![
                ("Alice".into(), Some("本を読んでいる".into())),
                ("Bob".into(), Some("紅茶を飲んでいる".into())),
            ],
            agent_id: "fixture".into(),
            name: "Alice".into(),
            soul: "Kind".into(),
            world: "Garden".into(),
            place: "Lounge".into(),
            names: vec!["Alice".into()],
            energy: 100,
            experiences: vec![],
            own_decision: None,
        };
        let request =
            super::request(&context, mederium_engine::gateway::Purpose::Decision).unwrap();
        let input: serde_json::Value = serde_json::from_str(&request.input).unwrap();
        assert_eq!(
            input["system"],
            crate::inference_binding::prompt(&mederium_engine::gateway::Purpose::Decision).1
        );
        assert!(request.input.contains("短い感想"));
        assert!(!request.input.contains("iconDataUrl"));
        assert_eq!(input["data"]["currentActivity"], "本を読んでいる");
        assert_eq!(
            input["data"]["participants"][1],
            json!({"name":"Bob","currentActivity":"紅茶を飲んでいる"})
        );
        println!(
            "Fixed 2-resident decision-v3 input: {} UTF-8 bytes",
            request.input.len()
        );
    }
    use super::*;
    use mederium_domain::Error;
    use mederium_engine::{
        gateway::{FakeLlm, Response},
        Clock, RandomSource,
    };
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };
    struct FixedClock(Arc<AtomicU64>);
    impl Clock for FixedClock {
        fn monotonic_millis(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(0)
        }
    }
    struct FixedRandom;
    impl RandomSource for FixedRandom {
        fn next_u64(&mut self) -> Result<u64, Error> {
            Ok(u64::MAX)
        }
    }
    async fn fixture() -> (Arc<Driver>, String) {
        let store = crate::storage::SqliteStore::memory().await.unwrap();
        store.load_samples().await.unwrap();
        let id = store.catalog().await.unwrap().agents.remove(0).id;
        store.set_member("join", &id, true, 0).await.unwrap();
        store
            .queue_theme("theme", "NEW-THEME-SENTINEL")
            .await
            .unwrap();
        let driver = Driver::new(
            store,
            Box::new(FixedClock(Arc::new(AtomicU64::new(0)))),
            Box::new(FixedRandom),
        )
        .await
        .unwrap();
        (Arc::new(driver), id)
    }

    #[tokio::test]
    async fn memory_summary_precedes_decision_and_reloads_own_budget_and_active_input() {
        let (driver, id) = fixture().await;
        {
            let state = driver.state.lock().await;
            state
                .store
                .save_lifecycle(Lifecycle::Running, true)
                .await
                .unwrap();
            for n in 0..100 {
                let snapshot = TurnSnapshot {
                    world: "架空の庭".into(),
                    place: "花壇".into(),
                    agents: vec![AgentInput {
                        current_activity: None,
                        id: id.clone(),
                        name: "本人".into(),
                        soul: "人格".into(),
                        energy: 0,
                        can_decide: false,
                        can_speak: false,
                        experiences: vec![],
                    }],
                };
                let turn_id = format!("memory-seed-{n}");
                state
                    .store
                    .begin_simulation_turn(&turn_id, &snapshot)
                    .await
                    .unwrap();
                let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
                turn.arbitrate(0).unwrap();
                state
                    .store
                    .commit_simulation_turn(&turn_id, &turn)
                    .await
                    .unwrap();
            }
            state
                .store
                .save_lifecycle(Lifecycle::Stopped, false)
                .await
                .unwrap();
        }
        let mut fake = FakeLlm::default();
        for text in [
            "私は庭の静けさを覚えている。",
            r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"聞いていたい","currentActivity":null}"#,
        ] {
            fake.script.push_back(Ok(Response {
                text: text.into(),
                account_targets: vec![(format!("mock:{id}"), 1)],
            }));
        }
        driver.control("memory-step", Control::Step).await.unwrap();
        assert!(driver.run_one(&mut fake).await.unwrap());
        assert_eq!(fake.requests[0].purpose, Purpose::Summary);
        assert_eq!(fake.requests.len(), 2);
        assert_eq!(fake.requests[1].purpose, Purpose::Decision);
        assert!(fake.requests[1]
            .input
            .contains("私は庭の静けさを覚えている。"));
        assert!(!fake.requests[1].input.contains("NEW-THEME-SENTINEL"));
        let state = driver.state.lock().await;
        assert_eq!(
            state
                .store
                .memory_head(&id)
                .await
                .unwrap()
                .compacted_through,
            20
        );
        assert_eq!(
            state.store.balance(&format!("mock:{id}")).await.unwrap().1,
            2
        );
        assert!(state
            .store
            .simulation_timeline(1000)
            .await
            .unwrap()
            .iter()
            .any(|e| e.text.contains("NEW-THEME-SENTINEL")));
    }

    #[tokio::test]
    async fn token_pressure_compresses_before_turn_threshold_and_before_any_decision() {
        let (driver, id) = fixture().await;
        {
            let state = driver.state.lock().await;
            for n in 0..3 {
                state
                    .store
                    .queue_theme(&format!("long-theme-{n}"), &"花".repeat(3000))
                    .await
                    .unwrap();
            }
            state
                .store
                .save_lifecycle(Lifecycle::Running, true)
                .await
                .unwrap();
            for n in 0..99 {
                let snapshot = TurnSnapshot {
                    world: "庭".into(),
                    place: "花壇".into(),
                    agents: vec![AgentInput {
                        current_activity: None,
                        id: id.clone(),
                        name: "本人".into(),
                        soul: "人格".into(),
                        energy: 0,
                        can_decide: false,
                        can_speak: false,
                        experiences: vec![],
                    }],
                };
                let turn_id = format!("pressure-seed-{n}");
                state
                    .store
                    .begin_simulation_turn(&turn_id, &snapshot)
                    .await
                    .unwrap();
                let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
                turn.arbitrate(0).unwrap();
                state
                    .store
                    .commit_simulation_turn(&turn_id, &turn)
                    .await
                    .unwrap();
            }
            state
                .store
                .save_lifecycle(Lifecycle::Stopped, false)
                .await
                .unwrap();
        }
        struct Fixture {
            agent: String,
            requests: Vec<Request>,
        }
        impl LlmGateway for Fixture {
            async fn infer(&mut self, request: &Request) -> Result<Response, Error> {
                self.requests.push(request.clone());
                Ok(Response {text:match request.purpose {Purpose::Summary=>"私は庭の花々を覚えている。".chars().take(request.max_output as usize).collect(),Purpose::Decision=>r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"静かに聞いていたい","currentActivity":null}"#.into(),_=>return Err(Error::InvalidInput)},account_targets:vec![(format!("mock:{}",self.agent),1)]})
            }
        }
        let mut fixture = Fixture {
            agent: id.clone(),
            requests: vec![],
        };
        driver
            .control("pressure-step", Control::Step)
            .await
            .unwrap();
        assert!(driver.run_one(&mut fixture).await.unwrap());
        assert_eq!(fixture.requests.first().unwrap().purpose, Purpose::Summary);
        assert_eq!(fixture.requests.last().unwrap().purpose, Purpose::Decision);
        assert!(fixture.requests.last().unwrap().input.chars().count() + 512 <= 8192);
        let state = driver.state.lock().await;
        assert_eq!(
            state
                .store
                .memory_head(&id)
                .await
                .unwrap()
                .compacted_through,
            19
        );
    }

    #[tokio::test]
    async fn memory_recovery_review_expires_on_sleep_and_replay_never_reopens_caps() {
        use crate::memory::{MemoryJobOptions, MemoryRecoveryChoice};
        let (driver, id) = fixture().await;
        let job = {
            let state = driver.state.lock().await;
            state
                .store
                .begin_memory_job("driver-recovery", &id, &MemoryJobOptions::mock(true))
                .await
                .unwrap()
                .unwrap()
        };
        let view = driver
            .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 1 })
            .await
            .unwrap();
        driver.notify_power(PowerEvent::Suspend);
        driver.notify_power(PowerEvent::Resume);
        assert!(driver
            .approve_memory_recovery("sleep-old-review", &view.review_id)
            .await
            .is_err());
        let current = driver
            .review_memory_recovery(&job.id, MemoryRecoveryChoice::Continue { max_steps: 1 })
            .await
            .unwrap();
        let receipt = driver
            .approve_memory_recovery("current-review", &current.review_id)
            .await
            .unwrap();
        assert_eq!(receipt.generation, 2);
        let replay = driver
            .approve_memory_recovery("current-review", &current.review_id)
            .await
            .unwrap();
        assert!(replay.replayed);
        assert_eq!(replay.generation, 2);
        assert!(!driver.snapshot().await.unwrap().run_intent);
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .memory_job(&job.id)
                .await
                .unwrap()
                .generation,
            2
        );
    }

    #[tokio::test]
    async fn native_mode_never_uses_the_mock_turn_runner_or_mock_credit() {
        use crate::inference_mode::InferenceMode;
        let (driver, _) = fixture().await;
        driver
            .state
            .lock()
            .await
            .store
            .set_inference_mode("native", 0, InferenceMode::Native)
            .await
            .unwrap();
        let mut fake = FakeLlm::default();
        assert_eq!(driver.run_one(&mut fake).await, Err(Error::GateClosed));
        assert!(fake.requests.is_empty());
        // The fixture has mock credit, but no native five-scope budgets/model.
        assert!(!driver
            .snapshot()
            .await
            .unwrap()
            .allowed_controls
            .contains(&Control::Step));
    }

    #[tokio::test]
    async fn mode_receipt_replay_does_not_revoke_a_later_explicit_start() {
        use crate::inference_mode::InferenceMode;
        let (driver, _) = fixture().await;
        driver
            .set_inference_mode("mock-choice", 0, InferenceMode::Mock)
            .await
            .unwrap();
        driver.control("new-step", Control::Step).await.unwrap();
        let permit = driver.dispatch_permit();
        assert!(permit.is_current());
        driver
            .set_inference_mode("mock-choice", 0, InferenceMode::Mock)
            .await
            .unwrap();
        assert!(permit.is_current());
        assert!(driver.snapshot().await.unwrap().run_intent);
    }

    #[tokio::test]
    async fn closed_public_gate_cannot_start_a_persisted_native_mode() {
        use crate::inference_mode::InferenceMode;
        let (driver, _) = fixture().await;
        driver
            .set_inference_mode("native-choice", 0, InferenceMode::Native)
            .await
            .unwrap();
        assert_eq!(
            driver
                .control_with_native_gate("closed-start", Control::Step, false)
                .await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            driver
                .control_with_native_gate("closed-start", Control::Step, true)
                .await,
            Err(Error::GateClosed)
        );
        assert!(!driver.snapshot().await.unwrap().run_intent);
    }

    #[tokio::test]
    async fn credentials_cannot_mutate_during_turn_intent_or_a_connection_operation() {
        let (driver, _) = fixture().await;
        let command = crate::credential_commands::CredentialMutation {
            command_id: uuid::Uuid::new_v4().to_string(),
            connection_id: uuid::Uuid::new_v4().to_string(),
            connection_revision: 1,
            credential_revision: 0,
        };
        let operation = driver.begin_connection_operation().await.unwrap();
        assert!(matches!(
            driver
                .store_credential(&command, zeroize::Zeroizing::new("DUMMY-NOT-A-KEY".into()))
                .await,
            Err(Error::Conflict)
        ));
        assert!(matches!(
            driver.remove_credential(&command).await,
            Err(Error::Conflict)
        ));
        drop(operation);
        driver
            .control("start-before-credential", Control::Step)
            .await
            .unwrap();
        assert!(matches!(
            driver
                .store_credential(&command, zeroize::Zeroizing::new("DUMMY-NOT-A-KEY".into()))
                .await,
            Err(Error::Conflict)
        ));
        assert!(matches!(
            driver.remove_credential(&command).await,
            Err(Error::Conflict)
        ));
        let state = driver.state.lock().await;
        let operations: i64 = sqlx::query_scalar("SELECT count(*) FROM credential_operations")
            .fetch_one(&state.store.pool)
            .await
            .unwrap();
        assert_eq!(operations, 0);
    }

    #[tokio::test]
    async fn connection_operation_owns_exclusion_until_finish_and_power_never_revives_its_permit() {
        let (driver, _) = fixture().await;
        let operation = driver.begin_connection_operation().await.unwrap();
        assert!(operation.permit.is_current());
        assert!(matches!(
            driver.begin_connection_operation().await,
            Err(Error::Conflict)
        ));
        assert_eq!(driver.load_samples().await, Err(Error::Conflict));
        assert_eq!(
            driver.control("while-connection-test", Control::Step).await,
            Err(Error::Conflict)
        );
        let snapshot = driver.snapshot().await.unwrap();
        assert!(snapshot.connection_operation_active);
        assert!(snapshot.allowed_controls.is_empty());
        driver.notify_power(PowerEvent::Suspend);
        driver.notify_power(PowerEvent::Resume);
        assert!(!operation.permit.is_current());
        assert!(driver.operations.is_busy());
        drop(operation);
        assert!(!driver.operations.is_busy());
        assert_eq!(
            driver.control("while-connection-test", Control::Step).await,
            Err(Error::Conflict)
        );
        assert!(driver.begin_connection_operation().await.is_ok());
    }
    #[tokio::test]
    async fn cancelling_a_connection_operation_keeps_exclusion_until_lease_drop() {
        let (driver, _) = fixture().await;
        let operation = driver.begin_connection_operation().await.unwrap();
        driver.cancel_connection_operation();
        assert!(!operation.permit.is_current());
        assert!(driver.operations.is_busy());
        assert!(matches!(
            driver.begin_connection_operation().await,
            Err(Error::Conflict)
        ));
        drop(operation);
        let next = driver.begin_connection_operation().await.unwrap();
        assert!(next.permit.is_current());
    }
    #[tokio::test]
    async fn lifecycle_dispatch_permits_never_revive_after_pause_or_power() {
        use crate::dispatch_permit::DispatchPermit;
        let (driver, _) = fixture().await;
        assert!(!driver.dispatch_permit().is_current());
        driver.control("step-permit", Control::Step).await.unwrap();
        let before_pause = driver.dispatch_permit();
        assert!(before_pause.is_current());
        driver
            .control("pause-permit", Control::Pause)
            .await
            .unwrap();
        assert!(!before_pause.is_current());
        driver.control("step-again", Control::Step).await.unwrap();
        assert!(!before_pause.is_current());
        let before_sleep = driver.dispatch_permit();
        assert!(before_sleep.is_current());
        driver.notify_power(PowerEvent::Suspend);
        assert!(!before_sleep.is_current());
        driver.notify_power(PowerEvent::Resume);
        driver.snapshot().await.unwrap();
        driver
            .control("step-after-sleep", Control::Step)
            .await
            .unwrap();
        assert!(!before_sleep.is_current());
        let before_shutdown = driver.dispatch_permit();
        assert!(before_shutdown.is_current());
        driver.request_shutdown();
        assert!(!before_shutdown.is_current());
    }

    #[tokio::test]
    async fn native_route_review_reobserves_without_model_http_and_rejects_power_change() {
        use crate::{network_observation::*, route_policy::PlaintextConsent};
        struct Resolver(Arc<AtomicU64>);
        impl AddressResolver for Resolver {
            async fn resolve(
                &self,
                _: &str,
                port: u16,
            ) -> Result<Vec<std::net::SocketAddr>, ObservationFailure> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(vec![std::net::SocketAddr::from(([127, 0, 0, 1], port))])
            }
        }
        struct Network(Option<Arc<Driver>>);
        impl NetworkSource for Network {
            async fn epoch(&self) -> Result<String, ObservationFailure> {
                Ok("fixture".into())
            }
            async fn observe(
                &self,
                _: &[std::net::SocketAddr],
                _: Option<u32>,
            ) -> Result<ObservedNetwork, ObservationFailure> {
                if let Some(driver) = &self.0 {
                    driver.notify_power(PowerEvent::Suspend);
                    driver.notify_power(PowerEvent::Resume);
                }
                Ok(ObservedNetwork {
                    identity: "fixture".into(),
                    epoch: "fixture".into(),
                    interface: Some(1),
                    prefixes: vec![],
                })
            }
        }
        let (driver, _) = fixture().await;
        let id = uuid::Uuid::new_v4().to_string();
        driver
            .state
            .lock()
            .await
            .store
            .save_connection(crate::catalog::ConnectionDto {
                id: id.clone(),
                name: "fixture".into(),
                url: "http://fixture.invalid:8888/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let calls = Arc::new(AtomicU64::new(0));
        let resolver = Resolver(calls.clone());
        let review = driver
            .review_connection_route_with(&id, 1, None, &resolver, &Network(None))
            .await
            .unwrap();
        driver
            .approve_connection_route_with(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &resolver,
                &Network(None),
            )
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(matches!(
            driver
                .review_connection_route_with(
                    &id,
                    1,
                    None,
                    &resolver,
                    &Network(Some(driver.clone()))
                )
                .await,
            Err(Error::GateClosed)
        ));
        assert!(!driver.snapshot().await.unwrap().run_intent);
        let review = driver
            .review_connection_route_with(&id, 1, None, &resolver, &Network(None))
            .await
            .unwrap();
        assert!(matches!(
            driver
                .approve_connection_route_with(
                    &uuid::Uuid::new_v4().to_string(),
                    &review.review_id,
                    PlaintextConsent::BodyOnly,
                    &resolver,
                    &Network(Some(driver.clone()))
                )
                .await,
            Err(Error::GateClosed)
        ));
    }

    #[tokio::test]
    async fn recovery_applies_accepted_budget_setup_using_the_injected_accounting_clock() {
        let store = SqliteStore::memory().await.unwrap();
        store.load_samples().await.unwrap();
        let agent = store.catalog().await.unwrap().agents[0].id.clone();
        let account = uuid::Uuid::new_v4().to_string();
        store
            .accept_management(
                "accepted-before-restart",
                Change::ActivityBudget(crate::budget_management::ActivityBudgetDto {
                    id: agent.clone(),
                    account_id: account.clone(),
                    unit: "requests".into(),
                    refill: "daily".into(),
                    capacity: "10".into(),
                    timezone: "UTC".into(),
                    new_account: true,
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
        let driver = Driver::new(
            store,
            Box::new(FixedClock(Arc::new(AtomicU64::new(0)))),
            Box::new(FixedRandom),
        )
        .await
        .unwrap();
        let state = driver.state.lock().await;
        assert_eq!(
            state
                .store
                .management_status("accepted-before-restart")
                .await
                .unwrap(),
            "Applied"
        );
        let period = state.store.current_budget_period(&account).await.unwrap();
        assert_eq!(period.window.unwrap().start_ms(), 0);
        assert_eq!(period.balance.granted(), 10);
        assert!(!state.scheduler.run_intent());
    }

    #[tokio::test]
    async fn budget_clock_review_pauses_dispatch_and_confirmation_never_restores_run_intent() {
        use std::sync::atomic::AtomicI64;
        struct AdjustableClock {
            utc: Arc<AtomicI64>,
            mono: Arc<AtomicU64>,
        }
        impl Clock for AdjustableClock {
            fn monotonic_millis(&self) -> u64 {
                self.mono.load(Ordering::SeqCst)
            }
            fn accounting_utc_seconds(&self) -> Result<i64, Error> {
                Ok(self.utc.load(Ordering::SeqCst))
            }
        }
        let store = SqliteStore::memory().await.unwrap();
        store.load_samples().await.unwrap();
        let agent = store.catalog().await.unwrap().agents[0].id.clone();
        store.set_member("join", &agent, true, 0).await.unwrap();
        let account = uuid::Uuid::new_v4().to_string();
        store
            .accept_management(
                "budget",
                Change::ActivityBudget(ActivityBudgetDto {
                    id: agent,
                    account_id: account.clone(),
                    unit: "requests".into(),
                    refill: "daily".into(),
                    capacity: "10".into(),
                    timezone: "UTC".into(),
                    new_account: true,
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
        let utc = Arc::new(AtomicI64::new(0));
        let mono = Arc::new(AtomicU64::new(0));
        let driver = Arc::new(
            Driver::new(
                store,
                Box::new(AdjustableClock {
                    utc: utc.clone(),
                    mono: mono.clone(),
                }),
                Box::new(FixedRandom),
            )
            .await
            .unwrap(),
        );
        driver.state.lock().await.continuous_verified = true;
        driver.control("resume", Control::Resume).await.unwrap();
        utc.store(172800, Ordering::SeqCst);
        mono.store(1, Ordering::SeqCst);
        let snapshot = driver.snapshot().await.unwrap();
        assert!(snapshot.budget_calendar.review.is_some());
        assert_eq!(snapshot.play_blocker, Some("ClockReview"));
        assert!(snapshot
            .play_setup
            .iter()
            .any(|issue| issue.code == "ClockReview"));
        assert!(!snapshot
            .play_setup
            .iter()
            .any(|issue| issue.code == "AccountingReviewRequired"));
        assert_eq!(snapshot.lifecycle, "Paused");
        assert!(!snapshot.run_intent);
        assert!(!snapshot.allowed_controls.contains(&Control::Resume));
        let mut fake = FakeLlm::default();
        assert!(!driver.run_one(&mut fake).await.unwrap());
        assert!(fake.requests.is_empty());
        driver
            .confirm_budget_calendar(
                "approve",
                snapshot.budget_calendar.revision,
                snapshot.budget_calendar.observed_utc_ms,
            )
            .await
            .unwrap();
        let after = driver.snapshot().await.unwrap();
        assert!(after.budget_calendar.review.is_none());
        assert_eq!(after.lifecycle, "Paused");
        assert!(!after.run_intent);
        assert!(!driver.run_one(&mut fake).await.unwrap());
        assert!(fake.requests.is_empty());
        driver
            .control("explicit-new-resume", Control::Resume)
            .await
            .unwrap();
        driver
            .confirm_budget_calendar(
                "approve",
                snapshot.budget_calendar.revision,
                snapshot.budget_calendar.observed_utc_ms,
            )
            .await
            .unwrap();
        let replayed = driver.snapshot().await.unwrap();
        assert_eq!(replayed.lifecycle, "Running");
        assert!(replayed.run_intent);
        driver
            .control("cleanup-pause", Control::Pause)
            .await
            .unwrap();
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .current_budget_period(&account)
                .await
                .unwrap()
                .sequence,
            2
        );
    }

    #[tokio::test]
    async fn shared_timezone_overrides_old_budget_payloads_in_applied_and_editing_views() {
        let store = SqliteStore::memory().await.unwrap();
        store.load_samples().await.unwrap();
        let world = store.catalog().await.unwrap().world.unwrap().id;
        store
            .accept_management(
                "global",
                Change::GlobalBudget(GlobalBudgetDto {
                    id: world.clone(),
                    app_daily_id: uuid::Uuid::new_v4().to_string(),
                    app_monthly_id: uuid::Uuid::new_v4().to_string(),
                    world_daily_id: uuid::Uuid::new_v4().to_string(),
                    world_monthly_id: uuid::Uuid::new_v4().to_string(),
                    app_daily: "0".into(),
                    app_monthly: "0".into(),
                    world_daily: "0".into(),
                    world_monthly: "0".into(),
                    linked: true,
                    apply_current: false,
                    timezone: "UTC".into(),
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
        let driver = Driver::new(
            store,
            Box::new(FixedClock(Arc::new(AtomicU64::new(0)))),
            Box::new(FixedRandom),
        )
        .await
        .unwrap();
        driver
            .accept_change(
                "timezone",
                Change::BudgetTimezone(crate::budget_timezone::BudgetTimezoneDto {
                    id: world,
                    timezone: "Asia/Tokyo".into(),
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.budgets.global.unwrap().timezone, "Asia/Tokyo");
        assert_eq!(
            snapshot.editing_global_budget.unwrap().timezone,
            "Asia/Tokyo"
        );
    }

    #[tokio::test]
    async fn budget_failure_invariant_stops_the_world_without_reroll_or_another_request() {
        for during_utterance in [false, true] {
            let (driver, id) = fixture().await;
            driver.state.lock().await.continuous_verified = true;
            let mut fake = FakeLlm::default();
            if during_utterance {
                fake.script.push_back(Ok(Response {
                    text: r#"{"wantsToSpeak":true,"speakingDesire":50,"reason":"話したい","currentActivity":null}"#.into(),
                    account_targets: vec![(format!("mock:{id}"), 1)],
                }));
            }
            fake.script.push_back(Err(Error::InvariantViolation));
            driver.control("start", Control::Start).await.unwrap();
            assert_eq!(
                driver.run_one(&mut fake).await,
                Err(Error::InvariantViolation)
            );
            let snapshot = driver.snapshot().await.unwrap();
            assert_eq!(snapshot.lifecycle, "Error");
            assert!(!snapshot.run_intent);
            assert!(!driver.run_one(&mut fake).await.unwrap());
            assert_eq!(fake.requests.len(), if during_utterance { 2 } else { 1 });
            assert!(!snapshot
                .timeline
                .iter()
                .any(|e| e.kind == "UtterancePublished" || e.kind == "SilenceRecorded"));
        }
    }

    #[tokio::test]
    async fn budget_failure_stale_snapshot_interrupts_and_pauses_without_inventing_silence() {
        for during_utterance in [false, true] {
            let (driver, id) = fixture().await;
            driver.state.lock().await.continuous_verified = true;
            let mut fake = FakeLlm::default();
            if during_utterance {
                fake.script.push_back(Ok(Response {
                    text: r#"{"wantsToSpeak":true,"speakingDesire":50,"reason":"話したい","currentActivity":null}"#.into(),
                    account_targets: vec![(format!("mock:{id}"), 1)],
                }));
            }
            fake.script.push_back(Err(Error::StaleBudgetSnapshot));
            driver.control("start", Control::Start).await.unwrap();
            assert!(driver.run_one(&mut fake).await.unwrap());
            let snapshot = driver.snapshot().await.unwrap();
            assert_eq!(snapshot.lifecycle, "Paused");
            assert!(!snapshot.run_intent);
            assert!(!driver.run_one(&mut fake).await.unwrap());
            assert_eq!(fake.requests.len(), if during_utterance { 2 } else { 1 });
            let state = driver.state.lock().await;
            let outcome: String = sqlx::query_scalar("SELECT outcome FROM simulation_turns")
                .fetch_one(&state.store.pool)
                .await
                .unwrap();
            assert_eq!(outcome, "interrupted");
            assert!(!snapshot
                .timeline
                .iter()
                .any(|e| e.kind == "UtterancePublished" || e.kind == "SilenceRecorded"));
        }
    }
    #[tokio::test]
    async fn explicit_mock_step_uses_new_publication_context_and_stops_after_one_finite_turn() {
        let (driver, id) = fixture().await;
        let mut fake = FakeLlm::default();
        fake.script.push_back(Ok(Response {
            text: r#"{"wantsToSpeak":true,"speakingDesire":50,"reason":"花が気になる","currentActivity":null}"#.into(),
            account_targets: vec![(format!("mock:{id}"), 1)],
        }));
        fake.script.push_back(Ok(Response {
            text: "この花、きれいだね。".into(),
            account_targets: vec![(format!("mock:{id}"), 1)],
        }));
        driver.control("step-1", Control::Step).await.unwrap();
        assert!(driver.run_one(&mut fake).await.unwrap());
        assert_eq!(fake.requests.len(), 2);
        assert!(fake
            .requests
            .iter()
            .all(|r| r.input.contains("NEW-THEME-SENTINEL")));
        assert!(!driver.run_one(&mut fake).await.unwrap());
        driver.control("step-1", Control::Step).await.unwrap();
        assert!(!driver.run_one(&mut fake).await.unwrap());
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Paused");
        assert!(!snapshot.run_intent);
        assert_eq!(
            snapshot
                .timeline
                .iter()
                .filter(|e| e.kind == "UtterancePublished")
                .count(),
            1
        );
        assert_eq!(snapshot.agents[0].remaining_requests, 98);
        assert_eq!(
            driver.control("auto", Control::Start).await,
            Err(Error::GateClosed)
        );
    }
    #[tokio::test]
    async fn pause_is_responsive_while_inference_waits_and_prevents_next_dispatch() {
        use mederium_engine::gateway::{LlmGateway, Request};
        use tokio::sync::Notify;
        struct Blocked {
            started: Arc<Notify>,
            release: Arc<Notify>,
            account: String,
            calls: usize,
        }
        impl LlmGateway for Blocked {
            async fn infer(&mut self, _: &Request) -> Result<Response, Error> {
                self.calls += 1;
                self.started.notify_one();
                self.release.notified().await;
                Ok(Response {
                    text: r#"{"wantsToSpeak":true,"speakingDesire":100,"reason":"話したい","currentActivity":null}"#
                        .into(),
                    account_targets: vec![(self.account.clone(), 1)],
                })
            }
        }
        let (driver, id) = fixture().await;
        driver.control("step", Control::Step).await.unwrap();
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let mut gateway = Blocked {
            started: started.clone(),
            release: release.clone(),
            account: format!("mock:{id}"),
            calls: 0,
        };
        let run = driver.run_one(&mut gateway);
        let pause = async {
            started.notified().await;
            tokio::time::timeout(
                std::time::Duration::from_secs(1),
                driver.control("pause", Control::Pause),
            )
            .await
            .unwrap()
            .unwrap();
            release.notify_one();
        };
        let (result, ()) = tokio::join!(run, pause);
        result.unwrap();
        assert_eq!(gateway.calls, 1);
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Paused");
        assert!(!snapshot.run_intent);
        assert!(!snapshot
            .timeline
            .iter()
            .any(|e| e.kind == "UtterancePublished"));
    }
    #[tokio::test]
    async fn preparation_failure_closes_the_unfinished_turn_and_cannot_dispatch_on_the_next_tick() {
        struct BrokenRandom;
        impl RandomSource for BrokenRandom {
            fn next_u64(&mut self) -> Result<u64, Error> {
                Err(Error::Storage)
            }
        }
        let (driver, _) = fixture().await;
        driver.state.lock().await.random = Box::new(BrokenRandom);
        driver.control("step", Control::Step).await.unwrap();
        let mut fake = FakeLlm::default();
        assert_eq!(driver.run_one(&mut fake).await, Err(Error::Storage));
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Error");
        assert!(!snapshot.run_intent);
        assert!(!driver.run_one(&mut fake).await.unwrap());
        assert!(fake.requests.is_empty());
    }
    #[tokio::test]
    async fn all_invalid_decisions_pause_continuous_mock_execution_without_inventing_silence() {
        let (driver, id) = fixture().await;
        driver.state.lock().await.continuous_verified = true; // Headless injected gate, not product IPC.
        driver.control("start", Control::Start).await.unwrap();
        let mut fake = FakeLlm::default();
        fake.script.push_back(Ok(Response {
            text: "not-json".into(),
            account_targets: vec![(format!("mock:{id}"), 1)],
        }));
        driver.run_one(&mut fake).await.unwrap();
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Paused");
        assert!(!snapshot.run_intent);
        assert!(!snapshot
            .timeline
            .iter()
            .any(|e| e.kind == "SilenceRecorded"));
        assert!(!driver.run_one(&mut fake).await.unwrap());
        let state = driver.state.lock().await;
        let artifact: String = sqlx::query_scalar("SELECT text FROM execution_results")
            .fetch_one(&state.store.pool)
            .await
            .unwrap();
        assert_eq!(artifact, "not-json");
    }
    #[tokio::test]
    async fn injected_sleep_before_publication_keeps_known_usage_but_does_not_publish_or_resume() {
        struct SleepOnUtterance {
            driver: Arc<Driver>,
            account: String,
        }
        impl LlmGateway for SleepOnUtterance {
            async fn infer(&mut self, r: &Request) -> Result<Response, Error> {
                let text = if r.purpose == Purpose::Decision {
                    r#"{"wantsToSpeak":true,"speakingDesire":100,"reason":"話したい","currentActivity":null}"#.into()
                } else {
                    self.driver.notify_power(PowerEvent::Suspend);
                    self.driver.notify_power(PowerEvent::Resume);
                    "must not be published after sleep".into()
                };
                Ok(Response {
                    text,
                    account_targets: vec![(self.account.clone(), 1)],
                })
            }
        }
        let (driver, id) = fixture().await;
        let mut gateway = SleepOnUtterance {
            driver: driver.clone(),
            account: format!("mock:{id}"),
        };
        driver.control("step", Control::Step).await.unwrap();
        driver.run_one(&mut gateway).await.unwrap();
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Paused");
        assert!(!snapshot.run_intent);
        assert_eq!(snapshot.agents[0].remaining_requests, 98);
        assert!(!snapshot
            .timeline
            .iter()
            .any(|e| e.kind == "UtterancePublished"));
        assert!(!driver.run_one(&mut gateway).await.unwrap());
    }
    #[tokio::test]
    async fn injected_sleep_cancellation_retains_unknown_and_only_new_explicit_step_uses_new_ids() {
        struct Canceled {
            driver: Arc<Driver>,
            id: Option<String>,
        }
        impl LlmGateway for Canceled {
            async fn infer(&mut self, r: &Request) -> Result<Response, Error> {
                self.id = Some(r.execution_id.clone());
                self.driver.notify_power(PowerEvent::Suspend);
                self.driver.notify_power(PowerEvent::Resume);
                Err(Error::GateClosed)
            }
        }
        let (driver, id) = fixture().await;
        driver.control("step", Control::Step).await.unwrap();
        let mut canceled = Canceled {
            driver: driver.clone(),
            id: None,
        };
        driver.run_one(&mut canceled).await.unwrap();
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.agents[0].held_requests, 1);
        assert_eq!(snapshot.agents[0].unknown_requests, 1);
        assert_eq!(snapshot.agents[0].consumed_requests, 0);
        let old = canceled.id.unwrap();
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .reservation_state(&old, &format!("mock:{id}"))
                .await
                .unwrap(),
            "Unknown"
        );
        let mut fake = FakeLlm::default();
        assert!(!driver.run_one(&mut fake).await.unwrap());
        driver.control("new-step", Control::Step).await.unwrap();
        fake.script.push_back(Ok(Response {
            text: r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"聞いていたい","currentActivity":null}"#.into(),
            account_targets: vec![(format!("mock:{id}"), 1)],
        }));
        driver.run_one(&mut fake).await.unwrap();
        assert_eq!(fake.requests.len(), 1);
        assert_ne!(fake.requests[0].execution_id, old);
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .reservation_state(&old, &format!("mock:{id}"))
                .await
                .unwrap(),
            "Unknown"
        );
    }
    #[cfg(all(feature = "app-shell", windows, target_arch = "x86_64"))]
    #[tokio::test]
    async fn verified_native_mock_activation_changes_availability_without_starting_work() {
        let (driver, _) = fixture().await;
        let before = driver.snapshot().await.unwrap();
        assert!(!before.continuous_enabled);
        assert!(!before.allowed_controls.contains(&Control::Start));
        driver.enable_verified_windows_continuous().await.unwrap();
        let after = driver.snapshot().await.unwrap();
        assert!(after.continuous_enabled);
        assert!(after.allowed_controls.contains(&Control::Start));
        assert_eq!(after.lifecycle, before.lifecycle);
        assert!(!after.run_intent);
        assert_eq!(after.turn_number, 0);
        let mut fake = FakeLlm::default();
        assert!(!driver.run_one(&mut fake).await.unwrap());
        assert!(fake.requests.is_empty());
    }

    #[tokio::test]
    async fn available_controls_follow_the_same_transition_checks_as_commands() {
        let (driver, _) = fixture().await;
        let s = driver.snapshot().await.unwrap();
        assert!(s.allowed_controls.contains(&Control::Step));
        assert!(!s.allowed_controls.contains(&Control::Start));
        driver.control("step", Control::Step).await.unwrap();
        let s = driver.snapshot().await.unwrap();
        assert!(s.allowed_controls.contains(&Control::Pause));
        assert!(!s.allowed_controls.contains(&Control::Step));
        driver.control("pause", Control::Pause).await.unwrap();
        assert!(driver
            .snapshot()
            .await
            .unwrap()
            .allowed_controls
            .contains(&Control::Step));
    }
    #[tokio::test]
    async fn native_datastore_lock_survives_until_the_last_driver_reference_drops() {
        use crate::process_lock::DatastoreLock;
        let dir =
            std::env::temp_dir().join(format!("mederium-driver-lock-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let lock = DatastoreLock::acquire(&dir).unwrap();
        let driver = Arc::new(
            Driver::with_datastore_lock(
                crate::storage::SqliteStore::memory().await.unwrap(),
                Box::new(FixedClock(Arc::new(AtomicU64::new(0)))),
                Box::new(FixedRandom),
                lock,
            )
            .await
            .unwrap(),
        );
        let retained = driver.clone();
        drop(driver);
        assert!(DatastoreLock::acquire(&dir).is_err());
        drop(retained);
        drop(DatastoreLock::acquire(&dir).unwrap());
        std::fs::remove_file(dir.join("mederium.lock")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[tokio::test]
    async fn rejected_new_configuration_does_not_appear_as_an_effective_editing_record() {
        let (driver, _) = fixture().await;
        let original = driver.snapshot().await.unwrap().catalog;
        let mut draft = original.agents[0].clone();
        draft.id = String::new();
        draft.revision = 0;
        draft.name = "must not appear".into();
        draft.world_id = "99999999-9999-4999-8999-999999999999".into();
        driver
            .accept_change("bad-new-agent", Change::Agent(draft), 0, 0)
            .await
            .unwrap();
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(
            snapshot.editing_catalog.agents.len(),
            snapshot.catalog.agents.len()
        );
        assert!(snapshot.pending.iter().any(|p| p.status == "Rejected"));
    }
    #[tokio::test]
    async fn stop_persistence_failure_still_disables_new_dispatch() {
        let (driver, _) = fixture().await;
        driver.control("step", Control::Step).await.unwrap();
        {
            let state = driver.state.lock().await;
            sqlx::raw_sql("CREATE TRIGGER fail_control BEFORE INSERT ON control_receipts BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&state.store.pool).await.unwrap();
        }
        assert_eq!(
            driver.control("stop", Control::Stop).await,
            Err(Error::Storage)
        );
        assert!(!driver.authorized());
        let mut fake = FakeLlm::default();
        assert!(!driver.run_one(&mut fake).await.unwrap());
        assert!(fake.requests.is_empty());
    }
    #[tokio::test]
    #[ignore = "finite Fake-only baseline; explicitly run before and after redesign"]
    async fn profile_mock_baseline() {
        for enabled in [false, true] {
            let mut micros = vec![];
            let mut calls = 0;
            let mut summaries = 0;
            for round in 0..5 {
                let (driver, _) = fixture().await;
                let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
                let run = crate::profile::ProfileRun::start(&dir, enabled).unwrap();
                let profile = run.profile();
                let mut demo = DemoGateway::immediate(driver.clone());
                for turn in 0..10 {
                    driver
                        .control(&format!("baseline-{round}-{turn}"), Control::Step)
                        .await
                        .unwrap();
                    let start = std::time::Instant::now();
                    profile
                        .measure(
                            crate::profile::Operation::TurnPoll,
                            crate::profile::Ids::default(),
                            driver.run_one(&mut demo),
                        )
                        .await
                        .unwrap();
                    micros.push(start.elapsed().as_micros());
                }
                let state = driver.state.lock().await;
                calls += sqlx::query_scalar::<_, i64>("SELECT count(*) FROM executions")
                    .fetch_one(&state.store.pool)
                    .await
                    .unwrap();
                summaries += sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM memory_jobs WHERE status='Committed'",
                )
                .fetch_one(&state.store.pool)
                .await
                .unwrap();
                drop(state);
                drop(profile);
                run.finish();
                if enabled {
                    std::fs::remove_dir_all(dir).unwrap();
                }
            }
            micros.sort_unstable();
            println!("PROFILE_BASELINE enabled={enabled} turns={} p50_us={} p95_us={} mean_us={} calls={calls} summaries={summaries}", micros.len(), micros[micros.len()/2], micros[micros.len()*95/100], micros.iter().sum::<u128>()/micros.len() as u128);
        }
    }

    #[tokio::test]
    async fn profile_fake_turn_preserves_accounting_result_and_random_sequence() {
        use crate::profile::{Ids, Operation, ProfileRun};
        struct CountRandom(Arc<AtomicU64>);
        impl RandomSource for CountRandom {
            fn next_u64(&mut self) -> Result<u64, Error> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(u64::MAX)
            }
        }
        let mut results = vec![];
        for enabled in [false, true] {
            let (driver, _) = fixture().await;
            let draws = Arc::new(AtomicU64::new(0));
            driver.state.lock().await.random = Box::new(CountRandom(draws.clone()));
            driver.control("step", Control::Step).await.unwrap();
            let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            let run = ProfileRun::start(&dir, enabled).unwrap();
            let mut demo = DemoGateway::immediate(driver.clone());
            run.profile()
                .measure(
                    Operation::TurnPoll,
                    Ids::default(),
                    driver.run_one(&mut demo),
                )
                .await
                .unwrap();
            let snapshot = driver.snapshot().await.unwrap();
            results.push((
                snapshot.agents[0].consumed_requests,
                snapshot.agents[0].held_requests,
                snapshot
                    .timeline
                    .iter()
                    .map(|e| {
                        (
                            e.kind.clone(),
                            e.text.clone(),
                            e.speaker.clone(),
                            e.sequence,
                            e.turn_number,
                        )
                    })
                    .collect::<Vec<_>>(),
                draws.load(Ordering::SeqCst),
            ));
            run.finish();
            if enabled {
                let log = std::fs::read_to_string(dir.join("profile-0.jsonl")).unwrap();
                for op in [
                    "turn",
                    "decision",
                    "utterance",
                    "budgetReserve",
                    "budgetSettle",
                    "turnCommit",
                ] {
                    assert!(
                        log.contains(&format!("\"operation\":\"{op}\"")),
                        "missing {op}"
                    );
                }
                assert!(!log.contains("NEW-THEME-SENTINEL"));
                std::fs::remove_dir_all(dir).unwrap();
            } else {
                assert!(!dir.exists());
            }
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[0].0, 2);
    }

    #[tokio::test]
    async fn native_demo_gateway_uses_only_reserved_mock_accounts_and_finite_known_costs() {
        let (driver, _) = fixture().await;
        driver.control("step", Control::Step).await.unwrap();
        let mut demo = DemoGateway::immediate(driver.clone());
        driver.run_one(&mut demo).await.unwrap();
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.agents[0].consumed_requests, 2);
        assert_eq!(snapshot.agents[0].held_requests, 0);
        assert!(snapshot
            .timeline
            .iter()
            .any(|e| e.kind == "UtterancePublished"));
    }
    #[tokio::test]
    async fn shutdown_is_one_way_and_never_allows_a_new_turn() {
        let (driver, _) = fixture().await;
        driver.control("step", Control::Step).await.unwrap();
        assert!(driver.request_shutdown());
        assert!(!driver.request_shutdown());
        assert!(driver.is_closing());
        let mut fake = FakeLlm::default();
        assert!(!driver.run_one(&mut fake).await.unwrap());
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Stopped");
        assert!(!snapshot.run_intent);
        assert_eq!(
            driver.control("new-step", Control::Step).await,
            Err(Error::GateClosed)
        );
        assert!(fake.requests.is_empty());
    }
}
