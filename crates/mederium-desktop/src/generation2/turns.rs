//! Atomic normal publication and autonomous recovery. No HTTP/renderer source.
#[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
mod evaluation_retry;
mod retry;
pub(crate) use retry::ObservationRetryEvidence;
#[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
use retry::TurnRetry;

use super::{
    scene::{self, NativeScene, Publication},
    *,
};
use crate::resource_ledger::{
    PreparedResourceRequest, ReservedResourceRequest, ResourceClockSession, TokenPurpose,
};
use crate::{dispatch_permit::DispatchPermit, resource_binding::TurnDraftSource};
use mederium_domain::configuration::ObservationScope;
use mederium_domain::resources::{
    activity::{Activity, ActivityKind},
    energy::{estimated_speech_tokens, Energy, EnergyAdmission, StaminaLevel, DEFAULT_BALANCE},
    recovery::{plan_recovery, RecoveryOutcome, ResidentEnergy, Vigor},
};
use mederium_engine::resource_turn::{Context, Outcome, Turn};
use serde_json::{json, Value};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct DecisionMemoryBoundaries<'a> {
    pub turn_ends: &'a [(i64, usize)],
    pub pending_publications: usize,
}

pub struct TurnPreparation {
    owner: uuid::Uuid,
    id: String,
    state: NativeScene,
    contexts: Vec<Context>,
}
impl TurnPreparation {
    pub fn scope(&self) -> &ObservationScope {
        &self.state.scope
    }

    pub(crate) fn readiness_fingerprint(&self) -> &str {
        &self.state.static_fingerprint
    }
    pub(crate) fn decision_memory_boundaries(
        &self,
        agent: &str,
    ) -> Result<DecisionMemoryBoundaries<'_>, Error> {
        let turns = self
            .state
            .experience_turn_ends
            .get(agent)
            .ok_or(Error::InvariantViolation)?;
        Ok(DecisionMemoryBoundaries {
            turn_ends: turns,
            pending_publications: self.state.publications.len(),
        })
    }

    pub fn contexts(&self) -> &[Context] {
        &self.contexts
    }
}
struct FrozenResident {
    id: String,
    name: String,
    activity: Option<Activity>,
    level: StaminaLevel,
    capacity: i64,
}
pub struct ActiveTurn {
    owner: uuid::Uuid,
    id: String,
    number: i64,
    scope: ObservationScope,
    static_fingerprint: String,
    residents: Vec<FrozenResident>,
    publications: Vec<Publication>,
    vigor: Vigor,
    selected: BTreeSet<String>,
    requests: Vec<ReservedResourceRequest>,
    machine: Turn,
    free: bool,
    postpaid: bool,
    pub(crate) evaluation_retries: bool,
}
impl ActiveTurn {
    pub fn turn_id(&self) -> &str {
        &self.id
    }
    pub fn requests(&self) -> &[ReservedResourceRequest] {
        &self.requests
    }
    pub fn machine(&self) -> &Turn {
        &self.machine
    }
    pub fn machine_mut(&mut self) -> &mut Turn {
        &mut self.machine
    }
}
pub enum TurnStart {
    Active(Box<ActiveTurn>),
    Dormant,
    EnergyRequestExceedsCapacity { agent_id: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnReceipt {
    pub turn_id: String,
    pub number: i64,
    pub outcome: String,
}
fn id(value: &str) -> Result<(), Error> {
    if uuid::Uuid::parse_str(value).is_ok_and(|id| !id.is_nil() && id.to_string() == value) {
        Ok(())
    } else {
        Err(Error::InvalidInput)
    }
}
fn outcome_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Spoken => "spoken",
        Outcome::Silent => "silent",
        Outcome::Failed => "failed",
        Outcome::Interrupted => "interrupted",
    }
}
async fn active_turn_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &ObservationScope,
    excluding: Option<&str>,
) -> Result<bool, Error> {
    // Legacy orphaned work must be resolved before admitting any new turn.
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM simulation_turns t
          LEFT JOIN observation_turn_origins o ON o.turn_id=t.id
          WHERE t.outcome IS NULL AND t.id IS NOT ?1
            AND (o.place_id=?2 OR o.turn_id IS NULL))",
    )
    .bind(excluding)
    .bind(scope.place_id.as_str())
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}

async fn require_idle_place(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &ObservationScope,
) -> Result<(), Error> {
    if active_turn_in(tx, scope, None).await? {
        return Err(Error::Conflict);
    }
    Ok(())
}
async fn append(
    tx: &mut Transaction<'_, Sqlite>,
    turn: &str,
    subject: Option<&str>,
    visibility: &str,
    kind: &str,
    payload: Value,
    recipients: &[String],
) -> Result<(), Error> {
    let event = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,?,?,?)").bind(&event).bind(turn).bind(subject).bind(visibility).bind(kind).bind(payload.to_string()).execute(&mut **tx).await.map_err(storage)?;
    for agent in recipients {
        sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
            .bind(agent)
            .bind(&event)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    Ok(())
}
fn proposal(turn: &ActiveTurn) -> Result<(String, &'static str), Error> {
    let outcome = outcome_name(turn.machine.outcome().ok_or(Error::Conflict)?);
    let activities: Vec<_> = turn
        .machine
        .activity_updates()
        .into_iter()
        .map(|(id, a)| json!({"id":id,"text":a.text(),"kind":a.kind().value()}))
        .collect();
    let private: Vec<_> = turn
        .machine
        .private_experiences()
        .into_iter()
        .map(|e| {
            let (kind, payload) = crate::scene_storage::experience_payload(&e.experience);
            json!({"id":e.agent_id,"kind":kind,"payload":payload})
        })
        .collect();
    let hash = scene::hash(
        &json!({"source":turn.static_fingerprint,"outcome":outcome,"utterance":turn.machine.utterance(),"activities":activities,"private":private}),
    )?;
    Ok((hash, outcome))
}
impl Generation2Store {
    /// Native actor preparation only. It may count these immutable contexts,
    /// then must submit every resident's prepared safe bound together.
    pub async fn prepare_turn(&self, turn_id: &str) -> Result<TurnPreparation, Error> {
        self.prepare_turn_in(turn_id, None).await
    }

