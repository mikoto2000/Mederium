//! Native private resource state. No renderer serialization or transport.
use super::*;
use mederium_domain::{
    configuration::AgentId,
    resources::energy::{Energy, StaminaLevel},
};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidentAssessmentState {
    Pending,
    Evaluating,
    Assessed,
}
pub struct ResourceResidentView {
    pub state: ResidentAssessmentState,
    pub revision: i64,
    pub energy: Option<Energy>,
}
/// Prepared only from the native immutable catalog. No renderer constructor,
/// Clone, Debug or serialization; this is not a network safety permit.
pub struct StaminaPreparation {
    world: String,
    world_revision: i64,
    resident_revision: i64,
    soul_sha256: String,
    request: PreparedResourceRequest,
}
impl StaminaPreparation {
    pub fn from_native_snapshot(
        world: &str,
        world_revision: i64,
        resident_revision: i64,
        soul: &str,
        request: PreparedResourceRequest,
    ) -> Result<Self, Error> {
        WorldId::parse(world)?;
        let facts = request.identity.facts();
        if world_revision <= 0
            || resident_revision <= 0
            || request.purpose != TokenPurpose::Stamina
            || facts.prompt_version != crate::stamina_contract::VERSION
            || facts.memory_revision.is_some()
            || facts.agent_revision.is_none()
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            world: world.into(),
            world_revision,
            resident_revision,
            soul_sha256: soul_hash(soul)?,
            request,
        })
    }
}
pub(super) fn soul_hash(soul: &str) -> Result<String, Error> {
    if soul.len() > 64 * 1024 {
        return Err(Error::InvalidInput);
    }
    Ok(format!("{:x}", Sha256::digest(soul.as_bytes())))
}
impl ResourceLedger {
    /// Binds exactly the already approved new execution; this creates no second
    /// reservation and never removes the old Unknown hold or its facts.
    pub async fn attach_stamina_retry(
        &self,
        reserved: ReservedResourceRequest,
        resident_revision: i64,
        soul: &str,
        session: &ResourceClockSession,
        utc_ms: i64,
    ) -> Result<ReservedResourceRequest, Error> {
        session.check_owner(self)?;
        let hash = soul_hash(soul)?;
        if resident_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc_ms).await?;
        super::executions::check_reserved_in(&mut tx, &reserved, self.instance_id, session, false)
            .await?;
        if !super::retry::check_dispatch_in(&mut tx, reserved.execution_id(), session).await? {
            return Err(Error::GateClosed);
        }
        let r=sqlx::query("SELECT e.world_id,e.agent_id FROM resource_executions e JOIN resource_retry_approvals a ON a.execution_id=e.id JOIN resource_retry_reviews q ON q.id=a.review_id JOIN stamina_completions c ON c.execution_id=q.old_execution_id WHERE e.id=? AND e.purpose='Stamina' AND e.turn_id IS NULL AND json_extract(e.identity,'$.promptVersion')='stamina-v1' AND json_extract(e.identity,'$.memoryRevision') IS NULL AND json_extract(e.identity,'$.agentRevision')>0 AND c.successful=0")
            .bind(reserved.execution_id()).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        let agent: String = r.get("agent_id");
        let changed=sqlx::query("UPDATE resource_residents SET state='Evaluating',active_execution=?,revision=revision+1 WHERE agent_id=? AND world_id=? AND soul_sha256=? AND state='Pending' AND revision=?")
            .bind(reserved.execution_id()).bind(&agent).bind(r.get::<String,_>("world_id")).bind(hash).bind(resident_revision).execute(&mut *tx).await.map_err(storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO stamina_attempts VALUES(?,?,?)")
            .bind(reserved.execution_id())
            .bind(agent)
            .bind(resident_revision.checked_add(1).ok_or(Error::Overflow)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(reserved)
    }
    pub async fn begin_stamina(
        &self,
        preparation: StaminaPreparation,
        session: &ResourceClockSession,
        utc_ms: i64,
    ) -> Result<ReservedResourceRequest, Error> {
        session.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc_ms).await?;
        if preparation.request.is_postpaid() {
            let fresh: bool = sqlx::query_scalar(
                "SELECT NOT EXISTS(SELECT 1 FROM stamina_attempts WHERE agent_id=?)",
            )
            .bind(preparation.request.agent_id().ok_or(Error::InvalidInput)?)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if !fresh {
                return Err(Error::GateClosed);
            }
        }
        let result = self.begin_stamina_in(&mut tx, preparation, utc_ms).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }

