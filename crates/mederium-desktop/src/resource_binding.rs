//! Native-owned resource payload and source binding. No renderer constructor.
//! Source validation is necessary but does not grant network dispatch authority.
use crate::{
    catalog::AgentDto,
    dispatch_permit::{DispatchPermit, SignalPermit},
    generation2::Generation2Store,
    resource_ledger::{
        CountedResourceInput, NativeRequestFacts, PreparedResourceRequest, RequestIdentity,
        StaminaPreparation, TokenPurpose,
    },
    resource_model::LoadedTokenModel,
    resource_payload::FrozenResourcePayload,
    route_policy::{RouteApproval, RouteSnapshot},
    storage::SqliteStore,
};
use mederium_domain::{
    configuration::{AgentId, ObservationScope},
    Error,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn digest(value: &impl serde::Serialize) -> Result<String, Error> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).map_err(|_| Error::Storage)?)
    ))
}
enum DraftOwner {
    Stamina,
    MemoryTraits { revision: i64 },
    Memory(crate::memory::resource::MemoryDraftSource),
    MemoryCount(crate::memory::resource_count::MemoryCountSource),
    Turn(TurnDraftSource),
}

pub(crate) struct TurnDraftSource {
    pub id: String,
    pub static_fingerprint: String,
    pub scope: ObservationScope,
    pub retry: bool,
    pub evaluation_retry: bool,
    pub observation_retry: bool,
}

struct Source {
    agent: AgentDto,
    resident_revision: i64,
    activity: Option<mederium_domain::resources::activity::Activity>,
    model: LoadedTokenModel,
    route: RouteSnapshot,
    route_revision: i64,
    credential_revision: Option<i64>,
    fingerprint: String,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryTraitConsent {
    pub assessment_revision: String,
    pub prior_unknown_execution_id: Option<String>,
}

/// This is native-owned and non-cloneable. It carries no raw credentials, and
/// none of its constructors accept renderer-supplied context or model facts.
pub struct NativeResourceDraft {
    owner: uuid::Uuid,
    generation: String,
    source: Source,
    payload: FrozenResourcePayload,
    identity: RequestIdentity,
    signal: SignalPermit,
    kind: DraftOwner,
    registration_budget_revision: Option<i64>,
    recovery: Option<crate::memory::resource_recovery::RecoveryDraftBinding>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum SourcePurpose {
    Stamina,
    MemoryTraits,
    Normal,
    Readiness,
    MemoryRecovery,
}
pub(crate) struct RecoveryModelSource {
    pub fingerprint: String,
    pub context_limit: u32,
    pub output_limit: u32,
    pub measurement_method: &'static str,
    pub connection_name: String,
    pub model_id: String,
    pub model_name: String,
}
pub(crate) async fn recovery_model_source_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<RecoveryModelSource, Error> {
    let source = source_in(tx, agent, "", SourcePurpose::MemoryRecovery).await?;
    Ok(RecoveryModelSource {
        fingerprint: source.fingerprint,
        context_limit: source.model.profile().context_limit,
        output_limit: source.model.profile().max_output,
        measurement_method: source.model.memory_measurement_method(),
        connection_name: source.model.connection().name.clone(),
        model_id: source.model.profile().model_id.clone(),
        model_name: source.model.model_name().into(),
    })
}
/// Configuration readiness only. It creates no payload or network permit.
pub(crate) async fn scene_decision_eligible_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    scope: &ObservationScope,
    retry: Option<&str>,
) -> Result<bool, Error> {
    Ok(
        decision_preparation_error_for_turn_in(tx, agent, Some(scope), retry)
            .await?
            .is_none(),
    )
}

pub(crate) async fn decision_preparation_error_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<Option<Error>, Error> {
    decision_preparation_error_for_turn_in(tx, agent, None, None).await
}

async fn decision_preparation_error_for_turn_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    scope: Option<&ObservationScope>,
    retry: Option<&str>,
) -> Result<Option<Error>, Error> {
    match source_for_turn_in(tx, agent, "", SourcePurpose::Readiness, scope, retry).await {
        Ok(_) => Ok(None),
        Err(
            error @ (Error::GateClosed
            | Error::SendingDisabled
            | Error::RouteApprovalRequired
            | Error::CredentialUnavailable
            | Error::ModelContractMissing
            | Error::ModelContractChanged
            | Error::ModelVerificationRequired
            | Error::ModelFixedSnapshotRequired
            | Error::ModelCapabilitiesChanged
            | Error::ModelApiFormatInvalid
            | Error::ModelSourceRequired),
        ) => Ok(Some(error)),
        Err(error) => Err(error),
    }
}
#[cfg(test)]
pub(crate) static PHASE3_SUMMARY_EXPERIMENT: std::sync::OnceLock<(String, String)> =
    std::sync::OnceLock::new();

pub(crate) fn bind_payload(
    model: &crate::resource_model::LoadedTokenModel,
    payload: FrozenResourcePayload,
) -> Result<FrozenResourcePayload, Error> {
    let mut payload = match model.endpoint() {
        crate::transport::ModelEndpoint::ChatCompletions => payload.for_chat_completions()?,
        crate::transport::ModelEndpoint::Responses => payload,
        _ => return Err(Error::InvariantViolation),
    };
    let mode = model.reasoning_for(payload.purpose());
    if mode != crate::resource_model::ReasoningMode::Default {
        payload.apply_reasoning(mode)?;
    }
    #[cfg(test)]
    {
        if let Some((connection, model_id)) = PHASE3_SUMMARY_EXPERIMENT.get() {
            payload.apply_phase3_reasoning_override(
                &model.connection().id,
                connection,
                model_id,
            )?;
        }
    }
    Ok(payload)
}

type CredentialMetadata = (i64, i64, Option<i64>, String);

pub(crate) struct ModelRoute {
    pub(crate) route: RouteSnapshot,
    pub(crate) route_revision: i64,
    pub(crate) credential: Option<CredentialMetadata>,
    pub(crate) credential_revision: Option<i64>,
}

pub(crate) async fn model_route_in(
    tx: &mut Transaction<'_, Sqlite>,
    connection: &crate::catalog::ConnectionDto,
) -> Result<ModelRoute, Error> {
    let route = SqliteStore::approved_route_in(tx, &connection.id, connection.revision)
        .await
        .map_err(|error| match error {
            Error::GateClosed => Error::RouteApprovalRequired,
            other => other,
        })?;
    let route_revision: i64 = sqlx::query_scalar(
        "SELECT max(revision) FROM connection_route_approvals WHERE connection_id=?",
    )
    .bind(&connection.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    let credential: Option<CredentialMetadata> =sqlx::query_as("SELECT config_revision,revision,generation,state FROM credential_states WHERE connection_id=?").bind(&connection.id).fetch_optional(&mut **tx).await.map_err(storage)?;
    let credential_revision = match connection.auth_mode.as_str() {
        "none" => None,
        "bearer" => match &credential {
            Some((revision, credential_revision, Some(_), state))
                if *revision == connection.revision && state == "Stored" =>
            {
                Some(*credential_revision)
            }
            _ => return Err(Error::CredentialUnavailable),
        },
        _ => return Err(Error::GateClosed),
    };
    Ok(ModelRoute {
        route,
        route_revision,
        credential,
        credential_revision,
    })
}

/// Applied model configuration for conversation. No observation, world budget,
/// local secret access or runtime transport check is performed here.
pub(crate) async fn model_preparation_in(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &str,
    native_mode: bool,
) -> Result<&'static str, Error> {
    let model = match crate::resource_model::load_in(tx, profile).await {
        Ok(model) => model,
        Err(
            Error::GateClosed
            | Error::ModelContractMissing
            | Error::ModelContractChanged
            | Error::ModelVerificationRequired
            | Error::ModelFixedSnapshotRequired
            | Error::ModelCapabilitiesChanged
            | Error::ModelApiFormatInvalid
            | Error::ModelSourceRequired
            | Error::ModelReasoningUnavailable,
        ) => return Ok("ModelContract"),
        Err(error) => return Err(error),
    };
    if !native_mode {
        return Ok("EnableSending");
    }
    match model_route_in(tx, model.connection()).await {
        Ok(_) => {}
        Err(Error::RouteApprovalRequired) => return Ok("ApproveRoute"),
        Err(Error::CredentialUnavailable) => return Ok("RegisterCredential"),
        Err(error) => return Err(error),
    }
    match crate::resource_ledger::ResourceLedger::connection_ready_in(tx, &model.connection().id)
        .await
    {
        Ok(_) => Ok("Ready"),
        Err(Error::GateClosed) => Ok("CheckResponse"),
        Err(error) => Err(error),
    }
}

async fn source_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    generation: &str,
    purpose: SourcePurpose,
) -> Result<Source, Error> {
    source_for_turn_in(tx, agent, generation, purpose, None, None).await
}

async fn source_for_turn_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    generation: &str,
    purpose: SourcePurpose,
    scope: Option<&ObservationScope>,
    retry: Option<&str>,
) -> Result<Source, Error> {
    let normal = purpose != SourcePurpose::Stamina;
    AgentId::parse(agent)?;
    let mode = inference_mode_in(tx).await?;
    if purpose == SourcePurpose::Normal {
        let running: bool = sqlx::query_scalar(
            "SELECT CASE WHEN ?1 IS NULL THEN
                 (SELECT lifecycle='Running' FROM checkpoint WHERE singleton=1)
             ELSE EXISTS(SELECT 1 FROM place_checkpoints c JOIN places p ON p.id=c.place_id
                         WHERE c.place_id=?1 AND p.world_id=?2 AND c.lifecycle='Running') END",
        )
        .bind(scope.map(|s| s.place_id.as_str()))
        .bind(scope.map(|s| s.world_id.as_str()))
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if !running {
            return Err(Error::GateClosed);
        }
    } else if matches!(
        purpose,
        SourcePurpose::Stamina | SourcePurpose::MemoryTraits
    ) {
        crate::storage::ensure_stopped_in(tx).await?;
    }
    let row=sqlx::query("SELECT a.data,r.revision,r.state,r.active_execution,r.world_id FROM agents a JOIN resource_residents r ON r.agent_id=a.id
        JOIN worlds w ON w.id=a.world_id
        WHERE a.id=?1 AND r.world_id=a.world_id
          AND ((?2 IS NULL AND w.singleton=1) OR (w.id=?2 AND EXISTS(
            SELECT 1 FROM resident_placements l WHERE l.agent_id=a.id AND l.place_id=?3)))
          AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)")
        .bind(agent).bind(scope.map(|s| s.world_id.as_str())).bind(scope.map(|s| s.place_id.as_str())).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    let agent: AgentDto =
        serde_json::from_str(&row.get::<String, _>("data")).map_err(|_| Error::Storage)?;
    let state: String = row.get("state");
    if if purpose == SourcePurpose::MemoryTraits {
        state == "Evaluating"
    } else if normal {
        state != "Assessed"
    } else {
        !(state == "Pending"
            || (state == "Evaluating"
                && row.get::<Option<String>, _>("active_execution").as_deref() == Some(generation)))
    } {
        return Err(Error::GateClosed);
    }
    let mut source = model_source_in(tx, agent, purpose, mode, retry).await?;
    let activity:Option<(String,String)>=sqlx::query_as("SELECT c.text,k.kind FROM current_activities c JOIN current_activity_kinds k USING(agent_id) WHERE c.agent_id=?").bind(&source.agent.id).fetch_optional(&mut **tx).await.map_err(storage)?;
    source.activity = activity
        .map(|(text, kind)| {
            mederium_domain::resources::activity::Activity::new(
                text,
                mederium_domain::resources::activity::ActivityKind::parse(&kind)?,
            )
        })
        .transpose()?;
    source.resident_revision = row.get("revision");
    Ok(source)
}

async fn inference_mode_in(tx: &mut Transaction<'_, Sqlite>) -> Result<(String, i64), Error> {
    let mode: (String, i64) =
        sqlx::query_as("SELECT mode,revision FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if mode.0 != "Native" {
        return Err(Error::SendingDisabled);
    }
    Ok(mode)
}

async fn model_source_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: AgentDto,
    purpose: SourcePurpose,
    mode: (String, i64),
    retry: Option<&str>,
) -> Result<Source, Error> {
    let soul_hash = format!("{:x}", Sha256::digest(agent.markdown.as_bytes()));
    let profile = crate::resource_model::effective_profile_id_for_agent_in(tx, &agent.id).await?;
    let model = crate::resource_model::load_in(tx, &profile).await?;
    let connection = model.connection();
    let connection_guard_revision =
        crate::resource_ledger::ResourceLedger::connection_ready_for_turn_in(
            tx,
            &connection.id,
            retry,
        )
        .await
        .map_err(|error| match (purpose, error) {
            (SourcePurpose::MemoryRecovery, Error::GateClosed) => {
                Error::ConnectionResponseCheckRequired
            }
            (SourcePurpose::Readiness, Error::GateClosed) => Error::AccountingReviewRequired,
            _ => error,
        })?;
    let ModelRoute {
        route,
        route_revision,
        credential,
        credential_revision,
    } = model_route_in(tx, connection).await?;
    let source: Value = json!({"agentId":agent.id,"worldId":agent.world_id,"agentRevision":agent.revision,"soulSha256":soul_hash,"profile":model.profile(),"contractRevision":model.contract().revision(),"modelName":model.model_name(),"connection":connection,"connectionGuardRevision":connection_guard_revision,"route":{"base":route.base_url(),"addresses":route.addresses(),"network":route.network_identity(),"interface":route.interface(),"revision":route_revision},"credential":credential,"mode":mode});
    let fingerprint = digest(&source)?;
    Ok(Source {
        agent,
        resident_revision: 0,
        activity: None,
        model,
        route,
        route_revision,
        credential_revision,
        fingerprint,
    })
}