    pub async fn prepare_turn_for(
        &self,
        turn_id: &str,
        scope: &ObservationScope,
    ) -> Result<TurnPreparation, Error> {
        self.prepare_turn_in(turn_id, Some(scope)).await
    }

    async fn prepare_turn_in(
        &self,
        turn_id: &str,
        scope: Option<&ObservationScope>,
    ) -> Result<TurnPreparation, Error> {
        id(turn_id)?;
        let mut tx = self.resources.pool.begin().await.map_err(storage)?;
        #[cfg(test)]
        if self.trial_preparations.lock().unwrap().is_some() {
            let number =
                sqlx::query_scalar("SELECT COALESCE(max(number),0)+1 FROM simulation_turns")
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            self.trial_preparations
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .push(number);
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM simulation_turns WHERE id=?)")
                .bind(turn_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if exists {
            return Err(Error::Conflict);
        }
        let state = match scope {
            Some(scope) => scene::load_scoped_in(&mut tx, scope).await?,
            None => scene::load_in(&mut tx).await?,
        };
        require_idle_place(&mut tx, &state.scope).await?;
        let contexts = Turn::new(state.scene.clone())?.decision_contexts();
        if contexts.is_empty() {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        Ok(TurnPreparation {
            owner: self.resources.owner_instance(),
            id: turn_id.into(),
            state,
            contexts,
        })
    }
    pub async fn prepare_decision_drafts(
        &self,
        preparation: &TurnPreparation,
        signal: crate::dispatch_permit::SignalPermit,
    ) -> Result<Vec<crate::resource_binding::NativeResourceDraft>, Error> {
        if preparation.owner != self.resources.owner_instance() || !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let mut tx = self.resources.pool.begin().await.map_err(storage)?;
        require_idle_place(&mut tx, preparation.scope()).await?;
        let current = scene::load_scoped_in(&mut tx, preparation.scope()).await?;
        if current.fingerprint != preparation.state.fingerprint || current.mode != "Native" {
            return Err(Error::StaleBudgetSnapshot);
        }
        let mut drafts = Vec::new();
        for context in &preparation.contexts {
            let memory = current
                .agents
                .get(&context.agent_id)
                .ok_or(Error::StaleBudgetSnapshot)?
                .1;
            drafts.push(
                crate::resource_binding::NativeResourceDraft::for_turn_in(
                    self,
                    &mut tx,
                    signal.clone(),
                    context,
                    TurnDraftSource {
                        id: preparation.id.clone(),
                        static_fingerprint: current.static_fingerprint.clone(),
                        scope: current.scope.clone(),
                        retry: false,
                        evaluation_retry: false,
                        observation_retry: false,
                    },
                    memory,
                )
                .await?,
            );
        }
        tx.commit().await.map_err(storage)?;
        Ok(drafts)
    }
    /// Count every prospective speaker before the one unbiased draw. Only the
    /// winner later obtains an execution link and a resource reservation.
    pub async fn prepare_utterance_drafts(
        &self,
        turn: &ActiveTurn,
        signal: crate::dispatch_permit::SignalPermit,
    ) -> Result<Vec<crate::resource_binding::NativeResourceDraft>, Error> {
        if turn.owner != self.resources.owner_instance() || !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let contexts = turn.machine.prospective_utterances()?;
        let mut tx = self.resources.pool.begin().await.map_err(storage)?;
        self.validate_turn_draft_in(
            &mut tx,
            &turn.id,
            &turn.scope,
            &turn.static_fingerprint,
            None,
            None,
            false,
        )
        .await?;
        Self::settled_turn_requests_in(&mut tx, turn).await?;
        let current = scene::load_scoped_in(&mut tx, &turn.scope).await?;
        let mut drafts = Vec::new();
        for context in contexts {
            let memory = current
                .agents
                .get(&context.agent_id)
                .ok_or(Error::StaleBudgetSnapshot)?
                .1;
            drafts.push(
                crate::resource_binding::NativeResourceDraft::for_turn_in(
                    self,
                    &mut tx,
                    signal.clone(),
                    &context,
                    TurnDraftSource {
                        id: turn.id.clone(),
                        static_fingerprint: turn.static_fingerprint.clone(),
                        scope: turn.scope.clone(),
                        retry: false,
                        evaluation_retry: false,
                        observation_retry: false,
                    },
                    memory,
                )
                .await?,
            );
        }
        tx.commit().await.map_err(storage)?;
        Ok(drafts)
    }
    pub(crate) async fn validate_turn_draft_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        turn: &str,
        scope: &ObservationScope,
        fingerprint: &str,
        dispatch: Option<(&str, &str, TokenPurpose)>,
        retry: Option<&str>,
        evaluation_retry: bool,
    ) -> Result<(), Error> {
        let current = scene::load_scoped_for_turn_in(tx, scope, retry).await?;
        if current.static_fingerprint != fingerprint || current.mode != "Native" {
            return Err(Error::StaleBudgetSnapshot);
        }
        let terminal: Option<Option<String>> = sqlx::query_scalar(
            "SELECT t.outcome FROM simulation_turns t
                 JOIN observation_turn_origins o ON o.turn_id=t.id
                 WHERE t.id=? AND o.world_id=? AND o.place_id=?",
        )
        .bind(turn)
        .bind(scope.world_id.as_str())
        .bind(scope.place_id.as_str())
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        if terminal.as_ref().is_some_and(Option::is_some) {
            return Err(Error::GateClosed);
        }
        if let Some((execution, agent, purpose)) = dispatch {
            let linked: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT 1 FROM generation2_turn_executions WHERE execution_id=?1 AND turn_id=?2 AND agent_id=?3 AND role=?4
                   UNION ALL SELECT 1 FROM resource_decision_corrections WHERE execution_id=?1 AND turn_id=?2 AND agent_id=?3 AND ?4='Decision'
                   UNION ALL SELECT 1 FROM resource_turn_retries r JOIN generation2_turn_executions x ON x.execution_id=r.original_execution_id
                     WHERE r.execution_id=?1 AND x.turn_id=?2 AND x.agent_id=?3 AND x.role=?4
                   UNION ALL SELECT 1 FROM observation_generation_retries r JOIN generation2_turn_executions x
                     ON x.execution_id=r.root_execution_id
                     WHERE r.execution_id=?1 AND x.turn_id=?2 AND x.agent_id=?3 AND x.role=?4
                       AND NOT EXISTS(SELECT 1 FROM observation_generation_retries n WHERE n.previous_execution_id=r.execution_id)
                 )",
            )
            .bind(execution).bind(turn).bind(agent).bind(purpose.value())
            .fetch_one(&mut **tx).await.map_err(storage)?;
            let linked = if linked || !evaluation_retry {
                linked
            } else {
                sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM selected_evaluation_retries a
                       JOIN generation2_turn_executions x ON x.execution_id=a.root_execution_id
                       WHERE a.execution_id=? AND x.turn_id=? AND x.agent_id=? AND x.role=?
                       AND NOT EXISTS(SELECT 1 FROM selected_evaluation_retries n
                                      WHERE n.previous_execution_id=a.execution_id))",
                )
                .bind(execution)
                .bind(turn)
                .bind(agent)
                .bind(purpose.value())
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?
            };
            if !linked || terminal != Some(None) {
                return Err(Error::GateClosed);
            }
        } else if active_turn_in(tx, scope, Some(turn)).await? {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
    pub async fn begin_turn(
        &self,
        preparation: TurnPreparation,
        requests: Vec<PreparedResourceRequest>,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<TurnStart, Error> {
        if preparation.owner != self.resources.owner_instance() {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM simulation_turns WHERE id=?)")
                .bind(&preparation.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if exists {
            return Err(Error::Conflict);
        }
        require_idle_place(&mut tx, preparation.scope()).await?;
        let lifecycle: Option<String> =
            sqlx::query_scalar("SELECT lifecycle FROM place_checkpoints WHERE place_id=?")
                .bind(preparation.scope().place_id.as_str())
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if lifecycle.as_deref() != Some("Running") {
            return Err(Error::GateClosed);
        }
        let current = scene::load_scoped_in(&mut tx, preparation.scope()).await?;
        if current.fingerprint != preparation.state.fingerprint {
            return Err(Error::StaleBudgetSnapshot);
        }
        let mut state = preparation.state;
        if requests.len()
            != state
                .scene
                .residents
                .iter()
                .filter(|r| r.can_decide)
                .count()
        {
            return Err(Error::InvalidInput);
        }
        let mut agents = BTreeSet::new();
        let mut execution_ids = BTreeSet::new();
        let mut eligible = Vec::new();
        let mut selected = BTreeSet::new();
        let mut minimum_energy = None::<i64>;
        let mut counted_only = true;
        for request in requests {
            let agent = request.agent_id().ok_or(Error::InvalidInput)?.to_owned();
            if request.turn_id() != Some(preparation.id.as_str())
                || request.purpose() != TokenPurpose::Decision
                || !agents.insert(agent.clone())
                || !execution_ids.insert(request.execution_id().to_owned())
            {
                return Err(Error::InvalidInput);
            }
            let expected = state.agents.get(&agent).ok_or(Error::InvalidInput)?;
            let facts = request.identity().facts();
            if facts.agent_revision != Some(expected.0)
                || facts.memory_revision != Some(expected.1)
                || facts.prompt_version != crate::resource_decision_contract::DECISION_VERSION
            {
                return Err(Error::StaleBudgetSnapshot);
            }
            if state.mode == "Native" {
                if !request.is_postpaid() {
                    self.resources
                        .check_turn_count_in(&mut tx, &request, session, utc)
                        .await?;
                }
                let effective =
                    crate::resource_model::effective_profile_id_for_agent_in(&mut tx, &agent)
                        .await?;
                let actual=sqlx::query("SELECT a.model_profile_id,p.revision AS profile_revision,p.connection_id,json_extract(p.data,'$.modelId') AS model_id,c.revision AS connection_revision FROM agents a JOIN active_model_profiles p ON p.id=? JOIN connections c ON c.id=p.connection_id WHERE a.id=?").bind(&effective).bind(&agent).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::ModelContractMissing)?;
                let model = crate::resource_model::load_in(&mut tx, &facts.profile_id).await?;
                if model.contract().revision() != facts.contract_revision
                    || model.model_name() != facts.model_name
                    || model.profile().count_towards_world_budget
                        != facts.count_towards_world_budget
                {
                    return Err(Error::StaleBudgetSnapshot);
                }
                if actual.get::<String, _>("model_profile_id") != facts.profile_id
                    || actual.get::<String, _>("connection_id") != facts.connection_id
                    || actual.get::<String, _>("model_id") != facts.model_id
                    || actual.get::<i64, _>("profile_revision") != facts.profile_revision
                    || actual.get::<i64, _>("connection_revision") != facts.connection_revision
                {
                    return Err(Error::StaleBudgetSnapshot);
                }
            }
            let resident = state
                .scene
                .residents
                .iter_mut()
                .find(|r| r.id == agent)
                .ok_or(Error::InvalidInput)?;
            if !resident.can_decide {
                return Err(Error::InvalidInput);
            }
            counted_only &= !request.is_postpaid();
            let threshold = request.energy_threshold();
            minimum_energy = Some(minimum_energy.map_or(threshold, |n| n.min(threshold)));
            match request.energy_admission(resident.energy)? {
                EnergyAdmission::ExceedsCapacity => {
                    return Ok(TurnStart::EnergyRequestExceedsCapacity { agent_id: agent })
                }
                EnergyAdmission::Insufficient => resident.can_decide = false,
                EnergyAdmission::Ready => {
                    selected.insert(agent);
                    eligible.push(request);
                }
            }
        }
        let free = eligible.is_empty();
        let reserved = if free {
            if !self
                .resources
                .recovery_turn_in(
                    &mut tx,
                    state.scope.world_id.as_str(),
                    minimum_energy,
                    counted_only,
                    session,
                    utc,
                )
                .await?
            {
                super::observation_coordinator::record_dormant_in(&mut tx, &state.scope).await?;
                tx.commit().await.map_err(storage)?;
                return Ok(TurnStart::Dormant);
            }
            vec![]
        } else {
            sqlx::query("SAVEPOINT normal_cohort")
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            match self
                .resources
                .reserve_turn_in(
                    &mut tx,
                    state.scope.world_id.as_str(),
                    state.budget_revision,
                    eligible,
                    session,
                    utc,
                )
                .await
            {
                Ok(reserved) => {
                    sqlx::query("RELEASE normal_cohort")
                        .execute(&mut *tx)
                        .await
                        .map_err(storage)?;
                    reserved
                }
                Err(Error::BudgetInsufficient) => {
                    sqlx::query("ROLLBACK TO normal_cohort")
                        .execute(&mut *tx)
                        .await
                        .map_err(storage)?;
                    sqlx::query("RELEASE normal_cohort")
                        .execute(&mut *tx)
                        .await
                        .map_err(storage)?;
                    super::observation_coordinator::record_dormant_in(&mut tx, &state.scope)
                        .await?;
                    tx.commit().await.map_err(storage)?;
                    return Ok(TurnStart::Dormant);
                }
                Err(error) => return Err(error),
            }
        };
        let previous: i64 =
            sqlx::query_scalar("SELECT COALESCE(max(number),0) FROM simulation_turns")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let number = previous.checked_add(1).ok_or(Error::Overflow)?;
        let ids: Vec<String> = state.scene.residents.iter().map(|r| r.id.clone()).collect();
        let archive = json!({
            "worldId": state.scope.world_id.as_str(),
            "placeId": state.scope.place_id.as_str(),
            "sourceHash": state.static_fingerprint,
            "agents": state.scene.residents.iter().map(|r| json!({"id": r.id, "name": r.name})).collect::<Vec<_>>()
        });
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES(?,?,?,?)",
        )
        .bind(&preparation.id)
        .bind(number)
        .bind(archive.to_string())
        .bind(json!(ids).to_string())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        for request in &reserved {
            let agent: String =
                sqlx::query_scalar("SELECT agent_id FROM resource_executions WHERE id=?")
                    .bind(request.execution_id())
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            sqlx::query("INSERT INTO generation2_turn_executions VALUES(?,?,?,'Decision')")
                .bind(request.execution_id())
                .bind(&preparation.id)
                .bind(agent)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        if free {
            let minimum = minimum_energy.ok_or(Error::GateClosed)?;
            sqlx::query("INSERT INTO turn_no_inference_witness VALUES(?,?,?,?,?)")
                .bind(&preparation.id)
                .bind(state.scope.world_id.as_str())
                .bind(state.budget_revision)
                .bind(minimum)
                .bind(&state.fingerprint)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        let residents = state
            .scene
            .residents
            .iter()
            .map(|r| FrozenResident {
                id: r.id.clone(),
                name: r.name.clone(),
                activity: r.activity.clone(),
                level: r.energy.level(),
                capacity: r.energy.capacity(),
            })
            .collect();
        #[cfg(feature = "diagnostic-dev")]
        let diagnostic_starts: Vec<_> = if self.resources.diagnostics_enabled() {
            state
                .scene
                .residents
                .iter()
                .map(|r| {
                    use crate::diagnostic::Event;
                    Some(Event::ResidentStart {
                        turn_id: uuid::Uuid::parse_str(&preparation.id).ok()?,
                        agent_id: uuid::Uuid::parse_str(&r.id).ok()?,
                        level: r.energy.level().value(),
                        capacity: r.energy.capacity(),
                        raw: r.energy.raw(),
                        held: r.energy.held(),
                        activity_kind: Activity::recovery_kind(r.activity.as_ref()).into(),
                        fatigue: r.energy.fatigue().into(),
                        decision_selected: selected.contains(&r.id),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let machine = Turn::new(state.scene)?;
        let active = ActiveTurn {
            owner: self.resources.owner_instance(),
            id: preparation.id,
            number,
            scope: state.scope,
            static_fingerprint: state.static_fingerprint,
            residents,
            publications: state.publications,
            vigor: state.vigor,
            selected,
            requests: reserved,
            machine,
            free,
            postpaid: !counted_only,
            evaluation_retries: false,
        };
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        {
            self.resources.trace(|| {
                Some(crate::diagnostic::Event::TurnStart {
                    turn_id: uuid::Uuid::parse_str(&active.id).ok()?,
                    world_id: uuid::Uuid::parse_str(active.scope.world_id.as_str()).ok()?,
                    number: active.number,
                    vigor: active.vigor.into(),
                })
            });
            for observation in diagnostic_starts {
                self.resources.trace(|| observation);
            }
        }
        Ok(TurnStart::Active(Box::new(active)))
    }
    /// One winner only; this reservation does not authorize a network send.
    pub async fn reserve_turn_utterance(
        &self,
        turn: &ActiveTurn,
        request: PreparedResourceRequest,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<ReservedResourceRequest, Error> {
        if turn.owner != self.resources.owner_instance() {
            return Err(Error::GateClosed);
        }
        let speaker = turn.machine.pending_speaker().ok_or(Error::Conflict)?;
        if request.purpose() != TokenPurpose::Utterance
            || request.turn_id() != Some(turn.id.as_str())
            || request.agent_id() != Some(speaker)
            || request.identity().facts().prompt_version
                != crate::resource_decision_contract::UTTERANCE_VERSION
        {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns t
            JOIN observation_turn_origins o ON o.turn_id=t.id
            JOIN place_checkpoints c ON c.place_id=o.place_id
            WHERE t.id=? AND o.place_id=? AND t.outcome IS NULL AND c.lifecycle='Running')",
        )
        .bind(&turn.id)
        .bind(turn.scope.place_id.as_str())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !active {
            return Err(Error::GateClosed);
        }
        let state = scene::load_scoped_in(&mut tx, &turn.scope).await?;
        if state.static_fingerprint != turn.static_fingerprint {
            return Err(Error::StaleBudgetSnapshot);
        }
        Self::settled_turn_requests_in(&mut tx, turn).await?;
        if state.mode == "Native" && !request.is_postpaid() {
            self.resources
                .check_turn_count_in(&mut tx, &request, session, utc)
                .await?;
        }
        let previous: Option<(String, bool)>=sqlx::query_as("SELECT e.identity,e.reservation_total IS NULL FROM generation2_turn_executions x JOIN resource_executions e ON e.id=x.execution_id WHERE x.turn_id=? AND x.agent_id=? AND x.role='Decision'").bind(&turn.id).bind(speaker).fetch_optional(&mut *tx).await.map_err(storage)?;
        let (previous, was_postpaid) = previous.ok_or(Error::InvariantViolation)?;
        if request.is_postpaid() != was_postpaid {
            return Err(Error::StaleBudgetSnapshot);
        }
        let previous: Value = serde_json::from_str(&previous).map_err(|_| Error::Storage)?;
        let actual =
            serde_json::to_value(request.identity().facts()).map_err(|_| Error::Storage)?;
        // Only the prompt and its payload change between these two calls.
        for key in [
            "connectionId",
            "connectionName",
            "profileId",
            "modelId",
            "modelName",
            "connectionRevision",
            "profileRevision",
            "countTowardsWorldBudget",
            "contractRevision",
            "routeRevision",
            "credentialRevision",
            "agentRevision",
            "memoryRevision",
            "safetySha256",
        ] {
            if previous[key] != actual[key] {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        let exists: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM generation2_turn_executions WHERE turn_id=? AND role='Utterance')").bind(&turn.id).fetch_one(&mut *tx).await.map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        let mut reserved = self
            .resources
            .reserve_turn_in(
                &mut tx,
                turn.scope.world_id.as_str(),
                state.budget_revision,
                vec![request],
                session,
                utc,
            )
            .await?;
        let request = reserved.pop().ok_or(Error::InvariantViolation)?;
        sqlx::query("INSERT INTO generation2_turn_executions VALUES(?,?,?,'Utterance')")
            .bind(request.execution_id())
            .bind(&turn.id)
            .bind(speaker)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(request)
    }
    pub(crate) async fn register_decision_corrections(
        &self,
        turn: &ActiveTurn,
        requests: Vec<(String, PreparedResourceRequest)>,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<Vec<ReservedResourceRequest>, Error> {
        if turn.owner != self.resources.owner_instance() || !turn.postpaid || requests.is_empty() {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.validate_turn_draft_in(
            &mut tx,
            &turn.id,
            &turn.scope,
            &turn.static_fingerprint,
            None,
            None,
            false,
        )
        .await?;
        let allowed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns t
             JOIN observation_turn_origins o ON o.turn_id=t.id
             JOIN place_checkpoints c ON c.place_id=o.place_id
             WHERE t.id=? AND o.place_id=? AND t.outcome IS NULL AND c.lifecycle='Running')
             AND NOT EXISTS(SELECT 1 FROM resource_decision_corrections WHERE turn_id=?)",
        )
        .bind(&turn.id)
        .bind(turn.scope.place_id.as_str())
        .bind(&turn.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !allowed {
            return Err(Error::GateClosed);
        }
        // Inspect the complete first cohort, including outcomes that could not
        // be sent or accounted. Only the narrowly allowlisted failure qualifies.
        let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT e.id,e.agent_id,e.identity,
               CASE WHEN r.status='Invalid' THEN COALESCE(l.basis, d.code) END
             FROM generation2_turn_executions x JOIN resource_executions e ON e.id=x.execution_id
             JOIN resource_communication_facts c ON c.execution_id=e.id AND c.status='Response'
             JOIN resource_header_facts h ON h.execution_id=e.id AND h.http_status BETWEEN 200 AND 299
             JOIN resource_result_facts r ON r.execution_id=e.id
             JOIN resource_effective_usage u ON u.execution_id=e.id AND u.total IS NOT NULL
             LEFT JOIN resource_decision_failures d ON d.execution_id=e.id
             LEFT JOIN resource_result_failures f ON f.execution_id=e.id
             LEFT JOIN resource_decision_output_limits l ON l.execution_id=e.id
             WHERE x.turn_id=? AND x.role='Decision' AND e.reservation_total IS NULL
             AND (r.status='Valid' OR (r.status='Invalid' AND (
               (f.failure='PurposeContract' AND d.code='ActivityKindOnlyChange')
               OR (f.failure='Truncated' AND l.basis IS NOT NULL
                   AND json_extract(u.evidence,'$.output.source')='Reported'
                   AND json_extract(u.evidence,'$.output.tokens')=l.sent_limit))))
             AND NOT EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id
               AND NOT EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=e.id
                 AND v.account=a.account AND v.usage_revision=u.revision))",
        ).bind(&turn.id).fetch_all(&mut *tx).await.map_err(storage)?;
        if rows.len() != turn.selected.len()
            || rows
                .iter()
                .any(|(_, agent, _, _)| !turn.selected.contains(agent))
        {
            return Err(Error::AccountingReviewRequired);
        }
        let mut targets: BTreeMap<_, _> = rows
            .into_iter()
            .filter_map(|(id, agent, identity, code)| {
                code.map(|code| (id, (agent, identity, code)))
            })
            .collect();
        if targets.len() != requests.len() {
            return Err(Error::GateClosed);
        }
        let mut links = Vec::new();
        for (original, request) in &requests {
            let (agent, identity, code) = targets.remove(original).ok_or(Error::GateClosed)?;
            use crate::{
                resource_payload::DecisionCorrection, resource_response::OutputLimitBasis,
            };
            let correction = match code.as_str() {
                "ActivityKindOnlyChange" => DecisionCorrection::ActivityKind,
                value => DecisionCorrection::OutputLimit(
                    OutputLimitBasis::parse(value).ok_or(Error::GateClosed)?,
                ),
            };
            let mut previous: crate::resource_ledger::NativeRequestFacts =
                serde_json::from_str(&identity).map_err(|_| Error::Storage)?;
            let actual = request.identity().facts();
            if !request.is_postpaid()
                || request.purpose() != TokenPurpose::Decision
                || request.turn_id() != Some(&turn.id)
                || request.agent_id() != Some(&agent)
                || previous.prompt_version != crate::resource_decision_contract::DECISION_VERSION
                || actual.prompt_version != correction.version()
                || actual.payload_sha256 == previous.payload_sha256
            {
                return Err(Error::GateClosed);
            }
            previous.prompt_version.clone_from(&actual.prompt_version);
            previous.payload_sha256.clone_from(&actual.payload_sha256);
            if previous != *actual {
                return Err(Error::StaleBudgetSnapshot);
            }
            links.push((original.clone(), agent, request.execution_id().to_owned()));
        }
        let budget_revision = scene::load_scoped_in(&mut tx, &turn.scope)
            .await?
            .budget_revision;
        let bound = self
            .resources
            .reserve_turn_in(
                &mut tx,
                turn.scope.world_id.as_str(),
                budget_revision,
                requests.into_iter().map(|(_, request)| request).collect(),
                session,
                utc,
            )
            .await?;
        for (original, agent, execution) in links {
            sqlx::query("INSERT INTO resource_decision_corrections VALUES(?,?,?,?)")
                .bind(&turn.id)
                .bind(agent)
                .bind(original)
                .bind(execution)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(bound)
    }

    async fn settled_turn_requests_in(
        tx: &mut Transaction<'_, Sqlite>,
        turn: &ActiveTurn,
    ) -> Result<(), Error> {
        let decisions:Vec<String>=sqlx::query_scalar("SELECT agent_id FROM generation2_turn_executions WHERE turn_id=? AND role='Decision' ORDER BY agent_id").bind(&turn.id).fetch_all(&mut **tx).await.map_err(storage)?;
        if decisions.into_iter().collect::<BTreeSet<_>>() != turn.selected {
            return Err(Error::InvariantViolation);
        }
        #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
        if turn.evaluation_retries {
            return Self::verify_evaluation_turn_leaves(tx, turn).await;
        }
        let missing: bool = sqlx::query_scalar(
            "WITH candidates AS (
               SELECT x.execution_id, d.execution_id IS NOT NULL AS requires_known,
                 CASE WHEN n.kind='Transport' THEN 'Interrupted' ELSE 'Response' END AS communication,
                 CASE WHEN n.kind='Transport' THEN 'Missing'
                      WHEN n.execution_id IS NOT NULL OR d.execution_id IS NOT NULL THEN 'Invalid'
                      ELSE 'Valid' END AS result
               FROM generation2_turn_executions x
               LEFT JOIN resource_decision_corrections d ON d.original_execution_id=x.execution_id
               LEFT JOIN resource_turn_retries n ON n.original_execution_id=x.execution_id
               WHERE x.turn_id=?1
                 AND NOT EXISTS(SELECT 1 FROM observation_generation_retries r WHERE r.previous_execution_id=x.execution_id)
               UNION ALL SELECT r.execution_id, 0, 'Response', 'Valid'
                 FROM observation_generation_retries r JOIN generation2_turn_executions x ON x.execution_id=r.root_execution_id
                 WHERE x.turn_id=?1
                   AND NOT EXISTS(SELECT 1 FROM observation_generation_retries n WHERE n.previous_execution_id=r.execution_id)
               UNION ALL SELECT execution_id, 1, 'Response', 'Valid' FROM resource_decision_corrections WHERE turn_id=?1
               UNION ALL SELECT n.execution_id, 0, 'Response', 'Valid' FROM resource_turn_retries n
                 JOIN generation2_turn_executions x ON x.execution_id=n.original_execution_id WHERE x.turn_id=?1
             )
             SELECT EXISTS(SELECT 1 FROM candidates x JOIN resource_executions e ON e.id=x.execution_id
               LEFT JOIN resource_communication_facts c ON c.execution_id=x.execution_id
               LEFT JOIN resource_result_facts f ON f.execution_id=x.execution_id
               LEFT JOIN resource_effective_usage u ON u.execution_id=x.execution_id
               WHERE c.status IS NOT x.communication OR f.status IS NOT x.result
                 OR u.revision IS NULL
                 OR (u.total IS NULL AND (e.reservation_total IS NOT NULL OR x.requires_known))
                 OR (u.total IS NOT NULL AND EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=x.execution_id
                     AND NOT EXISTS(SELECT 1 FROM resource_account_versions r WHERE r.execution_id=a.execution_id
                       AND r.account=a.account AND r.usage_revision=u.revision)))
               UNION ALL
               SELECT 1 FROM observation_generation_retries r
               JOIN generation2_turn_executions x ON x.execution_id=r.root_execution_id
               WHERE x.turn_id=?1 AND NOT EXISTS(SELECT 1 FROM observation_retry_evidence f
                 WHERE f.execution_id=r.previous_execution_id AND f.kind=r.kind))",
        ).bind(&turn.id).fetch_one(&mut **tx).await.map_err(storage)?;
        if missing {
            return Err(Error::AccountingReviewRequired);
        }
        Ok(())
    }
    /// The final lifecycle predicate is checked under the write boundary and
    /// again before commit. Cancellation rolls back tentative normal changes,
    /// then finalizes Interrupted without normal experience or recovery.
    pub async fn commit_turn_checked(
        &self,
        turn: &mut ActiveTurn,
        current: impl Fn() -> bool + Send,
    ) -> Result<TurnReceipt, Error> {
        let ids = crate::profile::Ids::turn(&turn.id);
        crate::profile::measure(
            crate::profile::Operation::TurnCommit,
            ids,
            self.commit_turn_inner(turn, current),
        )
        .await
    }
    async fn commit_turn_inner(
        &self,
        turn: &mut ActiveTurn,
        current: impl Fn() -> bool + Send,
    ) -> Result<TurnReceipt, Error> {
        if turn.owner != self.resources.owner_instance() {
            return Err(Error::GateClosed);
        }
        for _ in 0..2 {
            let mut tx = self
                .resources
                .pool
                .begin_with("BEGIN IMMEDIATE")
                .await
                .map_err(storage)?;
            let prior: Option<String> =
                sqlx::query_scalar("SELECT terminal_result FROM simulation_turns WHERE id=?")
                    .bind(&turn.id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            let (original_hash, original_outcome) = proposal(turn)?;
            if let Some(prior) = prior {
                let value: Value = serde_json::from_str(&prior).map_err(|_| Error::Storage)?;
                return if value["proposalHash"].as_str() == Some(&original_hash) {
                    Ok(TurnReceipt {
                        turn_id: turn.id.clone(),
                        number: turn.number,
                        outcome: original_outcome.into(),
                    })
                } else {
                    Err(Error::Conflict)
                };
            }
            if !current() {
                turn.machine.interrupt_unpublished();
            }
            let (proposal_hash, outcome) = proposal(turn)?;
            let normal = matches!(
                turn.machine.outcome(),
                Some(Outcome::Spoken | Outcome::Silent)
            );
            if normal {
                self.normal_commit_in(&mut tx, turn).await?;
            }
            #[cfg(all(test, feature = "experiment-dev", windows))]
            crate::experiment::ir06::hit("g2-commit");
            let changed=sqlx::query("UPDATE simulation_turns SET outcome=?,terminal_result=? WHERE id=? AND outcome IS NULL").bind(outcome).bind(json!({"proposalHash":proposal_hash,"outcome":outcome}).to_string()).bind(&turn.id).execute(&mut *tx).await.map_err(storage)?.rows_affected();
            if changed != 1 {
                return Err(Error::Conflict);
            }
            if normal && !current() {
                tx.rollback().await.map_err(storage)?;
                turn.machine.interrupt_unpublished();
                continue;
            }
            tx.commit().await.map_err(storage)?;
            #[cfg(feature = "diagnostic-dev")]
            if self.resources.diagnostics_enabled() {
                let residents: Vec<_> = turn.residents.iter().map(|r| r.id.as_str()).collect();
                self.resources
                    .trace_turn_end(&turn.id, turn.number, outcome, &residents)
                    .await;
            }
            return Ok(TurnReceipt {
                turn_id: turn.id.clone(),
                number: turn.number,
                outcome: outcome.into(),
            });
        }
        Err(Error::InvariantViolation)
    }
    async fn normal_commit_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        turn: &ActiveTurn,
    ) -> Result<(), Error> {
        if turn.postpaid {
            ResourceLedger::postpaid_guard_in(tx, turn.scope.world_id.as_str()).await?;
        } else {
            ResourceLedger::normal_commit_guard_in(tx, turn.scope.world_id.as_str()).await?;
        }
        if scene::load_scoped_in(tx, &turn.scope)
            .await?
            .static_fingerprint
            != turn.static_fingerprint
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        Self::settled_turn_requests_in(tx, turn).await?;
        let utterances: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM generation2_turn_executions WHERE turn_id=? AND role='Utterance'",
        )
        .bind(&turn.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if utterances != i64::from(turn.machine.outcome() == Some(Outcome::Spoken)) {
            return Err(Error::InvariantViolation);
        }
        if let Some((speaker, _)) = turn.machine.utterance() {
            let reserved_speaker:String=sqlx::query_scalar("SELECT agent_id FROM generation2_turn_executions WHERE turn_id=? AND role='Utterance'").bind(&turn.id).fetch_one(&mut **tx).await.map_err(storage)?;
            if reserved_speaker != speaker {
                return Err(Error::InvariantViolation);
            }
        }
        if turn.free {
            let witness: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM turn_no_inference_witness WHERE turn_id=?)",
            )
            .bind(&turn.id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            if !witness || !turn.selected.is_empty() {
                return Err(Error::InvariantViolation);
            }
        }
        let ids: Vec<String> = turn.residents.iter().map(|r| r.id.clone()).collect();
        for agent in &ids {
            sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
                .bind(agent)
                .bind(&turn.id)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        for publication in &turn.publications {
            let actual: Option<(String, String, String, Option<String>)> = sqlx::query_as(
                "SELECT command_id,kind,text,subject_agent_id FROM publication_pending q
                 JOIN publication_places p USING(sequence) WHERE q.sequence=? AND p.place_id=?",
            )
            .bind(publication.sequence)
            .bind(turn.scope.place_id.as_str())
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
            if actual
                != Some((
                    publication.command.clone(),
                    publication.kind.clone(),
                    publication.text.clone(),
                    publication.subject.clone(),
                ))
            {
                return Err(Error::StaleBudgetSnapshot);
            }
            append(
                tx,
                &turn.id,
                publication.subject.as_deref(),
                "Place",
                &publication.kind,
                json!({"text":scene::publication_text(publication)?}),
                &ids,
            )
            .await?;
            sqlx::query("DELETE FROM publication_pending WHERE sequence=?")
                .bind(publication.sequence)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        let updates: BTreeMap<String, Activity> =
            turn.machine.activity_updates().into_iter().collect();
        for (agent, activity) in &updates {
            let resident = turn
                .residents
                .iter()
                .find(|r| &r.id == agent)
                .ok_or(Error::InvariantViolation)?;
            sqlx::query("INSERT INTO current_activities VALUES(?,?,?) ON CONFLICT(agent_id) DO UPDATE SET text=excluded.text,turn_id=excluded.turn_id").bind(agent).bind(activity.text()).bind(&turn.id).execute(&mut **tx).await.map_err(storage)?;
            sqlx::query("INSERT INTO current_activity_kinds VALUES(?,?,?) ON CONFLICT(agent_id) DO UPDATE SET kind=excluded.kind,turn_id=excluded.turn_id").bind(agent).bind(activity.kind().value()).bind(&turn.id).execute(&mut **tx).await.map_err(storage)?;
            append(tx,&turn.id,Some(agent),"Place","ActivityChanged",json!({"text":format!("{}: {}",resident.name,activity.text()),"currentActivity":activity.text()}),&ids).await?;
        }
        for private in turn.machine.private_experiences() {
            if !ids.contains(&private.agent_id) {
                return Err(Error::InvariantViolation);
            }
            let (kind, payload) = crate::scene_storage::experience_payload(&private.experience);
            append(
                tx,
                &turn.id,
                Some(&private.agent_id),
                "Self",
                kind,
                payload,
                std::slice::from_ref(&private.agent_id),
            )
            .await?;
        }
        if let Some((speaker, text)) = turn.machine.utterance() {
            let resident = turn
                .residents
                .iter()
                .find(|r| r.id == speaker)
                .ok_or(Error::InvariantViolation)?;
            append(
                tx,
                &turn.id,
                Some(speaker),
                "Place",
                "UtterancePublished",
                json!({"text":text,"speaker":resident.name}),
                &ids,
            )
            .await?;
        } else {
            append(
                tx,
                &turn.id,
                None,
                "Place",
                "SilenceRecorded",
                json!({"text":"場は静かだった。"}),
                &ids,
            )
            .await?;
        }
        for agent in &ids {
            crate::memory::snapshot::measure_turn_in(tx, agent, &turn.id).await?;
        }
        crate::profile::measure(
            crate::profile::Operation::EnergyRecovery,
            crate::profile::Ids::turn(&turn.id),
            Self::recover_turn_in(tx, turn, &updates),
        )
        .await
    }
    async fn recover_turn_in(
        tx: &mut Transaction<'_, Sqlite>,
        turn: &ActiveTurn,
        updates: &BTreeMap<String, Activity>,
    ) -> Result<(), Error> {
        let mut states = Vec::new();
        let mut before = BTreeMap::new();
        for resident in &turn.residents {
            let r = sqlx::query("SELECT capacity,raw,held FROM resident_energy WHERE agent_id=?")
                .bind(&resident.id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
            if r.get::<i64, _>("capacity") != resident.capacity {
                return Err(Error::InvariantViolation);
            }
            let energy = Energy::restore_assessed(
                resident.level,
                resident.capacity,
                r.get("raw"),
                r.get("held"),
            )?;
            let energy = match turn.machine.utterance() {
                Some((speaker, text)) if speaker == resident.id => {
                    let charged = DEFAULT_BALANCE.spend_for_speech(energy, text);
                    sqlx::query("INSERT INTO speech_energy_debits(turn_id,agent_id,estimated_tokens,before_raw,after_raw) VALUES(?,?,?,?,?)")
                        .bind(&turn.id)
                        .bind(speaker)
                        .bind(estimated_speech_tokens(text))
                        .bind(energy.raw())
                        .bind(charged.raw())
                        .execute(&mut **tx)
                        .await
                        .map_err(storage)?;
                    charged
                }
                _ => energy,
            };
            // The recovery receipt records the balance immediately before recovery.
            before.insert(resident.id.as_str(), energy);
            let kind = updates
                .get(&resident.id)
                .or(resident.activity.as_ref())
                .map(Activity::kind)
                .unwrap_or(ActivityKind::Normal);
            states.push(ResidentEnergy {
                id: &resident.id,
                energy,
                present: true,
                kind,
            });
        }
        let speaker = turn.machine.utterance().map(|(id, _)| id);
        for grant in plan_recovery(&states, speaker, turn.vigor, RecoveryOutcome::Normal)? {
            let previous = before[grant.id];
            sqlx::query("UPDATE resident_energy SET raw=?,revision=revision+1 WHERE agent_id=?")
                .bind(grant.energy.raw())
                .bind(grant.id)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
            sqlx::query("INSERT INTO turn_recovery_receipts VALUES(?,?,?,?,?,?,?,?,?)")
                .bind(&turn.id)
                .bind(grant.id)
                .bind(previous.raw())
                .bind(grant.energy.raw())
                .bind(previous.held())
                .bind(grant.own_requested)
                .bind(grant.own_applied)
                .bind(grant.other_requested)
                .bind(grant.other_applied)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        Ok(())
    }
}
