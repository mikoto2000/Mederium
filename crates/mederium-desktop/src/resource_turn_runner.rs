//! One native turn: complete decision cohort, one draw, one utterance and one
//! atomic publication. The exclusive driver must complete Memory waves first.
use crate::{
    dispatch_permit::{DispatchPermit, SignalPermit},
    generation2::{ActiveTurn, Generation2Store, ObservationRetryEvidence, TurnReceipt, TurnStart},
    network_observation::{AddressResolver, NetworkSource},
    resource_binding::NativeResourceDraft,
    resource_gateway::{ResourceGateway, ResourceGatewayFailure},
    resource_ledger::{PreparedResourceRequest, ResourceClockSession},
    resource_payload::DecisionCorrection,
};
use mederium_domain::{budget::ClockReading, resources::energy::EnergyAdmission, Error};
use mederium_engine::{random::uniform_below_u128, RandomSource};
use tokio::sync::watch;

#[derive(Debug)]
pub enum ResourceTurnOutcome {
    Completed {
        receipt: TurnReceipt,
        failure: Option<ResourceGatewayFailure>,
    },
    Dormant,
    NeedsMemory {
        targets: std::collections::BTreeMap<String, i64>,
    },
    EnergyRequestExceedsCapacity {
        agent_id: String,
        before_dispatch: bool,
    },
}
enum Abort {
    Failure(ResourceGatewayFailure),
    Dormant,
    Capacity(String),
}
impl From<Error> for Abort {
    fn from(error: Error) -> Self {
        Self::Failure(error.into())
    }
}
impl From<ResourceGatewayFailure> for Abort {
    fn from(error: ResourceGatewayFailure) -> Self {
        match error {
            ResourceGatewayFailure::Admission(Error::BudgetInsufficient) => Self::Dormant,
            error => Self::Failure(error),
        }
    }
}
fn current<F: DispatchPermit>(flight: &F, cancel: &watch::Receiver<bool>) -> bool {
    flight.is_current() && !*cancel.borrow() && cancel.has_changed().is_ok()
}
fn utc(clock: &ResourceClockSession) -> Result<i64, Error> {
    clock
        .observed_reading()
        .map(|r| r.utc_ms)
        .ok_or(Error::GateClosed)
}
async fn energy(
    store: &Generation2Store,
    agent: &str,
) -> Result<mederium_domain::resources::energy::Energy, Error> {
    store
        .resources()
        .resource_resident(agent)
        .await?
        .and_then(|r| r.energy)
        .ok_or(Error::InvariantViolation)
}
async fn record_decision(
    store: &Generation2Store,
    turn: &mut ActiveTurn,
    agent: &str,
    _execution: &str,
    decision: mederium_engine::resource_turn::Decision,
) -> Result<(), Error> {
    #[cfg(feature = "diagnostic-dev")]
    store.resources().trace(|| {
        use mederium_domain::resources::activity::ActivityUpdate;
        Some(crate::diagnostic::Event::Decision {
            turn_id: uuid::Uuid::parse_str(turn.turn_id()).ok()?,
            agent_id: uuid::Uuid::parse_str(agent).ok()?,
            execution_id: uuid::Uuid::parse_str(_execution).ok()?,
            wants: decision.wants(),
            desire: decision.desire(),
            activity_kind: match decision.update() {
                ActivityUpdate::Keep => None,
                ActivityUpdate::Set(a) => Some(a.kind().into()),
            },
        })
    });
    let settled = energy(store, agent).await?;
    turn.machine_mut()
        .record_decision(agent, Ok(decision), settled, true)?;
    Ok(())
}

