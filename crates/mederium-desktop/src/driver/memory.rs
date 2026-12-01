//! Private memory maintenance before participation draws; no renderer payloads.
use super::*;
use crate::memory::{
    self as domain_memory, MemoryBackend, MemoryFailure, MemoryJob, MemoryJobOptions,
    MemoryMeasured, MemoryRunOutcome, MemoryWorkError,
};
use unicode_segmentation::UnicodeSegmentation;

fn grapheme_cut(text: &str, start: usize, end: usize) -> Option<usize> {
    text.get(start..end)?;
    let middle = start + (end - start) / 2;
    text.grapheme_indices(true)
        .map(|(index, _)| index)
        .filter(|index| *index > start && *index < end)
        .min_by_key(|index| index.abs_diff(middle))
}

struct MemoryFence {
    stamp: LifecycleStamp,
    admission: SignalPermit,
    flight: Option<SignalPermit>,
    network: Option<SignalPermit>,
}
impl DispatchPermit for MemoryFence {
    fn is_current(&self) -> bool {
        self.stamp.is_current()
            && self.admission.is_current()
            && self
                .flight
                .as_ref()
                .is_none_or(|flight| flight.is_current())
            && self.network.as_ref().is_none_or(|n| n.is_current())
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.admission.register_waker(waker);
        if let Some(flight) = &self.flight {
            flight.register_waker(waker);
        }
        if let Some(network) = &self.network {
            network.register_waker(waker);
        }
    }
    fn clear_waker(&self) {
        self.admission.clear_waker();
        if let Some(flight) = &self.flight {
            flight.clear_waker();
        }
        if let Some(network) = &self.network {
            network.clear_waker();
        }
    }
}
struct Adapter<'a, 'b, G> {
    driver: &'a Arc<Driver>,
    store: SqliteStore,
    backend: &'a mut live::RunBackend<'b, G>,
    turn: &'a str,
    fence: MemoryFence,
}
fn work_failure(error: Error) -> MemoryWorkError {
    match error {
        Error::Storage | Error::InvariantViolation | Error::Overflow => {
            MemoryWorkError::Infrastructure(error)
        }
        Error::BudgetInsufficient => MemoryWorkError::Blocked(MemoryFailure::BudgetWaiting),
        Error::AlreadySent => MemoryWorkError::Blocked(MemoryFailure::ResultMissing),
        Error::InvalidInput => MemoryWorkError::Blocked(MemoryFailure::ConfigurationBlocked),
        _ => MemoryWorkError::Blocked(MemoryFailure::Interrupted),
    }
}
#[cfg(windows)]
fn gateway_failure(error: crate::native_gateway::GatewayFailure) -> MemoryWorkError {
    use crate::native_gateway::GatewayFailure;
    match error {
        GatewayFailure::Admission(error) => work_failure(error),
        // A dispatched counter's invalid/unavailable response is technical.
        // Only pre-admission auxiliary budget exhaustion is a budget wait.
        GatewayFailure::InputCountUnavailable => {
            MemoryWorkError::Blocked(MemoryFailure::ProviderFailed)
        }
        GatewayFailure::Result(_) => MemoryWorkError::Blocked(MemoryFailure::ProviderFailed),
        GatewayFailure::Transport(crate::transport::TransportFailure::ProgressPersistence) => {
            MemoryWorkError::Infrastructure(Error::Storage)
        }
        _ => MemoryWorkError::Blocked(MemoryFailure::Interrupted),
    }
}
impl<G: LlmGateway> Adapter<'_, '_, G> {
    fn now(&self) -> Result<i64, Error> {
        self.driver
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)
    }
    async fn count(
        &self,
        job: &MemoryJob,
        mut request: Request,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        if !self.fence.is_current() {
            return Err(work_failure(Error::GateClosed));
        }
        #[cfg(not(windows))]
        {
            let _ = (job, request, text);
            Err(work_failure(Error::GateClosed))
        }
        #[cfg(windows)]
        {
            if let Some(cached) = self
                .store
                .begin_memory_measurement(&job.id, &mut request, text)
                .await
                .map_err(work_failure)?
            {
                return Ok(cached);
            }
            // A serialized body bound is a wire/resource limit, not a token
            // estimate. Check before creating any HTTP reservation or intent.
            let profile = self
                .store
                .load_validated_model_contract(
                    job.context.profile_id.as_deref().ok_or(Error::GateClosed)?,
                    self.now()?,
                )
                .await?;
            crate::responses_payload::ResponsesPayload::new(
                &profile.contract.profile().model_id,
                crate::inference_binding::prompt(&Purpose::Summary).1,
                &request.input,
                1,
            )
            .map_err(|_| MemoryWorkError::InputTooLarge)?;
            let owner = crate::inference_binding::InferenceOwner::Agent {
                agent_id: job.agent_id.clone(),
                turn_id: Some(self.turn.into()),
            };
            let prepared = self
                .store
                .prepare_approved_input_count(&request, &owner, self.now()?)
                .await
                .map_err(|e| {
                    if e == Error::BudgetInsufficient {
                        MemoryWorkError::Blocked(MemoryFailure::InputCountUnavailable)
                    } else {
                        work_failure(e)
                    }
                })?;
            let now = || self.now();
            let gateway = crate::native_gateway::NativeGateway::new(
                &self.store,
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
            let draft = gateway
                .count_input(prepared, &self.fence, &self.fence, cancel)
                .await
                .map_err(|error| match error {
                    crate::native_gateway::GatewayFailure::Admission(Error::BudgetInsufficient) => {
                        MemoryWorkError::Blocked(MemoryFailure::InputCountUnavailable)
                    }
                    error => gateway_failure(error),
                })?;
            self.store
                .complete_memory_measurement(&job.id, &request, text, draft)
                .await
                .map_err(work_failure)
        }
    }
}
impl<G: LlmGateway> MemoryBackend for Adapter<'_, '_, G> {
    fn preferred_cut(&self, source: &str, start: usize, end: usize) -> Option<usize> {
        grapheme_cut(source, start, end)
    }
    fn is_current(&self) -> bool {
        self.fence.is_current()
    }
    async fn measure(
        &mut self,
        job: &MemoryJob,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        if !self.backend.is_native() {
            return Ok(MemoryMeasured::mock(text));
        }
        let request = domain_memory::native::meter_request(text);
        if job.options().measurement_method == "OpenAIExactInputTokens" {
            let measured = self.count(job, request, text).await?;
            let baseline = self
                .count(job, domain_memory::native::meter_request(""), "")
                .await?;
            measured.without_frame(baseline).map_err(Into::into)
        } else {
            let measured = domain_memory::native::modeled_measure(
                &self.store,
                job,
                &request,
                text,
                self.now()?,
            )
            .await?;
            let baseline = domain_memory::native::modeled_measure(
                &self.store,
                job,
                &domain_memory::native::meter_request(""),
                "",
                self.now()?,
            )
            .await?;
            measured.without_frame(baseline).map_err(Into::into)
        }
    }
    async fn fits(&mut self, job: &MemoryJob, request: &Request) -> Result<bool, MemoryWorkError> {
        if !self.backend.is_native() {
            return Ok(request.input.chars().count() + request.max_output as usize
                <= job.options().context_limit as usize);
        }
        let probe = Request {
            execution_id: uuid::Uuid::new_v4().to_string(),
            purpose: Purpose::Summary,
            input: request.input.clone(),
            max_output: 1,
        };
        let measured = if job.options().measurement_method == "OpenAIExactInputTokens" {
            self.count(job, probe, &request.input).await?
        } else {
            domain_memory::native::modeled_measure(
                &self.store,
                job,
                &probe,
                &request.input,
                self.now()?,
            )
            .await?
        };
        Ok(measured
            .tokens()
            .checked_add(u64::from(request.max_output))
            .is_some_and(|sum| sum <= u64::from(job.options().context_limit)))
    }
    async fn generate(
        &mut self,
        job: &MemoryJob,
        request: &Request,
    ) -> Result<String, MemoryWorkError> {
        if !self.fence.is_current() {
            return Err(work_failure(Error::GateClosed));
        }
        match self.backend {
            live::RunBackend::Mock(gateway) => {
                let handle = ActorStore {
                    driver: self.driver.clone(),
                    turn_id: self.turn.into(),
                };
                match gateway::execute(
                    &handle,
                    *gateway,
                    request,
                    &[(format!("mock:{}", job.agent_id), 1)],
                )
                .await
                {
                    Ok(response) => {
                        handle
                            .result_status(
                                &request.execution_id,
                                &response.text,
                                !response.text.trim().is_empty(),
                            )
                            .await?;
                        Ok(response.text)
                    }
                    Err(error) => {
                        handle.interrupt(&request.execution_id).await?;
                        Err(work_failure(error))
                    }
                }
            }
            live::RunBackend::Native { .. } => {
                #[cfg(not(windows))]
                {
                    Err(work_failure(Error::GateClosed))
                }
                #[cfg(windows)]
                {
                    let owner = crate::inference_binding::InferenceOwner::Agent {
                        agent_id: job.agent_id.clone(),
                        turn_id: Some(self.turn.into()),
                    };
                    let now = || self.now();
                    let gateway = crate::native_gateway::NativeGateway::new(
                        &self.store,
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
                    let prepared = gateway
                        .prepare_with_count(
                            request,
                            &owner,
                            &self.fence,
                            &self.fence,
                            cancel.clone(),
                        )
                        .await
                        .map_err(gateway_failure)?;
                    gateway
                        .execute_with_flight_permit(prepared, &self.fence, &self.fence, cancel)
                        .await
                        .map_err(gateway_failure)
                }
            }
        }
    }
}

impl Driver {
    pub(super) async fn reload_memory_inputs(
        &self,
        snapshot: &mut TurnSnapshot,
        blocked: &std::collections::BTreeSet<String>,
    ) -> Result<(), Error> {
        crate::profile::measure(
            crate::profile::Operation::MemoryRead,
            crate::profile::Ids::default(),
            async {
                let state = self.state.lock().await;
                for agent in &mut snapshot.agents {
                    let budget = self.budget_for_agent(&state.store, &agent.id).await?;
                    agent.energy = budget.energy;
                    agent.can_decide = budget.ready && !blocked.contains(&agent.id);
                    agent.experiences.clear();
                    if agent.can_decide {
                        let memory = state.store.active_memory(&agent.id).await?;
                        agent.experiences = memory.experiences;
                        if !memory.summary.is_empty() {
                            agent.experiences.insert(
                                0,
                                mederium_engine::turn::Experience::MemorySummary(memory.summary),
                            );
                        }
                    }
                }
                Ok(())
            },
        )
        .await
    }
    pub(super) async fn maintain_memory<G: LlmGateway>(
        self: &Arc<Self>,
        turn: &str,
        agent: &str,
        backend: &mut live::RunBackend<'_, G>,
        token_pressure: bool,
    ) -> Result<Option<MemoryFailure>, Error> {
        crate::profile::measure(crate::profile::Operation::MemorySelect, crate::profile::Ids::agent(agent), async {
        let (store, fence) = {
            let mut state = self.state.lock().await;
            self.observe_power(&mut state).await?;
            self.observe_native_network(&mut state).await?;
            if !self.authorized()
                || !state.scheduler.may_dispatch()
                || !state.active.as_ref().is_some_and(|a| a.id == turn)
            {
                return Err(Error::GateClosed);
            }
            (
                SqliteStore {
                    pool: state.store.pool.clone(),
                },
                MemoryFence {
                    stamp: LifecycleStamp {
                        source: self.power.subscribe(),
                        epoch: self.power.borrow().epoch,
                    },
                    admission: self.dispatch_signal.permit(),
                    flight: if backend.is_native() {
                        Some(self.flight_signal.permit())
                    } else {
                        None
                    },
                    network: if backend.is_native() {
                        Some(
                            state
                                .native_session
                                .as_ref()
                                .ok_or(Error::GateClosed)?
                                .network
                                .clone(),
                        )
                    } else {
                        None
                    },
                },
            )
        };
        let mut adapter = Adapter {
            driver: self,
            store,
            backend,
            turn,
            fence,
        };
        for _ in 0..128 {
            if !adapter.fence.is_current() {
                return Err(Error::GateClosed);
            }
            let existing:Option<String>=sqlx::query_scalar("SELECT id FROM memory_jobs WHERE agent_id=? AND status NOT IN ('Committed','Superseded')").bind(agent).fetch_optional(&adapter.store.pool).await.map_err(storage)?;
            let job_id = if let Some(id) = existing {
                id
            } else {
                if !token_pressure {
                    let (turns, maximum, percent):(i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=a.id AND t.outcome IS NOT NULL AND t.number>COALESCE((SELECT compacted_through FROM memory_heads WHERE agent_id=a.id),0)),json_extract(w.data,'$.memoryTurns'),json_extract(w.data,'$.compressionPercent') FROM agents a JOIN worlds w ON w.id=a.world_id WHERE a.id=?")
                        .bind(agent).fetch_one(&adapter.store.pool).await.map_err(storage)?;
                    if mederium_domain::memory::compression_turn_count(
                        u64::try_from(turns).map_err(|_| Error::Storage)?,
                        u32::try_from(maximum).map_err(|_| Error::Storage)?,
                        u8::try_from(percent).map_err(|_| Error::Storage)?,
                        false,
                    )? == 0
                    {
                        return Ok(None);
                    }
                }
                let mut options = MemoryJobOptions::mock(token_pressure);
                if adapter.backend.is_native() {
                    let profile_id: String =
                        sqlx::query_scalar("SELECT model_profile_id FROM agents WHERE id=?")
                            .bind(agent)
                            .fetch_optional(&adapter.store.pool)
                            .await
                            .map_err(storage)?
                            .ok_or(Error::GateClosed)?;
                    let loaded = match adapter
                        .store
                        .load_validated_model_contract(&profile_id, adapter.now()?)
                        .await
                    {
                        Ok(value) => value,
                        Err(Error::Storage) => return Err(Error::Storage),
                        Err(_) => return Ok(Some(MemoryFailure::ConfigurationBlocked)),
                    };
                    options.mode = "Native".into();
                    options.measurement_method = loaded.contract.spec().estimation.policy.clone();
                    options.context_limit = loaded.contract.profile().context_limit;
                    options.output_limit = loaded.contract.profile().max_output;
                    options.target_tokens = options.output_limit;
                }
                let Some(job) = adapter
                    .store
                    .begin_memory_job(&uuid::Uuid::new_v4().to_string(), agent, &options)
                    .await?
                else {
                    return Ok(None);
                };
                job.id
            };
            if !self.stage(turn, agent, "記憶の整理中").await? {
                return Err(Error::GateClosed);
            }
            if !self.budget_for_agent(&adapter.store, agent).await?.ready {
                let (status, failure): (String, Option<String>) =
                    sqlx::query_as("SELECT status,failure FROM memory_jobs WHERE id=?")
                        .bind(&job_id)
                        .fetch_one(&adapter.store.pool)
                        .await
                        .map_err(storage)?;
                if matches!(status.as_str(), "Preparing" | "Running" | "BudgetWaiting")
                    && (failure.is_none()
                        || matches!(
                            failure.as_deref(),
                            Some("MemoryBudgetWaiting" | "MemoryInputCountUnavailable")
                        ))
                {
                    let candidate:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_steps s JOIN memory_candidates c ON c.execution_id=s.selected_execution_id WHERE s.job_id=? AND s.status='Prepared')").bind(&job_id).fetch_one(&adapter.store.pool).await.map_err(storage)?;
                    let frontier = adapter.store.memory_frontier(&job_id).await?;
                    if !candidate && !(frontier.nodes.len() == 1 && frontier.nodes[0].ready) {
                        let job = adapter.store.memory_job(&job_id).await?;
                        let reason = if failure.as_deref() == Some("MemoryInputCountUnavailable") {
                            MemoryFailure::InputCountUnavailable
                        } else {
                            MemoryFailure::BudgetWaiting
                        };
                        adapter
                            .store
                            .mark_memory_job_failure(&job_id, job.generation, reason)
                            .await?;
                        return Ok(Some(reason));
                    }
                }
            }
            let store = SqliteStore {
                pool: adapter.store.pool.clone(),
            };
            match domain_memory::run_memory_job(&store, &mut adapter, &job_id).await {
                Ok(MemoryRunOutcome::Committed) => {
                    if token_pressure {
                        return Ok(None);
                    }
                }
                Ok(MemoryRunOutcome::Blocked(failure)) => return Ok(Some(failure)),
                Err(Error::Conflict) => return Ok(Some(MemoryFailure::ConfigurationBlocked)),
                Err(error) => return Err(error),
            }
        }
        Ok(Some(MemoryFailure::LimitReached))
    }).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_refinement_prefers_complete_graphemes_and_leaves_giant_clusters_to_scalar_fallback() {
        let text = "前👨‍👩‍👧‍👦e\u{301}後";
        let cut = grapheme_cut(text, 0, text.len()).unwrap();
        assert!(text.grapheme_indices(true).any(|(index, _)| index == cut));
        let family = "👨‍👩‍👧‍👦";
        assert!(grapheme_cut(family, 0, family.len()).is_none());
        let fragment = mederium_domain::memory::Fragment {
            start: 0,
            end: family.len(),
        };
        let [first, second] = mederium_domain::memory::split_range(family, fragment, None).unwrap();
        assert_eq!(first.end, second.start);
        assert_eq!(second.end, family.len());
    }
}
