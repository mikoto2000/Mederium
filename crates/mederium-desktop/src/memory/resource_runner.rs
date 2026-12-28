//! Native Memory execution. Finite planner workers yield count requests and
//! generation proposals; one coordinator funds a whole wave before any send.
#[cfg(all(
    windows,
    any(feature = "app-shell", feature = "local-evaluation-cli", test)
))]
use super::resource::EvaluationCapacityRetry;
use super::{
    resource::PreparedMemoryWaveDraft, MemoryAttempt, MemoryBackend, MemoryCountPreparation,
    MemoryFailure, MemoryJob, MemoryMeasured, MemoryRunOutcome, MemoryWorkError,
};
use crate::{
    dispatch_permit::{DispatchPermit, SignalPermit},
    generation2::Generation2Store,
    network_observation::{AddressResolver, NetworkSource},
    resource_binding::NativeResourceDraft,
    resource_gateway::{ResourceGateway, ResourceGatewayFailure},
    resource_ledger::{CountedResourceInput, ResourceClockSession},
};
use mederium_domain::{budget::ClockReading, Error};
use mederium_engine::inference::Request;
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tokio::sync::{mpsc, oneshot, watch};
#[derive(Debug)]
pub enum ResourceMemoryBatchOutcome {
    Committed,
    EnergyDelayed { jobs: Vec<String> },
    Dormant,
    Blocked(MemoryFailure),
    EnergyRequestExceedsCapacity { agent_id: String },
}
#[allow(async_fn_in_trait)]
pub(crate) trait MemoryNetwork {
    fn clock(&self) -> &ResourceClockSession;
    async fn refresh(&mut self) -> Result<(), MemoryWorkError> {
        Ok(())
    }
    fn utc(&self) -> i64;
    async fn count(
        &mut self,
        draft: &NativeResourceDraft,
    ) -> Result<CountedResourceInput, MemoryWorkError>;
    async fn generate(
        &mut self,
        attempt: &super::ResourceMemoryWaveAttempt,
    ) -> Result<String, MemoryWorkError>;
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    fn evaluation_retries(&self) -> bool {
        false
    }

    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    async fn wait_for_capacity_retry(
        &mut self,
        _store: &Generation2Store,
        _previous: &MemoryAttempt,
    ) -> Result<EvaluationCapacityRetry, Error> {
        Err(Error::GateClosed)
    }

    async fn generate_for_step(
        &mut self,
        _: &Generation2Store,
        attempt: &super::ResourceMemoryWaveAttempt,
        lease: MemoryAttempt,
    ) -> (MemoryAttempt, Result<String, MemoryWorkError>) {
        (lease, self.generate(attempt).await)
    }
}
fn preparation(error: Error) -> MemoryWorkError {
    match error {
        Error::AlreadySent => MemoryWorkError::Blocked(MemoryFailure::InputCountUnavailable),
        Error::BudgetInsufficient => MemoryWorkError::Blocked(MemoryFailure::BudgetWaiting),
        Error::AccountingReviewRequired => MemoryWorkError::Blocked(MemoryFailure::ResultMissing),
        Error::InvalidInput | Error::RequestBodyTooLarge | Error::ModelContextExceeded => {
            MemoryWorkError::InputTooLarge
        }
        _ => MemoryWorkError::Infrastructure(error),
    }
}
fn network_error(error: ResourceGatewayFailure) -> MemoryWorkError {
    match error {
        ResourceGatewayFailure::Admission(error) => preparation(error),
        ResourceGatewayFailure::Invalidated => MemoryWorkError::Infrastructure(Error::GateClosed),
        ResourceGatewayFailure::Transport(_) => {
            MemoryWorkError::Blocked(MemoryFailure::ProviderFailed)
        }
        ResourceGatewayFailure::Result(
            crate::response_contract::ResultFailure::ContextLengthExceeded,
        ) => MemoryWorkError::Blocked(MemoryFailure::ProviderContextExceeded),
        ResourceGatewayFailure::Result(_) => {
            MemoryWorkError::Blocked(MemoryFailure::SummaryValidationFailed)
        }
    }
}
struct NativeNetwork<'a, 'g, R, N, C, F> {
    gateway: &'a ResourceGateway<'g, R, N, C>,
    flight: &'a F,
    clock: &'a mut ResourceClockSession,
    cancel: watch::Receiver<bool>,
}
impl<
        R: AddressResolver,
        N: NetworkSource,
        C: Fn() -> Result<ClockReading, Error>,
        F: DispatchPermit,
    > MemoryNetwork for NativeNetwork<'_, '_, R, N, C, F>
{
    async fn refresh(&mut self) -> Result<(), MemoryWorkError> {
        self.gateway
            .refresh(self.clock)
            .await
            .map(|_| ())
            .map_err(network_error)
    }
    fn clock(&self) -> &ResourceClockSession {
        self.clock
    }
    fn utc(&self) -> i64 {
        self.clock
            .observed_reading()
            .map(|r| r.utc_ms)
            .unwrap_or(i64::MIN)
    }
    async fn count(
        &mut self,
        draft: &NativeResourceDraft,
    ) -> Result<CountedResourceInput, MemoryWorkError> {
        if draft.recovery_binding().is_some() {
            self.gateway
                .count_memory_recovery(draft, self.flight, self.clock, self.cancel.clone())
                .await
                .map_err(network_error)
        } else {
            self.gateway
                .count(draft, self.flight, self.clock, self.cancel.clone())
                .await
                .map_err(network_error)
        }
    }
    async fn generate(
        &mut self,
        attempt: &super::ResourceMemoryWaveAttempt,
    ) -> Result<String, MemoryWorkError> {
        self.gateway
            .execute_summary(
                &attempt.draft,
                &attempt.reservation,
                self.flight,
                self.clock,
                self.cancel.clone(),
            )
            .await
            .map_err(network_error)
    }
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    fn evaluation_retries(&self) -> bool {
        self.gateway.selected_budget.is_some()
    }

    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    async fn wait_for_capacity_retry(
        &mut self,
        store: &Generation2Store,
        previous: &MemoryAttempt,
    ) -> Result<EvaluationCapacityRetry, Error> {
        use crate::local_evaluation::selected::{accounting, intake};
        let budget = self.gateway.selected_budget.ok_or(Error::GateClosed)?;
        let mut tx = store
            .resources()
            .pool
            .begin()
            .await
            .map_err(super::storage)?;
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM memory_capacity_retries WHERE job_id=?)",
        )
        .bind(&previous.job_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(super::storage)?;
        if used
            || accounting::retryable_attempt_in(&mut tx, previous.execution_id())
                .await?
                .as_deref()
                != Some(MemoryFailure::LongCapacityExceeded.code())
        {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(super::storage)?;

        let (root, ordinal) = intake::retry_position(store, previous.execution_id()).await?;
        let seconds = *intake::RETRY_DELAYS
            .get(usize::from(ordinal))
            .ok_or(Error::GateClosed)?;
        let elapsed_ms = budget
            .wait_before_retry(tokio::time::Instant::now(), seconds, &self.cancel)
            .await?;
        if !self.flight.is_current() {
            return Err(Error::TurnInterrupted);
        }
        budget.revalidate().await?;
        Ok(EvaluationCapacityRetry {
            root,
            previous: previous.execution_id().to_owned(),
            ordinal: ordinal + 1,
            elapsed_ms,
        })
    }

    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    async fn generate_for_step(
        &mut self,
        store: &Generation2Store,
        original: &super::ResourceMemoryWaveAttempt,
        mut lease: MemoryAttempt,
    ) -> (MemoryAttempt, Result<String, MemoryWorkError>) {
        use crate::local_evaluation::selected::{accounting, intake};
        let Some(budget) = self.gateway.selected_budget else {
            return (lease, self.generate(original).await);
        };
        let (root, ordinal) =
            match intake::retry_position(store, original.reservation.execution_id()).await {
                Ok(position) => position,
                Err(error) => return (lease, Err(error.into())),
            };
        let mut slots = intake::RETRY_DELAYS
            .into_iter()
            .enumerate()
            .skip(usize::from(ordinal));
        let mut current = None;
        loop {
            let attempt = current.as_ref().unwrap_or(original);
            let generated = self
                .gateway
                .execute_summary(
                    &attempt.draft,
                    &attempt.reservation,
                    self.flight,
                    self.clock,
                    self.cancel.clone(),
                )
                .await;
            let Err(failure) = generated else {
                return (lease, generated.map_err(network_error));
            };
            let confirmed = tokio::time::Instant::now();
            let Some((index, seconds)) = slots.next() else {
                return (lease, Err(network_error(failure)));
            };
            let retry = async {
                let previous = attempt.reservation.execution_id();
                if !matches!(
                    failure,
                    ResourceGatewayFailure::Result(_) | ResourceGatewayFailure::Transport(_)
                ) || !accounting::has_retryable_attempt(store, previous).await?
                {
                    return Err(network_error(failure));
                }
                let elapsed_ms = budget
                    .wait_before_retry(confirmed, seconds, &self.cancel)
                    .await?;
                if !attempt.draft.signal().is_current()
                    || !self.flight.is_current()
                    || *self.cancel.borrow()
                {
                    return Err(Error::TurnInterrupted.into());
                }
                budget.revalidate().await?;
                self.gateway
                    .refresh(self.clock)
                    .await
                    .map_err(network_error)?;
                store
                    .reserve_evaluation_memory_retry(
                        attempt,
                        &lease,
                        &intake::RetryLink {
                            root: &root,
                            previous,
                            ordinal: (index + 1) as u8,
                            wait_ms: seconds * 1000,
                            elapsed_ms,
                        },
                        self.clock,
                        self.utc(),
                    )
                    .await
                    .map_err(preparation)
            }
            .await;
            match retry {
                Ok((next_lease, next)) => {
                    lease = next_lease;
                    current = Some(next);
                }
                Err(error) => return (lease, Err(error)),
            }
        }
    }
}
/// The native actor owns the one clock/network port. Workers never hold a
/// transaction or application mutex across a count/generation HTTP wait.
#[allow(clippy::too_many_arguments)]
pub async fn run_resource_memory_jobs<
    R: AddressResolver,
    N: NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit + Clone + 'static,
