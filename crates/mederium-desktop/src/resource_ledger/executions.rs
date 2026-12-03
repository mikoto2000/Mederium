//! Token-resource admission only. These native Rust objects are not renderer DTOs
//! or HTTP/credential/route permits. C3 composes authoritative native facts and
//! the existing network safety permits; no real transport is called here.
use super::*;
use mederium_domain::{
    configuration::AgentId,
    resources::{
        usage::{BoundEvidence, ReservationBound},
        world::{Admission, Block, TokenBudget},
    },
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
}
impl RequestIdentity {
    pub fn from_native_facts(facts: NativeRequestFacts) -> Result<Self, Error> {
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
            || [
                facts.connection_revision,
                facts.profile_revision,
                facts.contract_revision,
            ]
            .into_iter()
            .any(|n| n <= 0)
            || facts.route_revision < 0
            || facts.credential_revision.is_some_and(|n| n <= 0)
            || facts.agent_revision.is_some_and(|n| n <= 0)
            || facts.memory_revision.is_some_and(|n| n < 0)
            || !hash(&facts.payload_sha256)
            || !hash(&facts.safety_sha256)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self { facts })
    }
    pub(super) fn encode(&self) -> Result<String, Error> {
        serde_json::to_string(&self.facts).map_err(|_| Error::Storage)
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
    ConnectionTest,
}
impl TokenPurpose {
    pub(crate) fn value(self) -> &'static str {
        match self {
            Self::Decision => "Decision",
            Self::Utterance => "Utterance",
            Self::Summary => "Summary",
            Self::Stamina => "Stamina",
            Self::ConnectionTest => "ConnectionTest",
        }
    }
    pub(super) fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "Decision" => Ok(Self::Decision),
            "Utterance" => Ok(Self::Utterance),
            "Summary" => Ok(Self::Summary),
            "Stamina" => Ok(Self::Stamina),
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
        match self.bound {
            Some(bound) => energy.admission(bound.total()),
            None if energy.raw() > 0 => Ok(EnergyAdmission::Ready),
            None => Ok(EnergyAdmission::Insufficient),
        }
    }

    pub(crate) fn energy_threshold(&self) -> i64 {
        self.bound.map_or(1, |bound| bound.total())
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
            || (purpose == TokenPurpose::Stamina && turn.is_some())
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
}
impl ResourceDispatchClaim {
    pub(super) fn from_recorded_claim(id: &str, ledger: &ResourceLedger) -> Self {
        Self {
            id: id.into(),
            ledger_id: ledger.instance_id,
        }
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
    let old_holds:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM world_token_periods p JOIN world_token_settings s ON s.world_id=p.world_id WHERE p.world_id=? AND p.id!=s.current_period AND p.held>0)").bind(world).fetch_one(&mut **tx).await.map_err(storage)?;
    if old_holds {
        return Err(Error::AccountingReviewRequired);
    }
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
    let row=sqlx::query("SELECT e.world_id,e.period_id,e.configuration_revision,e.identity,s.revision,s.current_period FROM resource_executions e JOIN world_token_settings s ON s.world_id=e.world_id WHERE e.id=?")
        .bind(&reserved.id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    if row.get::<String, _>("world_id") != reserved.world
        || row.get::<Option<String>, _>("period_id").as_deref() != Some(&reserved.period)
        || row.get::<Option<i64>, _>("configuration_revision") != Some(reserved.revision)
        || row.get::<i64, _>("revision") != reserved.revision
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
        WorldId::parse(world)?;
        if requests.is_empty() || expected_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut ids = BTreeSet::new();
        if requests.iter().any(|r| !ids.insert(&r.id)) {
            return Err(Error::AlreadySent);
        }
        let row=sqlx::query("SELECT s.revision,s.mode,s.cycle,s.capacity,s.current_period,p.capacity AS period_capacity,p.consumed,p.held,p.revision AS period_revision,p.starts_ms,p.ends_ms FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?")
            .bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        if row.get::<i64, _>("revision") != expected_revision {
            return Err(Error::StaleBudgetSnapshot);
        }
        let period: String = row.get("current_period");
        if utc_ms < row.get::<i64, _>("starts_ms")
            || row
                .get::<Option<i64>, _>("ends_ms")
                .is_some_and(|end| utc_ms >= end)
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let capacity: Option<i64> = row.get("capacity");
        if capacity != row.get::<Option<i64>, _>("period_capacity") {
            return Err(Error::InvariantViolation);
        }
        let consumed: i64 = row.get("consumed");
        let held: i64 = row.get("held");
        let aggregate: i64 = sqlx::query_scalar(
            "SELECT COALESCE(sum(held),0) FROM resource_world_holds WHERE period_id=?",
        )
        .bind(&period)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if aggregate != held {
            return Err(Error::InvariantViolation);
        }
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
        if capacity.is_some_and(|cap| consumed >= cap) {
            return Err(Error::BudgetInsufficient);
        }
        let counted: Vec<_> = requests
            .iter()
            .filter_map(|request| {
                request
                    .bound
                    .filter(|_| request.identity.facts().count_towards_world_budget)
            })
            .collect();
        let hold = if counted.is_empty() {
            0
        } else {
            let policy = match (row.get::<String, _>("mode").as_str(), capacity) {
                ("Capped", Some(capacity)) => {
                    Policy::capped(capacity, cycle_value(&row.get::<String, _>("cycle"))?)?
                }
                ("Uncapped", None) => Policy::Uncapped,
                _ => return Err(Error::InvariantViolation),
            };
            match TokenBudget::new(policy, consumed, held)?.admit(&counted, false)? {
                Admission::Ready { hold } => hold,
                Admission::Blocked(Block::Insufficient) => return Err(Error::BudgetInsufficient),
                Admission::Blocked(_) => return Err(Error::GateClosed),
            }
        };
        let cohort = uuid::Uuid::new_v4().to_string();
        let mut reserved = vec![];
        for request in requests {
            let world_hold = request
                .bound
                .filter(|_| request.identity.facts().count_towards_world_budget)
                .map_or(0, |bound| bound.total());
            sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,?,'World',?,?,?,?,?,?,?,?,?,?)")
                .bind(&request.id).bind(&cohort).bind(world).bind(&period).bind(&request.agent).bind(&request.turn).bind(request.purpose.value()).bind(expected_revision).bind(request.identity.encode()?).bind(request.bound.map(|b| b.input_upper())).bind(request.bound.map(|b| b.max_total_output())).bind(request.bound.map(|b| b.total())).bind(request.bound.map(|b| evidence_name(b.evidence()))).bind(utc_ms).execute(&mut **tx).await.map_err(storage)?;
            if !request.is_postpaid() {
                sqlx::query("INSERT INTO resource_world_holds(execution_id,world_id,period_id,held,accounted,revision) VALUES(?,?,?,?,0,1)").bind(&request.id).bind(world).bind(&period).bind(world_hold).execute(&mut **tx).await.map_err(storage)?;
            }
            sqlx::query(
                "INSERT INTO resource_required_accounts(execution_id,account) VALUES(?,'World')",
            )
            .bind(&request.id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
            super::energy::reserve_in(tx, world, &request).await?;
            reserved.push(ReservedResourceRequest {
                ledger_id: self.instance_id,
                id: request.id,
                world: world.into(),
                period: period.clone(),
                revision: expected_revision,
                identity: request.identity,
                postpaid: request.bound.is_none(),
            });
        }
        // Recovery uses this revision to distinguish its own execution
        // registrations from external ledger changes.
        let revision: i64 = row.get("period_revision");
        sqlx::query("UPDATE world_token_periods SET held=?,revision=? WHERE id=?")
            .bind(held.checked_add(hold).ok_or(Error::Overflow)?)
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
                "SELECT x.purpose='Stamina' OR EXISTS(SELECT 1 FROM resident_energy e
                  WHERE e.agent_id=x.agent_id AND e.raw>e.held)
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
        // Test the committed period usage in the same writer transaction as
        // the one-time claim. A prepared request can wait while usage changes.
        let (consumed, capacity): (i64, Option<i64>) = sqlx::query_as(
            "SELECT consumed,capacity FROM world_token_periods WHERE id=? AND world_id=?",
        )
        .bind(&reserved.period)
        .bind(&reserved.world)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if capacity.is_some_and(|cap| consumed >= cap) {
            return Err(Error::BudgetInsufficient);
        }
        sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms,world_usage_before,world_cap_before) VALUES(?,?,?,?)")
            .bind(&reserved.id)
            .bind(utc_ms)
            .bind(consumed)
            .bind(capacity)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ResourceDispatchClaim {
            id: reserved.id.clone(),
            ledger_id: self.instance_id,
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
            Ok(EnergyAdmission::Insufficient)
        );
    }
}
