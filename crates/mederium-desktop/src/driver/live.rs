//! Native turn admission. Mock credit is never consulted in Native mode.
use super::*;
use crate::inference_mode::InferenceMode;
use mederium_domain::budget::{plan_inference, BudgetScope};

pub(super) struct NativeSession {
    pub(super) network: SignalPermit,
    #[cfg(windows)]
    _watch: crate::network_watch::NetworkWatch,
}
impl NativeSession {
    fn start() -> Result<Self, Error> {
        #[cfg(windows)]
        {
            let watch =
                crate::network_watch::NetworkWatch::start().map_err(|_| Error::GateClosed)?;
            Ok(Self {
                network: watch.permit(),
                _watch: watch,
            })
        }
        #[cfg(not(windows))]
        {
            Err(Error::GateClosed)
        }
    }
    pub(super) fn is_current(&self) -> bool {
        self.network.is_current()
    }
}
#[cfg(windows)]
struct NativeFlight {
    driver: Arc<Driver>,
    epoch: u64,
    signal: SignalPermit,
    network: SignalPermit,
}
#[cfg(windows)]
impl DispatchPermit for NativeFlight {
    fn is_current(&self) -> bool {
        let power = *self.driver.power.borrow();
        self.signal.is_current()
            && self.network.is_current()
            && power.epoch == self.epoch
            && !power.suspended
            && !power.closing
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.signal.register_waker(waker);
        self.network.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.signal.clear_waker();
        self.network.clear_waker();
    }
}
pub(super) struct NativePrepared {
    #[cfg(windows)]
    prepared: crate::inference_binding::PreparedInference,
    #[cfg(windows)]
    flight: NativeFlight,
    #[cfg(windows)]
    energy: u8,
    #[cfg(windows)]
    input_hash: String,
}
pub(super) enum RunBackend<'a, G> {
    Mock(&'a mut G),
    Native {
        decisions: std::collections::BTreeMap<String, NativePrepared>,
        candidates: std::collections::BTreeMap<String, NativePrepared>,
        candidate_inputs_ready: bool,
    },
}
impl<G: LlmGateway> RunBackend<'_, G> {
    pub(super) fn is_native(&self) -> bool {
        matches!(self, Self::Native { .. })
    }
    pub(super) async fn execute(
        &mut self,
        driver: &Arc<Driver>,
        turn: &str,
        context: &AgentContext,
        purpose: Purpose,
    ) -> Result<String, Error> {
        crate::profile::measure(
            match purpose {
                Purpose::Decision => crate::profile::Operation::Decision,
                _ => crate::profile::Operation::Utterance,
            },
            crate::profile::Ids::agent(&context.agent_id),
            async {
                match self {
                    Self::Native {
                        decisions,
                        candidates,
                        candidate_inputs_ready,
                    } => {
                        let cached = if matches!(&purpose, Purpose::Decision) {
                            Some(
                                decisions
                                    .remove(&context.agent_id)
                                    .ok_or(Error::StaleBudgetSnapshot)?,
                            )
                        } else if matches!(&purpose, Purpose::Utterance) && *candidate_inputs_ready
                        {
                            Some(
                                candidates
                                    .remove(&context.agent_id)
                                    .ok_or(Error::StaleBudgetSnapshot)?,
                            )
                        } else {
                            None
                        };
                        driver
                            .execute_native_turn_request(turn, context, purpose, cached)
                            .await
                    }
                    Self::Mock(gateway) => {
                        let handle = ActorStore {
                            driver: driver.clone(),
                            turn_id: turn.to_owned(),
                        };
                        let request = request(context, purpose.clone())?;
                        match gateway::execute(
                            &handle,
                            *gateway,
                            &request,
                            &[(format!("mock:{}", context.agent_id), 1)],
                        )
                        .await
                        {
                            Ok(response) => {
                                let valid = match purpose {
                                    Purpose::Decision => parse_decision(&response.text).is_ok(),
                                    Purpose::Utterance => {
                                        mederium_domain::turn::validated_utterance(&response.text)
                                            .is_ok()
                                    }
                                    _ => false,
                                };
                                handle
                                    .result_status(&request.execution_id, &response.text, valid)
                                    .await?;
                                Ok(response.text)
                            }
                            Err(error) => {
                                handle.interrupt(&request.execution_id).await?;
                                Err(error)
                            }
                        }
                    }
                }
            },
        )
        .await
    }
    pub(super) async fn prepare_candidates(
        &mut self,
        driver: &Arc<Driver>,
        turn: &str,
        machine: &mut TurnMachine,
    ) -> Result<(), Error> {
        let Self::Native {
            candidates,
            candidate_inputs_ready,
            ..
        } = self
        else {
            return Ok(());
        };
        for mut context in machine.prospective_utterances()? {
            if !driver.stage(turn, &context.agent_id, "準備中").await? {
                return Err(Error::GateClosed);
            }
            let budget = {
                let state = driver.state.lock().await;
                driver
                    .budget_for_agent(&state.store, &context.agent_id)
                    .await?
            };
            context.energy = budget.energy;
            if !budget.ready || budget.energy == 0 {
                machine.refresh_candidate_budget(&context.agent_id, budget.energy, false)?;
                continue;
            }
            match driver
                .prepare_native_turn_request(turn, &context, Purpose::Utterance)
                .await
            {
                Ok(prepared) => {
                    candidates.insert(context.agent_id.clone(), prepared);
                }
                Err(Error::BudgetInsufficient | Error::InvalidInput) => {
                    machine.refresh_candidate_budget(&context.agent_id, budget.energy, false)?;
                }
                Err(error) => return Err(error),
            }
        }
        *candidate_inputs_ready = true;
        Ok(())
    }
    pub(super) async fn preflight(
        &mut self,
        store: &SqliteStore,
        _turn: &str,
        snapshot: &mut TurnSnapshot,
        now: i64,
    ) -> Result<(), Error> {
        if !self.is_native() {
            return Ok(());
        }
        // Use the engine's own information allowlist and participation rule.
        // These zero draws consume no RNG and select every eligible agent.
        let all = TurnMachine::new(snapshot.clone(), &vec![0; snapshot.agents.len()])?;
        for context in all.decision_contexts() {
            let ready = if let Self::Native { decisions, .. } = self {
                if let Some(prepared) = decisions.get_mut(&context.agent_id) {
                    #[cfg(windows)]
                    {
                        if prepared.energy != context.energy || !prepared.flight.is_current() {
                            false
                        } else {
                            match store
                                .refresh_prepared_inference(&mut prepared.prepared, now)
                                .await
                            {
                                Ok(()) => true,
                                Err(
                                    error @ (Error::Storage
                                    | Error::InvariantViolation
                                    | Error::Overflow),
                                ) => return Err(error),
                                Err(_) => false,
                            }
                        }
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = (prepared, store, now);
                        false
                    }
                } else {
                    false
                }
            } else {
                true
            };
            snapshot
                .agents
                .iter_mut()
                .find(|a| a.id == context.agent_id)
                .ok_or(Error::InvariantViolation)?
                .can_decide = ready;
        }
        Ok(())
    }
    /// Prepare complete Decision bodies before draws. Exact models count the
    /// actual immutable body; successful proofs are retained, never recounted
    /// merely because another resident needed memory maintenance.
    pub(super) async fn prepare_decisions(
        &mut self,
        driver: &Arc<Driver>,
        turn: &str,
        snapshot: &mut TurnSnapshot,
    ) -> Result<Vec<String>, Error> {
        let all = TurnMachine::new(snapshot.clone(), &vec![0; snapshot.agents.len()])?;
        let mut overflowing = vec![];
        for context in all.decision_contexts() {
            if !driver.can_continue(turn).await? {
                break;
            }
            match self {
                Self::Mock(_) => {
                    let request = request(&context, Purpose::Decision)?;
                    if request.input.chars().count() + request.max_output as usize
                        > crate::memory::MemoryJobOptions::mock(false).context_limit as usize
                    {
                        overflowing.push(context.agent_id);
                    }
                }
                Self::Native { decisions, .. } => {
                    #[cfg(windows)]
                    {
                        let store = {
                            let state = driver.state.lock().await;
                            SqliteStore {
                                pool: state.store.pool.clone(),
                            }
                        };
                        let expected = native_request(&store, &context, Purpose::Decision).await;
                        if let (Some(cached), Ok(expected)) =
                            (decisions.get(&context.agent_id), &expected)
                        {
                            if cached.energy == context.energy
                                && cached.input_hash == crate::memory::hash(&expected.input)
                                && cached.flight.is_current()
                            {
                                continue;
                            }
                        }
                        decisions.remove(&context.agent_id);
                    }
                    match driver
                        .prepare_native_turn_capacity(turn, &context, Purpose::Decision)
                        .await
                    {
                        Ok(Some(prepared)) => {
                            decisions.insert(context.agent_id, prepared);
                        }
                        Ok(None) => {
                            overflowing.push(context.agent_id);
                        }
                        Err(
                            error @ (Error::Storage | Error::InvariantViolation | Error::Overflow),
                        ) => return Err(error),
                        Err(_) => {
                            snapshot
                                .agents
                                .iter_mut()
                                .find(|a| a.id == context.agent_id)
                                .ok_or(Error::InvariantViolation)?
                                .can_decide = false;
                        }
                    }
                }
            }
        }
        Ok(overflowing)
    }
    pub(super) async fn can_speak(
        &mut self,
        store: &SqliteStore,
        turn: &str,
        context: &AgentContext,
        decision: &Result<mederium_engine::turn::Decision, Error>,
        energy: u8,
        now: i64,
    ) -> Result<bool, Error> {
        if !self.is_native() {
            return Ok(true);
        }
        let Ok(decision) = decision else {
            return Ok(false);
        };
        if let Self::Native {
            candidates,
            candidate_inputs_ready: true,
            ..
        } = self
        {
            let Some(prepared) = candidates.get_mut(&context.agent_id) else {
                return Ok(false);
            };
            #[cfg(windows)]
            {
                if prepared.energy != energy || !prepared.flight.is_current() {
                    return Err(Error::StaleBudgetSnapshot);
                }
                return match store
                    .refresh_prepared_inference(&mut prepared.prepared, now)
                    .await
                {
                    Ok(()) => Ok(true),
                    Err(Error::BudgetInsufficient) => Ok(false),
                    Err(error) => Err(error),
                };
            }
            #[cfg(not(windows))]
            {
                let _ = prepared;
                return Err(Error::GateClosed);
            }
        }
        let mut context = context.clone();
        context.current_activity = decision
            .current_activity
            .clone()
            .or(context.current_activity);
        context.own_decision = Some(decision.clone());
        context.energy = energy;
        can_prepare(store, turn, &context, Purpose::Utterance, now).await
    }
}
async fn native_request(
    store: &SqliteStore,
    context: &AgentContext,
    purpose: Purpose,
) -> Result<Request, Error> {
    let catalog = store.catalog().await?;
    let profile = catalog
        .agents
        .iter()
        .find(|a| a.id == context.agent_id)
        .and_then(|a| a.model_profile_id.as_ref())
        .ok_or(Error::GateClosed)?;
    let max = catalog
        .profiles
        .iter()
        .find(|p| p.id == *profile)
        .ok_or(Error::GateClosed)?
        .max_output;
    let mut request = request(context, purpose)?;
    request.max_output = max;
    Ok(request)
}
async fn can_prepare(
    store: &SqliteStore,
    turn: &str,
    context: &AgentContext,
    purpose: Purpose,
    now: i64,
) -> Result<bool, Error> {
    let result = async {
        let request = native_request(store, context, purpose).await?;
        store
            .preflight_inference(
                &request,
                &crate::inference_binding::InferenceOwner::Agent {
                    agent_id: context.agent_id.clone(),
                    turn_id: Some(turn.to_owned()),
                },
                now,
            )
            .await
    }
    .await;
    match result {
        Ok(_) => Ok(true),
        Err(error @ (Error::Storage | Error::InvariantViolation | Error::Overflow)) => Err(error),
        Err(_) => Ok(false),
    }
}