>(
    store: &Arc<Generation2Store>,
    gateway: &ResourceGateway<'_, R, N, C>,
    jobs: &[String],
    signal: SignalPermit,
    flight: &F,
    clock: &mut ResourceClockSession,
    cancel: watch::Receiver<bool>,
) -> Result<ResourceMemoryBatchOutcome, Error> {
    let mut network = NativeNetwork {
        gateway,
        flight,
        clock,
        cancel: cancel.clone(),
    };
    run_with_network(store, &mut network, jobs, signal, flight, cancel).await
}
mod recovery;
#[cfg(test)]
use recovery::run_recovery_with_network;
pub use recovery::run_resource_memory_recovery;

type CountReply = Result<(Box<NativeResourceDraft>, CountedResourceInput), MemoryWorkError>;
struct Proposal {
    draft: Box<NativeResourceDraft>,
    lease: MemoryAttempt,
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    capacity_retry: Option<EvaluationCapacityRetry>,
    reply: oneshot::Sender<(MemoryAttempt, Result<String, MemoryWorkError>)>,
}
enum Event {
    Count {
        draft: Box<NativeResourceDraft>,
        reply: oneshot::Sender<CountReply>,
    },
    Generate {
        index: usize,
        proposal: Proposal,
    },
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    CapacityRetry {
        previous: MemoryAttempt,
        reply: oneshot::Sender<Result<EvaluationCapacityRetry, Error>>,
    },
}
struct QueuedBackend<F> {
    store: Arc<Generation2Store>,
    flight: Arc<F>,
    signal: SignalPermit,
    cancel: watch::Receiver<bool>,
    events: mpsc::Sender<Event>,
    aborted: Arc<AtomicBool>,
    index: usize,
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    evaluation_retries: bool,
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    capacity_retry: Option<EvaluationCapacityRetry>,
}
impl<F: DispatchPermit> QueuedBackend<F> {
    async fn counted(&self, draft: Box<NativeResourceDraft>) -> CountReply {
        if !self.is_current() {
            return Err(Error::GateClosed.into());
        }
        let (reply, receive) = oneshot::channel();
        self.events
            .send(Event::Count { draft, reply })
            .await
            .map_err(|_| MemoryWorkError::Infrastructure(Error::GateClosed))?;
        receive
            .await
            .map_err(|_| MemoryWorkError::Infrastructure(Error::GateClosed))?
    }
    async fn metric(
        &self,
        prepared: MemoryCountPreparation,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        match prepared {
            MemoryCountPreparation::Cached(value) => Ok(value),
            MemoryCountPreparation::Ready(draft) => {
                let (draft, counted) = self.counted(draft).await?;
                self.store
                    .complete_resource_memory_count(draft, counted)
                    .await
                    .map_err(preparation)
            }
        }
    }
    async fn raw_measure(
        &self,
        job: &MemoryJob,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        if !self.is_current() {
            return Err(Error::GateClosed.into());
        }
        let prepared = self
            .store
            .prepare_resource_memory_meter(&job.id, text, self.signal.clone())
            .await
            .map_err(preparation)?;
        self.metric(prepared).await
    }
}
impl<F: DispatchPermit> MemoryBackend for QueuedBackend<F> {
    fn is_current(&self) -> bool {
        !self.aborted.load(Ordering::SeqCst)
            && self.signal.is_current()
            && self.flight.is_current()
            && !*self.cancel.borrow()
            && self.cancel.has_changed().is_ok()
    }
    async fn measure(
        &mut self,
        job: &MemoryJob,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        let baseline = self.raw_measure(job, "").await?;
        let measured = self.raw_measure(job, text).await?;
        measured.without_frame(baseline).map_err(Into::into)
    }
    async fn fits(&mut self, job: &MemoryJob, request: &Request) -> Result<bool, MemoryWorkError> {
        if !self.is_current() {
            return Err(Error::GateClosed.into());
        }
        let prepared = self
            .store
            .prepare_resource_memory_fit(&job.id, request, self.signal.clone())
            .await
            .map_err(preparation)?;
        let measured = self.metric(prepared).await?;
        let total = u128::from(measured.tokens()) + u128::from(request.max_output);
        Ok(total <= u128::from(job.options().context_limit))
    }
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    async fn before_capacity_retry(&mut self, previous: &MemoryAttempt) -> Result<(), Error> {
        if !self.evaluation_retries {
            return Ok(());
        }
        let (reply, receive) = oneshot::channel();
        self.events
            .send(Event::CapacityRetry {
                previous: previous.clone(),
                reply,
            })
            .await
            .map_err(|_| Error::GateClosed)?;
        let ready = receive.await.map_err(|_| Error::GateClosed)??;
        if !self.is_current() {
            return Err(Error::TurnInterrupted);
        }
        self.capacity_retry = Some(ready);
        Ok(())
    }