pub(crate) struct RegistrationTarget {
    pub fingerprint: String,
    pub budget_revision: i64,
}

impl RegistrationTarget {
    pub(crate) async fn load(
        tx: &mut Transaction<'_, Sqlite>,
        agent: AgentDto,
    ) -> Result<Self, Error> {
        let mode = inference_mode_in(tx).await?;
        let source = model_source_in(tx, agent, SourcePurpose::Stamina, mode, None).await?;
        let budget_revision = sqlx::query_scalar(
            "SELECT s.revision FROM world_token_settings s JOIN worlds w ON w.id=s.world_id
             WHERE w.singleton=1 AND w.id=?",
        )
        .bind(&source.agent.world_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::GateClosed)?;
        Ok(Self {
            fingerprint: source.fingerprint,
            budget_revision,
        })
    }
}

impl NativeResourceDraft {
    pub(crate) fn parse_decision(
        &self,
        text: &str,
    ) -> Result<mederium_engine::resource_turn::Decision, crate::response_contract::ResultFailure>
    {
        if self.payload.purpose() != TokenPurpose::Decision {
            return Err(crate::response_contract::ResultFailure::PurposeContract);
        }
        crate::resource_decision_contract::validate_native_decision(
            text,
            self.source.activity.as_ref(),
        )
    }
    pub(crate) fn validate_utterance(
        &self,
        text: &str,
    ) -> Result<(), crate::response_contract::ResultFailure> {
        mederium_engine::resource_turn::validated_speaker_utterance(text, &self.source.agent.name)
            .map(|_| ())
            .map_err(|_| crate::response_contract::ResultFailure::PurposeContract)
    }
    pub(crate) fn signal(&self) -> &SignalPermit {
        &self.signal
    }
    pub(crate) fn recovery_binding(
        &self,
    ) -> Option<&crate::memory::resource_recovery::RecoveryDraftBinding> {
        self.recovery.as_ref()
    }
    pub fn token_contract(&self) -> &mederium_domain::resources::model::ModelTokenContract {
        self.source.model.contract()
    }
    pub fn agent_id(&self) -> &str {
        &self.source.agent.id
    }
    pub fn world_id(&self) -> &str {
        &self.source.agent.world_id
    }
    pub fn generation_id(&self) -> &str {
        &self.generation
    }
    pub fn identity(&self) -> &RequestIdentity {
        &self.identity
    }
    pub fn payload(&self) -> &FrozenResourcePayload {
        &self.payload
    }
    pub fn route(&self) -> &RouteSnapshot {
        &self.source.route
    }
    pub async fn validate_source(&self, store: &Generation2Store) -> Result<(), Error> {
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        self.validate_source_in(store, &mut tx).await?;
        tx.commit().await.map_err(storage)
    }
    pub(crate) async fn validate_source_in(
        &self,
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<(), Error> {
        if self.owner != store.resources().owner_instance() || !self.signal.is_current() {
            return Err(Error::GateClosed);
        }
        if let Some(revision) = self.registration_budget_revision {
            let valid: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM world_token_settings s JOIN worlds w ON w.id=s.world_id
                 WHERE w.singleton=1 AND w.id=? AND s.revision=?)
                 AND (?=0 OR EXISTS(SELECT 1 FROM checkpoint WHERE singleton=1 AND lifecycle='Stopped'))",
            )
            .bind(self.world_id())
            .bind(revision)
            .bind(matches!(self.kind, DraftOwner::MemoryTraits { .. }))
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            if !valid {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        if let Some(recovery) = &self.recovery {
            recovery.validate_source_in(tx).await?;
        }
        let current = source_for_turn_in(
            tx,
            &self.source.agent.id,
            &self.generation,
            if matches!(self.kind, DraftOwner::Stamina) {
                SourcePurpose::Stamina
            } else if matches!(self.kind, DraftOwner::MemoryTraits { .. }) {
                SourcePurpose::MemoryTraits
            } else if self.recovery.is_some() {
                SourcePurpose::MemoryRecovery
            } else {
                SourcePurpose::Normal
            },
            match &self.kind {
                DraftOwner::Turn(turn) => Some(&turn.scope),
                _ => None,
            },
            self.turn_retry_id(),
        )
        .await?;
        if current.fingerprint != self.source.fingerprint || !self.signal.is_current() {
            return Err(Error::StaleBudgetSnapshot);
        }
        if let DraftOwner::Turn(turn) = &self.kind {
            store
                .validate_turn_draft_in(
                    tx,
                    &turn.id,
                    &turn.scope,
                    &turn.static_fingerprint,
                    None,
                    self.turn_retry_id(),
                    turn.evaluation_retry,
                )
                .await?;
        }
        if let DraftOwner::Memory(source) = &self.kind {
            source.validate_in(tx, false).await?;
        }
        if let DraftOwner::MemoryTraits { revision } = self.kind {
            if memory_trait_revision_in(tx, self.agent_id()).await? != revision {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        if let DraftOwner::MemoryCount(source) = &self.kind {
            source.validate_in(tx).await?;
        }
        Ok(())
    }
    /// Generation needs the formal cohort link, beyond source/count readiness.
    pub async fn validate_dispatch_source(&self, store: &Generation2Store) -> Result<(), Error> {
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        self.validate_dispatch_source_in(store, &mut tx).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn validate_dispatch_source_in(
        &self,
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<(), Error> {
        self.validate_source_in(store, tx).await?;
        if matches!(self.kind, DraftOwner::MemoryCount(_)) {
            return Err(Error::GateClosed);
        }
        if let DraftOwner::Turn(turn) = &self.kind {
            store
                .validate_turn_draft_in(
                    tx,
                    &turn.id,
                    &turn.scope,
                    &turn.static_fingerprint,
                    Some((
                        &self.generation,
                        &self.source.agent.id,
                        self.payload.purpose(),
                    )),
                    self.turn_retry_id(),
                    turn.evaluation_retry,
                )
                .await?;
        }
        if let DraftOwner::Memory(source) = &self.kind {
            source.validate_in(tx, true).await?;
        }
        Ok(())
    }
    /// Preserve a received selected summary before postprocessing or account
    /// completion. This grants no send or head-promotion authority.
    pub(crate) async fn record_summary_candidate(
        &self,
        store: &Generation2Store,
        text: &str,
    ) -> Result<(), Error> {
        if self.owner != store.resources().owner_instance() {
            return Err(Error::GateClosed);
        }
        self.memory_source()?.record_candidate(store, text).await
    }
    pub(crate) fn memory_source(
        &self,
    ) -> Result<&crate::memory::resource::MemoryDraftSource, Error> {
        if let DraftOwner::Memory(source) = &self.kind {
            Ok(source)
        } else {
            Err(Error::InvalidInput)
        }
    }
    pub(crate) fn postpaid_summary_request(&self) -> Result<PreparedResourceRequest, Error> {
        if !matches!(self.kind, DraftOwner::Memory(_)) || !self.postpaid_context_fits()? {
            return Err(Error::InvalidInput);
        }
        PreparedResourceRequest::postpaid(
            &self.generation,
            self.agent_id(),
            None,
            TokenPurpose::Summary,
            self.identity.clone(),
        )
    }

    pub fn summary_request(
        &self,
        counted: CountedResourceInput,
    ) -> Result<PreparedResourceRequest, Error> {
        if !matches!(self.kind, DraftOwner::Memory(_)) || counted.generation_id() != self.generation
        {
            return Err(Error::InvalidInput);
        }
        PreparedResourceRequest::from_native_snapshot(
            &self.generation,
            Some(&self.source.agent.id),
            None,
            TokenPurpose::Summary,
            counted.reservation(&self.payload, self.token_contract())?,
            self.identity.clone(),
        )
    }
    pub(crate) fn memory_count_source(
        &self,
    ) -> Result<&crate::memory::resource_count::MemoryCountSource, Error> {
        if let DraftOwner::MemoryCount(source) = &self.kind {
            Ok(source)
        } else {
            Err(Error::InvalidInput)
        }
    }
    pub(crate) async fn for_memory_count_with_recovery_in(
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
        signal: SignalPermit,
        binding: crate::memory::resource_count::MemoryCountSource,
        recovery: Option<crate::memory::resource_recovery::RecoveryDraftBinding>,
    ) -> Result<Self, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let generation = binding.execution().to_owned();
        if let Some(scope) = &recovery {
            if scope.job() != binding.job() {
                return Err(Error::GateClosed);
            }
            scope.validate_source_in(tx).await?;
        }
        let purpose = if recovery.is_some() {
            SourcePurpose::MemoryRecovery
        } else {
            SourcePurpose::Normal
        };
        let source = source_in(tx, binding.agent(), &generation, purpose).await?;
        let payload = FrozenResourcePayload::for_memory_job(
            &source.model.profile().model_id,
            binding.output(),
            binding.input(),
            binding.ratings(),
        )?;
        let payload = bind_payload(&source.model, payload)?;
        let connection = source.model.connection();
        let profile = source.model.profile();
        let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: connection.id.clone(),
            connection_name: connection.name.clone(),
            profile_id: profile.id.clone(),
            model_id: profile.model_id.clone(),
            model_name: source.model.model_name().into(),
            connection_revision: connection.revision,
            profile_revision: profile.revision,
            count_towards_world_budget: profile.count_towards_world_budget,
            contract_revision: source.model.contract().revision(),
            route_revision: source.route_revision,
            credential_revision: source.credential_revision,
            agent_revision: Some(source.agent.revision),
            memory_revision: Some(binding.memory_revision()),
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: digest(
                &json!({"source":source.fingerprint,"memoryCount":binding.fingerprint()}),
            )?,
        })?;
        Ok(Self {
            owner: store.resources().owner_instance(),
            generation,
            source,
            payload,
            identity,
            signal,
            kind: DraftOwner::MemoryCount(binding),
            registration_budget_revision: None,
            recovery,
        })
    }
    pub(crate) async fn for_memory_in(
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
        signal: SignalPermit,
        binding: crate::memory::resource::MemoryDraftSource,
    ) -> Result<Self, Error> {
        Self::for_memory_with_recovery_in(store, tx, signal, binding, None).await
    }
    pub(crate) async fn for_memory_with_recovery_in(
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
        signal: SignalPermit,
        binding: crate::memory::resource::MemoryDraftSource,
        recovery: Option<crate::memory::resource_recovery::RecoveryDraftBinding>,
    ) -> Result<Self, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let generation = binding.execution().to_owned();
        if let Some(scope) = &recovery {
            if scope.job() != binding.job() {
                return Err(Error::GateClosed);
            }
            scope.validate_source_in(tx).await?;
        }
        let purpose = if recovery.is_some() {
            SourcePurpose::MemoryRecovery
        } else {
            SourcePurpose::Normal
        };
        let source = source_in(tx, binding.agent(), &generation, purpose).await?;
        binding.require_pressure_target_in(tx).await?;
        binding.check_output_budget(&source.model)?;
        let payload = FrozenResourcePayload::for_memory_job(
            &source.model.profile().model_id,
            binding.output(),
            binding.input(),
            binding.is_h1(),
        )?;
        let payload = bind_payload(&source.model, payload)?;
        let connection = source.model.connection();
        let profile = source.model.profile();
        let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: connection.id.clone(),
            connection_name: connection.name.clone(),
            profile_id: profile.id.clone(),
            model_id: profile.model_id.clone(),
            model_name: source.model.model_name().into(),
            connection_revision: connection.revision,
            profile_revision: profile.revision,
            count_towards_world_budget: profile.count_towards_world_budget,
            contract_revision: source.model.contract().revision(),
            route_revision: source.route_revision,
            credential_revision: source.credential_revision,
            agent_revision: Some(source.agent.revision),
            memory_revision: Some(binding.memory_revision()),
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: digest(
                &json!({"source":source.fingerprint,"memory":binding.fingerprint()}),
            )?,
        })?;
        Ok(Self {
            owner: store.resources().owner_instance(),
            generation,
            source,
            payload,
            identity,
            signal,
            kind: DraftOwner::Memory(binding),
            registration_budget_revision: None,
            recovery,
        })
    }
    pub fn turn_request(
        &self,
        counted: CountedResourceInput,
    ) -> Result<PreparedResourceRequest, Error> {
        let DraftOwner::Turn(TurnDraftSource { id, .. }) = &self.kind else {
            return Err(Error::InvalidInput);
        };
        if counted.generation_id() != self.generation {
            return Err(Error::StaleBudgetSnapshot);
        }
        PreparedResourceRequest::from_native_snapshot(
            &self.generation,
            Some(&self.source.agent.id),
            Some(id),
            self.payload.purpose(),
            counted.reservation(&self.payload, self.token_contract())?,
            self.identity.clone(),
        )
    }
    pub(crate) async fn for_turn_in(
        store: &Generation2Store,
        tx: &mut Transaction<'_, Sqlite>,
        signal: SignalPermit,
        context: &mederium_engine::resource_turn::Context,
        turn: TurnDraftSource,
        memory_revision: i64,
    ) -> Result<Self, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let generation = uuid::Uuid::new_v4().to_string();
        let source = source_for_turn_in(
            tx,
            &context.agent_id,
            &generation,
            SourcePurpose::Normal,
            Some(&turn.scope),
            None,
        )
        .await?;
        if source.agent.world_id != turn.scope.world_id.as_str() {
            return Err(Error::GateClosed);
        }
        let purpose = if context.own_decision.is_some() {
            TokenPurpose::Utterance
        } else {
            TokenPurpose::Decision
        };
        let payload = FrozenResourcePayload::for_context(
            &source.model.profile().model_id,
            source.model.profile().max_output,
            purpose,
            context,
        )?;
        let payload = bind_payload(&source.model, payload)?;
        let connection = source.model.connection();
        let profile = source.model.profile();
        let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: connection.id.clone(),
            connection_name: connection.name.clone(),
            profile_id: profile.id.clone(),
            model_id: profile.model_id.clone(),
            model_name: source.model.model_name().into(),
            connection_revision: connection.revision,
            profile_revision: profile.revision,
            count_towards_world_budget: profile.count_towards_world_budget,
            contract_revision: source.model.contract().revision(),
            route_revision: source.route_revision,
            credential_revision: source.credential_revision,
            agent_revision: Some(source.agent.revision),
            memory_revision: Some(memory_revision),
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: digest(
                &json!({"source":source.fingerprint,"turn":turn.id,"scene":turn.static_fingerprint}),
            )?,
        })?;
        Ok(Self {
            owner: store.resources().owner_instance(),
            generation,
            source,
            payload,
            identity,
            signal,
            registration_budget_revision: None,
            recovery: None,
            kind: DraftOwner::Turn(turn),
        })
    }
    pub async fn revalidate_route(
        &self,
        store: &Generation2Store,
        observed: &RouteSnapshot,
    ) -> Result<RouteApproval, Error> {
        self.validate_source(store).await?;
        store
            .native_catalog()
            .connection_route_approval(
                &self.identity.facts().connection_id,
                self.identity.facts().connection_revision,
                self.identity.facts().route_revision,
                observed,
            )
            .await
    }
    pub(crate) fn confirmed_responses_output_contract(&self) -> bool {
        // A compatible endpoint's format alone does not establish coverage.
        self.source.model.supports_counted_probe()
    }

    pub(crate) fn correct_decision(
        mut self,
        correction: crate::resource_payload::DecisionCorrection,
    ) -> Result<Self, Error> {
        self.payload = self.payload.correct_decision(correction)?;
        self.generation = uuid::Uuid::new_v4().to_string();
        let mut facts = self.identity.facts().clone();
        facts.prompt_version = self.payload.version().into();
        facts.payload_sha256 = self.payload.payload_sha256();
        self.identity = RequestIdentity::from_native_facts(facts)?;
        Ok(self)
    }

    pub(crate) fn observe_turn_generation(&mut self) {
        if let DraftOwner::Turn(source) = &mut self.kind {
            source.observation_retry = true;
        }
    }

    pub(crate) fn use_reported_turn_usage(&self, valid: bool) -> bool {
        matches!(
            &self.kind,
            DraftOwner::Turn(source) if source.observation_retry && (source.retry || !valid)
        )
    }

    pub(crate) fn is_observation_retry(&self) -> bool {
        matches!(&self.kind, DraftOwner::Turn(source) if source.observation_retry && source.retry)
    }

    pub(crate) fn turn_retry_id(&self) -> Option<&str> {
        matches!(
            self.kind,
            DraftOwner::Turn(TurnDraftSource { retry: true, .. })
        )
        .then_some(&self.generation)
    }

    pub(crate) fn retry_turn_generation(
        mut self,
        correction: Option<crate::resource_payload::DecisionCorrection>,
        evaluation_retry: bool,
    ) -> Result<Self, Error> {
        match &self.kind {
            DraftOwner::Turn(source)
                if !source.retry || source.evaluation_retry == evaluation_retry => {}
            _ => return Err(Error::GateClosed),
        }
        self = match correction {
            Some(correction) => self.correct_decision(correction)?,
            None => {
                self.generation = uuid::Uuid::new_v4().to_string();
                self
            }
        };
        if let DraftOwner::Turn(source) = &mut self.kind {
            source.evaluation_retry = evaluation_retry;
            source.retry = true;
        }
        Ok(self)
    }

    pub(crate) fn postpaid_context_fits(&self) -> Result<bool, Error> {
        self.payload_fits(&self.payload)
    }

    /// Find the oldest complete prefix needed under the same decision-wire
    /// estimate as admission. The new summary has not been generated yet.
    pub(crate) fn pressure_compact_through(
        &self,
        context: &mederium_engine::resource_turn::Context,
        turns: &[(i64, usize)],
        pending_publications: usize,
    ) -> Result<i64, Error> {
        use mederium_engine::turn::Experience;
        if context.agent_id != self.agent_id() || self.payload.purpose() != TokenPurpose::Decision {
            return Err(Error::InvalidInput);
        }
        let (summary, tail) = match context.experiences.split_first() {
            Some((summary @ Experience::MemorySummary(_), rest)) => (Some(summary), rest),
            _ => (None, context.experiences.as_slice()),
        };
        let last = turns.last().map_or(0, |turn| turn.1);
        if last.checked_add(pending_publications) != Some(tail.len()) {
            return Err(Error::InvariantViolation);
        }
        let smallest_summary = crate::resource_payload::minimum_pressure_summary();
        let fits = |removed, summary| {
            let payload = FrozenResourcePayload::context_payload(
                &self.source.model.profile().model_id,
                self.payload.max_output_tokens(),
                TokenPurpose::Decision,
                context,
                std::iter::once(summary).chain(&tail[removed..]),
            )?;
            self.payload_fits(&bind_payload(&self.source.model, payload)?)
        };
        if !fits(last, &smallest_summary)? {
            return Err(Error::MemoryBackgroundExceedsContext);
        }
        let summary = summary.unwrap_or(&smallest_summary);
        let summary = if fits(last, summary)? {
            summary
        } else {
            &smallest_summary
        };
        if fits(0, summary)? {
            return Ok(0);
        }
        // Each boundary drops whole serialized experiences. When the existing
        // summary cannot fit by itself, the new summary must also get smaller.
        let (mut left, mut right) = (0, turns.len());
        while left < right {
            let middle = left + (right - left) / 2;
            if fits(turns[middle].1, summary)? {
                right = middle;
            } else {
                left = middle + 1;
            }
        }
        Ok(turns.get(left).map_or(0, |turn| turn.0))
    }

    fn payload_fits(&self, payload: &FrozenResourcePayload) -> Result<bool, Error> {
        payload.fits_context(self.source.model.profile().context_limit)
    }

    pub(crate) fn postpaid_turn_request(&self) -> Result<PreparedResourceRequest, Error> {
        let DraftOwner::Turn(TurnDraftSource { id, .. }) = &self.kind else {
            return Err(Error::GateClosed);
        };
        PreparedResourceRequest::postpaid(
            &self.generation,
            self.agent_id(),
            Some(id),
            self.payload.purpose(),
            self.identity.clone(),
        )
    }

    pub(crate) fn postpaid_stamina_preparation(
        &self,
        world_revision: i64,
    ) -> Result<crate::resource_ledger::StaminaPreparation, Error> {
        if !matches!(self.kind, DraftOwner::Stamina) {
            return Err(Error::GateClosed);
        }
        if !self.postpaid_context_fits()? {
            return Err(Error::ModelContextExceeded);
        }
        crate::resource_ledger::StaminaPreparation::from_native_snapshot(
            self.world_id(),
            world_revision,
            self.source.resident_revision,
            &self.source.agent.markdown,
            PreparedResourceRequest::postpaid(
                &self.generation,
                self.agent_id(),
                None,
                TokenPurpose::Stamina,
                self.identity.clone(),
            )?,
        )
    }
    pub fn stamina_preparation(
        &self,
        counted: CountedResourceInput,
        world_revision: i64,
    ) -> Result<StaminaPreparation, Error> {
        if !matches!(self.kind, DraftOwner::Stamina) || counted.generation_id() != self.generation {
            return Err(Error::StaleBudgetSnapshot);
        }
        let bound = counted.reservation(&self.payload, self.source.model.contract())?;
        let request = PreparedResourceRequest::from_native_snapshot(
            &self.generation,
            Some(&self.source.agent.id),
            None,
            TokenPurpose::Stamina,
            bound,
            self.identity.clone(),
        )?;
        StaminaPreparation::from_native_snapshot(
            &self.source.agent.world_id,
            world_revision,
            self.source.resident_revision,
            &self.source.agent.markdown,
            request,
        )
    }
}
impl Generation2Store {
    /// Initial evaluation only. A previous attempt requires the separately
    /// approved retry path before any new count request can be sent.
    pub(crate) async fn prepare_initial_stamina_draft(
        &self,
        agent: &str,
        signal: SignalPermit,
    ) -> Result<NativeResourceDraft, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        if !crate::resource_ledger::ResourceLedger::initial_stamina_available_in(
            &mut tx, agent, None,
        )
        .await?
        {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        Box::pin(self.prepare_pending_stamina_draft(agent, signal)).await
    }

