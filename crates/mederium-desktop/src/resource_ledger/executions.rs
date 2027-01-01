//! Token-resource admission only. These native Rust objects are not renderer DTOs
//! or HTTP/credential/route permits. C3 composes authoritative native facts and
//! the existing network safety permits; no real transport is called here.
use super::*;
use mederium_domain::{
    configuration::AgentId,
    resources::usage::{BoundEvidence, ReservationBound},
};
use sqlx::{Sqlite, Transaction};
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativeRequestFacts {
    pub connection_id: String,
    pub connection_name: String,
    pub profile_id: String,
    pub model_id: String,
    pub model_name: String,
    pub connection_revision: i64,
    pub profile_revision: i64,
    #[serde(
        default = "crate::catalog::count_towards_world_budget_by_default",
        skip_serializing_if = "crate::catalog::is_true"
    )]
    pub count_towards_world_budget: bool,
    pub contract_revision: i64,
    pub route_revision: i64,
    pub credential_revision: Option<i64>,
    pub agent_revision: Option<i64>,
    pub memory_revision: Option<i64>,
    pub prompt_version: String,
    pub payload_sha256: String,
    pub safety_sha256: String,
}
#[derive(Clone, PartialEq, Eq)]
pub struct RequestIdentity {
    facts: NativeRequestFacts,
    format_check: bool,
}
impl RequestIdentity {
    pub fn from_native_facts(facts: NativeRequestFacts) -> Result<Self, Error> {
        if facts.contract_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        Self::validate(facts, false)
    }

    pub(crate) fn for_format_check(facts: NativeRequestFacts) -> Result<Self, Error> {
        if facts.contract_revision != 0
            || facts.prompt_version != crate::resource_payload::COMPATIBLE_PROBE_VERSION
            || facts.agent_revision.is_some()
            || facts.memory_revision.is_some()
        {
            return Err(Error::InvalidInput);
        }
        Self::validate(facts, true)
    }

    fn validate(facts: NativeRequestFacts, format_check: bool) -> Result<Self, Error> {
        uuid(&facts.connection_id)?;
        uuid(&facts.profile_id)?;
        let bounded_text = |s: &str, limit: usize| {
            !s.trim().is_empty()
                && s.trim() == s
                && s.chars().count() <= limit
                && !s.chars().any(char::is_control)
        };
        let hash = |s: &str| {
            s.len() == 64
                && s.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        };
        if !bounded_text(&facts.connection_name, 100)
            || !bounded_text(&facts.model_id, 500)
            || !bounded_text(&facts.model_name, 500)
            || !bounded_text(&facts.prompt_version, 100)
            || facts.connection_revision <= 0
            || facts.profile_revision <= 0
            || facts.route_revision < 0
            || facts.credential_revision.is_some_and(|n| n <= 0)
            || facts.agent_revision.is_some_and(|n| n <= 0)
            || facts.memory_revision.is_some_and(|n| n < 0)
            || !hash(&facts.payload_sha256)
            || !hash(&facts.safety_sha256)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            facts,
            format_check,
        })
    }
    pub(crate) fn is_format_check(&self) -> bool {
        self.format_check
    }
    pub(super) fn encode(&self) -> Result<String, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct FormatFacts<'a> {
            #[serde(flatten)]
            facts: &'a NativeRequestFacts,
            format_check_policy: &'static str,
        }
        if self.format_check {
            serde_json::to_string(&FormatFacts {
                facts: &self.facts,
                format_check_policy: crate::resource_probe::FORMAT_CHECK_VERSION,
            })
        } else {
            serde_json::to_string(&self.facts)
        }
        .map_err(|_| Error::Storage)
    }
    pub(crate) fn facts(&self) -> &NativeRequestFacts {
        &self.facts
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TokenPurpose {
    Decision,
    Utterance,
    Summary,
    Stamina,
    MemoryTraits,
    ConnectionTest,
}
impl TokenPurpose {
    pub(crate) fn value(self) -> &'static str {
        match self {
            Self::Decision => "Decision",
            Self::Utterance => "Utterance",
            Self::Summary => "Summary",
            Self::Stamina => "Stamina",
            Self::MemoryTraits => "MemoryTraits",
            Self::ConnectionTest => "ConnectionTest",
        }
    }
    pub(super) fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "Decision" => Ok(Self::Decision),
            "Utterance" => Ok(Self::Utterance),
            "Summary" => Ok(Self::Summary),
            "Stamina" => Ok(Self::Stamina),
            "MemoryTraits" => Ok(Self::MemoryTraits),
            _ => Err(Error::Storage),
        }
    }
}
pub struct PreparedResourceRequest {
    pub(super) id: String,
    pub(super) agent: Option<String>,
    pub(super) turn: Option<String>,
    pub(super) purpose: TokenPurpose,
    pub(super) bound: Option<ReservationBound>,
    pub(super) identity: RequestIdentity,
}