async fn cleanup(store: &Generation2Store, turn: &ActiveTurn) -> Result<(), Error> {
    let ids: Vec<String> = if turn.evaluation_retries {
        sqlx::query_scalar("SELECT id FROM resource_executions WHERE turn_id=? ORDER BY id")
            .bind(turn.turn_id())
            .fetch_all(&store.resources().pool)
            .await
            .map_err(|_| Error::Storage)?
    } else {
        sqlx::query_scalar(
        "SELECT execution_id FROM generation2_turn_executions WHERE turn_id=?1
         UNION ALL SELECT execution_id FROM resource_decision_corrections WHERE turn_id=?1
         UNION ALL SELECT r.execution_id FROM resource_turn_retries r JOIN generation2_turn_executions x
            ON x.execution_id=r.original_execution_id WHERE x.turn_id=?1
         UNION ALL SELECT r.execution_id FROM observation_generation_retries r JOIN generation2_turn_executions x
            ON x.execution_id=r.root_execution_id WHERE x.turn_id=?1 ORDER BY execution_id")
        .bind(turn.turn_id()).fetch_all(&store.resources().pool).await.map_err(|_| Error::Storage)?
    };
    for id in ids {
        // A dispatch claim keeps its facts/hold. Only durable proof of no send
        // can release it; cancelling the turn does not supply that proof.
        match store.resources().cancel_unclaimed(&id).await {
            Ok(()) | Err(Error::AccountingReviewRequired) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TurnRetryPolicy {
    LimitedDecisionCorrections,
    Observation,
}

fn retry_format_failure(error: ResourceGatewayFailure) -> bool {
    use crate::response_contract::ResultFailure::*;
    matches!(
        error,
        ResourceGatewayFailure::Result(
            PurposeContract
                | DecisionContract(_)
                | Missing
                | Malformed
                | Truncated
                | Empty
                | OutputTokenLimitReached(_)
        )
    )
}

#[cfg(all(
    windows,
    any(feature = "app-shell", feature = "local-evaluation-cli", test)
))]
fn evaluation_transport_failure(error: ResourceGatewayFailure) -> bool {
    matches!(error, ResourceGatewayFailure::Transport(kind)
        if crate::local_evaluation::selected::accounting::possibly_transient_transport(kind))
}

enum RetriedTurnResult {
    Decision(String, mederium_engine::resource_turn::Decision),
    Utterance(String),
}

pub(crate) const RETRY_DELAYS: [i64; 3] = [10, 30, 60];

pub(crate) async fn wait_until_retry(
    wake: tokio::time::Instant,
    mut cancel: watch::Receiver<bool>,
) -> Result<(), Error> {
    if *cancel.borrow() || cancel.has_changed().is_err() {
        return Err(Error::TurnInterrupted);
    }
    tokio::select! {
        biased;
        _ = cancel.changed() => Err(Error::TurnInterrupted),
        _ = tokio::time::sleep_until(wake) => Ok(()),
    }
}

struct RetryWaiting<'a, F: DispatchPermit>(&'a F);
impl<F: DispatchPermit> Drop for RetryWaiting<'_, F> {
    fn drop(&mut self) {
        self.0.set_observation_retry_wait(None);
    }
}