    // Also used after a confirmed comparison interruption. Its reservation
    // rechecks the proof and the resident revision in the write transaction.
    pub(crate) async fn prepare_pending_stamina_draft(
        &self,
        agent: &str,
        signal: SignalPermit,
    ) -> Result<NativeResourceDraft, Error> {
        let draft = Box::pin(self.prepare_stamina_draft(agent, signal)).await?;
        // Issue #340: no world budget configuration or remaining cap is required
        // before an initial evaluation. A usage-attribution period is created on
        // first use, and the unsettled-usage guard still applies.
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        crate::resource_ledger::ResourceLedger::postpaid_guard_in(&mut tx, draft.world_id())
            .await?;
        crate::resource_ledger::ResourceLedger::ensure_world_period_in(
            &mut tx,
            draft.world_id(),
            0,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(draft)
    }
    /// Invoked only by the exclusive native registration/evaluation operation.
    /// General save/startup never calls this factory or performs HTTP.
    pub async fn prepare_stamina_draft(
        &self,
        agent: &str,
        signal: SignalPermit,
    ) -> Result<NativeResourceDraft, Error> {
        self.prepare_trait_draft(agent, signal, SourcePurpose::Stamina)
            .await
    }

    pub async fn prepare_memory_trait_draft(
        &self,
        agent: &str,
        signal: SignalPermit,
    ) -> Result<NativeResourceDraft, Error> {
        self.prepare_trait_draft(agent, signal, SourcePurpose::MemoryTraits)
            .await
    }

    async fn prepare_trait_draft(
        &self,
        agent: &str,
        signal: SignalPermit,
        purpose: SourcePurpose,
    ) -> Result<NativeResourceDraft, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let generation = uuid::Uuid::new_v4().to_string();
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let source = Box::pin(source_in(&mut tx, agent, &generation, purpose)).await?;
        let profile = source.model.profile();
        let (payload, kind) = if purpose == SourcePurpose::MemoryTraits {
            let revision = memory_trait_revision_in(&mut tx, agent).await?;
            (
                FrozenResourcePayload::for_memory_traits(
                    &profile.model_id,
                    profile.max_output,
                    &source.agent.markdown,
                )?,
                DraftOwner::MemoryTraits { revision },
            )
        } else {
            (
                FrozenResourcePayload::for_stamina(
                    &profile.model_id,
                    profile.max_output,
                    &source.agent.markdown,
                )?,
                DraftOwner::Stamina,
            )
        };
        let payload = bind_payload(&source.model, payload)?;
        let connection = source.model.connection();
        let profile = source.model.profile();
        let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: connection.id.clone(),
            connection_name: connection.name.clone(),
            profile_id: profile.id.clone(),
            model_id: profile.model_id.clone(),
            model_name: source.model.model_name().into(),
            connection_revision: connection.revision,
            profile_revision: profile.revision,
            count_towards_world_budget: profile.count_towards_world_budget,
            contract_revision: source.model.contract().revision(),
            route_revision: source.route_revision,
            credential_revision: source.credential_revision,
            agent_revision: Some(source.agent.revision),
            memory_revision: None,
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: source.fingerprint.clone(),
        })?;
        tx.commit().await.map_err(storage)?;
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        Ok(NativeResourceDraft {
            owner: self.resources().owner_instance(),
            generation,
            source,
            payload,
            identity,
            signal,
            kind,
            registration_budget_revision: None,
            recovery: None,
        })
    }
}
async fn memory_trait_revision_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<i64, Error> {
    sqlx::query_scalar(
        "SELECT COALESCE((SELECT revision FROM resident_memory_traits WHERE agent_id=?),0)",
    )
    .bind(agent)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}

