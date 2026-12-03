//! Durable native facts precede account settlement. No response text is stored.
use super::*;
use mederium_domain::resources::usage::{NormalizedUsage, Quantity, Source};
use sqlx::{Sqlite, Transaction};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CommunicationFact {
    Response,
    Interrupted,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultFact {
    Valid,
    Invalid,
    Missing,
}
#[derive(Clone, Copy)]
pub enum ResourceUsage {
    Normalized(NormalizedUsage),
    Invalid,
}
pub struct NativeOutcome {
    pub communication: CommunicationFact,
    pub result: ResultFact,
    pub usage: ResourceUsage,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceSettlementReceipt {
    pub target: i64,
    pub delta: i64,
    pub released: i64,
    pub overrun: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbandonedResource {
    CancelledUnsent,
    Unknown,
    Settled(ResourceSettlementReceipt),
}
pub(super) struct EncodedOutcome {
    communication: &'static str,
    result: &'static str,
    status: &'static str,
    pub(super) total: Option<i64>,
    pub(super) evidence: String,
}
fn quantity(q: Quantity) -> serde_json::Value {
    match q {
        Quantity::Unknown => serde_json::Value::Null,
        Quantity::Known { tokens, source } => {
            serde_json::json!({"tokens":tokens,"source":match source { Source::Reported=>"Reported",Source::Tokenizer=>"Tokenizer",Source::ConservativeEstimate=>"ConservativeEstimate" }})
        }
    }
}
impl NativeOutcome {
    pub(super) fn encode(self) -> Result<EncodedOutcome, Error> {
        if self.communication == CommunicationFact::Interrupted
            && self.result != ResultFact::Missing
        {
            return Err(Error::InvalidInput);
        }
        let communication = match self.communication {
            CommunicationFact::Response => "Response",
            CommunicationFact::Interrupted => "Interrupted",
        };
        let result = match self.result {
            ResultFact::Valid => "Valid",
            ResultFact::Invalid => "Invalid",
            ResultFact::Missing => "Missing",
        };
        let (status, total, evidence) = match self.usage {
            ResourceUsage::Invalid => ("Invalid", None, serde_json::json!({"invalid":true})),
            ResourceUsage::Normalized(usage) => {
                let total = usage.total()?;
                let report=usage.reported().map(|r| serde_json::json!({"input":r.input(),"output":r.output(),"cachedInput":r.cached_input(),"reasoningOutput":r.reasoning_output(),"total":r.reported_total()}));
                (
                    if total.is_some() { "Known" } else { "Unknown" },
                    total,
                    serde_json::json!({"input":quantity(usage.input()),"output":quantity(usage.output()),"reported":report}),
                )
            }
        };
        Ok(EncodedOutcome {
            communication,
            result,
            status,
            total,
            evidence: evidence.to_string(),
        })
    }
}
pub(super) async fn check_guard_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    admission: bool,
) -> Result<(), Error> {
    let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions e JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND ((e.reservation_total IS NOT NULL AND u.total IS NULL) OR EXISTS(SELECT 1 FROM resource_usage_versions v WHERE v.execution_id=e.id AND (v.total>e.reservation_total OR json_extract(v.evidence,'$.input.tokens')>e.input_upper OR json_extract(v.evidence,'$.output.tokens')>e.output_upper) AND v.revision>COALESCE((SELECT max(a.violation_revision) FROM resource_overrun_acks a WHERE a.execution_id=e.id),0)) OR (? AND u.total IS NOT NULL AND EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions r WHERE r.execution_id=a.execution_id AND r.account=a.account AND r.usage_revision=u.revision)))))").bind(world).bind(admission).fetch_one(&mut **tx).await.map_err(storage)?;
    if blocked {
        Err(Error::AccountingReviewRequired)
    } else {
        Ok(())
    }
}
impl ResourceLedger {
    pub async fn record_headers(
        &self,
        claim: &ResourceDispatchClaim,
        status: u16,
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        if !(100..=599).contains(&status) {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<i64> = sqlx::query_scalar(
            "SELECT http_status FROM resource_header_facts WHERE execution_id=?",
        )
        .bind(claim.execution_id())
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == i64::from(status) {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        sqlx::query("INSERT INTO resource_header_facts(execution_id,http_status) VALUES(?,?)")
            .bind(claim.execution_id())
            .bind(i64::from(status))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn record_outcome(
        &self,
        claim: &ResourceDispatchClaim,
        outcome: NativeOutcome,
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        let encoded = outcome.encode()?;
        let id = claim.execution_id();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::write_outcome_in(&mut tx, id, encoded).await?;
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        self.trace_execution(
            id,
            crate::diagnostic::observations::ExecutionStage::Received,
        )
        .await;
        Ok(())
    }
    pub(super) async fn write_outcome_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        encoded: EncodedOutcome,
    ) -> Result<(), Error> {
        let EncodedOutcome {
            communication,
            result,
            status,
            total,
            evidence,
        } = encoded;
        let prior=sqlx::query("SELECT c.status AS communication,r.status AS result,u.status AS usage,u.total,u.evidence FROM resource_communication_facts c JOIN resource_result_facts r USING(execution_id) JOIN resource_usage_facts u USING(execution_id) WHERE c.execution_id=?").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
        if let Some(prior) = prior {
            return if prior.get::<String, _>("communication") == communication
                && prior.get::<String, _>("result") == result
                && prior.get::<String, _>("usage") == status
                && prior.get::<Option<i64>, _>("total") == total
                && prior.get::<String, _>("evidence") == evidence
            {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        if communication == "Response"
            && !sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM resource_header_facts WHERE execution_id=?)",
            )
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?
        {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO resource_communication_facts(execution_id,status) VALUES(?,?)")
            .bind(id)
            .bind(communication)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_result_facts(execution_id,status) VALUES(?,?)")
            .bind(id)
            .bind(result)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "INSERT INTO resource_usage_facts(execution_id,status,total,evidence) VALUES(?,?,?,?)",
        )
        .bind(id)
        .bind(status)
        .bind(total)
        .bind(evidence)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        Ok(())
    }
    /// Free, explicit repair of an already durable quantity. The exclusive
    /// native actor must have stopped/joined all work before calling this.
    /// Never accept a replacement quantity or turn an Unknown into zero.
    pub async fn repair_known_execution(
        &self,
        id: &str,
        expected_revision: i64,
    ) -> Result<(), Error> {
        uuid(id)?;
        if expected_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let (revision,total,claimed,unsent)=sqlx::query_as::<_,(i64,Option<i64>,bool,bool)>("SELECT u.revision,u.total,EXISTS(SELECT 1 FROM resource_dispatch_claims d WHERE d.execution_id=u.execution_id),EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=u.execution_id) FROM resource_effective_usage u WHERE u.execution_id=?").bind(id).fetch_optional(&self.pool).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
        if revision != expected_revision {
            return Err(Error::Conflict);
        }
        if total.is_none() || !claimed || unsent {
            return Err(Error::AccountingReviewRequired);
        }
        match self.recover_abandoned_execution(id).await? {
            AbandonedResource::Settled(_) => Ok(()),
            _ => Err(Error::InvariantViolation),
        }
    }
    /// Called by the exclusive native turn actor after it has stopped/joined all
    /// old work. Never exposed as an IPC command or invoked on every pool open.
    pub async fn recover_abandoned_execution(&self, id: &str) -> Result<AbandonedResource, Error> {
        uuid(id)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let row=sqlx::query("SELECT e.scope,EXISTS(SELECT 1 FROM resource_dispatch_claims WHERE execution_id=e.id) AS claimed,u.status,u.total FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
        let unsent: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if unsent {
            return Ok(AbandonedResource::CancelledUnsent);
        }
        let probe = row.get::<String, _>("scope") == "ConnectionTest";
        let claimed: bool = row.get("claimed");
        let total: Option<i64> = row.get("total");
        if claimed && row.get::<Option<String>, _>("status").is_none() {
            let unknown = NormalizedUsage::resolve(
                mederium_domain::resources::usage::Report::Missing,
                None,
                None,
            )?;
            Self::write_outcome_in(
                &mut tx,
                id,
                NativeOutcome {
                    communication: CommunicationFact::Interrupted,
                    result: ResultFact::Missing,
                    usage: ResourceUsage::Normalized(unknown),
                }
                .encode()?,
            )
            .await?;
        }
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        self.trace_execution(
            id,
            crate::diagnostic::observations::ExecutionStage::Recovered,
        )
        .await;
        if !claimed {
            self.cancel_unclaimed(id).await?;
            Ok(AbandonedResource::CancelledUnsent)
        } else if total.is_some() {
            let world_result = if probe {
                self.settle_token_probe(id).await?
            } else {
                let world = self.settle_world(id).await;
                let has_energy: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_required_accounts WHERE execution_id=? AND account='Energy')")
                    .bind(id).fetch_one(&self.pool).await.map_err(storage)?;
                let energy = if has_energy {
                    self.settle_energy(id).await.map(|_| ())
                } else {
                    Ok(())
                };
                // Each account gets an attempt even if its peer failed. Both
                // retain their own durable target/delta receipt on retry.
                let receipt = world?;
                energy?;
                receipt
            };
            Ok(AbandonedResource::Settled(world_result))
        } else {
            Ok(AbandonedResource::Unknown)
        }
    }
    pub async fn settle_world(&self, id: &str) -> Result<ResourceSettlementReceipt, Error> {
        let result = crate::profile::measure(
            crate::profile::Operation::BudgetSettle,
            crate::profile::Ids::execution(id),
            self.settle_world_inner(id),
        )
        .await;
        #[cfg(feature = "diagnostic-dev")]
        if result.is_ok() {
            self.trace_execution(
                id,
                crate::diagnostic::observations::ExecutionStage::WorldSettled,
            )
            .await;
        }
        result
    }
    async fn settle_world_inner(&self, id: &str) -> Result<ResourceSettlementReceipt, Error> {
        uuid(id)?;
        let _order = self.dispatch_order.lock().await;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some(r)=sqlx::query("SELECT r.target,r.delta,r.released,r.overrun FROM resource_account_versions r JOIN resource_effective_usage u ON u.execution_id=r.execution_id AND u.revision=r.usage_revision WHERE r.execution_id=? AND r.account='World'").bind(id).fetch_optional(&mut *tx).await.map_err(storage)? {
            return Ok(ResourceSettlementReceipt{target:r.get("target"),delta:r.get("delta"),released:r.get("released"),overrun:r.get("overrun")});
        }
        let row=sqlx::query("SELECT COALESCE(json_extract(e.identity,'$.countTowardsWorldBudget'),1) AS counts_for_world,e.reservation_total,e.input_upper,e.output_upper,h.period_id,h.held AS own_hold,h.accounted,h.revision AS hold_revision,p.consumed,p.held,p.revision,u.total,u.revision AS usage_revision,json_extract(u.evidence,'$.input.tokens') AS actual_input,json_extract(u.evidence,'$.output.tokens') AS actual_output FROM resource_executions e JOIN resource_world_holds h ON h.execution_id=e.id JOIN world_token_periods p ON p.id=h.period_id JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::AccountingReviewRequired)?;
        let actual: i64 = row
            .get::<Option<i64>, _>("total")
            .ok_or(Error::AccountingReviewRequired)?;
        let target = if row.get::<bool, _>("counts_for_world") {
            actual
        } else {
            0
        };
        let own: i64 = row.get("own_hold");
        let plan = mederium_domain::settlement(
            row.get("consumed"),
            row.get("held"),
            own,
            row.get("accounted"),
            target,
        )?;
        let overrun = row
            .get::<Option<i64>, _>("reservation_total")
            .is_some_and(|bound| {
                actual > bound
                    || row
                        .get::<Option<i64>, _>("actual_input")
                        .is_some_and(|n| n > row.get::<i64, _>("input_upper"))
                    || row
                        .get::<Option<i64>, _>("actual_output")
                        .is_some_and(|n| n > row.get::<i64, _>("output_upper"))
            });
        sqlx::query("UPDATE world_token_periods SET consumed=?,held=?,revision=? WHERE id=?")
            .bind(plan.consumed)
            .bind(plan.held)
            .bind(
                row.get::<i64, _>("revision")
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
            .bind(row.get::<String, _>("period_id"))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "UPDATE resource_world_holds SET held=0,accounted=?,revision=? WHERE execution_id=?",
        )
        .bind(target)
        .bind(
            row.get::<i64, _>("hold_revision")
                .checked_add(1)
                .ok_or(Error::Overflow)?,
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let usage_revision: i64 = row.get("usage_revision");
        if usage_revision == 1 {
            sqlx::query("INSERT INTO resource_account_receipts(execution_id,account,target,delta,released,overrun) VALUES(?,'World',?,?,?,?)").bind(id).bind(target).bind(plan.delta).bind(own).bind(overrun).execute(&mut *tx).await.map_err(storage)?;
        } else {
            sqlx::query("INSERT INTO resource_account_adjustments(execution_id,account,usage_revision,target,delta,released,overrun) VALUES(?,'World',?,?,?,?,?)").bind(id).bind(usage_revision).bind(target).bind(plan.delta).bind(own).bind(overrun).execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(ResourceSettlementReceipt {
            target,
            delta: plan.delta,
            released: own,
            overrun,
        })
    }
    /// Proven unsent by the mandatory, durable dispatch-claim protocol. An intent
    /// alone never authorizes HTTP. A claimed attempt needs a separate native
    /// NotDispatched fact; absence of a response is never proof of no send.
    pub async fn cancel_unclaimed(&self, id: &str) -> Result<(), Error> {
        uuid(id)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::cancel_unsent_in(&mut tx, id).await?;
        tx.commit().await.map_err(storage)
    }
    pub(super) async fn cancel_unsent_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
    ) -> Result<(), Error> {
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?)",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?
        {
            return Ok(());
        }
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM resource_dispatch_claims c WHERE c.execution_id=? AND NOT EXISTS(SELECT 1 FROM resource_transport_failures f WHERE f.execution_id=c.execution_id AND f.evidence='NotDispatched'))",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?
        {
            return Err(Error::AccountingReviewRequired);
        }
        if let Some(probe)=sqlx::query("SELECT h.held,h.accounted,h.revision FROM resource_probe_holds h JOIN resource_executions e ON e.id=h.execution_id WHERE h.execution_id=? AND e.scope='ConnectionTest'").bind(id).fetch_optional(&mut **tx).await.map_err(storage)? {
            if probe.get::<i64,_>("accounted")!=0 {return Err(Error::InvariantViolation);}
            sqlx::query("UPDATE resource_probe_holds SET held=0,revision=? WHERE execution_id=?").bind(probe.get::<i64,_>("revision").checked_add(1).ok_or(Error::Overflow)?).bind(id).execute(&mut **tx).await.map_err(storage)?;
            sqlx::query("INSERT INTO resource_unsent_receipts(execution_id,released) VALUES(?,?)").bind(id).bind(probe.get::<i64,_>("held")).execute(&mut **tx).await.map_err(storage)?;
            return Ok(());
        }
        let row=sqlx::query("SELECT h.period_id,h.held AS own_hold,h.accounted,h.revision AS hold_revision,p.held,p.revision FROM resource_world_holds h JOIN world_token_periods p ON p.id=h.period_id WHERE h.execution_id=?").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
        if row.get::<i64, _>("accounted") != 0 {
            return Err(Error::InvariantViolation);
        }
        let own: i64 = row.get("own_hold");
        let held = row
            .get::<i64, _>("held")
            .checked_sub(own)
            .filter(|n| *n >= 0)
            .ok_or(Error::InvariantViolation)?;
        sqlx::query("UPDATE world_token_periods SET held=?,revision=? WHERE id=?")
            .bind(held)
            .bind(
                row.get::<i64, _>("revision")
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
            .bind(row.get::<String, _>("period_id"))
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE resource_world_holds SET held=0,revision=? WHERE execution_id=?")
            .bind(
                row.get::<i64, _>("hold_revision")
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_unsent_receipts(execution_id,released) VALUES(?,?)")
            .bind(id)
            .bind(own)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        super::energy::cancel_in(tx, id).await?;
        Ok(())
    }
}