#[allow(clippy::too_many_arguments)]
async fn retry_turn_generation<R, N, C, F>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, C>,
    turn: &mut ActiveTurn,
    mut draft: NativeResourceDraft,
    mut failure: ResourceGatewayFailure,
    confirmed: tokio::time::Instant,
    flight: &F,
    clock: &mut ResourceClockSession,
    cancel: &watch::Receiver<bool>,
    policy: TurnRetryPolicy,
) -> Result<RetriedTurnResult, Abort>
where
    R: AddressResolver,
    N: NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit,
{
    use crate::resource_ledger::TokenPurpose;
    let observation = policy == TurnRetryPolicy::Observation;
    let root = draft.generation_id().to_owned();
    let mut resolve_issues = false;
    let mut confirmed = confirmed;
    for (index, seconds) in RETRY_DELAYS.into_iter().map(Some).chain([None]).enumerate() {
        if !draft.signal().is_current() || !current(flight, cancel) {
            return Err(Error::GateClosed.into());
        }
        let ordinal = (index + 1) as u8;
        let attempt = if observation {
            if !(retry_format_failure(failure)
                || matches!(failure, ResourceGatewayFailure::Transport(_)))
            {
                return Err(failure.into());
            }
            match store
                .observation_retry_evidence(turn, draft.generation_id())
                .await?
            {
                ObservationRetryEvidence::Eligible => {}
                ObservationRetryEvidence::Unconfirmed => {
                    return Err(Error::TurnRetryEndUnconfirmed.into())
                }
                ObservationRetryEvidence::Ineligible => return Err(failure.into()),
            }
            let seconds = seconds.ok_or(Error::TurnRetriesExhausted)?;
            let wake = tokio::time::Instant::now() + std::time::Duration::from_secs(seconds as u64);
            let permits =
                crate::dispatch_permit::CombinedPermit::new(draft.signal().clone(), flight);
            {
                flight.set_observation_retry_wait(Some((ordinal, wake)));
                let _waiting = RetryWaiting(flight);
                crate::dispatch_permit::guard(&permits, wait_until_retry(wake, cancel.clone()))
                    .await
                    .map_err(|_| Error::TurnInterrupted)??;
            }
            if !permits.is_current() || !current(flight, cancel) {
                return Err(Error::GateClosed.into());
            }
            gateway.refresh(clock).await?;
            store
                .register_observation_retry(turn, &root, draft, ordinal, clock, utc(clock)?, || {
                    permits.is_current() && current(flight, cancel)
                })
                .await
                .map_err(ResourceGatewayFailure::from)?
        } else {
            #[cfg(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            ))]
            {
                use crate::local_evaluation::selected::accounting;
                let Some(seconds) = seconds else {
                    return Err(failure.into());
                };
                let budget = gateway.selected_budget.ok_or(Error::GateClosed)?;
                if !(retry_format_failure(failure) || evaluation_transport_failure(failure))
                    || !accounting::has_retryable_attempt(store, draft.generation_id()).await?
                {
                    return Err(failure.into());
                }
                let elapsed_ms = budget.wait_before_retry(confirmed, seconds, cancel).await?;
                if !draft.signal().is_current() || !current(flight, cancel) {
                    return Err(Error::GateClosed.into());
                }
                budget.revalidate().await?;
                gateway.refresh(clock).await?;
                let correction = match failure {
                    ResourceGatewayFailure::Result(failure)
                        if draft.payload().version()
                            == crate::resource_decision_contract::DECISION_VERSION =>
                    {
                        DecisionCorrection::for_failure(failure)
                    }
                    _ => None,
                };
                let Some(attempt) = store
                    .register_evaluation_turn_retry(
                        turn,
                        &root,
                        draft,
                        correction,
                        ordinal,
                        seconds * 1000,
                        elapsed_ms,
                        clock,
                        utc(clock)?,
                    )
                    .await?
                else {
                    return Err(failure.into());
                };
                attempt
            }
            #[cfg(not(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            )))]
            {
                let _ = confirmed;
                return Err(failure.into());
            }
        };
        resolve_issues |= attempt.interrupted;
        let sent = match attempt.draft.payload().purpose() {
            TokenPurpose::Decision => gateway
                .execute_decision(
                    &attempt.draft,
                    &attempt.reservation,
                    flight,
                    clock,
                    cancel.clone(),
                )
                .await
                .map(|decision| {
                    RetriedTurnResult::Decision(
                        attempt.reservation.execution_id().to_owned(),
                        decision,
                    )
                }),
            TokenPurpose::Utterance => gateway
                .execute_utterance(
                    &attempt.draft,
                    &attempt.reservation,
                    flight,
                    clock,
                    cancel.clone(),
                )
                .await
                .map(RetriedTurnResult::Utterance),
            _ => return Err(Error::GateClosed.into()),
        };
        match sent {
            Ok(result) => {
                if resolve_issues {
                    store
                        .release_observation_retry_issues(turn, &attempt.draft, || {
                            current(flight, cancel)
                        })
                        .await?;
                }
                return Ok(result);
            }
            Err(next) => {
                failure = next;
                draft = attempt.draft;
                confirmed = tokio::time::Instant::now();
            }
        }
    }
    Err(failure.into())
}