    async fn generate(
        &mut self,
        job: &MemoryJob,
        request: &Request,
        lease: MemoryAttempt,
    ) -> (MemoryAttempt, Result<String, MemoryWorkError>) {
        let generated = async {
            if !self.is_current() {
                return Err(Error::GateClosed.into());
            }
            let draft = self
                .store
                .prepare_resource_summary_draft(&job.id, &request.execution_id, self.signal.clone())
                .await
                .map_err(preparation)?;
            if !draft.postpaid_context_fits()? {
                return Err(MemoryWorkError::InputTooLarge);
            }
            let (reply, receive) = oneshot::channel();
            self.events
                .send(Event::Generate {
                    index: self.index,
                    proposal: Proposal {
                        draft: Box::new(draft),
                        lease: lease.clone(),
                        #[cfg(all(
                            windows,
                            any(feature = "app-shell", feature = "local-evaluation-cli", test)
                        ))]
                        capacity_retry: self.capacity_retry.take(),
                        reply,
                    },
                })
                .await
                .map_err(|_| MemoryWorkError::Infrastructure(Error::GateClosed))?;
            receive
                .await
                .map_err(|_| MemoryWorkError::Infrastructure(Error::GateClosed))
        }
        .await;
        match generated {
            Ok(completed) => completed,
            Err(error) => (lease, Err(error)),
        }
    }
}
type Worker =
    Pin<Box<dyn Future<Output = (usize, Result<MemoryRunOutcome, Error>)> + Send + 'static>>;
