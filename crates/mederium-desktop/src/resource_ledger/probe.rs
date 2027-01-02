//! An explicitly approved, finite connection probe has a separate token account.
//! These resource handles never authorize route/credentials or HTTP by themselves.
use super::*;
use mederium_domain::{budget::ClockReading, resources::usage::ReservationBound};
use sqlx::{Sqlite, Transaction};
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenProbeReview {
    pub review_id: String,
    pub execution_id: String,
    pub reservation: String,
    pub retained_holds: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TokenProbeReceipt {
    pub execution_id: String,
    pub review_id: String,
}
pub struct ReservedTokenProbe {
    id: String,
    ledger_id: uuid::Uuid,
    identity: RequestIdentity,
}
impl ReservedTokenProbe {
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
pub struct ApprovedTokenProbe {
    pub receipt: TokenProbeReceipt,
    pub request: Option<ReservedTokenProbe>,
}
async fn retained_in(
    tx: &mut Transaction<'_, Sqlite>,
    identity: &RequestIdentity,
    exclude: Option<&str>,
) -> Result<i64, Error> {
    sqlx::query_scalar("SELECT COALESCE(sum(h.held),0) FROM resource_probe_holds h JOIN resource_executions e ON e.id=h.execution_id WHERE json_extract(e.identity,'$.profileId')=? AND (? IS NULL OR e.id!=?)").bind(&identity.facts().profile_id).bind(exclude).bind(exclude).fetch_one(&mut **tx).await.map_err(storage)
}
fn check_review(
    q: &sqlx::sqlite::SqliteRow,
    current: &RequestIdentity,
    session: &ResourceClockSession,
    reading: ClockReading,
) -> Result<(), Error> {
    let now = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
    if q.get::<String, _>("session_id") != session.review_session()
        || now < q.get::<i64, _>("created_mono")
        || now >= q.get::<i64, _>("expires_mono")
        || q.get::<String, _>("identity") != current.encode()?
    {
        return Err(Error::GateClosed);
    }
    Ok(())
}
pub(crate) enum ProbeBudget {
    Counted(ReservationBound),
    ConfiguredContext { context: i64, output: u32 },
}
impl ResourceLedger {
    pub async fn review_token_probe(
        &self,
        world: &str,
        id: &str,
        bound: ReservationBound,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<TokenProbeReview, Error> {
        self.review_probe_budget(
            world,
            id,
            ProbeBudget::Counted(bound),
            identity,
            session,
            reading,
        )
        .await
    }
    /// A response probe approved without an observation world records
    /// `world_id` as NULL: the check is not owned by any world and never
    /// creates or selects one.
    pub(crate) async fn review_probe_budget_unowned(
        &self,
        id: &str,
        budget: ProbeBudget,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<TokenProbeReview, Error> {
        self.review_probe_budget_in(None, id, budget, identity, session, reading)
            .await
    }
    pub(crate) async fn review_probe_budget(
        &self,
        world: &str,
        id: &str,
        budget: ProbeBudget,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<TokenProbeReview, Error> {
        WorldId::parse(world)?;
        self.review_probe_budget_in(Some(world), id, budget, identity, session, reading)
            .await
    }
    #[allow(clippy::too_many_arguments)]
    async fn review_probe_budget_in(
        &self,
        world: Option<&str>,
        id: &str,
        budget: ProbeBudget,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<TokenProbeReview, Error> {
        uuid(id)?;
        session.check_owner(self)?;
        let facts = identity.facts();
        let (input, output, total, evidence) = match budget {
            ProbeBudget::Counted(bound) if facts.prompt_version == "connection-test-v2" => (
                Some(bound.input_upper()),
                bound.max_total_output(),
                bound.total(),
                Some(super::executions::evidence_name(bound.evidence())),
            ),
            ProbeBudget::ConfiguredContext { context, output }
                if facts.prompt_version == crate::resource_payload::COMPATIBLE_PROBE_VERSION
                    && output > 0
                    && i64::from(output) <= context =>
            {
                (None, i64::from(output), context, None)
            }
            _ => return Err(Error::GateClosed),
        };
        if facts.agent_revision.is_some() || facts.memory_revision.is_some() {
            return Err(Error::GateClosed);
        }
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id=?)")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        let retained = retained_in(&mut tx, identity, None).await?;
        retained.checked_add(total).ok_or(Error::Overflow)?;
        let review = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_probe_reviews(id,execution_id,world_id,session_id,created_mono,expires_mono,identity,input_upper,output_upper,reservation_total,bound_evidence,retained_holds) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)").bind(&review).bind(id).bind(world).bind(session.review_session()).bind(created).bind(expires).bind(identity.encode()?).bind(input).bind(output).bind(total).bind(evidence).bind(retained).execute(&mut *tx).await.map_err(storage)?;
        // world is Option<&str>; the column is nullable since resources_0082.
        tx.commit().await.map_err(storage)?;
        Ok(TokenProbeReview {
            review_id: review,
            execution_id: id.into(),
            reservation: total.to_string(),
            retained_holds: retained.to_string(),
        })
    }
    pub async fn approve_token_probe(
        &self,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ApprovedTokenProbe, Error> {
        uuid(command)?;
        uuid(review)?;
        session.check_owner(self)?;
        let semantic = serde_json::json!({"reviewId":review}).to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return if operation == "ApproveTokenProbe" && request == semantic {
                Ok(ApprovedTokenProbe {
                    receipt: serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
                    request: None,
                })
            } else {
                Err(Error::Conflict)
            };
        }
        let q = sqlx::query("SELECT * FROM resource_probe_reviews WHERE id=?")
            .bind(review)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        check_review(&q, current, session, reading)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        if retained_in(&mut tx, current, None).await? != q.get::<i64, _>("retained_holds") {
            return Err(Error::StaleBudgetSnapshot);
        }
        let id: String = q.get("execution_id");
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id=?)")
                .bind(&id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-execution");
        sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,NULL,'ConnectionTest',NULL,NULL,'ConnectionTest',NULL,?,?,?,?,?,?)").bind(&id).bind(review).bind(q.get::<Option<String>,_>("world_id")).bind(current.encode()?).bind(q.get::<Option<i64>,_>("input_upper")).bind(q.get::<i64,_>("output_upper")).bind(q.get::<i64,_>("reservation_total")).bind(q.get::<Option<String>,_>("bound_evidence")).bind(reading.utc_ms).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query(
            "INSERT INTO resource_probe_approvals(review_id,execution_id,command_id) VALUES(?,?,?)",
        )
        .bind(review)
        .bind(&id)
        .bind(command)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query("INSERT INTO resource_probe_holds(execution_id,held,accounted,revision) VALUES(?,?,0,1)").bind(&id).bind(q.get::<i64,_>("reservation_total")).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("INSERT INTO resource_required_accounts(execution_id,account) VALUES(?,'ConnectionTest')").bind(&id).execute(&mut *tx).await.map_err(storage)?;
        let receipt = TokenProbeReceipt {
            execution_id: id.clone(),
            review_id: review.into(),
        };
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'ApproveTokenProbe',?,?)").bind(command).bind(semantic).bind(serde_json::to_string(&receipt).map_err(|_|Error::Storage)?).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        self.trace_execution(
            &id,
            crate::diagnostic::observations::ExecutionStage::Reserved,
        )
        .await;
        Ok(ApprovedTokenProbe {
            receipt,
            request: Some(ReservedTokenProbe {
                id,
                ledger_id: self.instance_id,
                identity: current.clone(),
            }),
        })
    }
    pub async fn claim_token_probe(
        &self,
        reserved: &ReservedTokenProbe,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ResourceDispatchClaim, Error> {
        session.check_owner(self)?;
        if reserved.ledger_id != self.instance_id || current != &reserved.identity {
            return Err(Error::GateClosed);
        }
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
        let q=sqlx::query("SELECT q.* FROM resource_probe_approvals a JOIN resource_probe_reviews q ON q.id=a.review_id WHERE a.execution_id=?").bind(&reserved.id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        check_review(&q, current, session, reading)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        if retained_in(&mut tx, current, Some(&reserved.id)).await?
            != q.get::<i64, _>("retained_holds")
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let cancelled: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)",
        )
        .bind(&reserved.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if cancelled {
            return Err(Error::AlreadySent);
        }
        if current.is_format_check() {
            crate::resource_probe::validate_format_claim_in(&mut tx, current, &reserved.id).await?;
        }
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-intent");
        sqlx::query("INSERT INTO resource_send_intents(execution_id,recorded_ms) VALUES(?,?)")
            .bind(&reserved.id)
            .bind(reading.utc_ms)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,?)")
            .bind(&reserved.id)
            .bind(reading.utc_ms)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ResourceDispatchClaim::from_recorded_claim(
            &reserved.id,
            self,
        ))
    }
    pub async fn settle_token_probe(&self, id: &str) -> Result<ResourceSettlementReceipt, Error> {
        let result = crate::profile::measure(
            crate::profile::Operation::BudgetSettle,
            crate::profile::Ids::execution(id),
            self.settle_token_probe_inner(id),
        )
        .await;
        #[cfg(feature = "diagnostic-dev")]
        if result.is_ok() {
            self.trace_execution(
                id,
                crate::diagnostic::observations::ExecutionStage::ProbeSettled,
            )
            .await;
        }
        result
    }
    async fn settle_token_probe_inner(&self, id: &str) -> Result<ResourceSettlementReceipt, Error> {
        uuid(id)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some(r)=sqlx::query("SELECT r.target,r.delta,r.released,r.overrun FROM resource_account_versions r JOIN resource_effective_usage u ON u.execution_id=r.execution_id AND u.revision=r.usage_revision WHERE r.execution_id=? AND r.account='ConnectionTest'").bind(id).fetch_optional(&mut *tx).await.map_err(storage)? {return Ok(ResourceSettlementReceipt{target:r.get("target"),delta:r.get("delta"),released:r.get("released"),overrun:r.get("overrun")});}
        let r=sqlx::query("SELECT h.held,h.accounted,h.revision,e.reservation_total,e.input_upper,e.output_upper,u.total,u.revision AS usage_revision,json_extract(u.evidence,'$.input.tokens') AS input,json_extract(u.evidence,'$.output.tokens') AS output FROM resource_probe_holds h JOIN resource_executions e ON e.id=h.execution_id JOIN resource_effective_usage u ON u.execution_id=h.execution_id WHERE h.execution_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::AccountingReviewRequired)?;
        let target: i64 = r
            .get::<Option<i64>, _>("total")
            .ok_or(Error::AccountingReviewRequired)?;
        let held: i64 = r.get("held");
        let accounted: i64 = r.get("accounted");
        let plan = mederium_domain::settlement(accounted, held, held, accounted, target)?;
        let overrun = target > r.get::<i64, _>("reservation_total")
            || r.get::<Option<i64>, _>("input")
                .zip(r.get::<Option<i64>, _>("input_upper"))
                .is_some_and(|(n, limit)| n > limit)
            || r.get::<Option<i64>, _>("output")
                .is_some_and(|n| n > r.get::<i64, _>("output_upper"));
        sqlx::query(
            "UPDATE resource_probe_holds SET held=0,accounted=?,revision=? WHERE execution_id=?",
        )
        .bind(target)
        .bind(
            r.get::<i64, _>("revision")
                .checked_add(1)
                .ok_or(Error::Overflow)?,
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let revision: i64 = r.get("usage_revision");
        if revision == 1 {
            sqlx::query("INSERT INTO resource_account_receipts(execution_id,account,target,delta,released,overrun) VALUES(?,'ConnectionTest',?,?,?,?)").bind(id).bind(target).bind(plan.delta).bind(held).bind(overrun).execute(&mut *tx).await.map_err(storage)?;
        } else {
            sqlx::query("INSERT INTO resource_account_adjustments(execution_id,account,usage_revision,target,delta,released,overrun) VALUES(?,'ConnectionTest',?,?,?,?,?)").bind(id).bind(revision).bind(target).bind(plan.delta).bind(held).bind(overrun).execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(ResourceSettlementReceipt {
            target,
            delta: plan.delta,
            released: held,
            overrun,
        })
    }
}