pub async fn run_resource_turn<R, N, C, F, D>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, C>,
    signal: SignalPermit,
    flight: &F,
    clock: &mut ResourceClockSession,
    random: &mut D,
    cancel: watch::Receiver<bool>,
) -> Result<ResourceTurnOutcome, Error>
where
    R: AddressResolver,
    N: NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit,
    D: RandomSource + ?Sized,
{
    run_resource_turn_with_policy(
        store,
        gateway,
        signal,
        flight,
        clock,
        random,
        cancel,
        TurnRetryPolicy::LimitedDecisionCorrections,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_resource_turn_with_policy<R, N, C, F, D>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, C>,
    signal: SignalPermit,
    flight: &F,
    clock: &mut ResourceClockSession,
    random: &mut D,
    cancel: watch::Receiver<bool>,
    retry_policy: TurnRetryPolicy,
) -> Result<ResourceTurnOutcome, Error>
where
    R: AddressResolver,
    N: NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit,
    D: RandomSource + ?Sized,
{
    crate::profile::measure(
        crate::profile::Operation::TurnPoll,
        crate::profile::Ids::default(),
        run_resource_turn_profiled(
            store,
            gateway,
            signal,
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
async fn run_resource_turn_profiled<R, N, C, F, D>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, C>,
    signal: SignalPermit,
    flight: &F,
    clock: &mut ResourceClockSession,
    random: &mut D,
    cancel: watch::Receiver<bool>,
    retry_policy: TurnRetryPolicy,
) -> Result<ResourceTurnOutcome, Error>
where
    R: AddressResolver,
    N: NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit,
    D: RandomSource + ?Sized,
{
    if !signal.is_current() || !current(flight, &cancel) {
        return Err(Error::GateClosed);
    }
    let turn_id = uuid::Uuid::new_v4().to_string();
    let prep = match flight.observation_scope() {
        Some(scope) => store.prepare_turn_for(&turn_id, scope).await?,
        None => store.prepare_turn(&turn_id).await?,
    };
    let drafts = store.prepare_decision_drafts(&prep, signal.clone()).await?;
    let mut prepared = Vec::new();
    let mut decisions = Vec::new();
    let mut pressure = std::collections::BTreeMap::new();
    gateway
        .refresh(clock)
        .await
        .map_err(|_| Error::GateClosed)?;
    for mut draft in drafts {
        if retry_policy == TurnRetryPolicy::Observation {
            draft.observe_turn_generation();
        }
        if !draft.postpaid_context_fits()? {
            let context = prep
                .contexts()
                .iter()
                .find(|context| context.agent_id == draft.agent_id())
                .ok_or(Error::InvariantViolation)?;
            let boundaries = prep.decision_memory_boundaries(draft.agent_id())?;
            let through = draft.pressure_compact_through(
                context,
                boundaries.turn_ends,
                boundaries.pending_publications,
            )?;
            pressure.insert(draft.agent_id().to_owned(), through);
            continue;
        }
        let request = draft.postpaid_turn_request()?;
        let agent = request
            .agent_id()
            .ok_or(Error::InvariantViolation)?
            .to_owned();
        prepared.push(request);
        decisions.push((agent, draft));
    }
    if !pressure.is_empty() {
        return Ok(ResourceTurnOutcome::NeedsMemory { targets: pressure });
    }
    let mut turn = match store.begin_turn(prep, prepared, clock, utc(clock)?).await? {
        TurnStart::Active(turn) => turn,
        TurnStart::Dormant => return Ok(ResourceTurnOutcome::Dormant),
        TurnStart::EnergyRequestExceedsCapacity { agent_id } => {
            return Ok(ResourceTurnOutcome::EnergyRequestExceedsCapacity {
                agent_id,
                before_dispatch: true,
            })
        }
    };
    let advance = async {
        let mut corrections: Vec<(NativeResourceDraft, DecisionCorrection)> = Vec::new();
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        let mut evaluation_failures = Vec::new();
        for (agent, draft) in decisions {
            // Energy-skipped residents have no reservation, request or draw.
            let Some(reserved) = turn
                .requests()
                .iter()
                .find(|r| r.execution_id() == draft.generation_id())
            else {
                continue;
            };
            match gateway
                .execute_decision(&draft, reserved, flight, clock, cancel.clone())
                .await
            {
                Ok(decision) => {
                    record_decision(store, &mut turn, &agent, draft.generation_id(), decision)
                        .await?
                }
                Err(error) if retry_policy == TurnRetryPolicy::Observation => {
                    let retried = Box::pin(retry_turn_generation(
                        store,
                        gateway,
                        &mut turn,
                        draft,
                        error,
                        tokio::time::Instant::now(),
                        flight,
                        clock,
                        &cancel,
                        retry_policy,
                    ))
                    .await?;
                    let RetriedTurnResult::Decision(execution, decision) = retried else {
                        return Err(Error::InvariantViolation.into());
                    };
                    record_decision(store, &mut turn, &agent, &execution, decision).await?;
                }
                #[cfg(all(
                    windows,
                    any(feature = "app-shell", feature = "local-evaluation-cli", test)
                ))]
                Err(error)
                    if gateway.selected_budget.is_some() && evaluation_transport_failure(error) =>
                {
                    let retried = Box::pin(retry_turn_generation(
                        store,
                        gateway,
                        &mut turn,
                        draft,
                        error,
                        tokio::time::Instant::now(),
                        flight,
                        clock,
                        &cancel,
                        retry_policy,
                    ))
                    .await?;
                    let RetriedTurnResult::Decision(execution, decision) = retried else {
                        return Err(Error::InvariantViolation.into());
                    };
                    record_decision(store, &mut turn, &agent, &execution, decision).await?;
                }
                #[cfg(all(
                    windows,
                    any(feature = "app-shell", feature = "local-evaluation-cli", test)
                ))]
                Err(error) if gateway.selected_budget.is_some() && retry_format_failure(error) => {
                    evaluation_failures.push((agent, draft, error, tokio::time::Instant::now()));
                }
                Err(ResourceGatewayFailure::Result(failure)) => {
                    let Some(correction) = DecisionCorrection::for_failure(failure) else {
                        return Err(ResourceGatewayFailure::Result(failure).into());
                    };
                    corrections.push((draft, correction));
                }
                Err(error) => return Err(error.into()),
            }
        }
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        for (agent, draft, error, confirmed) in evaluation_failures {
            let retried = Box::pin(retry_turn_generation(
                store,
                gateway,
                &mut turn,
                draft,
                error,
                confirmed,
                flight,
                clock,
                &cancel,
                retry_policy,
            ))
            .await?;
            let RetriedTurnResult::Decision(execution, decision) = retried else {
                return Err(Error::InvariantViolation.into());
            };
            record_decision(store, &mut turn, &agent, &execution, decision).await?;
        }
        if !corrections.is_empty() {
            if !signal.is_current() || !current(flight, &cancel) {
                return Err(Error::GateClosed.into());
            }
            gateway.refresh(clock).await.map_err(Abort::Failure)?;
            let mut drafts = Vec::new();
            let mut requests = Vec::new();
            for (draft, correction) in corrections {
                draft.validate_source(store).await?;
                let original = draft.generation_id().to_owned();
                let corrected = draft.correct_decision(correction)?;
                if !corrected.postpaid_context_fits()? {
                    return Err(Error::ModelContextExceeded.into());
                }
                requests.push((original, corrected.postpaid_turn_request()?));
                drafts.push(corrected);
            }
            let reserved = store
                .register_decision_corrections(&turn, requests, clock, utc(clock)?)
                .await?;
            for (draft, reservation) in drafts.iter().zip(&reserved) {
                if !signal.is_current() || !current(flight, &cancel) {
                    return Err(Error::GateClosed.into());
                }
                let decision = gateway
                    .execute_decision(draft, reservation, flight, clock, cancel.clone())
                    .await
                    .map_err(Abort::Failure)?;
                record_decision(
                    store,
                    &mut turn,
                    draft.agent_id(),
                    reservation.execution_id(),
                    decision,
                )
                .await?;
            }
        }
        let utterances = store
            .prepare_utterance_drafts(&turn, signal.clone())
            .await?;
        let mut candidates: Vec<(_, PreparedResourceRequest)> = Vec::new();
        for mut draft in utterances {
            if retry_policy == TurnRetryPolicy::Observation {
                draft.observe_turn_generation();
            }
            if !draft.postpaid_context_fits()? {
                return Err(Error::ModelContextExceeded.into());
            }
            let request = draft.postpaid_turn_request()?;
            let agent = request
                .agent_id()
                .ok_or(Error::InvariantViolation)?
                .to_owned();
            let settled = energy(store, &agent).await?;
            let ready = match request.energy_admission(settled)? {
                EnergyAdmission::Ready => true,
                EnergyAdmission::Insufficient => false,
                EnergyAdmission::ExceedsCapacity => return Err(Abort::Capacity(agent)),
            };
            turn.machine_mut()
                .refresh_candidate(&agent, settled, ready)?;
            if ready {
                candidates.push((draft, request));
            }
        }
        #[cfg(feature = "diagnostic-dev")]
        if store.resources().diagnostics_enabled() {
            match turn.machine().lottery_weights() {
                Ok(weights) => {
                    for (agent, weight) in weights {
                        store.resources().trace(|| {
                            Some(crate::diagnostic::Event::LotteryCandidate {
                                turn_id: uuid::Uuid::parse_str(turn.turn_id()).ok()?,
                                agent_id: uuid::Uuid::parse_str(&agent).ok()?,
                                weight: weight.to_string(),
                            })
                        });
                    }
                }
                Err(_) => store.resources().trace(|| None),
            }
        }
        let total = turn.machine().total_weight()?;
        let draw = if total == 0 {
            0
        } else {
            uniform_below_u128(random, total)?
        };
        crate::profile::measure_sync(
            crate::profile::Operation::SpeakerLottery,
            crate::profile::Ids::default(),
            || turn.machine_mut().arbitrate(draw),
        )?;
        #[cfg(feature = "diagnostic-dev")]
        store.resources().trace(|| {
            Some(crate::diagnostic::Event::Lottery {
                turn_id: uuid::Uuid::parse_str(turn.turn_id()).ok()?,
                total: total.to_string(),
                draw: (total > 0).then(|| draw.to_string()),
                winner: match turn.machine().pending_speaker() {
                    Some(id) => Some(uuid::Uuid::parse_str(id).ok()?),
                    None => None,
                },
            })
        });
        if let Some(speaker) = turn.machine().pending_speaker() {
            let index = candidates
                .iter()
                .position(|(_, r)| r.agent_id() == Some(speaker))
                .ok_or(Error::InvariantViolation)?;
            let (draft, request) = candidates.swap_remove(index);
            let reservation = match store
                .reserve_turn_utterance(&turn, request, clock, utc(clock)?)
                .await
            {
                Ok(reservation) => reservation,
                Err(Error::BudgetInsufficient) => return Err(Abort::Dormant),
                Err(error) => return Err(error.into()),
            };
            turn.machine_mut().take_utterance()?;
            let text = match gateway
                .execute_utterance(&draft, &reservation, flight, clock, cancel.clone())
                .await
            {
                Ok(text) => text,
                Err(error) if retry_policy == TurnRetryPolicy::Observation => {
                    let retried = Box::pin(retry_turn_generation(
                        store,
                        gateway,
                        &mut turn,
                        draft,
                        error,
                        tokio::time::Instant::now(),
                        flight,
                        clock,
                        &cancel,
                        retry_policy,
                    ))
                    .await?;
                    let RetriedTurnResult::Utterance(text) = retried else {
                        return Err(Error::InvariantViolation.into());
                    };
                    text
                }
                #[cfg(all(
                    windows,
                    any(feature = "app-shell", feature = "local-evaluation-cli", test)
                ))]
                Err(error)
                    if gateway.selected_budget.is_some()
                        && (retry_format_failure(error) || evaluation_transport_failure(error)) =>
                {
                    let retried = Box::pin(retry_turn_generation(
                        store,
                        gateway,
                        &mut turn,
                        draft,
                        error,
                        tokio::time::Instant::now(),
                        flight,
                        clock,
                        &cancel,
                        retry_policy,
                    ))
                    .await?;
                    let RetriedTurnResult::Utterance(text) = retried else {
                        return Err(Error::InvariantViolation.into());
                    };
                    text
                }
                Err(error) => return Err(error.into()),
            };
            turn.machine_mut().finish_utterance(Ok(text))?;
        }
        Ok(())
    };
    // The experiment's debug tests poll this large future inside the driver
    // and profiling futures on the same test thread.
    #[cfg(all(test, feature = "experiment-dev"))]
    let advance = Box::pin(advance);
    let advance: Result<(), Abort> = advance.await;
    let mut failure = None;
    match &advance {
        Err(Abort::Failure(error)) => {
            failure = Some(*error);
            turn.machine_mut().fail_unpublished();
        }
        Err(Abort::Dormant | Abort::Capacity(_)) => turn.machine_mut().interrupt_unpublished(),
        Ok(()) => {}
    }
    if !current(flight, &cancel) {
        turn.machine_mut().interrupt_unpublished();
    }
    cleanup(store, &turn).await?;
    let receipt = match store
        .commit_turn_checked(&mut turn, || current(flight, &cancel))
        .await
    {
        Ok(receipt) => receipt,
        Err(error) => {
            // Never leave a tentative normal result after a final source or
            // accounting fence fails. Durable facts remain independently paid.
            failure = Some(error.into());
            turn.machine_mut().fail_unpublished();
            store
                .commit_turn_checked(&mut turn, || current(flight, &cancel))
                .await?
        }
    };
    Ok(match advance {
        Err(Abort::Dormant) => ResourceTurnOutcome::Dormant,
        Err(Abort::Capacity(agent_id)) => ResourceTurnOutcome::EnergyRequestExceedsCapacity {
            agent_id,
            before_dispatch: false,
        },
        _ => ResourceTurnOutcome::Completed { receipt, failure },
    })
}