struct WorkerInputs<F> {
    store: Arc<Generation2Store>,
    flight: Arc<F>,
    signal: SignalPermit,
    cancel: watch::Receiver<bool>,
    events: mpsc::Sender<Event>,
    aborted: Arc<AtomicBool>,
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    evaluation_retries: bool,
}
impl<F: DispatchPermit + Clone + 'static> WorkerInputs<F> {
    fn start(&self, index: usize, job: String) -> Worker {
        let mut backend = QueuedBackend {
            store: self.store.clone(),
            flight: self.flight.clone(),
            signal: self.signal.clone(),
            cancel: self.cancel.clone(),
            events: self.events.clone(),
            aborted: self.aborted.clone(),
            index,
            #[cfg(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            ))]
            evaluation_retries: self.evaluation_retries,
            #[cfg(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            ))]
            capacity_retry: None,
        };
        let store = backend.store.clone();
        Box::pin(async move {
            let result = super::run_memory_job(store.native_catalog(), &mut backend, &job).await;
            (index, result)
        })
    }
}
#[derive(Clone)]
enum Stop {
    Dormant,
    Blocked(MemoryFailure),
    Infrastructure(Error),
    Exceeds(String),
}
impl Stop {
    fn error(&self) -> MemoryWorkError {
        match self {
            Self::Dormant => MemoryWorkError::Blocked(MemoryFailure::BudgetWaiting),
            Self::Blocked(cause) => MemoryWorkError::Blocked(*cause),
            Self::Infrastructure(error) => MemoryWorkError::Infrastructure(*error),
            Self::Exceeds(_) => MemoryWorkError::Blocked(MemoryFailure::ConfigurationBlocked),
        }
    }
    fn outcome(self) -> Result<ResourceMemoryBatchOutcome, Error> {
        match self {
            Self::Dormant => Ok(ResourceMemoryBatchOutcome::Dormant),
            Self::Blocked(cause) => Ok(ResourceMemoryBatchOutcome::Blocked(cause)),
            Self::Infrastructure(error) => Err(error),
            Self::Exceeds(agent_id) => {
                Ok(ResourceMemoryBatchOutcome::EnergyRequestExceedsCapacity { agent_id })
            }
        }
    }
}
fn stop_from_error(error: &MemoryWorkError) -> Stop {
    match error {
        MemoryWorkError::Infrastructure(error) => Stop::Infrastructure(*error),
        MemoryWorkError::Blocked(MemoryFailure::BudgetWaiting) => Stop::Dormant,
        MemoryWorkError::Blocked(cause) => Stop::Blocked(*cause),
        MemoryWorkError::InputTooLarge => Stop::Blocked(MemoryFailure::ConfigurationBlocked),
    }
}
enum Next {
    Event(Event),
    Done(usize, Result<MemoryRunOutcome, Error>),
}
pub(crate) async fn run_with_network<P: MemoryNetwork, F: DispatchPermit + Clone + 'static>(
    store: &Arc<Generation2Store>,
    network: &mut P,
    jobs: &[String],
    signal: SignalPermit,
    flight: &F,
    cancel: watch::Receiver<bool>,
) -> Result<ResourceMemoryBatchOutcome, Error> {
    if jobs.is_empty() {
        return Ok(ResourceMemoryBatchOutcome::Committed);
    }
    if jobs.iter().collect::<BTreeSet<_>>().len() != jobs.len() {
        return Err(Error::InvalidInput);
    }
    let (events, mut receive) = mpsc::channel(jobs.len());
    let inputs = WorkerInputs {
        store: store.clone(),
        flight: Arc::new(flight.clone()),
        signal,
        cancel,
        events,
        aborted: Arc::new(AtomicBool::new(false)),
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        evaluation_retries: network.evaluation_retries(),
    };
    let mut workers = tokio::task::JoinSet::new();
    for (index, job) in jobs.iter().enumerate() {
        workers.spawn(inputs.start(index, job.clone()));
    }
    let mut done = BTreeSet::<usize>::new();
    let mut delayed = BTreeSet::<usize>::new();
    let mut waiting = BTreeMap::<usize, Proposal>::new();
    let mut stop: Option<Stop> = None;
    let result=async {
    loop {
        if done.len() == jobs.len() {
            return if let Some(stop) = stop {
                stop.outcome()
            } else if delayed.is_empty() {
                Ok(ResourceMemoryBatchOutcome::Committed)
            } else {
                Ok(ResourceMemoryBatchOutcome::EnergyDelayed {
                    jobs: delayed.into_iter().map(|i| jobs[i].clone()).collect(),
                })
            };
        }
        if let Some(cause) = &stop {
            inputs.aborted.store(true, Ordering::SeqCst);
            for (_, proposal) in std::mem::take(&mut waiting) {
                let _ = proposal.reply.send((proposal.lease, Err(cause.error())));
            }
        } else if !waiting.is_empty() && waiting.len() + done.len() == jobs.len() {
            // Rejoin energy-delayed workers at each later finite wave. They
            // reuse a proven never-reserved attempt/count, never resend an ID.
            if !delayed.is_empty() {
                for index in std::mem::take(&mut delayed) {
                    done.remove(&index);
                    workers.spawn(inputs.start(index,jobs[index].clone()));
                }
                continue;
            }
            let proposals = std::mem::take(&mut waiting);
            let mut replies = BTreeMap::new();
            let mut drafts = Vec::new();
            for (index, proposal) in proposals {
                replies.insert(
                    proposal.draft.generation_id().to_owned(),
                    (index, proposal.lease, proposal.reply),
                );
                drafts.push(PreparedMemoryWaveDraft {
                    draft: *proposal.draft,
                    counted: None,
                    #[cfg(all(windows, any(feature = "app-shell", feature = "local-evaluation-cli", test)))]
                    capacity_retry: proposal.capacity_retry,
                });
            }
            match store
                .reserve_prepared_memory_wave(drafts, network.clock(), network.utc())
                .await
            {
                Ok(wave) => {
                    for job in &wave.skipped {
                        let index = jobs
                            .iter()
                            .position(|id| id == job)
                            .ok_or(Error::InvariantViolation)?;
                        delayed.insert(index);
                    }
                    let mut failure = None;
                    for attempt in &wave.attempts {
                        let (_, lease, reply) = replies
                            .remove(attempt.reservation.execution_id())
                            .ok_or(Error::InvariantViolation)?;
                        let result = if let Some(cause) = &failure {
                            store
                                .resources()
                                .cancel_unclaimed(attempt.reservation.execution_id())
                                .await?;
                            (lease, Err(Stop::error(cause)))
                        } else {
                            Box::pin(network.generate_for_step(store, attempt, lease)).await
                        };
                        if let Err(error) = &result.1 {
                            failure = Some(stop_from_error(error));
                        }
                        let _ = reply.send(result);
                    }
                    for (_, (index, lease, reply)) in replies {
                        if !delayed.contains(&index) {
                            return Err(Error::InvariantViolation);
                        }
                        let _ =
                            reply.send((lease, Err(MemoryWorkError::Blocked(MemoryFailure::BudgetWaiting))));
                    }
                    if failure.is_some() {
                        stop = failure;
                    }
                }
                Err(error) => {
                    let cause = match error {
                        super::ResourceMemoryWaveFailure::Native(Error::BudgetInsufficient) => {
                            Stop::Dormant
                        }
                        super::ResourceMemoryWaveFailure::Native(error) => {
                            Stop::Infrastructure(error)
                        }
                        super::ResourceMemoryWaveFailure::EnergyRequestExceedsCapacity {
                            agent_id,
                        } => Stop::Exceeds(agent_id),
                    };
                    for (_, (_, lease, reply)) in replies {
                        let _ = reply.send((lease, Err(cause.error())));
                    }
                    stop = Some(cause);
                }
            }
            continue;
        }
        let next=tokio::select! {
            result=workers.join_next()=>{let (index,result)=result.ok_or(Error::InvariantViolation)?.map_err(|_|Error::Storage)?;Next::Done(index,result)},
            event=receive.recv()=>Next::Event(event.ok_or(Error::InvariantViolation)?),
        };
        match next {
            Next::Done(index, result) => {
                done.insert(index);
                match result {
                    Ok(MemoryRunOutcome::Committed) => {}
                    Ok(MemoryRunOutcome::Blocked(MemoryFailure::BudgetWaiting))
                        if delayed.contains(&index) => {}
                    Ok(MemoryRunOutcome::Blocked(cause)) => {
                        if stop.is_none() {
                            stop = Some(if matches!(cause, MemoryFailure::BudgetWaiting) {
                                Stop::Dormant
                            } else {
                                Stop::Blocked(cause)
                            });
                        }
                    }
                    Err(error) => {
                        if stop.is_none() {
                            stop = Some(Stop::Infrastructure(error));
                        }
                    }
                }
            }
            Next::Event(Event::Generate { index, proposal }) => {
                if let Some(cause) = &stop {
                    let _ = proposal.reply.send((proposal.lease, Err(cause.error())));
                } else if waiting.insert(index, proposal).is_some() {
                    return Err(Error::Conflict);
                }
            }
            #[cfg(all(windows, any(feature = "app-shell", feature = "local-evaluation-cli", test)))]
            Next::Event(Event::CapacityRetry { previous, reply }) => {
                let result = if stop.is_some() || !inputs.signal.is_current() {
                    Err(Error::GateClosed)
                } else {
                    Box::pin(network.wait_for_capacity_retry(store, &previous)).await
                };
                let _ = reply.send(result);
            }
            Next::Event(Event::Count { draft, reply }) => {
                if let Some(cause) = &stop {
                    let _ = reply.send(Err(cause.error()));
                    continue;
                }
                let result = network.count(&draft).await;
                if let Err(error) = &result {
                    stop = Some(stop_from_error(error));
                }
                let _ = reply.send(result.map(|counted| (draft, counted)));
            }
        }
    }
    }.await;
    inputs.aborted.store(true, Ordering::SeqCst);
    workers.shutdown().await;
    result
}

#[cfg(test)]
pub(crate) mod tests {
    pub(crate) mod phase3_live;
    use super::*;
    use crate::{
        dispatch_permit::PermitSignal, generation2::Generation2Store,
        resource_binding::NativeResourceDraft, resource_ledger::*,
    };
    use mederium_domain::resources::{
        usage::{NormalizedUsage, Report, ReportedUsage},
        world::{Cycle, Policy},
    };
    #[derive(Clone, Copy, PartialEq)]
    enum RetryInterruption {
        BeforeSend,
        AfterClaim,
        AfterResponse,
    }