// The latest reservation consumes the confirmation, even if no request was sent.
async fn memory_trait_confirmation_in(
    tx: &mut Transaction<'_, Sqlite>,
    owner: uuid::Uuid,
    source: &Source,
    capacity_revision: i64,
    prior_unknown_execution_id: Option<&str>,
) -> Result<String, Error> {
    let latest: Option<String> = sqlx::query_scalar(
        "SELECT id FROM resource_executions WHERE agent_id=? AND purpose='MemoryTraits'
         ORDER BY rowid DESC LIMIT 1",
    )
    .bind(&source.agent.id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    digest(&(
        owner.as_bytes(),
        &source.fingerprint,
        capacity_revision,
        crate::memory_trait_contract::VERSION,
        mederium_domain::memory::MEMORY_CAPACITY_TABLE_VERSION,
        latest,
        prior_unknown_execution_id,
    ))
}

/// Snapshot revision for the displayed confirmation. Not a consent token on
/// its own: every reservation recomputes the digest from native state.
pub(crate) async fn memory_trait_display_revision_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<String, Error> {
    Ok(memory_trait_revision_in(tx, agent).await?.to_string())
}
pub(crate) async fn memory_trait_confirmation_for_player_in(
    tx: &mut Transaction<'_, Sqlite>,
    owner: uuid::Uuid,
    agent: &str,
    prior_unknown_execution_id: Option<&str>,
) -> Result<Option<String>, Error> {
    let source = match source_in(tx, agent, "", SourcePurpose::MemoryTraits).await {
        Ok(source) => source,
        Err(Error::Storage) => return Err(Error::Storage),
        Err(_) => return Ok(None),
    };
    let revision = memory_trait_revision_in(tx, agent).await?;
    Ok(Some(
        memory_trait_confirmation_in(tx, owner, &source, revision, prior_unknown_execution_id)
            .await?,
    ))
}

impl NativeResourceDraft {
    pub(crate) fn bind_registration(mut self, target: &RegistrationTarget) -> Result<Self, Error> {
        if self.source.fingerprint != target.fingerprint {
            return Err(Error::StaleBudgetSnapshot);
        }
        self.registration_budget_revision = Some(target.budget_revision);
        Ok(self)
    }

    pub(crate) async fn initial_memory_trait_consent(
        &self,
        store: &Generation2Store,
    ) -> Result<MemoryTraitConsent, Error> {
        if !matches!(self.kind, DraftOwner::MemoryTraits { revision: 0 })
            || self.registration_budget_revision.is_none()
        {
            return Err(Error::GateClosed);
        }
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        self.validate_source_in(store, &mut tx).await?;
        let attempted: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_executions WHERE agent_id=? AND purpose='MemoryTraits')",
        )
        .bind(self.agent_id())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if attempted {
            return Err(Error::GateClosed);
        }
        let assessment_revision =
            memory_trait_confirmation_in(&mut tx, self.owner, &self.source, 0, None).await?;
        tx.commit().await.map_err(storage)?;
        Ok(MemoryTraitConsent {
            assessment_revision,
            prior_unknown_execution_id: None,
        })
    }

    pub async fn reserve_memory_traits(
        &self,
        store: &Generation2Store,
        clock: &crate::resource_ledger::ResourceClockSession,
        utc: i64,
        consent: &MemoryTraitConsent,
    ) -> Result<crate::resource_ledger::ReservedResourceRequest, Error> {
        let DraftOwner::MemoryTraits { revision } = self.kind else {
            return Err(Error::GateClosed);
        };
        if !self.postpaid_context_fits()? {
            return Err(Error::ModelContextExceeded);
        }
        let ledger = store.resources();
        let mut tx = ledger
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.validate_source_in(store, &mut tx).await?;
        let unresolved: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT e.id,comm.status FROM resource_executions e
            LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
            LEFT JOIN resource_communication_facts comm ON comm.execution_id=e.id
            WHERE e.agent_id=? AND e.purpose='MemoryTraits' AND u.total IS NULL
            AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
            ORDER BY e.created_ms DESC,e.rowid DESC LIMIT 1",
        )
        .bind(self.agent_id())
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        match (unresolved, consent.prior_unknown_execution_id.as_deref()) {
            (None, None) => {}
            (Some((id, Some(_))), Some(approved)) if id == approved => {}
            _ => return Err(Error::AccountingReviewRequired),
        }
        if memory_trait_confirmation_in(
            &mut tx,
            self.owner,
            &self.source,
            revision,
            consent.prior_unknown_execution_id.as_deref(),
        )
        .await?
            != consent.assessment_revision
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let world_revision =
            sqlx::query_scalar("SELECT revision FROM world_token_settings WHERE world_id=?")
                .bind(self.world_id())
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let request = self.postpaid_memory_traits_request()?;
        let mut reserved = ledger
            .reserve_turn_in(
                &mut tx,
                self.world_id(),
                world_revision,
                vec![request],
                clock,
                utc,
            )
            .await?;
        let reserved = reserved.pop().ok_or(Error::InvariantViolation)?;
        tx.commit().await.map_err(storage)?;
        Ok(reserved)
    }

    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn reserve_evaluation_preparation_retry(
        &self,
        store: &Generation2Store,
        clock: &crate::resource_ledger::ResourceClockSession,
        utc: i64,
        retry: &crate::local_evaluation::selected::intake::RetryLink<'_>,
    ) -> Result<crate::resource_ledger::ReservedResourceRequest, Error> {
        use crate::local_evaluation::selected::{accounting, intake};
        let purpose = self.payload.purpose();
        if !matches!(
            self.kind,
            DraftOwner::Stamina | DraftOwner::MemoryTraits { .. }
        ) || !self.postpaid_context_fits()?
        {
            return Err(Error::GateClosed);
        }
        let ledger = store.resources();
        let mut tx = ledger
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.validate_source_in(store, &mut tx).await?;
        let reason = accounting::retryable_attempt_in(&mut tx, retry.previous)
            .await?
            .ok_or(Error::AccountingReviewRequired)?;
        let prior: Option<(String, i64, i64)> = sqlx::query_as(
            "SELECT p.identity,w.revision,COALESCE(
                (SELECT a.ordinal FROM selected_evaluation_retries a WHERE a.execution_id=p.id),0)
             FROM resource_executions original
             JOIN resource_executions p ON p.id=?2 AND p.agent_id=original.agent_id
                 AND p.purpose=original.purpose AND p.period_id=original.period_id
                 AND p.configuration_revision=original.configuration_revision
             JOIN world_token_settings w ON w.world_id=original.world_id
                 AND w.current_period=original.period_id AND w.revision=original.configuration_revision
             JOIN resource_residents r ON r.agent_id=original.agent_id AND r.world_id=w.world_id
             WHERE original.id=?1 AND original.agent_id=?3 AND original.world_id=?4
                 AND original.purpose=?5 AND original.turn_id IS NULL AND p.turn_id IS NULL
                 AND p.id=(SELECT id FROM resource_executions
                            WHERE agent_id=?3 AND purpose=?5 ORDER BY rowid DESC LIMIT 1)
                 AND p.id=COALESCE((SELECT a.execution_id FROM selected_evaluation_retries a
                                    WHERE a.root_execution_id=original.id ORDER BY a.ordinal DESC LIMIT 1),original.id)
                 AND (
                    (?5='Stamina' AND r.state='Pending' AND EXISTS(
                        SELECT 1 FROM stamina_attempts a JOIN stamina_completions c USING(execution_id)
                        WHERE a.execution_id=p.id AND c.successful=0 AND r.revision=a.resident_revision+1))
                    OR
                    (?5='MemoryTraits' AND r.state='Assessed' AND
                        NOT EXISTS(SELECT 1 FROM resident_memory_traits m
                                   WHERE m.agent_id=r.agent_id AND m.origin='Assessed'))
                 )",
        )
        .bind(retry.root).bind(retry.previous).bind(self.agent_id()).bind(self.world_id())
        .bind(purpose.value()).fetch_optional(&mut *tx).await.map_err(storage)?;
        let Some((identity, world_revision, previous_ordinal)) = prior else {
            return Err(Error::GateClosed);
        };
        let previous: NativeRequestFacts =
            serde_json::from_str(&identity).map_err(|_| Error::Storage)?;
        if &previous != self.identity.facts() || previous_ordinal + 1 != i64::from(retry.ordinal) {
            return Err(Error::StaleBudgetSnapshot);
        }
        let reserved = if matches!(self.kind, DraftOwner::Stamina) {
            ledger
                .reserve_evaluation_stamina_in(
                    &mut tx,
                    self.postpaid_stamina_preparation(world_revision)?,
                    clock,
                    utc,
                )
                .await?
        } else {
            let request = self.postpaid_memory_traits_request()?;
            ledger
                .reserve_turn_in(
                    &mut tx,
                    self.world_id(),
                    world_revision,
                    vec![request],
                    clock,
                    utc,
                )
                .await?
                .pop()
                .ok_or(Error::InvariantViolation)?
        };
        intake::link_retry_in(&mut tx, reserved.execution_id(), retry, &reason).await?;
        tx.commit().await.map_err(storage)?;
        Ok(reserved)
    }

    fn postpaid_memory_traits_request(&self) -> Result<PreparedResourceRequest, Error> {
        PreparedResourceRequest::postpaid(
            self.generation_id(),
            self.agent_id(),
            None,
            TokenPurpose::MemoryTraits,
            self.identity.clone(),
        )
    }

    pub(crate) async fn apply_memory_traits(
        &self,
        store: &Generation2Store,
        assessment: crate::memory_trait_contract::Assessment,
    ) -> Result<(), Error> {
        use mederium_domain::memory::MEMORY_CAPACITY_TABLE_VERSION;
        let DraftOwner::MemoryTraits { revision } = self.kind else {
            return Err(Error::GateClosed);
        };
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.validate_source_in(store, &mut tx).await?;
        let accounted: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_executions e
            JOIN resource_result_facts r ON r.execution_id=e.id
            JOIN resource_effective_usage u ON u.execution_id=e.id
            JOIN resource_account_versions v ON v.execution_id=e.id AND v.usage_revision=u.revision AND v.account='World'
            WHERE e.id=? AND e.agent_id=? AND e.purpose='MemoryTraits' AND r.status='Valid' AND u.total IS NOT NULL)",
        ).bind(self.generation_id()).bind(self.agent_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        if !accounted {
            return Err(Error::AccountingReviewRequired);
        }
        let next = revision.checked_add(1).ok_or(Error::Overflow)?;
        let soul_hash = format!(
            "{:x}",
            Sha256::digest(self.source.agent.markdown.as_bytes())
        );
        sqlx::query(
            "INSERT INTO resident_memory_traits VALUES(?,?,'Assessed',?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(agent_id) DO UPDATE SET revision=excluded.revision,origin=excluded.origin,
            short_capacity=excluded.short_capacity,long_capacity=excluded.long_capacity,
            short_level=excluded.short_level,long_level=excluded.long_level,
            short_basis=excluded.short_basis,long_basis=excluded.long_basis,soul_hash=excluded.soul_hash,
            evaluation_version=excluded.evaluation_version,table_version=excluded.table_version,
            execution_id=excluded.execution_id",
        )
        .bind(self.agent_id()).bind(next)
        .bind(assessment.short.level.short_capacity().get() as i64)
        .bind(assessment.long.level.long_capacity().get() as i64)
        .bind(i64::from(assessment.short.level.get())).bind(i64::from(assessment.long.level.get()))
        .bind(assessment.short.basis.storage()).bind(assessment.long.basis.storage())
        .bind(soul_hash).bind(self.payload.version()).bind(MEMORY_CAPACITY_TABLE_VERSION)
        .bind(self.generation_id())
        .execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::{
        catalog::{AgentDto, ConnectionDto, ProfileDto, WorldDto},
        dispatch_permit::PermitSignal,
        generation2::Generation2Store,
        resource_model::TokenModelSetting,
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
    };
    use std::sync::Arc;
    const WORLD: &str = "11111111-1111-4111-8111-111111111111";
    const AGENT: &str = "33333333-3333-4333-8333-333333333333";
    const CONNECTION: &str = "55555555-5555-4555-8555-555555555555";
    const PROFILE: &str = "66666666-6666-4666-8666-666666666666";

    async fn memory_consent(
        store: &Generation2Store,
        prior_unknown: Option<&str>,
    ) -> super::MemoryTraitConsent {
        let resident = store.player_snapshot().await.unwrap().residents.remove(0);
        super::MemoryTraitConsent {
            assessment_revision: resident.memory_assessment_revision.unwrap(),
            prior_unknown_execution_id: prior_unknown.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn definition_capacity_blocks_both_assessments_before_dispatch() {
        let (store, signal, clock) = assessed_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        let body = "花🌱".repeat(40000);
        agent.markdown = body.clone();
        store.save_agent(agent.clone()).await.unwrap();
        agent.id = uuid::Uuid::new_v4().to_string();
        agent.revision = 0;
        store.save_agent(agent.clone()).await.unwrap();
        let stamina = store
            .prepare_stamina_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        let traits = store
            .prepare_memory_trait_draft(AGENT, signal.permit())
            .await
            .unwrap();
        let consent = memory_consent(&store, None).await;
        let utc = clock.observed_reading().unwrap().utc_ms;
        let errors = [
            stamina.postpaid_stamina_preparation(1).err().unwrap(),
            traits
                .reserve_memory_traits(&store, &clock, utc, &consent)
                .await
                .err()
                .unwrap(),
        ];
        for draft in [&stamina, &traits] {
            let count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM resource_executions WHERE id=?")
                    .bind(draft.generation_id())
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
            assert_eq!(count, 0);
        }
        assert!(store.catalog().await.unwrap().agents[0].markdown == body);
        for error in errors {
            assert_eq!(error, mederium_domain::Error::ModelContextExceeded);
        }
    }
    #[tokio::test]
    async fn memory_trait_consent_rejects_a_new_capacity_revision_and_replay() {
        let (store, signal, clock) = assessed_fixture().await;
        let utc = clock.observed_reading().unwrap().utc_ms;
        let consent = memory_consent(&store, None).await;
        sqlx::query("INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version) VALUES(?,1,'Provisional',12000,6000,'resident-memory-capacity-v1') ON CONFLICT(agent_id) DO UPDATE SET revision=revision+1")
            .bind(AGENT).execute(&store.resources().pool).await.unwrap();
        let changed = store
            .prepare_memory_trait_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert!(matches!(
            changed
                .reserve_memory_traits(&store, &clock, utc, &consent)
                .await,
            Err(mederium_domain::Error::StaleBudgetSnapshot)
        ));
        let fresh = memory_consent(&store, None).await;
        let reserved = changed
            .reserve_memory_traits(&store, &clock, utc, &fresh)
            .await
            .unwrap();
        store
            .resources()
            .cancel_unclaimed(reserved.execution_id())
            .await
            .unwrap();
        let next = store
            .prepare_memory_trait_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert!(matches!(
            next.reserve_memory_traits(&store, &clock, utc, &fresh)
                .await,
            Err(mederium_domain::Error::StaleBudgetSnapshot)
        ));
        let sent: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM resource_send_intents i JOIN resource_executions e ON e.id=i.execution_id WHERE e.purpose='MemoryTraits'")
            .fetch_one(&store.resources().pool).await.unwrap();
        assert_eq!(sent, 0);
    }

    #[tokio::test]
    async fn memory_trait_consent_binds_subject_soul_and_model_contract() {
        let (store, signal, clock) = assessed_fixture().await;
        let utc = clock.observed_reading().unwrap().utc_ms;
        let old = memory_consent(&store, None).await;
        let mut other = store.catalog().await.unwrap().agents.remove(0);
        other.id = "33333333-3333-4333-8333-333333333335".into();
        other.name = "other".into();
        other.revision = 0;
        store.save_agent(other.clone()).await.unwrap();
        let other_draft = store
            .prepare_memory_trait_draft(&other.id, signal.permit())
            .await
            .unwrap();
        assert!(matches!(
            other_draft
                .reserve_memory_traits(&store, &clock, utc, &old)
                .await,
            Err(mederium_domain::Error::StaleBudgetSnapshot)
        ));
        assert_eq!(
            old.assessment_revision,
            memory_consent(&store, None).await.assessment_revision
        );

        let mut subject = store.catalog().await.unwrap().agents.remove(0);
        subject.markdown.push_str("\nUpdate to the resident's SOUL");
        store.save_agent(subject).await.unwrap();
        let changed = store
            .prepare_memory_trait_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert!(matches!(
            changed
                .reserve_memory_traits(&store, &clock, utc, &old)
                .await,
            Err(mederium_domain::Error::StaleBudgetSnapshot)
        ));
        let with_soul = memory_consent(&store, None).await;
        sqlx::query("INSERT INTO resource_token_model_versions SELECT profile_id,2,profile_revision,connection_revision,json_set(data,'$.revision',2) FROM resource_token_model_versions WHERE profile_id=? AND revision=1")
            .bind(PROFILE).execute(&store.resources().pool).await.unwrap();
        let changed = store
            .prepare_memory_trait_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert!(matches!(
            changed
                .reserve_memory_traits(&store, &clock, utc, &with_soul)
                .await,
            Err(mederium_domain::Error::StaleBudgetSnapshot)
        ));

        let wrong_use: String = sqlx::query_scalar(
            "SELECT id FROM resource_executions WHERE agent_id=? AND purpose='Stamina'",
        )
        .bind(AGENT)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        let wrong = memory_consent(&store, Some(&wrong_use)).await;
        assert!(matches!(
            changed
                .reserve_memory_traits(&store, &clock, utc, &wrong)
                .await,
            Err(mederium_domain::Error::AccountingReviewRequired)
        ));
        let queued: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM resource_executions WHERE purpose='MemoryTraits'",
        )
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!(queued, 0);
    }

    #[tokio::test]
    async fn memory_trait_restart_preserves_capacity_and_accounting() {
        use crate::resource_ledger::{CommunicationFact, NativeOutcome, ResourceUsage, ResultFact};
        use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};

        for boundary in 0..=6 {
            let dir = std::env::temp_dir().join(format!(
                "mederium-memory-assessment-{}",
                uuid::Uuid::new_v4()
            ));
            let (store, signal, clock) =
                assessed_fixture_on(Generation2Store::open(&dir).await.unwrap()).await;
            let capacity_before = store
                .player_snapshot()
                .await
                .unwrap()
                .residents
                .remove(0)
                .memory_traits;
            let original = capacity_before
                .as_ref()
                .map(|row| (row.short_capacity, row.long_capacity));
            let utc = clock.observed_reading().unwrap().utc_ms;
            let draft = store
                .prepare_memory_trait_draft(AGENT, signal.permit())
                .await
                .unwrap();
            let reserved = draft
                .reserve_memory_traits(&store, &clock, utc, &memory_consent(&store, None).await)
                .await
                .unwrap();
            let ledger = store.resources();
            if boundary >= 1 {
                ledger
                    .record_send_intent(&reserved, &clock, utc)
                    .await
                    .unwrap();
            }
            if boundary >= 2 {
                let claim = ledger
                    .claim_dispatch(&reserved, draft.identity(), &clock, utc)
                    .await
                    .unwrap();
                if boundary >= 3 {
                    ledger.record_headers(&claim, 200).await.unwrap();
                }
                if boundary >= 4 {
                    let usage = NormalizedUsage::resolve(
                        Report::Valid(
                            ReportedUsage::new(Some(2), Some(3), None, None, Some(5)).unwrap(),
                        ),
                        None,
                        None,
                    )
                    .unwrap();
                    ledger
                        .record_outcome(
                            &claim,
                            NativeOutcome {
                                communication: CommunicationFact::Response,
                                result: ResultFact::Valid,
                                usage: ResourceUsage::Normalized(usage),
                            },
                        )
                        .await
                        .unwrap();
                }
            }
            let id = reserved.execution_id().to_owned();
            if boundary == 4 {
                let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
                assert_eq!(view["observationSettlementExecutionId"], id);
                assert_eq!(view["residents"][0]["memoryAssessmentExecutionId"], id);
                assert_eq!(
                    view["residents"][0]["memoryAssessmentState"],
                    "SettlementRequired"
                );
                assert!(view["accountingExecutions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|execution| execution["executionId"] == id
                        && execution["status"] == "PendingSettlement"));
                let mut tx = store.resources().pool.begin().await.unwrap();
                assert_eq!(
                    crate::resource_ledger::ResourceLedger::postpaid_guard_in(&mut tx, WORLD).await,
                    Err(mederium_domain::Error::AccountingReviewRequired)
                );
            }
            if boundary >= 5 {
                ledger.settle_world(&id).await.unwrap();
            }
            if boundary == 6 {
                let assessment = crate::memory_trait_contract::parse(r#"{"shortTermMemory":{"level":4,"basis":"supported"},"longTermMemory":{"level":2,"basis":"supported"}}"#).unwrap();
                draft.apply_memory_traits(&store, assessment).await.unwrap();
            }
            drop(draft);
            store.close().await;
            let recovered = Generation2Store::open(&dir).await.unwrap();
            let mut snapshot = recovered.player_snapshot().await.unwrap();
            if boundary == 6 {
                assert!(snapshot.setup_residents.is_empty());
            }
            let resident = snapshot.residents.remove(0);
            let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_account_versions WHERE execution_id=? AND account='World'")
                .bind(&id).fetch_one(&recovered.resources().pool).await.unwrap();
            let claims: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?",
            )
            .bind(&id)
            .fetch_one(&recovered.resources().pool)
            .await
            .unwrap();
            assert_eq!(claims, i64::from(boundary >= 2));
            assert_eq!(receipts, i64::from(boundary >= 4));
            let actual = resident
                .memory_traits
                .map(|row| (row.short_capacity, row.long_capacity));
            assert_eq!(
                actual,
                if boundary == 6 {
                    Some((14000, 5000))
                } else {
                    original
                }
            );
            match boundary {
                0 | 1 => {
                    let cancelled: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)")
                        .bind(&id).fetch_one(&recovered.resources().pool).await.unwrap();
                    assert!(cancelled);
                }
                2 | 3 => {
                    assert_eq!(resident.memory_assessment_state, "ReviewRequired");
                    assert_eq!(
                        resident.memory_unknown_execution_id.as_deref(),
                        Some(id.as_str())
                    );
                }
                4 | 5 => assert_eq!(resident.memory_assessment_state, "SettledUnapplied"),
                6 => assert_eq!(resident.memory_assessment_state, "Assessed"),
                _ => unreachable!(),
            }
            assert_eq!(
                recovered
                    .resources()
                    .usage_history(&id)
                    .await
                    .unwrap()
                    .last()
                    .and_then(|usage| usage.total),
                (boundary >= 4).then_some(5)
            );
            recovered.close().await;
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[tokio::test]
    async fn memory_traits_commit_with_own_execution_after_world_settlement() {
        use crate::resource_ledger::{CommunicationFact, NativeOutcome, ResourceUsage, ResultFact};
        use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
        use mederium_domain::Error;

        let (store, signal, clock) = assessed_fixture().await;
        let agent = store.catalog().await.unwrap().agents.remove(0);
        let before: (i64, i64, i64) =
            sqlx::query_as("SELECT capacity,raw,revision FROM resident_energy WHERE agent_id=?")
                .bind(&agent.id)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        let draft = store
            .prepare_memory_trait_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        assert_eq!(draft.payload().version(), "resident-memory-traits-v2");
        assert!(!draft.payload().non_reasoning());
        let utc = clock.observed_reading().unwrap().utc_ms;
        let reserved = draft
            .reserve_memory_traits(&store, &clock, utc, &memory_consent(&store, None).await)
            .await
            .unwrap();
        store
            .resources()
            .record_send_intent(&reserved, &clock, utc)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&reserved, draft.identity(), &clock, utc)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        let assessment = || {
            crate::memory_trait_contract::parse(r#"{"shortTermMemory":{"level":4,"basis":"supported"},"longTermMemory":{"level":2,"basis":"supported"}}"#).unwrap()
        };
        assert_eq!(
            draft.apply_memory_traits(&store, assessment()).await,
            Err(Error::AccountingReviewRequired)
        );
        let usage = NormalizedUsage::resolve(
            Report::Valid(ReportedUsage::new(Some(2), Some(3), None, None, Some(5)).unwrap()),
            None,
            None,
        )
        .unwrap();
        store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: ResultFact::Valid,
                    usage: ResourceUsage::Normalized(usage),
                },
            )
            .await
            .unwrap();
        assert_eq!(
            draft.apply_memory_traits(&store, assessment()).await,
            Err(Error::AccountingReviewRequired)
        );
        store
            .resources()
            .settle_world(reserved.execution_id())
            .await
            .unwrap();
        draft
            .apply_memory_traits(&store, assessment())
            .await
            .unwrap();
        let saved: (i64,i64,String) = sqlx::query_as("SELECT short_capacity,long_capacity,origin FROM resident_memory_traits WHERE agent_id=?")
            .bind(&agent.id).fetch_one(&store.resources().pool).await.unwrap();
        assert_eq!(saved, (14000, 5000, "Assessed".into()));
        assert_eq!(
            draft.apply_memory_traits(&store, assessment()).await,
            Err(Error::StaleBudgetSnapshot)
        );
        let after: (i64, i64, i64) =
            sqlx::query_as("SELECT capacity,raw,revision FROM resident_energy WHERE agent_id=?")
                .bind(&agent.id)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        assert_eq!(before, after);

        // Relabel the settled fixture as a historical v1 evaluation, as stored
        // by the prior product. Preparing and reserving a v2 reassessment must
        // leave this record and its provenance intact until a new result is settled.
        sqlx::query("UPDATE resident_memory_traits SET evaluation_version='resident-memory-traits-v1' WHERE agent_id=?")
            .bind(&agent.id)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let interrupted = store
            .prepare_memory_trait_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        let attempt = interrupted
            .reserve_memory_traits(&store, &clock, utc, &memory_consent(&store, None).await)
            .await
            .unwrap();
        store
            .resources()
            .record_send_intent(&attempt, &clock, utc)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&attempt, interrupted.identity(), &clock, utc)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: ResultFact::Valid,
                    usage: ResourceUsage::Normalized(
                        NormalizedUsage::resolve(Report::Missing, None, None).unwrap(),
                    ),
                },
            )
            .await
            .unwrap();
        let retry = store
            .prepare_memory_trait_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        assert!(matches!(
            retry
                .reserve_memory_traits(&store, &clock, utc, &memory_consent(&store, None).await)
                .await,
            Err(Error::AccountingReviewRequired)
        ));
        let next = retry
            .reserve_memory_traits(
                &store,
                &clock,
                utc,
                &memory_consent(&store, Some(attempt.execution_id())).await,
            )
            .await
            .unwrap();
        assert_ne!(next.execution_id(), attempt.execution_id());
        assert_eq!(retry.payload().version(), "resident-memory-traits-v2");
        let preserved: (i64, i64, String, String) = sqlx::query_as(
            "SELECT short_capacity,long_capacity,evaluation_version,execution_id FROM resident_memory_traits WHERE agent_id=?",
        ).bind(&agent.id).fetch_one(&store.resources().pool).await.unwrap();
        assert_eq!(
            preserved,
            (
                14_000,
                5_000,
                "resident-memory-traits-v1".into(),
                reserved.execution_id().to_owned()
            )
        );

        assert!(store
            .resources()
            .usage_history(attempt.execution_id())
            .await
            .unwrap()[0]
            .total
            .is_none());
    }

    pub(crate) async fn fixture() -> (Generation2Store, Arc<PermitSignal>) {
        fixture_on(Generation2Store::memory().await.unwrap()).await
    }
    pub(crate) async fn fixture_on(
        store: Generation2Store,
    ) -> (Generation2Store, Arc<PermitSignal>) {
        fixture_with_url(store, "https://api.openai.com/v1").await
    }
    pub(crate) async fn fixture_with_url(
        store: Generation2Store,
        url: &str,
    ) -> (Generation2Store, Arc<PermitSignal>) {
        fixture_with_context(store, url, 4096).await
    }

    pub(crate) async fn fixture_with_context(
        store: Generation2Store,
        url: &str,
        context_limit: u32,
    ) -> (Generation2Store, Arc<PermitSignal>) {
        store
            .save_world(WorldDto {
                id: WORLD.into(),
                name: "world".into(),
                markdown: "WORLD must not enter stamina".into(),
                revision: 0,
                interval_seconds: 180,
            })
            .await
            .unwrap();
        store
            .save_connection(ConnectionDto {
                id: CONNECTION.into(),
                name: "bound connection".into(),
                url: url.into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .save_profile(ProfileDto {
                id: PROFILE.into(),
                connection_id: CONNECTION.into(),
                model_id: "fixture-2026-01-01".into(),
                context_limit,
                max_output: 512,
                count_towards_world_budget: true,
                verification: "Manual".into(),
                source: "offline fixture".into(),
                confirmed_at: "".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
                TokenModelSetting {
                    profile_id: PROFILE.into(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: "Frozen model".into(),
                    adapter: if url == "https://api.openai.com/v1" {
                        "OpenAIResponses"
                    } else {
                        "OpenAIChatCompletions"
                    }
                    .into(),
                    input_method: if url == "https://api.openai.com/v1" {
                        "OpenAIExactInputTokens"
                    } else {
                        "Unavailable"
                    }
                    .into(),
                    total_output_confirmed: url == "https://api.openai.com/v1",
                    evidence_source: "offline fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        store
            .save_agent(AgentDto {
                id: AGENT.into(),
                world_id: WORLD.into(),
                name: "resident".into(),
                markdown: "own SOUL".into(),
                revision: 0,
                model_profile_id: Some(PROFILE.into()),
                icon_data_url: None,
            })
            .await
            .unwrap();
        let signal = Arc::new(PermitSignal::new());
        signal.activate();
        (store, signal)
    }

    /// Connection and model only: no world, place or resident exists yet.
    /// The native route is approved so probes are the only missing step.
    pub(crate) async fn worldless_probe_fixture() -> (Generation2Store, Arc<PermitSignal>) {
        let store = Generation2Store::memory().await.unwrap();
        store
            .save_connection(ConnectionDto {
                id: CONNECTION.into(),
                name: "bound connection".into(),
                url: "https://api.openai.com/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .save_profile(ProfileDto {
                id: PROFILE.into(),
                connection_id: CONNECTION.into(),
                model_id: "fixture-2026-01-01".into(),
                context_limit: 4096,
                max_output: 512,
                count_towards_world_budget: true,
                verification: "Manual".into(),
                source: "offline fixture".into(),
                confirmed_at: "".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
                TokenModelSetting {
                    profile_id: PROFILE.into(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: "Frozen model".into(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "OpenAIExactInputTokens".into(),
                    total_output_confirmed: true,
                    evidence_source: "offline fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            "https://api.openai.com/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            None,
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let signal = Arc::new(PermitSignal::new());
        signal.activate();
        (store, signal)
    }
    #[tokio::test]
    async fn local_responses_cannot_borrow_the_official_input_count_contract() {
        let url = "http://gx10-707e.local:8888";
        let (store, signal) =
            fixture_with_url(Generation2Store::memory().await.unwrap(), url).await;
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            url,
            &["192.168.1.20:8888".parse().unwrap()],
            "offline-lan",
            Some(1),
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab",
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();
        // Earlier builds allowed this combination to be saved. Keep the old
        // revision intact and exercise the actual assessment entry point.
        sqlx::query("INSERT INTO resource_token_model_versions SELECT profile_id,2,profile_revision,connection_revision,json_set(data,'$.revision',2,'$.adapter','OpenAIResponses','$.inputMethod','OpenAIExactInputTokens') FROM resource_token_model_versions WHERE profile_id=? AND revision=1")
            .bind(PROFILE).execute(&store.resources().pool).await.unwrap();
        assert!(matches!(
            store
                .prepare_initial_stamina_draft(AGENT, signal.permit())
                .await,
            Err(mederium_domain::Error::ModelApiFormatInvalid)
        ));
        store.close().await;
    }
    #[tokio::test]
    async fn chat_payload_requires_approved_route_and_keeps_the_local_model_alias() {
        let url = "http://127.0.0.1:18743/v1";
        let (store, signal) =
            fixture_with_url(Generation2Store::memory().await.unwrap(), url).await;
        let mut profile = store.catalog().await.unwrap().profiles.remove(0);
        profile.model_id = "local-alias".into();
        store.save_profile(profile).await.unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaba",
                TokenModelSetting {
                    profile_id: PROFILE.into(),
                    profile_revision: 2,
                    connection_revision: 1,
                    revision: 1,
                    model_name: "Local model".into(),
                    adapter: "OpenAIChatCompletions".into(),
                    input_method: "Unavailable".into(),
                    total_output_confirmed: false,
                    evidence_source: "explicit local fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            store.prepare_stamina_draft(AGENT, signal.permit()).await,
            Err(mederium_domain::Error::RouteApprovalRequired)
        ));

        let preparation = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        assert_eq!(
            preparation["modelPreparation"],
            serde_json::json!([{ "profileId": PROFILE, "status": "ApproveRoute" }])
        );
        assert_eq!(preparation["residentPreparation"], serde_json::json!([]));

        let route = RouteSnapshot::new(
            url,
            &["127.0.0.1:18743".parse().unwrap()],
            "offline-loopback",
            Some(1),
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaabb",
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();
        let preparation = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        assert_eq!(
            preparation["modelPreparation"],
            serde_json::json!([{ "profileId": PROFILE, "status": "Ready" }])
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let draft = store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert_eq!(
            draft.payload().endpoint(),
            crate::transport::ModelEndpoint::ChatCompletions
        );
        assert_eq!(draft.payload().model_id(), "local-alias");
        assert!(draft.payload().count_body().is_empty());
        assert!(draft.identity().facts().credential_revision.is_none());
        let now = mederium_domain::budget::ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let mut clock = store.resources().clock_session().await.unwrap();
        store
            .resources()
            .observe_clock(&mut clock, now)
            .await
            .unwrap();
        let review = store
            .prepare_resource_probe(PROFILE, 4096, signal.permit(), &clock, now)
            .await
            .expect("compatible connection can review its fixed probe");
        assert_eq!(review.review().budget.max_metadata_requests, 0);
        assert_eq!(review.review().budget.max_generations, 1);
        assert_eq!(review.review().budget.max_tokens, "4096");
    }

    #[tokio::test]
    async fn stamina_draft_reads_native_sources_and_rejects_mode_route_or_lifecycle_changes() {
        let (store, signal) = fixture().await;
        assert!(store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .is_err());
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .is_err());
        let route = RouteSnapshot::new(
            "https://api.openai.com/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            None,
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let draft = store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert_eq!(draft.identity().facts().connection_name, "bound connection");
        assert_eq!(draft.identity().facts().model_name, "Frozen model");
        assert_eq!(draft.identity().facts().agent_revision, Some(1));
        assert_eq!(draft.identity().facts().memory_revision, None);
        let body = String::from_utf8_lossy(draft.payload().generation_body());
        assert!(body.contains("own SOUL"));
        assert!(!body.contains("WORLD must not enter stamina"));
        draft.validate_source(&store).await.unwrap();
        signal.close();
        signal.activate();
        assert!(draft.validate_source(&store).await.is_err());
        let fresh = store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .unwrap();
        sqlx::query("UPDATE inference_mode SET revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(fresh.validate_source(&store).await.is_err());
        let before_edit = store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .unwrap();
        let mut profile = store.catalog().await.unwrap().profiles.remove(0);
        profile.max_output = 1024;
        store.save_profile(profile).await.unwrap();
        assert!(before_edit.validate_source(&store).await.is_err());
        store.close().await;
    }
    pub(crate) async fn assessed_fixture() -> (
        Generation2Store,
        Arc<PermitSignal>,
        crate::resource_ledger::ResourceClockSession,
    ) {
        assessed_fixture_on(Generation2Store::memory().await.unwrap()).await
    }
    pub(crate) async fn assessed_fixture_on(
        store: Generation2Store,
    ) -> (
        Generation2Store,
        Arc<PermitSignal>,
        crate::resource_ledger::ResourceClockSession,
    ) {
        assessed_fixture_with_interface(store, None).await
    }
    pub(crate) async fn assessed_fixture_with_interface(
        store: Generation2Store,
        interface: Option<u32>,
    ) -> (
        Generation2Store,
        Arc<PermitSignal>,
        crate::resource_ledger::ResourceClockSession,
    ) {
        use crate::{catalog::PlaceDto, resource_ledger::*};
        use mederium_domain::{
            budget::ClockReading,
            resources::world::{Cycle, Policy},
        };
        let (store, signal) = fixture_on(store).await;
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            "https://api.openai.com/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            interface,
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        store
            .save_place(PlaceDto {
                id: "22222222-2222-4222-8222-222222222222".into(),
                world_id: WORLD.into(),
                name: "place".into(),
                markdown: "public place".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .resources()
            .configure(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                WORLD,
                0,
                WorldConfiguration {
                    policy: Policy::capped(5000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let mut clock = store.resources().clock_session().await.unwrap();
        store
            .resources()
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
        sqlx::query("INSERT INTO resident_placements VALUES(?,?) ON CONFLICT(agent_id) DO NOTHING")
            .bind(AGENT)
            .bind("22222222-2222-4222-8222-222222222222")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assess_registered_fixture(&store, AGENT, &signal, &clock).await;
        (store, signal, clock)
    }
    pub(crate) async fn set_test_short_capacity(store: &Generation2Store, agent: &str, short: i64) {
        sqlx::query("INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version)
                     VALUES(?,1,'Provisional',?,6000,'resident-memory-capacity-v1')
                     ON CONFLICT(agent_id) DO UPDATE SET short_capacity=excluded.short_capacity")
            .bind(agent).bind(short).execute(&store.resources().pool).await.unwrap();
    }

    pub(crate) async fn assess_registered_fixture(
        store: &Generation2Store,
        agent: &str,
        signal: &Arc<PermitSignal>,
        clock: &crate::resource_ledger::ResourceClockSession,
    ) {
        finish_registered_fixture(
            store,
            agent,
            signal,
            clock,
            Some(r#"{"staminaLevel":3,"reason":"fixture"}"#),
            Some(0),
        )
        .await;
        set_test_short_capacity(store, agent, 12_000).await;
    }
    async fn finish_registered_fixture(
        store: &Generation2Store,
        agent: &str,
        signal: &Arc<PermitSignal>,
        clock: &crate::resource_ledger::ResourceClockSession,
        reply: Option<&str>,
        known_output_tokens: Option<i64>,
    ) {
        use crate::resource_ledger::*;
        use mederium_domain::resources::usage::{
            BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound,
        };
        let owner = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == agent)
            .unwrap();
        let world_revision = store
            .resources()
            .world(&owner.world_id)
            .await
            .unwrap()
            .unwrap()
            .revision;
        let resident_revision = store
            .resources()
            .resource_resident(agent)
            .await
            .unwrap()
            .unwrap()
            .revision;
        // Conditional fixture ports create a completed prior assessment; no HTTP.
        let stamina = store
            .prepare_stamina_draft(agent, signal.permit())
            .await
            .unwrap();
        let req = PreparedResourceRequest::from_native_snapshot(
            stamina.generation_id(),
            Some(agent),
            None,
            TokenPurpose::Stamina,
            ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            stamina.identity().clone(),
        )
        .unwrap();
        let r = store
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(
                    &owner.world_id,
                    world_revision,
                    resident_revision,
                    &owner.markdown,
                    req,
                )
                .unwrap(),
                clock,
                1000,
            )
            .await
            .unwrap();
        store
            .resources()
            .record_send_intent(&r, clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&r, stamina.identity(), clock, 1000)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        let usage = ResourceUsage::Normalized(
            NormalizedUsage::resolve(
                if let Some(output) = known_output_tokens {
                    Report::Valid(
                        ReportedUsage::new(Some(0), Some(output), None, None, Some(output))
                            .unwrap(),
                    )
                } else {
                    Report::Missing
                },
                None,
                None,
            )
            .unwrap(),
        );
        store
            .resources()
            .record_stamina_observation(
                &claim,
                if reply.is_some() {
                    CommunicationFact::Response
                } else {
                    CommunicationFact::Interrupted
                },
                usage,
                reply,
                &[],
            )
            .await
            .unwrap();
        store
            .resources()
            .finish_stamina(stamina.generation_id())
            .await
            .unwrap();
        if known_output_tokens.is_some() {
            store
                .resources()
                .settle_world(stamina.generation_id())
                .await
                .unwrap();
        }
        // Explicit initial-presence precondition for normal-turn fixtures. Product
        // registration remains absent and requires a separate invitation.
        sqlx::query("UPDATE memberships SET present=1 WHERE agent_id=?")
            .bind(agent)
            .execute(&store.resources().pool)
            .await
            .unwrap();
    }
    async fn stopped_stamina_destination(
        store: &Generation2Store,
    ) -> crate::resident_transfer::DestinationGuard {
        use crate::{catalog::PlaceDto, resident_transfer::DestinationGuard};
        use uuid::Uuid;

        let world = WorldDto {
            id: Uuid::new_v4().to_string(),
            name: "destination".into(),
            markdown: "fixture world".into(),
            revision: 0,
            interval_seconds: 180,
        };
        let place = PlaceDto {
            id: Uuid::new_v4().to_string(),
            world_id: world.id.clone(),
            name: "destination place".into(),
            markdown: "fixture place".into(),
            revision: 0,
        };
        let destination = DestinationGuard {
            world_id: world.id.clone(),
            world_revision: 1,
            place_id: place.id.clone(),
            place_revision: 1,
        };
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        store
            .create_observation_world(world, place, || Ok(()))
            .await
            .unwrap();
        destination
    }

    #[tokio::test]
    async fn settled_failed_stamina_can_start_an_explicit_new_assessment_after_moving() {
        use crate::generation2::MembershipChange;
        use mederium_domain::{budget::ClockReading, Error};
        use uuid::Uuid;

        let (store, signal, clock) = assessed_fixture().await;
        let pool = &store.resources().pool;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.id = Uuid::new_v4().to_string();
        agent.revision = 0;
        store.save_agent(agent.clone()).await.unwrap();
        finish_registered_fixture(
            &store,
            &agent.id,
            &signal,
            &clock,
            Some("invalid"),
            Some(11),
        )
        .await;
        let before = store.player_snapshot().await.unwrap();
        let resident = before.residents.iter().find(|r| r.id == agent.id).unwrap();
        assert!(!resident.can_assess);
        let old = resident.assessment_execution_id.as_ref().unwrap();
        let reading = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let old_retry = store
            .prepare_stamina_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        let review = store
            .resources()
            .review_stamina_retry_scope(
                &agent.id,
                old,
                old_retry.generation_id(),
                old_retry.payload(),
                old_retry.identity(),
                &clock,
                reading,
            )
            .await
            .unwrap();
        let mut unresolved = agent.clone();
        unresolved.id = Uuid::new_v4().to_string();
        store.save_agent(unresolved.clone()).await.unwrap();
        finish_registered_fixture(
            &store,
            &unresolved.id,
            &signal,
            &clock,
            Some("invalid"),
            None,
        )
        .await;
        let destination = stopped_stamina_destination(&store).await;
        let change = MembershipChange::World {
            world_id: destination.world_id.clone(),
            world_revision: destination.world_revision,
        };
        assert_eq!(
            store
                .change_resident_membership(Uuid::new_v4(), &unresolved.id, 1, &change, || Ok(()))
                .await,
            Err(Error::GateClosed)
        );
        store
            .change_resident_membership(Uuid::new_v4(), &agent.id, 1, &change, || Ok(()))
            .await
            .unwrap();
        store
            .select_observation_scope(&destination, || Ok(()))
            .await
            .unwrap();
        let after = store.player_snapshot().await.unwrap();
        let resident = after.residents.iter().find(|r| r.id == agent.id).unwrap();
        assert_eq!(resident.assessment_execution_id, None);
        assert!(resident.can_assess);
        assert_eq!(resident.assessment_block_reason, None);

        let draft = store
            .prepare_initial_stamina_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        draft.validate_source(&store).await.unwrap();
        assert_eq!(draft.world_id(), destination.world_id);
        assert_ne!(draft.generation_id(), old);
        assert!(matches!(
            store
                .resources()
                .review_stamina_retry_scope(
                    &agent.id,
                    old,
                    draft.generation_id(),
                    draft.payload(),
                    draft.identity(),
                    &clock,
                    reading,
                )
                .await,
            Err(Error::GateClosed)
        ));
        store
            .resources()
            .begin_stamina(draft.postpaid_stamina_preparation(1).unwrap(), &clock, 1000)
            .await
            .unwrap();
        let (old_world, old_total, claims, review_kept): (String, i64, i64, bool) = sqlx::query_as(
            "SELECT e.world_id,u.total,(SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?2),
                EXISTS(SELECT 1 FROM resource_stamina_retry_reviews r
                    WHERE r.id=?3 AND r.old_execution_id=e.id AND r.world_id=e.world_id)
             FROM resource_executions e JOIN resource_effective_usage u ON u.execution_id=e.id
             JOIN resource_account_versions a ON a.execution_id=e.id AND a.usage_revision=u.revision
             WHERE e.id=?1 AND a.account='World'",
        )
        .bind(old)
        .bind(draft.generation_id())
        .bind(review.review_id)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(
            (old_world.as_str(), old_total, claims, review_kept),
            (WORLD, 11, 0, true)
        );
        let charged_world: String =
            sqlx::query_scalar("SELECT world_id FROM resource_executions WHERE id=?")
                .bind(draft.generation_id())
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(charged_world, destination.world_id);
        store.close().await;
    }

    #[tokio::test]
    async fn settled_interrupted_stamina_explains_refusal_after_moving() {
        use crate::{generation2::MembershipChange, resource_ledger::QuantityEvidenceSource};
        use mederium_domain::{
            budget::ClockReading,
            resources::usage::{NormalizedUsage, Report, ReportedUsage},
            Error,
        };
        use uuid::Uuid;

        let (store, signal, clock) = assessed_fixture().await;
        let ledger = store.resources();
        let mut resident = store.catalog().await.unwrap().agents.remove(0);
        resident.id = Uuid::new_v4().to_string();
        resident.revision = 0;
        store.save_agent(resident.clone()).await.unwrap();
        finish_registered_fixture(&store, &resident.id, &signal, &clock, None, None).await;
        let source = store.player_snapshot().await.unwrap();
        let pending = source
            .residents
            .iter()
            .find(|r| r.id == resident.id)
            .unwrap();
        let execution = pending.assessment_execution_id.as_ref().unwrap();
        assert_eq!(pending.assessment_block_reason, None);

        let destination = stopped_stamina_destination(&store).await;
        let change = MembershipChange::World {
            world_id: destination.world_id.clone(),
            world_revision: destination.world_revision,
        };
        assert_eq!(
            store
                .change_resident_membership(Uuid::new_v4(), &resident.id, 1, &change, || Ok(()))
                .await,
            Err(Error::GateClosed)
        );
        let reading = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        let reported = ReportedUsage::new(Some(5), Some(6), None, None, Some(11)).unwrap();
        let usage = NormalizedUsage::resolve(Report::Valid(reported), None, None).unwrap();
        let review = ledger
            .prepare_usage_review(
                execution,
                usage,
                QuantityEvidenceSource::ProviderStatement,
                &clock,
                reading,
            )
            .await
            .unwrap();
        let receipt = ledger
            .approve_usage_review(
                &Uuid::new_v4().to_string(),
                &review.review_id,
                &clock,
                reading,
            )
            .await
            .unwrap();
        assert_eq!(receipt.usage_revision, 2);
        ledger.settle_world(execution).await.unwrap();
        store
            .change_resident_membership(Uuid::new_v4(), &resident.id, 1, &change, || Ok(()))
            .await
            .unwrap();
        store
            .select_observation_scope(&destination, || Ok(()))
            .await
            .unwrap();

        let snapshot = store.player_snapshot().await.unwrap();
        let blocked = snapshot
            .residents
            .iter()
            .find(|r| r.id == resident.id)
            .unwrap();
        assert_eq!(blocked.assessment_execution_id, None);
        assert!(!blocked.can_assess);
        let view = serde_json::to_value(blocked).unwrap();
        assert_eq!(view["assessmentBlockReason"], "InterruptedInPreviousWorld");
        assert!(matches!(
            store
                .prepare_initial_stamina_draft(&resident.id, signal.permit())
                .await,
            Err(Error::GateClosed)
        ));
        assert!(matches!(
            store
                .prepare_stamina_draft(&resident.id, signal.permit())
                .await,
            Err(Error::GateClosed)
        ));

        let settled: (String, i64, i64, i64) = sqlx::query_as(
            "SELECT e.world_id,u.total,a.target,p.consumed FROM resource_executions e
             JOIN world_token_periods p ON p.id=e.period_id
             JOIN resource_effective_usage u ON u.execution_id=e.id
             JOIN resource_account_versions a ON a.execution_id=e.id AND a.usage_revision=u.revision
             WHERE e.id=? AND a.account='World'",
        )
        .bind(execution)
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
        assert_eq!(
            (settled.0.as_str(), settled.1, settled.2, settled.3),
            (WORLD, 11, 11, 11)
        );
        let new_executions: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM resource_executions WHERE agent_id=? AND world_id=?",
        )
        .bind(&resident.id)
        .bind(&destination.world_id)
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
        assert_eq!(new_executions, 0);
        store.close().await;
    }

    #[tokio::test]
    async fn initial_stamina_requires_fresh_pending_and_funding_before_count_metadata() {
        use mederium_domain::Error;
        let (store, signal, clock) = assessed_fixture().await;
        let assessed = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        assert_eq!(assessed["residents"][0]["canAssess"], false);
        assert_eq!(
            assessed["residents"][0]["assessmentExecutionId"],
            serde_json::Value::Null
        );
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.id = uuid::Uuid::new_v4().to_string();
        agent.revision = 0;
        store.save_agent(agent.clone()).await.unwrap();
        assert!(store
            .prepare_initial_stamina_draft(&agent.id, signal.permit())
            .await
            .is_ok());
        finish_registered_fixture(&store, &agent.id, &signal, &clock, Some("invalid"), Some(0))
            .await;
        let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        let resident = view["residents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == agent.id)
            .unwrap();
        assert_eq!(resident["assessmentState"], "Pending");
        assert_eq!(resident["canAssess"], false);
        assert!(resident["assessmentExecutionId"].is_string());
        assert!(matches!(
            store
                .prepare_initial_stamina_draft(&agent.id, signal.permit())
                .await,
            Err(Error::GateClosed)
        ));
        let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(claims, 2);
        agent.id = uuid::Uuid::new_v4().to_string();
        store.save_agent(agent.clone()).await.unwrap();
        let mut config = store
            .resources()
            .world(WORLD)
            .await
            .unwrap()
            .unwrap()
            .configuration;
        config.policy = mederium_domain::resources::world::Policy::capped(
            1,
            mederium_domain::resources::world::Cycle::Manual,
        )
        .unwrap();
        store
            .resources()
            .configure(&uuid::Uuid::new_v4().to_string(), WORLD, 1, config, 1000)
            .await
            .unwrap();
        sqlx::query("UPDATE world_token_periods SET consumed=capacity WHERE world_id=?")
            .bind(WORLD)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        // Issue #340: a spent world cap no longer blocks the initial evaluation
        // draft; no metadata count is created by preparing it.
        assert!(store
            .prepare_initial_stamina_draft(&agent.id, signal.permit())
            .await
            .is_ok());
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
        let mut connection = store.catalog().await.unwrap().connections.remove(0);
        connection.name = "new display name".into();
        store.save_connection(connection).await.unwrap();
        let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        let executions = view["accountingExecutions"].as_array().unwrap();
        assert_eq!(executions.len(), 2);
        for execution in executions {
            assert_eq!(execution["connectionName"], "bound connection");
            assert_eq!(execution["modelName"], "Frozen model");
            assert_eq!(execution["status"], "Known");
            assert_eq!(execution["total"], "0");
            assert!(execution.get("agentId").is_none());
            assert!(execution.get("purpose").is_none());
            assert!(execution.get("identity").is_none());
        }
        store.close().await;
    }
    #[tokio::test]
    async fn public_accounting_keeps_unknown_blank_after_a_valid_assessment() {
        let (store, signal, clock) = assessed_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.id = uuid::Uuid::new_v4().to_string();
        agent.revision = 0;
        store.save_agent(agent.clone()).await.unwrap();
        finish_registered_fixture(
            &store,
            &agent.id,
            &signal,
            &clock,
            Some(r#"{"staminaLevel":3,"reason":"PRIVATE_REASON"}"#),
            None,
        )
        .await;
        let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        let unknown = view["accountingExecutions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["status"] == "Unknown")
            .unwrap();
        assert_eq!(unknown["total"], serde_json::Value::Null);
        assert_eq!(unknown["input"], serde_json::Value::Null);
        assert_eq!(unknown["output"], serde_json::Value::Null);
        assert!(unknown.get("held").is_none());
        let resident = view["residents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == agent.id)
            .unwrap();
        assert_eq!(resident["assessmentState"], "Assessed");
        assert_eq!(resident["canAssess"], false);
        assert_eq!(resident["assessmentExecutionId"], serde_json::Value::Null);
        assert!(!view.to_string().contains("PRIVATE_REASON"));
        let settings = serde_json::to_value(store.player_settings().await.unwrap()).unwrap();
        assert!(settings["worldTokens"].get("held").is_none());
        assert_eq!(settings["worldTokens"]["available"], "5000");
        assert_eq!(settings["worldTokens"]["admissionBlocked"], false);
        store.close().await;
    }
    #[tokio::test]
    async fn decision_drafts_require_a_native_preparation_and_formal_whole_turn_link() {
        use crate::{resource_binding::NativeResourceDraft, resource_ledger::*};
        use mederium_domain::resources::usage::{
            BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound,
        };
        let (store, signal, clock) = assessed_fixture().await;
        let turn = "44444444-4444-4444-8444-444444444444";
        let prep = store.prepare_turn(turn).await.unwrap();
        assert!(store
            .prepare_decision_drafts(&prep, signal.permit())
            .await
            .is_err());
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let drafts: Vec<NativeResourceDraft> = store
            .prepare_decision_drafts(&prep, signal.permit())
            .await
            .unwrap();
        assert_eq!(drafts.len(), 1);
        let draft = &drafts[0];
        assert_eq!(draft.identity().facts().memory_revision, Some(0));
        assert_eq!(
            draft.payload().version(),
            crate::resource_decision_contract::DECISION_VERSION
        );
        let body = String::from_utf8_lossy(draft.payload().generation_body());
        assert!(body.contains("public place") && body.contains("own SOUL"));
        assert!(!body.contains("staminaLevel") && !body.contains("100000"));
        draft.validate_source(&store).await.unwrap();
        // Source/count readiness alone cannot grant generation before the cohort.
        assert!(draft.validate_dispatch_source(&store).await.is_err());
        let req = PreparedResourceRequest::from_native_snapshot(
            draft.generation_id(),
            Some(AGENT),
            Some(turn),
            TokenPurpose::Decision,
            ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            draft.identity().clone(),
        )
        .unwrap();
        assert!(store
            .begin_turn(prep, vec![req], &clock, 1000)
            .await
            .is_err());
        let prep = store.prepare_turn(turn).await.unwrap();
        let count = store
            .resources()
            .prepare_metadata_count(
                "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_metadata_count(&count, draft.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_metadata_headers(&claim, 200)
            .await
            .unwrap();
        let evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":37}"#,
        )
        .unwrap();
        let counted = store
            .resources()
            .complete_metadata_count(&claim, &evidence)
            .await
            .unwrap();
        let req = draft.turn_request(counted).unwrap();
        let active = store
            .begin_turn(prep, vec![req], &clock, 1000)
            .await
            .unwrap();
        let mut active = match active {
            crate::generation2::TurnStart::Active(active) => active,
            _ => panic!("expected active"),
        };
        draft.validate_dispatch_source(&store).await.unwrap();
        let archive_scope: (String, String) = sqlx::query_as(
            "SELECT json_extract(snapshot,'$.worldId'), json_extract(snapshot,'$.placeId')
             FROM simulation_turns WHERE id=?",
        )
        .bind(turn)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        let catalog = store.catalog().await.unwrap();
        assert_eq!(
            archive_scope,
            (catalog.world.unwrap().id, catalog.place.unwrap().id)
        );
        assert!(store
            .prepare_utterance_drafts(&active, signal.permit())
            .await
            .is_err());
        let reserved = &active.requests()[0];
        store
            .resources()
            .record_send_intent(reserved, &clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(reserved, draft.identity(), &clock, 1000)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        let usage = ResourceUsage::Normalized(
            NormalizedUsage::resolve(
                Report::Valid(ReportedUsage::new(Some(37), Some(3), None, None, Some(40)).unwrap()),
                None,
                None,
            )
            .unwrap(),
        );
        store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: ResultFact::Valid,
                    usage,
                },
            )
            .await
            .unwrap();
        store
            .resources()
            .settle_world(draft.generation_id())
            .await
            .unwrap();
        store
            .resources()
            .settle_energy(draft.generation_id())
            .await
            .unwrap();
        let energy = store
            .resources()
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        let decision = mederium_engine::resource_turn::Decision::new(
            true,
            100,
            "休む".into(),
            mederium_domain::resources::activity::ActivityUpdate::Set(
                mederium_domain::resources::activity::Activity::new(
                    "椅子で休む".into(),
                    mederium_domain::resources::activity::ActivityKind::Rest,
                )
                .unwrap(),
            ),
        )
        .unwrap();
        active
            .machine_mut()
            .record_decision(AGENT, Ok(decision), energy, true)
            .unwrap();
        let utterances = store
            .prepare_utterance_drafts(&active, signal.permit())
            .await
            .unwrap();
        assert_eq!(utterances.len(), 1);
        let utterance = &utterances[0];
        let body = String::from_utf8_lossy(utterance.payload().generation_body());
        assert!(body.contains("椅子で休む"));
        let input: serde_json::Value =
            serde_json::from_slice(utterance.payload().generation_body()).unwrap();
        let encoded = input.to_string();
        assert!(!encoded.contains("activityKind") && !encoded.contains("100000"));
        assert!(utterance.validate_dispatch_source(&store).await.is_err());
        let count = store
            .resources()
            .prepare_metadata_count(
                "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
                utterance.generation_id(),
                utterance.payload(),
                utterance.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_metadata_count(&count, utterance.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_metadata_headers(&claim, 200)
            .await
            .unwrap();
        let counted = store
            .resources()
            .complete_metadata_count(&claim, &evidence)
            .await
            .unwrap();
        let request = utterance.turn_request(counted).unwrap();
        active.machine_mut().arbitrate(0).unwrap();
        store
            .reserve_turn_utterance(&active, request, &clock, 1000)
            .await
            .unwrap();
        utterance.validate_dispatch_source(&store).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(draft.validate_dispatch_source(&store).await.is_err());
        store.close().await;
    }
    #[tokio::test]
    async fn configured_residents_define_the_decision_set_and_missing_settings_are_never_free_recovery(
    ) {
        use mederium_domain::Error;
        let (store, signal, clock) = assessed_fixture().await;
        let mut second = store.catalog().await.unwrap().agents.remove(0);
        second.id = "33333333-3333-4333-8333-333333333334".into();
        second.name = "Second".into();
        second.revision = 0;
        store.save_agent(second.clone()).await.unwrap();
        assess_registered_fixture(&store, &second.id, &signal, &clock).await;
        second = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == second.id)
            .unwrap();
        second.model_profile_id = None;
        store.save_agent(second).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let prep = store
            .prepare_turn("44444444-4444-4444-8444-444444444444")
            .await
            .unwrap();
        assert_eq!(prep.contexts().len(), 1);
        assert_eq!(prep.contexts()[0].agent_id, AGENT);
        assert_eq!(
            store
                .prepare_decision_drafts(&prep, signal.permit())
                .await
                .unwrap()
                .len(),
            1
        );
        // A safety hold is not a per-resident energy skip.
        sqlx::query("INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason) VALUES('fixture','Generation',?,'RecoveredUnknown')").bind(CONNECTION).execute(&store.resources().pool).await.unwrap();
        assert!(matches!(
            store
                .prepare_turn("55555555-5555-4555-8555-555555555555")
                .await,
            Err(Error::AccountingReviewRequired)
        ));
        // Missing configuration alone cannot invent a zero-cost normal turn.
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let mut first = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == AGENT)
            .unwrap();
        first.model_profile_id = None;
        store.save_agent(first).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            store
                .prepare_turn("66666666-6666-4666-8666-666666666666")
                .await,
            Err(Error::GateClosed)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM simulation_turns")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        store.close().await;
    }
    #[tokio::test]
    async fn unassigned_resident_inherits_the_app_default_model() {
        let (store, signal, _clock) = assessed_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = None;
        store.save_agent(agent).await.unwrap();
        store
            .save_default_resident_model(Some(PROFILE), 0)
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let prep = store
            .prepare_turn("77777777-7777-4777-8777-777777777777")
            .await
            .unwrap();
        let drafts = store
            .prepare_decision_drafts(&prep, signal.permit())
            .await
            .unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].identity().facts().profile_id, PROFILE);
        store.close().await;
    }

    #[tokio::test]
    async fn explicit_resident_model_ignores_the_app_default() {
        let (store, signal, _clock) = assessed_fixture().await;
        let mut other = store.catalog().await.unwrap().profiles.remove(0);
        other.id = "77777777-7777-4777-8777-777777777777".into();
        other.model_id = "fixture-other-2026-01-01".into();
        other.revision = 0;
        store.save_profile(other.clone()).await.unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaabb",
                TokenModelSetting {
                    profile_id: other.id.clone(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: "Frozen model".into(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "OpenAIExactInputTokens".into(),
                    total_output_confirmed: true,
                    evidence_source: "offline fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        store
            .save_default_resident_model(Some(&other.id), 0)
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let prep = store
            .prepare_turn("88888888-8888-4888-8888-888888888888")
            .await
            .unwrap();
        let drafts = store
            .prepare_decision_drafts(&prep, signal.permit())
            .await
            .unwrap();
        assert_eq!(drafts[0].identity().facts().profile_id, PROFILE);
        store.close().await;
    }

    #[tokio::test]
    async fn unassigned_resident_without_default_has_no_model() {
        let (store, _signal, _clock) = assessed_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = None;
        store.save_agent(agent).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            store
                .prepare_turn("99999999-9999-4999-8999-999999999999")
                .await,
            Err(mederium_domain::Error::GateClosed)
        ));
        store.close().await;
    }

    #[tokio::test]
    async fn default_model_change_does_not_retarget_a_prepared_draft() {
        let (store, signal) = fixture_on(Generation2Store::memory().await.unwrap()).await;
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            "https://api.openai.com/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            None,
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = None;
        store.save_agent(agent).await.unwrap();
        store
            .save_default_resident_model(Some(PROFILE), 0)
            .await
            .unwrap();
        let draft = store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .unwrap();
        assert_eq!(draft.identity().facts().profile_id, PROFILE);
        let mut other = store.catalog().await.unwrap().profiles.remove(0);
        other.id = "88888888-8888-4888-8888-888888888888".into();
        other.model_id = "fixture-other-2026-01-01".into();
        other.revision = 0;
        store.save_profile(other.clone()).await.unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaabc",
                TokenModelSetting {
                    profile_id: other.id.clone(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: "Frozen model".into(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "OpenAIExactInputTokens".into(),
                    total_output_confirmed: true,
                    evidence_source: "offline fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        store
            .save_default_resident_model(Some(&other.id), 1)
            .await
            .unwrap();
        assert!(matches!(
            draft.validate_source(&store).await,
            Err(mederium_domain::Error::StaleBudgetSnapshot)
        ));
        store.close().await;
    }
    #[tokio::test]
    async fn explicit_assignment_to_a_retired_profile_does_not_fall_back_to_the_default() {
        let (store, signal) = fixture_on(Generation2Store::memory().await.unwrap()).await;
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            "https://api.openai.com/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            None,
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), CONNECTION, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaae",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let mut other = store.catalog().await.unwrap().profiles.remove(0);
        other.id = "88888888-8888-4888-8888-888888888888".into();
        other.model_id = "fixture-other-2026-01-01".into();
        other.revision = 0;
        store.save_profile(other.clone()).await.unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaae",
                TokenModelSetting {
                    profile_id: other.id.clone(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: "Frozen model".into(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "OpenAIExactInputTokens".into(),
                    total_output_confirmed: true,
                    evidence_source: "offline fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        store
            .save_default_resident_model(Some(&other.id), 0)
            .await
            .unwrap();
        sqlx::query("INSERT INTO retired_model_profiles(profile_id) VALUES(?)")
            .bind(PROFILE)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let agent = store.catalog().await.unwrap().agents.remove(0);
        assert_eq!(agent.model_profile_id.as_deref(), Some(PROFILE));
        assert_eq!(
            store
                .player_settings()
                .await
                .unwrap()
                .default_resident_model_profile_id
                .as_deref(),
            Some(other.id.as_str())
        );
        let result = store
            .prepare_stamina_draft(AGENT, signal.permit())
            .await
            .map_err(|error| format!("{error:?}"));
        assert_eq!(result.err().as_deref(), Some("ModelContractChanged"));
        store.close().await;
    }
    #[tokio::test]
    async fn preparation_reports_the_inherited_default_for_an_unassigned_resident() {
        let (store, _signal, _clock) = assessed_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = None;
        store.save_agent(agent).await.unwrap();
        let model_missing = |snapshot: serde_json::Value| {
            snapshot["setupResidents"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["agentId"] == AGENT && row["status"] == "ResidentModelMissing")
        };
        let before = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        assert!(model_missing(before));
        store
            .save_default_resident_model(Some(PROFILE), 0)
            .await
            .unwrap();
        let after = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        assert!(!model_missing(after));
        store.close().await;
    }
}