impl PreparedResourceRequest {
    pub(crate) fn execution_id(&self) -> &str {
        &self.id
    }
    pub(crate) fn agent_id(&self) -> Option<&str> {
        self.agent.as_deref()
    }
    pub(crate) fn turn_id(&self) -> Option<&str> {
        self.turn.as_deref()
    }
    pub(crate) fn purpose(&self) -> TokenPurpose {
        self.purpose
    }
    pub(crate) fn bound(&self) -> Result<ReservationBound, Error> {
        self.bound.ok_or(Error::GateClosed)
    }
    pub(crate) fn identity(&self) -> &RequestIdentity {
        &self.identity
    }
    /// Supplied only by native preparation. No Deserialize/IPC constructor is
    /// provided. A resource reservation never establishes model/route authority.
    pub fn from_native_snapshot(
        id: &str,
        agent: Option<&str>,
        turn: Option<&str>,
        purpose: TokenPurpose,
        bound: ReservationBound,
        identity: RequestIdentity,
    ) -> Result<Self, Error> {
        Self::prepare(id, agent, turn, purpose, Some(bound), identity)
    }

    pub(crate) fn postpaid(
        id: &str,
        agent: &str,
        turn: Option<&str>,
        purpose: TokenPurpose,
        identity: RequestIdentity,
    ) -> Result<Self, Error> {
        Self::prepare(id, Some(agent), turn, purpose, None, identity)
    }

    pub(crate) fn is_postpaid(&self) -> bool {
        self.bound.is_none()
    }

    pub(crate) fn energy_admission(
        &self,
        energy: mederium_domain::resources::energy::Energy,
    ) -> Result<mederium_domain::resources::energy::EnergyAdmission, Error> {
        use mederium_domain::resources::energy::EnergyAdmission;
        Ok(
            if self.purpose != TokenPurpose::Utterance || energy.raw() > 0 {
                EnergyAdmission::Ready
            } else {
                EnergyAdmission::Insufficient
            },
        )
    }

    pub(crate) fn energy_threshold(&self) -> i64 {
        1
    }

    fn prepare(
        id: &str,
        agent: Option<&str>,
        turn: Option<&str>,
        purpose: TokenPurpose,
        bound: Option<ReservationBound>,
        identity: RequestIdentity,
    ) -> Result<Self, Error> {
        uuid(id)?;
        if let Some(agent) = agent {
            AgentId::parse(agent)?;
        }
        if let Some(turn) = turn {
            uuid(turn)?;
        }
        if purpose == TokenPurpose::ConnectionTest {
            return Err(Error::GateClosed);
        }
        if agent.is_none()
            || (matches!(purpose, TokenPurpose::Decision | TokenPurpose::Utterance)
                && turn.is_none())
            || (matches!(purpose, TokenPurpose::Stamina | TokenPurpose::MemoryTraits)
                && turn.is_some())
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            id: id.into(),
            agent: agent.map(str::to_owned),
            turn: turn.map(str::to_owned),
            purpose,
            bound,
            identity,
        })
    }
}
/// Kept by the native actor; not reconstructable from a persisted execution.
pub struct ReservedResourceRequest {
    ledger_id: uuid::Uuid,
    id: String,
    world: String,
    period: String,
    revision: i64,
    identity: RequestIdentity,
    pub(crate) postpaid: bool,
    pub(crate) turn_retry: bool,
}
impl ReservedResourceRequest {
    pub(super) fn check_owner(&self, ledger: &ResourceLedger) -> Result<(), Error> {
        if self.ledger_id == ledger.instance_id {
            Ok(())
        } else {
            Err(Error::GateClosed)
        }
    }
    pub(super) fn identity(&self) -> &RequestIdentity {
        &self.identity
    }