    pub(crate) async fn begin_postpaid_stamina_retry(
        &self,
        preparation: StaminaPreparation,
        scope: &StaminaRetryScope,
        session: &ResourceClockSession,
        reading: mederium_domain::budget::ClockReading,
    ) -> Result<ReservedResourceRequest, Error> {
        session.check_owner(self)?;
        if !preparation.request.is_postpaid() {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::stamina_scope::check_postpaid_preparation_in(
            &mut tx,
            self,
            scope,
            &preparation.request,
            &preparation.world,
            session,
            reading,
        )
        .await?;
        let result = self
            .begin_stamina_in(&mut tx, preparation, reading.utc_ms)
            .await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }

    async fn begin_stamina_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        preparation: StaminaPreparation,
        utc_ms: i64,
    ) -> Result<ReservedResourceRequest, Error> {
        let StaminaPreparation {
            world,
            world_revision,
            resident_revision,
            soul_sha256,
            request,
        } = preparation;
        let agent = request.agent.clone().ok_or(Error::InvalidInput)?;
        let id = request.id.clone();
        if request.is_postpaid() {
            Self::postpaid_guard_in(tx, &world).await?;
        } else {
            super::executions::world_guard_in(tx, &world, true).await?;
        }
        let changed=sqlx::query("UPDATE resource_residents SET state='Evaluating',active_execution=?,revision=revision+1 WHERE agent_id=? AND world_id=? AND soul_sha256=? AND state='Pending' AND revision=?")
            .bind(&id).bind(&agent).bind(&world).bind(soul_sha256).bind(resident_revision).execute(&mut **tx).await.map_err(storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        let mut reserved = self
            .reserve_world_in(tx, &world, world_revision, vec![request], utc_ms)
            .await?;
        sqlx::query("INSERT INTO stamina_attempts VALUES(?,?,?)")
            .bind(id)
            .bind(agent)
            .bind(resident_revision.checked_add(1).ok_or(Error::Overflow)?)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        reserved.pop().ok_or(Error::InvariantViolation)
    }
    /// Only the validated bounded candidate survives; raw reply and secrets do
    /// not enter storage. Usage facts remain independent of contract validity.
    pub async fn record_stamina_observation(
        &self,
        claim: &ResourceDispatchClaim,
        communication: CommunicationFact,
        usage: ResourceUsage,
        text: Option<&str>,
        secrets: &[&str],
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        let id = claim.execution_id();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let row=sqlx::query("SELECT r.empty_soul,h.http_status FROM stamina_attempts a JOIN resource_residents r ON r.agent_id=a.agent_id LEFT JOIN resource_header_facts h ON h.execution_id=a.execution_id WHERE a.execution_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        if communication == CommunicationFact::Interrupted && text.is_some() {
            return Err(Error::InvalidInput);
        }
        let candidate = if communication == CommunicationFact::Response
            && row
                .get::<Option<i64>, _>("http_status")
                .is_some_and(|s| (200..300).contains(&s))
        {
            text.and_then(|t| {
                crate::stamina_contract::parse_for_empty(t, row.get("empty_soul"), secrets).ok()
            })
        } else {
            None
        };
        let result = if candidate.is_some() {
            ResultFact::Valid
        } else if text.is_some() {
            ResultFact::Invalid
        } else {
            ResultFact::Missing
        };
        Self::write_outcome_in(
            &mut tx,
            id,
            NativeOutcome {
                communication,
                result,
                usage,
            }
            .encode()?,
        )
        .await?;
        if let Some(candidate) = candidate {
            let level = i64::from(candidate.level().value());
            let capacity = candidate.level().capacity();
            if let Some(prior) = sqlx::query(
                "SELECT stamina_level,capacity,reason FROM stamina_candidates WHERE execution_id=?",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            {
                if prior.get::<i64, _>("stamina_level") != level
                    || prior.get::<i64, _>("capacity") != capacity
                    || prior.get::<String, _>("reason") != candidate.reason()
                {
                    return Err(Error::Conflict);
                }
            } else {
                sqlx::query("INSERT INTO stamina_candidates VALUES(?,?,?,?)")
                    .bind(id)
                    .bind(level)
                    .bind(capacity)
                    .bind(candidate.reason())
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        self.trace_execution(
            id,
            crate::diagnostic::observations::ExecutionStage::Received,
        )
        .await;
        Ok(())
    }
    /// Safe to repeat after a crash. A valid response fixes energy exactly once
    /// even if metering is Unknown; the independent world hold still blocks use.
    pub async fn finish_stamina(&self, id: &str) -> Result<ResourceResidentView, Error> {
        uuid(id)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let attempt=sqlx::query("SELECT a.agent_id,a.resident_revision,r.state,r.revision,r.active_execution FROM stamina_attempts a JOIN resource_residents r ON r.agent_id=a.agent_id WHERE a.execution_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
        let agent: String = attempt.get("agent_id");
        let done: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM stamina_completions WHERE execution_id=?)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if done {
            tx.commit().await.map_err(storage)?;
            return self.resource_resident(&agent).await?.ok_or(Error::Storage);
        }
        if attempt.get::<String, _>("state") != "Evaluating"
            || attempt.get::<i64, _>("revision") != attempt.get::<i64, _>("resident_revision")
            || attempt
                .get::<Option<String>, _>("active_execution")
                .as_deref()
                != Some(id)
        {
            return Err(Error::Conflict);
        }
        let candidate = sqlx::query(
            "SELECT stamina_level,capacity,reason FROM stamina_candidates WHERE execution_id=?",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let terminal:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_result_facts WHERE execution_id=?) OR EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)").bind(id).bind(id).fetch_one(&mut *tx).await.map_err(storage)?;
        if !terminal {
            return Err(Error::GateClosed);
        }
        let successful = candidate.is_some();
        if let Some(c) = candidate {
            sqlx::query("INSERT INTO resident_assessments VALUES(?,?,?,?,1,?)")
                .bind(&agent)
                .bind(id)
                .bind(c.get::<i64, _>("stamina_level"))
                .bind(c.get::<i64, _>("capacity"))
                .bind(c.get::<String, _>("reason"))
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            sqlx::query("INSERT INTO resident_energy VALUES(?,?,?,0,1)")
                .bind(&agent)
                .bind(c.get::<i64, _>("capacity"))
                .bind(c.get::<i64, _>("capacity"))
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("UPDATE resource_residents SET state=?,active_execution=NULL,revision=revision+1 WHERE agent_id=?").bind(if successful {"Assessed"} else {"Pending"}).bind(&agent).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("INSERT INTO stamina_completions VALUES(?,?)")
            .bind(id)
            .bind(successful)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        self.resource_resident(&agent).await?.ok_or(Error::Storage)
    }
    /// Native catalog registration; saving settings or opening the store does
    /// not evaluate stamina or create energy credit.
    pub async fn register_resource_resident(
        &self,
        world: &str,
        agent: &str,
        soul: &str,
    ) -> Result<ResourceResidentView, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::register_resident_in(&mut tx, world, agent, soul).await?;
        tx.commit().await.map_err(storage)?;
        self.resource_resident(agent).await?.ok_or(Error::Storage)
    }
    pub(crate) async fn register_resident_in(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        world: &str,
        agent: &str,
        soul: &str,
    ) -> Result<(), Error> {
        WorldId::parse(world)?;
        AgentId::parse(agent)?;
        let hash = soul_hash(soul)?;
        if let Some(row) =
            sqlx::query("SELECT world_id,soul_sha256 FROM resource_residents WHERE agent_id=?")
                .bind(agent)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?
        {
            if row.get::<String, _>("world_id") != world
                || row.get::<String, _>("soul_sha256") != hash
            {
                return Err(Error::Conflict);
            }
        } else {
            sqlx::query("INSERT INTO resource_residents VALUES(?,?,?,?,'Pending',1,NULL)")
                .bind(agent)
                .bind(world)
                .bind(hash)
                .bind(soul.trim().is_empty())
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        Ok(())
    }
    pub async fn resource_resident(
        &self,
        agent: &str,
    ) -> Result<Option<ResourceResidentView>, Error> {
        AgentId::parse(agent)?;
        let row=sqlx::query("SELECT r.state,r.revision,a.stamina_level,e.capacity,e.raw,e.held FROM resource_residents r LEFT JOIN resident_assessments a ON a.agent_id=r.agent_id LEFT JOIN resident_energy e ON e.agent_id=r.agent_id WHERE r.agent_id=?").bind(agent).fetch_optional(&self.pool).await.map_err(storage)?;
        row.map(|r| {
            let state = match r.get::<String, _>("state").as_str() {
                "Pending" => ResidentAssessmentState::Pending,
                "Evaluating" => ResidentAssessmentState::Evaluating,
                "Assessed" => ResidentAssessmentState::Assessed,
                _ => return Err(Error::Storage),
            };
            let energy = r
                .get::<Option<i64>, _>("capacity")
                .map(|capacity| {
                    let level = StaminaLevel::new(
                        r.get::<i64, _>("stamina_level")
                            .try_into()
                            .map_err(|_| Error::Storage)?,
                    )?;
                    Energy::restore_assessed(level, capacity, r.get("raw"), r.get("held"))
                })
                .transpose()?;
            if (state == ResidentAssessmentState::Assessed) != energy.is_some() {
                return Err(Error::Storage);
            }
            Ok(ResourceResidentView {
                state,
                revision: r.get("revision"),
                energy,
            })
        })
        .transpose()
    }
}