impl Driver {
    pub(super) async fn observe_native_network(&self, state: &mut State) -> Result<(), Error> {
        if state.scheduler.run_intent()
            && state.store.inference_mode().await?.mode == InferenceMode::Native
            && !state
                .native_session
                .as_ref()
                .is_some_and(|s| s.is_current())
        {
            state.pause_reason = Some(PauseReason::NetworkChanged);
            state.scheduler.pause();
            state.manual_step = false;
            self.revoke_dispatch();
            state
                .store
                .save_lifecycle(state.scheduler.lifecycle(), false)
                .await?;
        }
        Ok(())
    }
    pub(super) async fn prepare_native_control(
        &self,
        state: &mut State,
        action: Control,
    ) -> Result<Option<NativeSession>, Error> {
        if matches!(action, Control::Start | Control::Resume | Control::Step)
            && state.store.inference_mode().await?.mode == InferenceMode::Native
        {
            NativeSession::start().map(Some)
        } else {
            Ok(None)
        }
    }
    pub(super) async fn run_one_native(self: &Arc<Self>) -> Result<bool, Error> {
        let mut backend: RunBackend<'_, DemoGateway> = RunBackend::Native {
            decisions: Default::default(),
            candidates: Default::default(),
            candidate_inputs_ready: false,
        };
        self.run_backend(&mut backend).await
    }
    async fn prepare_native_turn_request(
        self: &Arc<Self>,
        turn: &str,
        context: &AgentContext,
        purpose: Purpose,
    ) -> Result<NativePrepared, Error> {
        self.prepare_native_turn_capacity(turn, context, purpose)
            .await?
            .ok_or(Error::InvalidInput)
    }
    async fn prepare_native_turn_capacity(
        self: &Arc<Self>,
        turn: &str,
        context: &AgentContext,
        purpose: Purpose,
    ) -> Result<Option<NativePrepared>, Error> {
        #[cfg(not(windows))]
        {
            let _ = (turn, context, purpose);
            Err(Error::GateClosed)
        }
        #[cfg(windows)]
        {
            let (store, flight) = {
                let mut state = self.state.lock().await;
                self.observe_power(&mut state).await?;
                if !self.authorized()
                    || !state.scheduler.may_dispatch()
                    || !state.active.as_ref().is_some_and(|a| a.id == turn)
                {
                    return Err(Error::GateClosed);
                }
                let session = state.native_session.as_ref().ok_or(Error::GateClosed)?;
                let power = *self.power.borrow();
                (
                    SqliteStore {
                        pool: state.store.pool.clone(),
                    },
                    NativeFlight {
                        driver: self.clone(),
                        epoch: power.epoch,
                        signal: self.flight_signal.permit(),
                        network: session.network.clone(),
                    },
                )
            };
            let now = || {
                self.clock
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)
            };
            let gateway = crate::native_gateway::NativeGateway::new(
                &store,
                &crate::network_observation::OsAddressResolver,
                &crate::network_observation::NativeNetworkSource,
                &now,
                crate::transport::TransportLimits {
                    connect: std::time::Duration::from_secs(10),
                    body_idle: std::time::Duration::from_secs(60),
                    total: std::time::Duration::from_secs(180),
                    max_body: 2 * 1024 * 1024,
                },
            );
            let request = native_request(&store, context, purpose).await?;
            let owner = crate::inference_binding::InferenceOwner::Agent {
                agent_id: context.agent_id.clone(),
                turn_id: Some(turn.to_owned()),
            };
            // ALPHA_TASK 8.8: retain the public gate until the new provider
            // path has a scoped, explicitly authorized integration trial.
            if !crate::native_gateway::COUNTED_PROVIDER_READY
                && store
                    .request_requires_count(&request, &owner, now()?)
                    .await?
            {
                return Err(Error::GateClosed);
            }
            let (_keepalive, cancel) = watch::channel(false);
            match gateway
                .prepare_with_count(&request, &owner, &self.dispatch_permit(), &flight, cancel)
                .await
            {
                Ok(prepared) => Ok(Some(NativePrepared {
                    prepared,
                    flight,
                    energy: context.energy,
                    input_hash: crate::memory::hash(&request.input),
                })),
                Err(crate::native_gateway::GatewayFailure::Admission(Error::InvalidInput)) => {
                    Ok(None)
                }
                Err(error) => self.native_failure(&store, &context.agent_id, error).await,
            }
        }
    }
    async fn execute_native_turn_request(
        self: &Arc<Self>,
        turn: &str,
        context: &AgentContext,
        purpose: Purpose,
        prepared: Option<NativePrepared>,
    ) -> Result<String, Error> {
        #[cfg(not(windows))]
        {
            let _ = (turn, context, purpose, prepared);
            Err(Error::GateClosed)
        }
        #[cfg(windows)]
        {
            let mut prepared = match prepared {
                Some(prepared) => prepared,
                None => {
                    self.prepare_native_turn_request(turn, context, purpose.clone())
                        .await?
                }
            };
            let store = {
                let mut state = self.state.lock().await;
                self.observe_power(&mut state).await?;
                if !self.authorized()
                    || !state.scheduler.may_dispatch()
                    || !state.active.as_ref().is_some_and(|a| a.id == turn)
                {
                    return Err(Error::GateClosed);
                }
                SqliteStore {
                    pool: state.store.pool.clone(),
                }
            };
            let now = || {
                self.clock
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)
            };
            if matches!(purpose, Purpose::Decision) {
                let expected = native_request(&store, context, Purpose::Decision).await?;
                if prepared.energy != context.energy
                    || prepared.input_hash != crate::memory::hash(&expected.input)
                    || !prepared.flight.is_current()
                {
                    return Err(Error::StaleBudgetSnapshot);
                }
                store
                    .refresh_prepared_inference(&mut prepared.prepared, now()?)
                    .await?;
            }
            let gateway = crate::native_gateway::NativeGateway::new(
                &store,
                &crate::network_observation::OsAddressResolver,
                &crate::network_observation::NativeNetworkSource,
                &now,
                crate::transport::TransportLimits {
                    connect: std::time::Duration::from_secs(10),
                    body_idle: std::time::Duration::from_secs(60),
                    total: std::time::Duration::from_secs(180),
                    max_body: 2 * 1024 * 1024,
                },
            );
            let (_keepalive, cancel) = watch::channel(false);
            match gateway
                .execute_with_flight_permit(
                    prepared.prepared,
                    &self.dispatch_permit(),
                    &prepared.flight,
                    cancel,
                )
                .await
            {
                Ok(text) => Ok(text),
                Err(error) => self.native_failure(&store, &context.agent_id, error).await,
            }
        }
    }
    #[cfg(windows)]
    async fn native_failure<T>(
        &self,
        store: &SqliteStore,
        agent: &str,
        failure: crate::native_gateway::GatewayFailure,
    ) -> Result<T, Error> {
        use crate::native_gateway::GatewayFailure;
        use crate::transport::TransportFailure;
        match failure {
            GatewayFailure::InputCountUnavailable => {
                self.pause_native_failure().await?;
                Err(Error::GateClosed)
            }
            GatewayFailure::Admission(error) => {
                let connection = gateway_connection(store, agent).await?;
                if store
                    .connection_hold(&connection)
                    .await?
                    .is_some_and(|h| h.active)
                {
                    self.pause_native_failure().await?;
                }
                Err(error)
            }
            GatewayFailure::Transport(TransportFailure::ProgressPersistence) => Err(Error::Storage),
            GatewayFailure::Transport(_) | GatewayFailure::Invalidated => {
                self.pause_native_failure().await?;
                Err(Error::GateClosed)
            }
            GatewayFailure::Result(_) => Err(Error::InvalidInput),
        }
    }
    #[cfg(windows)]
    async fn pause_native_failure(&self) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        if (state.scheduler.run_intent() || state.manual_step) && state.pause_reason.is_none() {
            state.pause_reason = Some(PauseReason::NativeInferenceFailed);
        }
        state.scheduler.pause();
        state.manual_step = false;
        self.revoke_dispatch();
        state
            .store
            .save_lifecycle(state.scheduler.lifecycle(), false)
            .await
    }
    pub async fn set_inference_mode(
        &self,
        command: &str,
        revision: i64,
        mode: InferenceMode,
    ) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        if self.operations.is_busy() || state.active.is_some() {
            return Err(Error::Conflict);
        }
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        let before = state.store.inference_mode().await?;
        state
            .store
            .set_inference_mode(command, revision, mode)
            .await?;
        // Changing a setting cannot restore any old dispatch generation.
        if state.store.inference_mode().await? != before {
            state.pause_reason = None;
            self.revoke_dispatch();
        }
        Ok(())
    }
    pub(super) async fn budget_for_agent(
        &self,
        store: &SqliteStore,
        agent: &str,
    ) -> Result<Budget, Error> {
        if store.inference_mode().await?.mode == InferenceMode::Mock {
            return store.mock_budget(agent).await;
        }
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        match store.native_agent_budget(agent, now).await {
            Ok(budget) => Ok(budget),
            Err(
                Error::GateClosed
                | Error::BudgetInsufficient
                | Error::StaleBudgetSnapshot
                | Error::AccountingReviewRequired
                | Error::InvalidInput,
            ) => store.activity_projection(agent).await,
            Err(error) => Err(error),
        }
    }
}
#[cfg(windows)]
async fn gateway_connection(store: &SqliteStore, agent: &str) -> Result<String, Error> {
    sqlx::query_scalar("SELECT p.connection_id FROM agents a JOIN model_profiles p ON p.id=a.model_profile_id WHERE a.id=?").bind(agent).fetch_one(&store.pool).await.map_err(storage)
}
impl SqliteStore {
    async fn activity_projection(&self, agent: &str) -> Result<Budget, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let id:Option<String>=sqlx::query_scalar("SELECT account_id FROM budget_account_definitions WHERE scope='activity' AND owner_kind='agent' AND agent_id=? AND active=1 AND unit IN ('requests','tokens')").bind(agent).fetch_optional(&mut *tx).await.map_err(storage)?;
        let Some(id) = id else {
            return Ok(Budget::default());
        };
        let b = Self::current_period_in(&mut tx, &id).await?.balance;
        let unknown:i64=sqlx::query_scalar("SELECT COALESCE(sum(held_remaining),0) FROM reservations WHERE account_id=? AND state='Unknown'").bind(&id).fetch_one(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(Budget {
            energy: b.energy(),
            ready: false,
            unknown,
            remaining: b.available()?,
            granted: b.granted(),
            consumed: b.consumed(),
            held: b
                .held()
                .checked_add(b.carried_holds())
                .ok_or(Error::Overflow)?,
        })
    }
    pub(super) async fn native_agent_budget(&self, agent: &str, now: i64) -> Result<Budget, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        Self::check_guard(&mut tx).await?;
        let (world, profile): (String, Option<String>) =
            sqlx::query_as("SELECT world_id,model_profile_id FROM agents WHERE id=?")
                .bind(agent)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .ok_or(Error::InvalidInput)?;
        let profile = profile.ok_or(Error::GateClosed)?;
        let contract = Self::load_validated_model_contract_in(&mut tx, &profile, now).await?;
        Self::connection_hold_revision_in(&mut tx, &contract.contract.profile().connection_id)
            .await?;
        let route = Self::approved_route_in(
            &mut tx,
            &contract.contract.profile().connection_id,
            contract.connection_revision,
        )
        .await?;
        Self::check_money_policy_in(&mut tx, &world, &profile).await?;
        let accounts = Self::owned_scopes_in(&mut tx, &world, Some(agent)).await?;
        for account in &accounts {
            if Self::current_period_in(&mut tx, &account.id)
                .await?
                .window
                .is_some_and(|window| !window.contains(now))
            {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        let activity = accounts
            .iter()
            .find(|a| a.scope == BudgetScope::Activity)
            .ok_or(Error::GateClosed)?;
        Self::check_activity_method_in(&mut tx, &profile, activity.unit).await?;
        // Necessary checks only; no HTTP and no reservation capability. Every
        // real generation still binds its full body and reserves exact costs.
        let readiness = if contract.contract.requires_input_count() {
            if !contract.contract.supports_exact_count_at(route.base_url()) {
                return Err(Error::GateClosed);
            }
            // Activity readiness is independent of whether another metadata
            // count can be sent. A retained count must still be usable after
            // spending the last auxiliary slot. Actual count preparation owns
            // the auxiliary period/debt/quantity checks and pauses if blocked.
            mederium_domain::budget::counted_request_may_fit(
                &accounts,
                i64::from(contract.contract.profile().max_output),
                contract.contract.pricing(),
                false,
            )
        } else {
            let estimate = contract
                .contract
                .estimate(0, contract.contract.profile().max_output)?;
            plan_inference(&accounts, &estimate, false).map(|_| ())
        };
        let mut ready = match readiness {
            Ok(()) => true,
            Err(Error::GateClosed | Error::BudgetInsufficient) => false,
            Err(error) => return Err(error),
        };
        // Only a known, unsent memory count budget wait needs another count.
        // Ordinary retained count evidence stays usable after the last auxiliary slot.
        let waiting_for_count:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_jobs WHERE agent_id=? AND status='BudgetWaiting' AND failure='MemoryInputCountUnavailable')").bind(agent).fetch_one(&mut *tx).await.map_err(storage)?;
        if ready && waiting_for_count && contract.contract.requires_input_count() {
            let auxiliary = Self::owned_scopes_in(&mut tx, &world, None).await?;
            for account in &auxiliary {
                if Self::current_period_in(&mut tx, &account.id)
                    .await?
                    .window
                    .is_some_and(|window| !window.contains(now))
                {
                    return Err(Error::StaleBudgetSnapshot);
                }
            }
            match mederium_domain::budget::plan_verified_free_request(&auxiliary, false) {
                Ok(_) => {}
                Err(Error::BudgetInsufficient) => ready = false,
                Err(error) => return Err(error),
            }
        }
        let result = Budget {
            energy: activity.balance.energy(),
            ready,
            remaining: activity.balance.available()?,
            granted: activity.balance.granted(),
            consumed: activity.balance.consumed(),
            held: activity
                .balance
                .held()
                .checked_add(activity.balance.carried_holds())
                .ok_or(Error::Overflow)?,
            unknown: 0,
        };
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use crate as mederium_desktop;
    include!("../../tests/support/inference_fixture.rs");

    #[tokio::test]
    async fn native_counted_budget_checks_necessary_conditions_without_reserving() {
        let (store, owner, _, _) = crate::inference_binding::exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            panic!("fixture owner")
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        store.save_agent_dto(agent.clone()).await.unwrap();
        let before = freeze(&store).await;
        let budget = store.native_agent_budget(&agent.id, 100).await.unwrap();
        assert!(budget.ready);
        assert_eq!(budget.energy, 100);
        assert_eq!(freeze(&store).await, before);
        assert!(store.accounting_executions().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn memory_count_budget_wait_stays_unready_until_auxiliary_credit_returns() {
        use crate::memory::MemoryFailure;
        let (store, owner, _, auxiliary) = crate::inference_binding::exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        store.save_agent_dto(agent.clone()).await.unwrap();
        let (job, _) = crate::memory::native::prepare_test_job(&store, &agent.id).await;
        store
            .mark_memory_job_failure(
                &job.id,
                job.generation,
                MemoryFailure::InputCountUnavailable,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE budget_accounts SET consumed=grant_total WHERE id=?")
            .bind(&auxiliary)
            .execute(&store.pool)
            .await
            .unwrap();
        let before = freeze(&store).await;
        let waiting = store.native_agent_budget(&agent.id, 100).await.unwrap();
        assert!(waiting.energy > 0);
        assert!(
            !waiting.ready,
            "an auxiliary budget wait must not immediately redispatch"
        );
        assert_eq!(freeze(&store).await, before);
        sqlx::query("UPDATE budget_accounts SET grant_total=grant_total+1 WHERE id=?")
            .bind(&auxiliary)
            .execute(&store.pool)
            .await
            .unwrap();
        assert!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .ready
        );
        assert!(store.accounting_executions().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn last_auxiliary_count_does_not_disable_an_already_counted_generation() {
        let (store, owner, route, auxiliary) = crate::inference_binding::exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        store.save_agent_dto(agent.clone()).await.unwrap();
        let (_, request) = crate::memory::native::prepare_test_job(&store, &agent.id).await;
        sqlx::query("UPDATE budget_accounts SET grant_total=1,base_capacity=1,revision=revision+1 WHERE id=?").bind(&auxiliary).execute(&store.pool).await.unwrap();
        let owner = InferenceOwner::Agent {
            agent_id: agent.id.clone(),
            turn_id: None,
        };
        let count = store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
        let count_id = count.prepared().execution_id().to_owned();
        store
            .reserve_prepared_inference(count.prepared(), 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(count.prepared(), 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&count_id, &route, 100)
            .await
            .unwrap();
        let evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":37}"#,
        )
        .unwrap();
        let draft = store
            .complete_input_count(count, claim, 200, evidence, 100)
            .await
            .unwrap();
        assert_eq!(store.balance(&auxiliary).await.unwrap(), (1, 1, 0));
        assert!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .ready
        );
        let prepared = store.prepare_counted_inference(draft, 100).await.unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        assert_eq!(store.balance(&auxiliary).await.unwrap(), (1, 1, 0));
    }

    #[tokio::test]
    async fn native_energy_and_admission_follow_real_activity_and_global_holds() {
        let (store, _, profile, _, _, route, _) = binding_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile);
        store.save_agent_dto(agent.clone()).await.unwrap();
        let mut request = test_request();
        request.purpose = Purpose::Decision;
        store
            .set_member("test-native-join", &agent.id, true, 0)
            .await
            .unwrap();
        store
            .save_lifecycle(mederium_domain::turn::Lifecycle::Running, true)
            .await
            .unwrap();
        let turn_id = uuid::Uuid::new_v4().to_string();
        store
            .begin_simulation_turn(
                &turn_id,
                &mederium_engine::turn::TurnSnapshot {
                    world: "架空の庭".into(),
                    place: "場所".into(),
                    agents: vec![mederium_engine::turn::AgentInput {
                        current_activity: None,
                        id: agent.id.clone(),
                        name: agent.name.clone(),
                        soul: agent.markdown.clone(),
                        energy: 100,
                        can_decide: true,
                        can_speak: true,
                        experiences: vec![],
                    }],
                },
            )
            .await
            .unwrap();
        let owner = InferenceOwner::Agent {
            agent_id: agent.id.clone(),
            turn_id: Some(turn_id),
        };
        let prepared = store
            .prepare_approved_inference(&request, &owner, 100)
            .await
            .unwrap();
        assert!(matches!(
            store
                .prepare_approved_inference(
                    &request,
                    &InferenceOwner::Agent {
                        agent_id: agent.id.clone(),
                        turn_id: Some(uuid::Uuid::new_v4().to_string())
                    },
                    100
                )
                .await,
            Err(Error::GateClosed)
        ));
        assert_eq!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .energy,
            100
        );
        assert!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .ready
        );
        // A native reservation lowers activity energy and also holds all globals.
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        assert_eq!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .energy,
            90
        );
        assert_eq!(freeze(&store).await.len(), 5);
        let response=crate::response_contract::parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        for _ in 0..2 {
            request.execution_id = uuid::Uuid::new_v4().to_string();
            let prepared = store
                .prepare_approved_inference(&request, &owner, 100)
                .await
                .unwrap();
            store
                .reserve_prepared_inference(&prepared, 100)
                .await
                .unwrap();
            store
                .record_bound_send_intent(&prepared, 100)
                .await
                .unwrap();
            let claim = store
                .claim_bound_dispatch(&request.execution_id, &route, 100)
                .await
                .unwrap();
            store
                .record_native_response(&claim, 200, &response)
                .await
                .unwrap();
        }
        let budget = store.native_agent_budget(&agent.id, 100).await.unwrap();
        assert_eq!(budget.energy, 70);
        assert!(!budget.ready);
        assert_eq!(store.balance(IDS[0]).await.unwrap(), (10, 3, 0));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 9, 0));
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Windows read-only route/notifications and localhost scripted turn; no real LLM"]
    async fn windows_native_turn_uses_real_scopes_and_publishes_a_scripted_utterance() {
        for pause_at in [None, Some(0), Some(1)] {
            native_turn_case(pause_at, false, 1).await;
        }
        native_turn_case(None, true, 1).await;
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Windows read-only route/notifications and localhost three-resident turn; no real LLM"]
    async fn windows_native_three_residents_keep_private_souls_and_share_four_constraints() {
        native_turn_case(None, false, 3).await;
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Windows native player start against localhost fixture only; no real LLM"]
    async fn windows_native_player_start_selects_real_mode_and_preserves_control_replay() {
        native_turn_case_with_player(Some(1), false, 1, true).await;
    }
    #[cfg(windows)]
    async fn native_turn_case(pause_at: Option<usize>, blocked_context: bool, residents: usize) {
        native_turn_case_with_player(pause_at, blocked_context, residents, false).await;
    }
    #[cfg(windows)]
    async fn native_turn_case_with_player(
        pause_at: Option<usize>,
        blocked_context: bool,
        residents: usize,
        player: bool,
    ) {
        use super::*;
        use crate::network_observation::{observe_route, NativeNetworkSource, OsAddressResolver};
        use std::time::Duration;
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        struct Clock;
        impl mederium_engine::Clock for Clock {
            fn monotonic_millis(&self) -> u64 {
                0
            }
            fn accounting_utc_seconds(&self) -> Result<i64, Error> {
                Ok(1)
            }
        }
        struct Random;
        impl mederium_engine::RandomSource for Random {
            fn next_u64(&mut self) -> Result<u64, Error> {
                Ok(u64::MAX)
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut draft = crate::catalog::sample_draft();
        for (index, agent) in draft.agents.iter_mut().enumerate() {
            agent.markdown = if blocked_context {
                "fictional garden ".repeat(500)
            } else {
                format!("private-soul-marker-{index}")
            };
        }
        let store = populate_with_definitions(
            SqliteStore::memory().await.unwrap(),
            BudgetUnit::Requests,
            draft,
        )
        .await;
        let (store, world, profile, _, mut setting, _, _) = binding_fixture_with_store(store).await;
        let mut profile_setting = store.catalog().await.unwrap().profiles.remove(0);
        profile_setting.max_output = 512;
        if blocked_context {
            profile_setting.context_limit = 800;
        }
        store.save_profile(profile_setting).await.unwrap();
        setting.profile_revision = 2;
        let mut agents = store.catalog().await.unwrap().agents;
        agents.truncate(residents);
        let mut accounts = vec![IDS[0].to_owned()];
        for (index, agent) in agents.iter_mut().enumerate() {
            agent.model_profile_id = Some(profile.clone());
            store.save_agent_dto(agent.clone()).await.unwrap();
            store
                .set_member(&format!("native-join-{index}"), &agent.id, true, 0)
                .await
                .unwrap();
            if index > 0 {
                let account = uuid::Uuid::new_v4().to_string();
                store
                    .create_budget_account(
                        &BudgetDefinition {
                            id: account.clone(),
                            owner_kind: BudgetOwnerKind::Agent,
                            world_id: Some(world.clone()),
                            agent_id: Some(agent.id.clone()),
                            timezone: "UTC".into(),
                            spec: BudgetAccountSpec {
                                scope: BudgetScope::Activity,
                                unit: BudgetUnit::Requests,
                                capacity: 10,
                                refill: RefillKind::Manual,
                            },
                        },
                        100,
                    )
                    .await
                    .unwrap();
                accounts.push(account);
            }
        }
        let mut connection = store.catalog().await.unwrap().connections.remove(0);
        connection.url = format!("http://127.0.0.1:{}/v1", address.port());
        store.save_connection(connection.clone()).await.unwrap();
        setting.connection_revision = 2;
        setting.spec.capabilities.expires_at_ms = 10_000;
        setting.spec.estimation.evidence.expires_at_ms = 10_000;
        let price = if residents > 1 { 1 } else { 3 };
        if let PricingDto::FixedRequest {
            evidence,
            money_per_request,
        } = &mut setting.spec.pricing
        {
            evidence.expires_at_ms = 10_000;
            *money_per_request = format!("0.00000000{price}");
        }
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 0)
            .await
            .unwrap();
        let route = observe_route(
            &OsAddressResolver,
            &NativeNetworkSource,
            &connection.url,
            None,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        let consents = RouteConsentService::new();
        let review = consents
            .review(&store, &connection.id, 2, &route, 0)
            .await
            .unwrap();
        consents
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();
        if !player {
            store
                .set_inference_mode("native-mode", 0, InferenceMode::Native)
                .await
                .unwrap();
        }
        let driver = Arc::new(
            Driver::new(store, Box::new(Clock), Box::new(Random))
                .await
                .unwrap(),
        );
        let peer_driver = driver.clone();
        let expected_requests = if blocked_context {
            0
        } else if pause_at == Some(0) {
            1
        } else {
            residents + 1
        };
        let server = tokio::spawn(async move {
            let mut decision_names = std::collections::BTreeSet::new();
            for index in 0..expected_requests {
                let text = if index < residents {
                    r#"{"wantsToSpeak":true,"speakingDesire":100,"reason":"fictional","currentActivity":null}"#
                } else {
                    "青い鳥が庭を歩いているね。"
                };
                let (mut stream, _) =
                    tokio::time::timeout(Duration::from_secs(5), listener.accept())
                        .await
                        .unwrap()
                        .unwrap();
                let mut input = Vec::new();
                loop {
                    let mut chunk = [0; 8192];
                    let read =
                        tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk))
                            .await
                            .unwrap()
                            .unwrap();
                    assert!(read > 0);
                    input.extend_from_slice(&chunk[..read]);
                    assert!(input.len() < 65536);
                    if let Some(end) = input.windows(4).position(|p| p == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&input[..end]).to_ascii_lowercase();
                        let length: usize = headers
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length:"))
                            .unwrap()
                            .trim()
                            .parse()
                            .unwrap();
                        if input.len() >= end + 4 + length {
                            let body: serde_json::Value =
                                serde_json::from_slice(&input[end + 4..end + 4 + length]).unwrap();
                            assert_eq!(body["model"], "fixture");
                            assert_eq!(body["max_tokens"], 512);
                            let payload = body["messages"][1]["content"].as_str().unwrap();
                            assert!(!payload.contains("agent_id"));
                            if residents > 1 {
                                let data: serde_json::Value =
                                    serde_json::from_str(payload).unwrap();
                                let own_soul = data["data"]["soul"].as_str().unwrap();
                                assert_eq!(
                                    (0..residents)
                                        .filter(|n| payload
                                            .contains(&format!("private-soul-marker-{n}")))
                                        .count(),
                                    1
                                );
                                assert!(own_soul.starts_with("private-soul-marker-"));
                                assert_eq!(
                                    data["data"]["participants"].as_array().unwrap().len(),
                                    residents
                                );
                                if index < residents {
                                    assert!(decision_names
                                        .insert(data["data"]["name"].as_str().unwrap().to_owned()));
                                } else {
                                    assert_eq!(decision_names.len(), residents);
                                }
                            }
                            break;
                        }
                    }
                }
                if pause_at == Some(index) {
                    peer_driver
                        .control("pause-sent", Control::Pause)
                        .await
                        .unwrap();
                }
                let body=serde_json::json!({"choices":[{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}).to_string();
                stream
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
                if pause_at == Some(0) {
                    break;
                }
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(150), listener.accept())
                    .await
                    .is_err()
            );
        });
        let action = if blocked_context {
            driver.state.lock().await.continuous_verified = true;
            Control::Start
        } else {
            Control::Step
        };
        if player {
            driver.state.lock().await.continuous_verified = true;
            assert!(driver
                .snapshot_for_play(true)
                .await
                .unwrap()
                .allowed_controls
                .contains(&Control::Start));
            assert!(!driver
                .snapshot_for_play(false)
                .await
                .unwrap()
                .allowed_controls
                .contains(&Control::Start));
            driver
                .control_play("native-player-start", Control::Start, true)
                .await
                .unwrap();
            driver
                .control_play("native-player-start", Control::Start, true)
                .await
                .unwrap();
        } else {
            driver.control("native-step", action).await.unwrap();
        }
        assert!(
            tokio::time::timeout(Duration::from_secs(15), driver.run_one_native())
                .await
                .unwrap()
                .unwrap()
        );
        let snapshot = driver.snapshot().await.unwrap();
        assert_eq!(snapshot.lifecycle, "Paused");
        assert!(!snapshot.run_intent);
        assert_eq!(
            snapshot
                .timeline
                .iter()
                .any(|e| e.kind == "UtterancePublished" && e.text == "青い鳥が庭を歩いているね。"),
            !blocked_context && pause_at != Some(0)
        );
        let state = driver.state.lock().await;
        let executions = expected_requests as i64;
        let mut total_activity = 0;
        for account in &accounts {
            let (grant, consumed, held) = state.store.balance(account).await.unwrap();
            assert_eq!((grant, held), (10, 0));
            if residents > 1 {
                assert!((1..=2).contains(&consumed));
            }
            total_activity += consumed;
        }
        assert_eq!(total_activity, executions);
        for id in &IDS[1..] {
            assert_eq!(
                state.store.balance(id).await.unwrap(),
                (10, price * executions, 0)
            );
        }
        for agent in &agents {
            assert_eq!(
                state.store.mock_budget(&agent.id).await.unwrap().consumed,
                0
            );
        }
        drop(state);
        server.await.unwrap();
        if blocked_context {
            assert_eq!(
                snapshot.pause_reason,
                Some(super::super::PauseReason::MemoryReviewRequired)
            );
            assert!(snapshot
                .memory_statuses
                .iter()
                .any(|s| s.failure.as_deref() == Some("MemoryConfigurationBlocked")));
            assert!(!snapshot
                .timeline
                .iter()
                .any(|e| e.kind == "SilenceRecorded"));
        }
        if pause_at.is_none() && !blocked_context {
            driver.control("network-step", Control::Step).await.unwrap();
            let changed = Arc::new(PermitSignal::new());
            changed.activate();
            let old_network = changed.permit();
            driver
                .state
                .lock()
                .await
                .native_session
                .as_mut()
                .unwrap()
                .network = changed.permit();
            changed.close();
            let snapshot = driver.snapshot().await.unwrap();
            assert_eq!(
                snapshot.pause_reason,
                Some(super::super::PauseReason::NetworkChanged)
            );
            assert_eq!(snapshot.lifecycle, "Paused");
            assert!(!snapshot.run_intent);
            assert!(!driver.run_one_native().await.unwrap());
            driver.control("network-step", Control::Step).await.unwrap();
            assert!(!driver.snapshot().await.unwrap().run_intent);
            let old_flight = driver.flight_signal.permit();
            driver.notify_power(PowerEvent::Suspend);
            driver.notify_power(PowerEvent::Resume);
            assert!(!old_flight.is_current());
            assert_eq!(driver.snapshot().await.unwrap().lifecycle, "Paused");
            driver
                .control("new-native-step", Control::Step)
                .await
                .unwrap();
            assert!(!old_network.is_current());
            assert!(!old_flight.is_current());
            driver
                .control("stop-before-http", Control::Stop)
                .await
                .unwrap();
        }
    }
}