    struct FakeNetwork<'a> {
        store: &'a Generation2Store,
        clock: ResourceClockSession,
        generated: usize,
        metadata: usize,
        reserved_before_first: i64,
        oversize_responses: usize,
        omit_first_usage: bool,
        interruption: Option<(RetryInterruption, Arc<tokio::sync::Notify>)>,
    }
    impl FakeNetwork<'_> {
        async fn interrupt_retry(&self, stage: RetryInterruption) {
            if self.generated == 1 {
                if let Some((expected, evidence)) = &self.interruption {
                    if *expected == stage {
                        evidence.notify_one();
                        std::future::pending::<()>().await;
                    }
                }
            }
        }
    }

    impl MemoryNetwork for FakeNetwork<'_> {
        fn clock(&self) -> &ResourceClockSession {
            &self.clock
        }
        fn utc(&self) -> i64 {
            self.clock.observed_reading().unwrap().utc_ms
        }
        async fn count(
            &mut self,
            draft: &NativeResourceDraft,
        ) -> Result<CountedResourceInput, super::MemoryWorkError> {
            draft.validate_source(self.store).await?;
            if let Some(binding) = draft.recovery_binding() {
                binding
                    .validate_count(
                        self.store,
                        draft,
                        &self.clock,
                        self.clock.observed_reading().unwrap(),
                    )
                    .await?;
            }
            if let Some(c) = self
                .store
                .resources()
                .restore_completed_count(draft)
                .await?
            {
                return Ok(c);
            }
            let count = self
                .store
                .resources()
                .prepare_metadata_count(
                    &uuid::Uuid::new_v4().to_string(),
                    draft.generation_id(),
                    draft.payload(),
                    draft.identity(),
                    &self.clock,
                    self.utc(),
                )
                .await?;
            if let Some(binding) = draft.recovery_binding() {
                binding
                    .link_count(
                        self.store,
                        &count,
                        draft,
                        &self.clock,
                        self.clock.observed_reading().unwrap(),
                    )
                    .await?;
            }
            let claim = self
                .store
                .resources()
                .claim_metadata_count(&count, draft.identity(), &self.clock, self.utc())
                .await?;
            self.store
                .resources()
                .record_metadata_headers(&claim, 200)
                .await?;
            let bytes = format!(
                "{{\"object\":\"response.input_tokens\",\"input_tokens\":{}}}",
                draft.payload().generation_body().len()
            );
            let evidence = crate::input_token_count::parse_input_count(bytes.as_bytes()).unwrap();
            self.metadata += 1;
            Ok(self
                .store
                .resources()
                .complete_metadata_count(&claim, &evidence)
                .await?)
        }
        async fn generate(
            &mut self,
            attempt: &crate::memory::ResourceMemoryWaveAttempt,
        ) -> Result<String, super::MemoryWorkError> {
            attempt.draft.validate_dispatch_source(self.store).await?;
            if self.generated == 0 {
                self.reserved_before_first =
                    sqlx::query_scalar("SELECT count(*) FROM resource_memory_wave_executions")
                        .fetch_one(&self.store.resources().pool)
                        .await
                        .unwrap();
            }
            self.interrupt_retry(RetryInterruption::BeforeSend).await;
            let ledger = self.store.resources();
            let id = attempt.reservation.execution_id();
            ledger
                .record_send_intent(&attempt.reservation, &self.clock, self.utc())
                .await?;
            let claim = ledger
                .claim_dispatch(
                    &attempt.reservation,
                    attempt.draft.identity(),
                    &self.clock,
                    self.utc(),
                )
                .await?;
            self.interrupt_retry(RetryInterruption::AfterClaim).await;
            ledger.record_headers(&claim, 200).await?;
            let input = i64::try_from(attempt.draft.payload().generation_body().len()).unwrap();
            let report = if self.omit_first_usage && self.generated == 0 {
                Report::Missing
            } else {
                Report::Valid(
                    ReportedUsage::new(Some(input), Some(3), None, None, Some(input + 3)).unwrap(),
                )
            };
            ledger
                .record_outcome(
                    &claim,
                    NativeOutcome {
                        communication: CommunicationFact::Response,
                        result: ResultFact::Valid,
                        usage: ResourceUsage::Normalized(
                            NormalizedUsage::resolve(report, None, None).unwrap(),
                        ),
                    },
                )
                .await?;
            let text = if attempt.draft.payload().version() == crate::memory::h1::VERSION {
                let wire: serde_json::Value =
                    serde_json::from_slice(attempt.draft.payload().generation_body()).unwrap();
                let candidates: Vec<serde_json::Value> =
                    serde_json::from_str(wire["input"][1]["content"].as_str().unwrap()).unwrap();
                let items: Vec<_> = candidates
                    .iter()
                    .map(|row| {
                        serde_json::json!({
                            "id":row["id"], "importance":if row["id"]=="E001" {1} else {5},
                        })
                    })
                    .collect();
                serde_json::json!({"items":items}).to_string()
            } else if self.generated < self.oversize_responses {
                "私の長い覚え書きです。".repeat(4)
            } else {
                "私は庭で静かに過ごした。".to_owned()
            };
            attempt
                .draft
                .record_summary_candidate(self.store, &text)
                .await?;
            self.interrupt_retry(RetryInterruption::AfterResponse).await;
            self.generated += 1;
            if self.omit_first_usage && self.generated == 1 {
                return Err(Error::AccountingReviewRequired.into());
            }
            let world = ledger.settle_world(id).await;
            let energy = ledger.settle_energy(id).await;
            world?;
            energy?;
            Ok(text)
        }
    }
    mod core_contracts;
    mod h1_contracts;
    mod planner_contracts;
    mod recovery_contracts;
    mod resident_file_lifecycle;
    pub(crate) type Fixture = (
        Arc<Generation2Store>,
        Arc<PermitSignal>,
        ResourceClockSession,
        Vec<String>,
        Vec<String>,
        String,
    );
    async fn fixture(source_repeats: usize) -> Fixture {
        fixture_mode(source_repeats, true).await
    }
    pub(crate) async fn fixture_mode(source_repeats: usize, create_jobs: bool) -> Fixture {
        fixture_mode_on(
            Generation2Store::memory().await.unwrap(),
            source_repeats,
            create_jobs,
        )
        .await
    }
    async fn fixture_mode_on(
        store: Generation2Store,
        source_repeats: usize,
        create_jobs: bool,
    ) -> Fixture {
        fixture_with_past_turn(store, source_repeats, create_jobs, 1).await
    }
    async fn fixture_with_past_turn(
        store: Generation2Store,
        source_repeats: usize,
        create_jobs: bool,
        past_turn: i64,
    ) -> Fixture {
        let (store, signal, clock) =
            crate::resource_binding::tests::assessed_fixture_on(store).await;
        let store = Arc::new(store);
        let mut catalog = store.catalog().await.unwrap();
        let first = catalog.agents.remove(0);
        let mut second = first.clone();
        second.id = "33333333-3333-4333-8333-333333333335".into();
        second.name = "other".into();
        second.markdown = "other SOUL".into();
        second.revision = 0;
        store.save_agent(second.clone()).await.unwrap();
        crate::resource_binding::tests::assess_registered_fixture(
            &store, &second.id, &signal, &clock,
        )
        .await;
        let world = catalog.world.unwrap();
        let world_id = world.id.clone();
        store.save_world(world).await.unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world_id,
                1,
                WorldConfiguration {
                    policy: Policy::capped(100000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('past',?,'{}','[]','silent')").bind(past_turn).execute(&store.resources().pool).await.unwrap();
        let mut jobs = Vec::new();
        for (i, agent) in [first.clone(), second.clone()].iter().enumerate() {
            let event = format!("event-{i}");
            sqlx::query("INSERT INTO experienced_turns VALUES(?,'past')")
                .bind(&agent.id)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let reason = "私は庭を眺めていた。".repeat(source_repeats);
            let reason = if past_turn == 1 {
                reason
            } else {
                format!("r6-private-{i}-{reason}")
            };
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,'past',?,'Self','SpeakingIntentDeclared',?)").bind(&event).bind(&agent.id).bind(serde_json::json!({"wantsToSpeak":false,"reason":reason}).to_string()).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(&agent.id)
                .bind(&event)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            if create_jobs {
                crate::resource_binding::tests::set_test_short_capacity(&store, &agent.id, 1).await;
                let job = store
                    .begin_legacy_memory_job_fixture(
                        &uuid::Uuid::new_v4().to_string(),
                        &agent.id,
                        false,
                    )
                    .await
                    .unwrap()
                    .unwrap();
                jobs.push(job.id);
            }
        }
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        (
            store,
            signal,
            clock,
            jobs,
            vec![first.id, second.id],
            world_id,
        )
    }

    #[tokio::test]
    async fn finite_workers_fund_every_job_before_the_first_summary_and_commit_own_heads() {
        let (store, signal, clock, jobs, agents, world_id) = fixture(20).await;
        let flight = std::sync::Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        let mut network = FakeNetwork {
            store: &store,
            clock,
            generated: 0,
            metadata: 0,
            reserved_before_first: 0,
            oversize_responses: 0,
            omit_first_usage: false,
            interruption: None,
        };
        let outcome = run_with_network(
            &store,
            &mut network,
            &jobs,
            signal.permit(),
            &flight.permit(),
            receive,
        )
        .await
        .unwrap();
        assert!(matches!(outcome, ResourceMemoryBatchOutcome::Committed));
        assert_eq!(network.generated, 2);
        assert_eq!(network.reserved_before_first, 2);
        for agent in agents {
            let head = store.native_catalog().memory_head(&agent).await.unwrap();
            assert_eq!((head.revision, head.compacted_through), (1, 1));
            assert_eq!(head.summary, "私は庭で静かに過ごした。");
        }
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert!(balance.consumed > 0);
        assert_eq!(balance.held, 0);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            network.metadata as i64
        );
        drop(network);
        match Arc::try_unwrap(store) {
            Ok(store) => store.close().await,
            Err(_) => panic!("worker datastore ownership leaked"),
        }
    }
    #[tokio::test]
    async fn over_capacity_final_summary_retries_at_most_once_with_known_world_usage() {
        for (oversize_responses, accepted) in [(0, true), (1, true), (2, false)] {
            let (store, signal, clock, _, agents, _) = fixture_mode(20, false).await;
            crate::resource_binding::tests::set_test_short_capacity(&store, &agents[0], 1).await;
            sqlx::query("UPDATE resident_memory_traits SET long_capacity=20 WHERE agent_id=?")
                .bind(&agents[0])
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let job = store
                .begin_legacy_memory_job_fixture("capacity-test", &agents[0], false)
                .await
                .unwrap()
                .unwrap();
            let flight = Arc::new(PermitSignal::new());
            flight.activate();
            let (_cancel, receive) = watch::channel(false);
            let mut network = FakeNetwork {
                store: &store,
                clock,
                generated: 0,
                metadata: 0,
                reserved_before_first: 0,
                oversize_responses,
                omit_first_usage: false,
                interruption: None,
            };
            let outcome = run_with_network(
                &store,
                &mut network,
                std::slice::from_ref(&job.id),
                signal.permit(),
                &flight.permit(),
                receive,
            )
            .await
            .unwrap();
            assert_eq!(
                network.generated,
                if oversize_responses == 0 { 1 } else { 2 }
            );
            let retries: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_capacity_retries WHERE job_id=? AND execution_id<>original_execution_id")
                .bind(&job.id).fetch_one(&store.resources().pool).await.unwrap();
            assert_eq!(retries, i64::from(oversize_responses > 0));
            let head = store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap();
            if accepted {
                assert!(matches!(outcome, ResourceMemoryBatchOutcome::Committed));
                assert_eq!(head.summary, "私は庭で静かに過ごした。");
            } else {
                assert!(matches!(
                    outcome,
                    ResourceMemoryBatchOutcome::Blocked(MemoryFailure::LongCapacityExceeded)
                ));
                assert_eq!(
                    (head.revision, head.compacted_through, head.summary.as_str()),
                    (0, 0, "")
                );
            }
        }
    }

    #[tokio::test]
    async fn capacity_retry_slot_and_dispatch_facts_survive_reopening() {
        for stage in [
            RetryInterruption::BeforeSend,
            RetryInterruption::AfterClaim,
            RetryInterruption::AfterResponse,
        ] {
            let dir = std::env::temp_dir()
                .join(format!("mederium-capacity-retry-{}", uuid::Uuid::new_v4()));
            let (store, signal, clock, _, agents, _) =
                fixture_mode_on(Generation2Store::open(&dir).await.unwrap(), 20, false).await;
            crate::resource_binding::tests::set_test_short_capacity(&store, &agents[0], 1).await;
            sqlx::query("UPDATE resident_memory_traits SET long_capacity=20 WHERE agent_id=?")
                .bind(&agents[0])
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let job = store
                .begin_legacy_memory_job_fixture("durable-retry", &agents[0], false)
                .await
                .unwrap()
                .unwrap();
            let flight = Arc::new(PermitSignal::new());
            flight.activate();
            let (_cancel, receive) = watch::channel(false);
            let reached = Arc::new(tokio::sync::Notify::new());
            {
                let mut network = FakeNetwork {
                    store: &store,
                    clock,
                    generated: 0,
                    metadata: 0,
                    reserved_before_first: 0,
                    oversize_responses: 2,
                    omit_first_usage: false,
                    interruption: Some((stage, Arc::clone(&reached))),
                };
                let jobs = [job.id.clone()];
                let flight = flight.permit();
                tokio::select! {
                    result = run_with_network(&store, &mut network, &jobs, signal.permit(), &flight, receive) => {
                        panic!("runner completed before the simulated process loss: {:?}", result.err());
                    }
                    () = reached.notified() => {}
                }
            }
            let (original, retry): (String, String) = sqlx::query_as("SELECT original_execution_id,execution_id FROM memory_capacity_retries WHERE job_id=?")
                .bind(&job.id).fetch_one(&store.resources().pool).await.unwrap();
            assert_ne!(original, retry);
            store.resources().close().await;
            drop(store);
            let reopened = Arc::new(Generation2Store::open(&dir).await.unwrap());
            let ledger = reopened.resources();
            let links: Vec<(String, String)> = sqlx::query_as("SELECT original_execution_id,execution_id FROM memory_capacity_retries WHERE job_id=?")
                .bind(&job.id).fetch_all(&ledger.pool).await.unwrap();
            assert_eq!(links, vec![(original.clone(), retry.clone())]);
            let facts: (bool, bool, Option<i64>) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?1), EXISTS(SELECT 1 FROM resource_dispatch_claims WHERE execution_id=?1), (SELECT total FROM resource_effective_usage WHERE execution_id=?1)")
                .bind(&retry).fetch_one(&ledger.pool).await.unwrap();
            match stage {
                RetryInterruption::BeforeSend => assert_eq!(facts, (true, false, None)),
                RetryInterruption::AfterClaim => assert_eq!(facts, (false, true, None)),
                RetryInterruption::AfterResponse => {
                    assert!(matches!(facts, (false, true, Some(_))))
                }
            }
            let original_claims: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?",
            )
            .bind(&original)
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
            assert_eq!(original_claims, 1);
            let head = reopened
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap();
            assert_eq!(
                (head.revision, head.compacted_through, head.summary.as_str()),
                (0, 0, "")
            );
            let memory = reopened
                .native_catalog()
                .active_memory(&agents[0])
                .await
                .unwrap();
            assert_eq!(memory.retained_turns, 1);
            if stage == RetryInterruption::AfterResponse {
                sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
                    .execute(&ledger.pool)
                    .await
                    .unwrap();
                let mut clock = ledger.clock_session().await.unwrap();
                ledger
                    .observe_clock(
                        &mut clock,
                        ClockReading {
                            utc_ms: 1000,
                            monotonic_ms: 0,
                        },
                    )
                    .await
                    .unwrap();
                let (_cancel, receive) = watch::channel(false);
                let mut network = FakeNetwork {
                    store: &reopened,
                    clock,
                    generated: 0,
                    metadata: 0,
                    reserved_before_first: 0,
                    oversize_responses: 0,
                    omit_first_usage: false,
                    interruption: None,
                };
                let outcome = run_with_network(
                    &reopened,
                    &mut network,
                    std::slice::from_ref(&job.id),
                    signal.permit(),
                    &flight.permit(),
                    receive,
                )
                .await
                .unwrap();
                assert!(matches!(
                    outcome,
                    ResourceMemoryBatchOutcome::Blocked(MemoryFailure::LongCapacityExceeded)
                ));
                assert_eq!(network.generated, 0);
                let attempts: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id WHERE s.job_id=?")
                    .bind(&job.id).fetch_one(&ledger.pool).await.unwrap();
                assert_eq!(attempts, 2);
            }
            Arc::try_unwrap(reopened).ok().unwrap().close().await;
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[tokio::test]
    async fn oversized_candidate_with_unknown_usage_spends_no_capacity_retry() {
        let (store, signal, clock, _, agents, _) = fixture_mode(20, false).await;
        crate::resource_binding::tests::set_test_short_capacity(&store, &agents[0], 1).await;
        sqlx::query("UPDATE resident_memory_traits SET long_capacity=20 WHERE agent_id=?")
            .bind(&agents[0])
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let job = store
            .begin_legacy_memory_job_fixture("unknown-capacity", &agents[0], false)
            .await
            .unwrap()
            .unwrap();
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = watch::channel(false);
        let mut network = FakeNetwork {
            store: &store,
            clock,
            generated: 0,
            metadata: 0,
            reserved_before_first: 0,
            oversize_responses: 1,
            omit_first_usage: true,
            interruption: None,
        };
        let _ = run_with_network(
            &store,
            &mut network,
            std::slice::from_ref(&job.id),
            signal.permit(),
            &flight.permit(),
            receive,
        )
        .await;
        assert_eq!(network.generated, 1);
        let (retries, claims, unknown): (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM memory_capacity_retries WHERE job_id=?1),
               count(c.execution_id),sum(u.total IS NULL)
             FROM memory_steps s JOIN memory_attempts a ON a.step_id=s.id
             JOIN resource_dispatch_claims c ON c.execution_id=a.execution_id
             JOIN resource_effective_usage u ON u.execution_id=a.execution_id WHERE s.job_id=?1",
        )
        .bind(&job.id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!((retries, claims, unknown), (0, 1, 1));
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            0
        );
    }

    #[tokio::test]
    async fn needed_memory_runs_at_zero_energy_and_charges_only_the_world() {
        let (store, signal, clock, jobs, agents, world_id) = fixture(20).await;
        sqlx::query("UPDATE resident_energy SET raw=0,revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = watch::channel(false);
        let mut network = FakeNetwork {
            store: &store,
            clock,
            generated: 0,
            metadata: 0,
            reserved_before_first: 0,
            oversize_responses: 0,
            omit_first_usage: false,
            interruption: None,
        };
        let outcome = run_with_network(
            &store,
            &mut network,
            &jobs,
            signal.permit(),
            &flight.permit(),
            receive,
        )
        .await
        .unwrap();
        assert!(matches!(outcome, ResourceMemoryBatchOutcome::Committed));
        assert_eq!(network.generated, 2);
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert!(balance.consumed > 0);
        assert_eq!(balance.held, 0);
        for agent in agents {
            let head = store.native_catalog().memory_head(&agent).await.unwrap();
            assert_eq!(head.revision, 1);
            let resident = store
                .resources()
                .resource_resident(&agent)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(resident.energy.unwrap().raw(), 0);
        }
        drop(network);
        match Arc::try_unwrap(store) {
            Ok(store) => store.close().await,
            Err(_) => panic!("worker datastore ownership leaked"),
        }
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_cycle_commits_both_memory_heads_before_all_independent_decisions() {
        use crate::{
            resource_gateway::{
                tests::{loopback::Loopback, LOCAL_TLS_LOCK},
                tls_fixture::FixedServer,
                ResourceGateway,
            },
            route_consents::RouteConsentService,
            route_policy::{PlaintextConsent, RouteSnapshot},
            transport::{tls_contract::Certificates, TransportLimits},
        };
        use std::time::Duration;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let (store, signal, mut clock, _jobs, agents, world_id) = fixture(2).await;
        signal.close();
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let connection = store.catalog().await.unwrap().connections.remove(0);
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let consent = RouteConsentService::new();
        let review = consent
            .review(
                store.native_catalog(),
                &connection.id,
                connection.revision,
                &route,
                0,
            )
            .await
            .unwrap();
        consent
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        signal.activate();
        let mut server = FixedServer::memory_cycle(&certificates.directory);
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut gateway = ResourceGateway::new(
            &store,
            &Loopback,
            &Loopback,
            &now,
            TransportLimits {
                connect: Duration::from_secs(2),
                body_idle: Duration::from_secs(2),
                total: Duration::from_secs(5),
                max_body: 16384,
            },
        );
        gateway.test_root = Some(certificates.root());
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = watch::channel(false);
        struct NoDraw;
        impl mederium_engine::RandomSource for NoDraw {
            fn next_u64(&mut self) -> Result<u64, Error> {
                panic!("all false: no participation or speaker draw")
            }
        }
        let outcome = crate::resource_driver::run_cycle_with_gateway(
            &store,
            &gateway,
            signal.permit(),
            &flight.permit(),
            &mut clock,
            &mut NoDraw,
            receive,
            crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections,
        )
        .await
        .unwrap();
        assert!(
            matches!(outcome, crate::resource_turn_runner::ResourceTurnOutcome::Completed{receipt,failure:None} if receipt.outcome=="silent" && receipt.number==2)
        );
        for agent in agents {
            let head = store.native_catalog().memory_head(&agent).await.unwrap();
            assert_eq!((head.revision, head.compacted_through), (1, 1));
            assert_eq!(head.summary, "私は庭で静かに過ごした。");
        }
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            8
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_memory_wave_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            2
        );
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert!(balance.consumed > 0);
        assert_eq!(balance.held, 0);
        server.finish();
        drop(gateway);
        match Arc::try_unwrap(store) {
            Ok(store) => store.close().await,
            Err(_) => panic!("worker datastore ownership leaked"),
        }
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_pressure_compresses_only_owned_memory_before_any_paid_decision() {
        Box::pin(h1_tls_pressure(true)).await;
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_pressure_preserves_memory_when_h1_cannot_make_room() {
        Box::pin(h1_tls_pressure(false)).await;
    }

    #[cfg(windows)]
    async fn h1_tls_pressure(makes_room: bool) {
        use crate::{
            resource_gateway::{
                tests::{loopback::Loopback, LOCAL_TLS_LOCK},
                tls_fixture::FixedServer,
                ResourceGateway,
            },
            route_consents::RouteConsentService,
            route_policy::{PlaintextConsent, RouteSnapshot},
            transport::{tls_contract::Certificates, TransportLimits},
        };
        use std::time::Duration;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let (store, signal, mut clock, initial_jobs, agents, world_id) =
            fixture_with_past_turn(Generation2Store::memory().await.unwrap(), 333, false, 2).await;
        signal.close();
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let mut world = store.catalog().await.unwrap().world.unwrap();
        world.markdown = "背景".repeat(850);
        store.save_world(world).await.unwrap();
        let pool = &store.resources().pool;
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('r6-short',1,'{}','[]','silent')")
            .execute(pool).await.unwrap();
        for (i, agent) in agents.iter().enumerate() {
            let id = format!("r6-short-{i}");
            let payload =
                serde_json::json!({"wantsToSpeak":false,"reason":format!("r6-marker-{i}")})
                    .to_string();
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,'r6-short',?,'Self','SpeakingIntentDeclared',?)")
                .bind(&id).bind(agent).bind(payload).execute(pool).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(agent)
                .bind(&id)
                .execute(pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO experienced_turns VALUES(?,'r6-short')")
                .bind(agent)
                .execute(pool)
                .await
                .unwrap();
            // A stray reference to someone else's private event does not grant access.
            let other = format!("event-{}", 1 - i);
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(agent)
                .bind(other)
                .execute(pool)
                .await
                .unwrap();
        }
        if makes_room {
            sqlx::query("UPDATE resident_memory_traits SET long_capacity=100")
                .execute(pool)
                .await
                .unwrap();
        }
        let connection = store.catalog().await.unwrap().connections.remove(0);
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let consent = RouteConsentService::new();
        let review = consent
            .review(
                store.native_catalog(),
                &connection.id,
                connection.revision,
                &route,
                0,
            )
            .await
            .unwrap();
        consent
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        signal.activate();
        assert!(initial_jobs.is_empty());
        let baseline_claims: i64 =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        let mut server = FixedServer::memory_pressure(&certificates.directory);
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut gateway = ResourceGateway::new(
            &store,
            &Loopback,
            &Loopback,
            &now,
            TransportLimits {
                connect: Duration::from_secs(2),
                body_idle: Duration::from_secs(2),
                total: Duration::from_secs(5),
                max_body: 16384,
            },
        );
        gateway.test_root = Some(certificates.root());
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = watch::channel(false);
        struct NoDraw;
        impl mederium_engine::RandomSource for NoDraw {
            fn next_u64(&mut self) -> Result<u64, Error> {
                panic!("all false: no participation or speaker draw")
            }
        }
        let outcome = crate::resource_driver::run_cycle_with_gateway(
            &store,
            &gateway,
            signal.permit(),
            &flight.permit(),
            &mut clock,
            &mut NoDraw,
            receive,
            crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections,
        )
        .await;
        if makes_room {
            assert!(
                matches!(outcome, Ok(crate::resource_turn_runner::ResourceTurnOutcome::Completed{receipt,failure:None}) if receipt.outcome=="silent" && receipt.number==3)
            );
        } else {
            assert!(
                matches!(outcome, Err(Error::MemoryConfigurationBlocked)),
                "{outcome:?}"
            );
        }
        for (i, agent) in agents.iter().enumerate() {
            let head = store.native_catalog().memory_head(agent).await.unwrap();
            if makes_room {
                assert_eq!((head.revision, head.compacted_through), (1, 2));
                assert_eq!(
                    head.summary,
                    format!("[E001] 私は聞いていたいと思った。r6-marker-{i}")
                );
            } else {
                assert_eq!(
                    (head.revision, head.compacted_through, head.summary.as_str()),
                    (0, 0, "")
                );
                let memory = store.native_catalog().active_memory(agent).await.unwrap();
                assert_eq!(memory.retained_turns, 2);
            }
        }
        let metadata: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let generated: i64 =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap()
                - baseline_claims;
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM resource_executions WHERE purpose='Decision'"
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            if makes_room { 2 } else { 0 }
        );
        let commits: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_h1_commits")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(commits, if makes_room { 2 } else { 0 });
        let jobs: Vec<String> = sqlx::query_scalar("SELECT id FROM memory_jobs")
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(jobs.len(), 2);
        for job in jobs {
            assert!(
                store
                    .native_catalog()
                    .memory_job(&job)
                    .await
                    .unwrap()
                    .context
                    .options
                    .token_pressure
            );
        }
        assert!((6..=80).contains(&(metadata + generated)));
        eprintln!("fixed localhost pressure fixture: metadata={metadata}, generation={generated}");
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert!(balance.consumed > 0);
        assert_eq!(balance.held, 0);
        if makes_room {
            server.finish_exact(usize::try_from(metadata + generated).unwrap());
        } else {
            assert_eq!(generated, 2, "only the two H1 requests were sent");
        }
        drop(server);
        drop(gateway);
        match Arc::try_unwrap(store) {
            Ok(store) => store.close().await,
            Err(_) => panic!("worker datastore ownership leaked"),
        }
    }
}