    pub fn execution_id(&self) -> &str {
        &self.id
    }
}
/// One resource claim, not a network permit. No Clone/Serialize/Debug.
pub struct ResourceDispatchClaim {
    id: String,
    ledger_id: uuid::Uuid,
    stamina_empty_soul: Option<bool>,
}
impl ResourceDispatchClaim {
    pub(super) fn from_recorded_claim(id: &str, ledger: &ResourceLedger) -> Self {
        Self {
            id: id.into(),
            ledger_id: ledger.instance_id,
            stamina_empty_soul: None,
        }
    }
    pub(super) fn stamina_empty_soul(&self) -> Option<bool> {
        self.stamina_empty_soul
    }
    pub fn execution_id(&self) -> &str {
        &self.id
    }
    pub(super) fn check_owner(&self, ledger: &ResourceLedger) -> Result<(), Error> {
        if self.ledger_id == ledger.instance_id {
            Ok(())
        } else {
            Err(Error::GateClosed)
        }
    }
}
pub struct ResourceExecutionView {
    pub execution_id: String,
    pub world_id: String,
    pub period_id: Option<String>,
    pub reservation_total: Option<i64>,
    pub has_send_intent: bool,
    pub has_dispatch_claim: bool,
}
pub(super) fn evidence_name(evidence: BoundEvidence) -> &'static str {
    match evidence {
        BoundEvidence::VerifiedEnvelope => "VerifiedEnvelope",
        BoundEvidence::ExactTokenizer => "ExactTokenizer",
        BoundEvidence::VerifiedRemoteCount => "VerifiedRemoteCount",
    }
}
pub(super) async fn world_guard_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    admission: bool,
) -> Result<(), Error> {
    super::outcomes::check_guard_in(tx, world, admission).await?;
    Ok(())
}
pub(super) async fn check_reserved_in(
    tx: &mut Transaction<'_, Sqlite>,
    reserved: &ReservedResourceRequest,
    ledger_id: uuid::Uuid,
    session: &ResourceClockSession,
) -> Result<(), Error> {
    if reserved.ledger_id != ledger_id {
        return Err(Error::GateClosed);
    }
    // Issue #340: the world budget and its settings revision no longer gate or
    // invalidate a send. The execution still has to belong to this world, period
    // and identity, and the period must remain current for attribution.
    let row=sqlx::query("SELECT e.world_id,e.period_id,e.configuration_revision,e.identity,s.current_period FROM resource_executions e JOIN world_token_settings s ON s.world_id=e.world_id WHERE e.id=?")
        .bind(&reserved.id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    if row.get::<String, _>("world_id") != reserved.world
        || row.get::<Option<String>, _>("period_id").as_deref() != Some(&reserved.period)
        || row.get::<Option<i64>, _>("configuration_revision") != Some(reserved.revision)
        || row.get::<String, _>("current_period") != reserved.period
        || row.get::<String, _>("identity") != reserved.identity.encode()?
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    let cancelled: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)",
    )
    .bind(&reserved.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if cancelled {
        return Err(Error::AlreadySent);
    }
    // A generic token reservation cannot authorize a fresh stamina evaluation.
    // The once-only resident transition and its attempt must be committed in
    // the same transaction as the world reservation before any send intent.
    let stamina: bool =
        sqlx::query_scalar("SELECT purpose='Stamina' FROM resource_executions WHERE id=?")
            .bind(&reserved.id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if stamina {
        let active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM stamina_attempts a JOIN resource_residents r ON r.agent_id=a.agent_id WHERE a.execution_id=? AND r.state='Evaluating' AND r.active_execution=a.execution_id AND r.revision=a.resident_revision AND NOT EXISTS(SELECT 1 FROM stamina_completions c WHERE c.execution_id=a.execution_id))")
            .bind(&reserved.id).fetch_one(&mut **tx).await.map_err(storage)?;
        if !active {
            return Err(Error::GateClosed);
        }
    }
    if reserved.postpaid {
        super::memory_scope::check_dispatch_in(tx, &reserved.id, session).await?;
        return super::stamina_scope::check_postpaid_dispatch_in(tx, &reserved.id, session).await;
    }
    world_guard_in(tx, &reserved.world, false).await
}
impl ResourceLedger {
    pub async fn reserve_cohort(
        &self,
        world: &str,
        expected_revision: i64,
        requests: Vec<PreparedResourceRequest>,
        session: &ResourceClockSession,
        utc_ms: i64,
    ) -> Result<Vec<ReservedResourceRequest>, Error> {
        session.check_owner(self)?;
        crate::profile::measure(
            crate::profile::Operation::BudgetReserve,
            crate::profile::Ids::default(),
            self.reserve_cohort_inner(world, expected_revision, requests, session, utc_ms),
        )
        .await
    }
    async fn reserve_cohort_inner(
        &self,
        world: &str,
        expected_revision: i64,
        requests: Vec<PreparedResourceRequest>,
        session: &ResourceClockSession,
        utc_ms: i64,
    ) -> Result<Vec<ReservedResourceRequest>, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc_ms).await?;
        world_guard_in(&mut tx, world, true).await?;
        let reserved = self
            .reserve_world_in(&mut tx, world, expected_revision, requests, utc_ms)
            .await?;
        tx.commit().await.map_err(storage)?;
        Ok(reserved)
    }
    /// Issue #340: make sure a world has a usage-attribution period without
    /// requiring a budget configuration. Returns the period id.
    pub(crate) async fn ensure_world_period(
        &self,
        world: &str,
        utc_ms: i64,
    ) -> Result<String, Error> {
        WorldId::parse(world)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::ensure_world_period_in(&mut tx, world, utc_ms).await?;
        let period: String =
            sqlx::query_scalar("SELECT current_period FROM world_token_settings WHERE world_id=?")
                .bind(world)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(period)
    }
    /// Issue #340: usage records still need a world period for attribution. A
    /// world with no explicit budget settings receives one uncapped manual
    /// period at first use; an existing configuration keeps its current period.
    pub(crate) async fn ensure_world_period_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        utc_ms: i64,
    ) -> Result<(), Error> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM world_token_settings WHERE world_id=?)",
        )
        .bind(world)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if exists {
            return Ok(());
        }
        if utc_ms < 0 {
            return Err(Error::InvalidInput);
        }
        let period_id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period) VALUES(?,1,'Uncapped',NULL,'Manual','UTC',0,20,?)")
            .bind(world)
            .bind(&period_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,?,NULL,'Manual','UTC',NULL,0,0,1)")
            .bind(&period_id)
            .bind(world)
            .bind(utc_ms)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(())
    }
    /// Internal account mutation after a caller has checked its native clock and
    /// either the ordinary guard or one specific, finite recovery approval.
    pub(super) async fn reserve_world_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        world: &str,
        expected_revision: i64,
        requests: Vec<PreparedResourceRequest>,
        utc_ms: i64,
    ) -> Result<Vec<ReservedResourceRequest>, Error> {
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-reserve");
        WorldId::parse(world)?;
        if requests.is_empty() || expected_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut ids = BTreeSet::new();
        if requests.iter().any(|r| !ids.insert(&r.id)) {
            return Err(Error::AlreadySent);
        }
        // Issue #340: observation no longer requires a world budget period to be
        // configured. Usage still attributes to a period for history, so a world
        // without settings gets the same manual, uncapped period as before, once.
        Self::ensure_world_period_in(tx, world, utc_ms).await?;
        let row=sqlx::query("SELECT s.revision,s.capacity,s.current_period,p.capacity AS period_capacity,p.consumed,p.revision AS period_revision,p.starts_ms,p.ends_ms FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?")
            .bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        let period: String = row.get("current_period");
        let capacity: Option<i64> = row.get("capacity");
        if capacity != row.get::<Option<i64>, _>("period_capacity") {
            return Err(Error::InvariantViolation);
        }
        // Issue #340: the stored period bounds no longer reject a request; the
        // only remaining time check is that the attributed period is current.
        for request in &requests {
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id=? UNION ALL SELECT 1 FROM resource_metadata_counts WHERE id=?)")
                    .bind(&request.id)
                    .bind(&request.id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
            if exists {
                return Err(Error::AlreadySent);
            }
        }
        // Issue #340: a spent cap no longer blocks a new request.
        let cohort = uuid::Uuid::new_v4().to_string();
        let mut reserved = vec![];
        for request in requests {
            #[cfg(all(test, feature = "experiment-dev", windows))]
            crate::experiment::ir06::hit("g2-execution");
            sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,?,'World',?,?,?,?,?,?,?,?,?,?)")
                .bind(&request.id).bind(&cohort).bind(world).bind(&period).bind(&request.agent).bind(&request.turn).bind(request.purpose.value()).bind(expected_revision).bind(request.identity.encode()?).bind(request.bound.map(|b| b.input_upper())).bind(request.bound.map(|b| b.max_total_output())).bind(request.bound.map(|b| b.total())).bind(request.bound.map(|b| evidence_name(b.evidence()))).bind(utc_ms).execute(&mut **tx).await.map_err(storage)?;
            sqlx::query(
                "INSERT INTO resource_required_accounts(execution_id,account) VALUES(?,'World')",
            )
            .bind(&request.id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
            super::energy::check_resident_in(tx, world, &request).await?;
            reserved.push(ReservedResourceRequest {
                ledger_id: self.instance_id,
                id: request.id,
                world: world.into(),
                period: period.clone(),
                revision: expected_revision,
                identity: request.identity,
                postpaid: request.bound.is_none(),
                turn_retry: false,
            });
        }
        // Recovery uses this revision to distinguish its own execution
        // registrations from external ledger changes.
        let revision: i64 = row.get("period_revision");
        sqlx::query("UPDATE world_token_periods SET revision=? WHERE id=?")
            .bind(revision.checked_add(1).ok_or(Error::Overflow)?)
            .bind(&period)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(reserved)
    }
    pub async fn record_send_intent(
        &self,
        reserved: &ReservedResourceRequest,
        session: &ResourceClockSession,
        utc_ms: i64,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc_ms).await?;
        check_reserved_in(&mut tx, reserved, self.instance_id, session).await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_send_intents WHERE execution_id=?)",
        )
        .bind(&reserved.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-intent");
        sqlx::query("INSERT INTO resource_send_intents(execution_id,recorded_ms) VALUES(?,?)")
            .bind(&reserved.id)
            .bind(utc_ms)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn claim_dispatch(
        &self,
        reserved: &ReservedResourceRequest,
        current_identity: &RequestIdentity,
        session: &ResourceClockSession,
        utc_ms: i64,
    ) -> Result<ResourceDispatchClaim, Error> {
        self.claim_dispatch_checked(reserved, current_identity, session, utc_ms, None)
            .await
    }

    pub(crate) async fn claim_dispatch_checked(
        &self,
        reserved: &ReservedResourceRequest,
        current_identity: &RequestIdentity,
        session: &ResourceClockSession,
        utc_ms: i64,
        retry: Option<(
            &crate::generation2::Generation2Store,
            &crate::resource_binding::NativeResourceDraft,
        )>,
    ) -> Result<ResourceDispatchClaim, Error> {
        self.claim_dispatch_for_source(reserved, current_identity, session, utc_ms, retry, false)
            .await
    }

    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn claim_evaluation_dispatch(
        &self,
        reserved: &ReservedResourceRequest,
        session: &ResourceClockSession,
        utc_ms: i64,
        store: &crate::generation2::Generation2Store,
        draft: &crate::resource_binding::NativeResourceDraft,
    ) -> Result<ResourceDispatchClaim, Error> {
        self.claim_dispatch_for_source(
            reserved,
            draft.identity(),
            session,
            utc_ms,
            Some((store, draft)),
            true,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn claim_dispatch_for_source(
        &self,
        reserved: &ReservedResourceRequest,
        current_identity: &RequestIdentity,
        session: &ResourceClockSession,
        utc_ms: i64,
        source: Option<(
            &crate::generation2::Generation2Store,
            &crate::resource_binding::NativeResourceDraft,
        )>,
        evaluation: bool,
    ) -> Result<ResourceDispatchClaim, Error> {
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-claim");
        session.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let claimed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_dispatch_claims WHERE execution_id=?)",
        )
        .bind(&reserved.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if claimed {
            return Err(Error::AlreadySent);
        }
        super::clock::check_clock_in(&mut tx, session, utc_ms).await?;
        check_reserved_in(&mut tx, reserved, self.instance_id, session).await?;
        if current_identity != &reserved.identity {
            return Err(Error::StaleBudgetSnapshot);
        }
        let retry_id = source.and_then(|(_, draft)| draft.turn_retry_id());
        if reserved.turn_retry != (retry_id == Some(reserved.execution_id()))
            || (!evaluation && reserved.turn_retry != source.is_some())
        {
            return Err(Error::GateClosed);
        }
        if let Some((store, draft)) = source {
            if draft.generation_id() != reserved.execution_id() {
                return Err(Error::GateClosed);
            }
            draft.validate_dispatch_source_in(store, &mut tx).await?;
            Self::postpaid_guard_in(&mut tx, &reserved.world).await?;
            #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
            if evaluation {
                crate::local_evaluation::selected::intake::verify_claim_in(
                    &mut tx,
                    reserved.execution_id(),
                )
                .await?;
            }
        }
        let intent: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_send_intents WHERE execution_id=?)",
        )
        .bind(&reserved.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !intent {
            return Err(Error::GateClosed);
        }
        if reserved.postpaid {
            let eligible: bool = sqlx::query_scalar(
                "SELECT x.purpose!='Utterance' OR EXISTS(SELECT 1 FROM resident_energy e
                  WHERE e.agent_id=x.agent_id AND e.raw>0)
                 FROM resource_executions x WHERE x.id=?",
            )
            .bind(&reserved.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if !eligible {
                return Err(Error::GateClosed);
            }
        }
        // Issue #340: the spent world cap no longer blocks the one-time claim.
        // The old usage/cap snapshot columns stay NULL: they were a budget
        // admission record, not a usage fact.
        sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms,world_usage_before,world_cap_before) VALUES(?,?,NULL,NULL)")
            .bind(&reserved.id)
            .bind(utc_ms)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let stamina_empty_soul = sqlx::query_scalar(
            "SELECT empty_soul FROM resource_residents WHERE active_execution=? AND state='Evaluating'",
        ).bind(&reserved.id).fetch_optional(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ResourceDispatchClaim {
            id: reserved.id.clone(),
            ledger_id: self.instance_id,
            stamina_empty_soul,
        })
    }
    pub async fn execution(&self, id: &str) -> Result<Option<ResourceExecutionView>, Error> {
        uuid(id)?;
        let row=sqlx::query("SELECT e.id,e.world_id,e.period_id,e.reservation_total,EXISTS(SELECT 1 FROM resource_send_intents i WHERE i.execution_id=e.id) AS has_intent,EXISTS(SELECT 1 FROM resource_dispatch_claims c WHERE c.execution_id=e.id) AS has_claim FROM resource_executions e WHERE e.id=?").bind(id).fetch_optional(&self.pool).await.map_err(storage)?;
        Ok(row.map(|r| ResourceExecutionView {
            execution_id: r.get("id"),
            world_id: r.get("world_id"),
            period_id: r.get("period_id"),
            reservation_total: r.get("reservation_total"),
            has_send_intent: r.get("has_intent"),
            has_dispatch_claim: r.get("has_claim"),
        }))
    }
}

#[cfg(test)]
mod postpaid_energy_tests {
    use super::*;
    use mederium_domain::resources::energy::{Energy, EnergyAdmission, StaminaLevel};

    #[tokio::test]
    async fn legacy_holds_do_not_block_postpaid_energy_admission() {
        let (store, draft, _, _) = crate::resource_stamina_retry::tests::failed_fixture().await;
        let agent = store.catalog().await.unwrap().agents.remove(0);
        let request = PreparedResourceRequest::postpaid(
            &uuid::Uuid::new_v4().to_string(),
            &agent.id,
            None,
            TokenPurpose::Summary,
            draft.identity().clone(),
        )
        .unwrap();
        let level = StaminaLevel::new(3).unwrap();
        let positive = Energy::restore(level, 1, 40).unwrap();
        assert_eq!(
            request.energy_admission(positive),
            Ok(EnergyAdmission::Ready)
        );
        let exhausted = Energy::restore(level, 0, 40).unwrap();
        assert_eq!(
            request.energy_admission(exhausted),
            Ok(EnergyAdmission::Ready)
        );
    }
}
