//! Explicit acknowledgement after all usage is accounted and bounds corrected.
//! Native resource evidence only: C3 also revalidates the actual model contract.
use super::*;
use mederium_domain::{budget::ClockReading, resources::usage::ReservationBound};
use sqlx::{Sqlite, Transaction};
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverrunReview {
    pub review_id: String,
    pub execution_id: String,
    pub actual: String,
    pub corrected_reservation: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OverrunApprovalReceipt {
    pub execution_id: String,
    pub violation_revision: i64,
}
struct Violation {
    usage_revision: i64,
    violation_revision: i64,
    actual: i64,
    input: i64,
    output: i64,
    identity: String,
}
pub(super) async fn check_contract_floor_in(
    tx: &mut Transaction<'_, Sqlite>,
    identity: &RequestIdentity,
) -> Result<(), Error> {
    let f = identity.facts();
    let floor:i64=sqlx::query_scalar("SELECT COALESCE(max(json_extract(q.identity,'$.contractRevision')),0) FROM resource_overrun_acks a JOIN resource_overrun_reviews q ON q.id=a.review_id WHERE json_extract(q.identity,'$.connectionId')=? AND json_extract(q.identity,'$.profileId')=? AND json_extract(q.identity,'$.modelId')=?").bind(&f.connection_id).bind(&f.profile_id).bind(&f.model_id).fetch_one(&mut **tx).await.map_err(storage)?;
    let bad_probe:Option<i64>=sqlx::query_scalar("SELECT max(json_extract(e.identity,'$.contractRevision')) FROM resource_executions e JOIN resource_usage_versions v ON v.execution_id=e.id WHERE e.scope='ConnectionTest' AND json_extract(e.identity,'$.connectionId')=? AND json_extract(e.identity,'$.profileId')=? AND json_extract(e.identity,'$.modelId')=? AND (v.total>e.reservation_total OR json_extract(v.evidence,'$.input.tokens')>e.input_upper OR json_extract(v.evidence,'$.output.tokens')>e.output_upper)").bind(&f.connection_id).bind(&f.profile_id).bind(&f.model_id).fetch_one(&mut **tx).await.map_err(storage)?;
    if f.contract_revision < floor || bad_probe.is_some_and(|bad| f.contract_revision <= bad) {
        Err(Error::GateClosed)
    } else {
        Ok(())
    }
}
async fn violation_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<Violation, Error> {
    let row=sqlx::query("SELECT e.world_id,e.identity,u.revision,(SELECT max(v.revision) FROM resource_usage_versions v WHERE v.execution_id=e.id AND (v.total>e.reservation_total OR json_extract(v.evidence,'$.input.tokens')>e.input_upper OR json_extract(v.evidence,'$.output.tokens')>e.output_upper) AND v.revision>COALESCE((SELECT max(a.violation_revision) FROM resource_overrun_acks a WHERE a.execution_id=e.id),0)) AS violation,(SELECT max(total) FROM resource_usage_versions WHERE execution_id=e.id) AS actual,(SELECT max(json_extract(evidence,'$.input.tokens')) FROM resource_usage_versions WHERE execution_id=e.id) AS input,(SELECT max(json_extract(evidence,'$.output.tokens')) FROM resource_usage_versions WHERE execution_id=e.id) AS output FROM resource_executions e JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.id=? AND e.scope='World'").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    let world: String = row.get("world_id");
    let pending:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AND (u.total IS NULL OR EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions r WHERE r.execution_id=e.id AND r.account=a.account AND r.usage_revision=u.revision))))").bind(&world).fetch_one(&mut **tx).await.map_err(storage)?;
    if pending {
        return Err(Error::AccountingReviewRequired);
    }
    Ok(Violation {
        usage_revision: row.get("revision"),
        violation_revision: row
            .get::<Option<i64>, _>("violation")
            .ok_or(Error::InvalidInput)?,
        actual: row.get::<Option<i64>, _>("actual").ok_or(Error::Storage)?,
        input: row.get::<Option<i64>, _>("input").ok_or(Error::Storage)?,
        output: row.get::<Option<i64>, _>("output").ok_or(Error::Storage)?,
        identity: row.get("identity"),
    })
}
fn check_correction(
    v: &Violation,
    current: &RequestIdentity,
    bound: ReservationBound,
) -> Result<(), Error> {
    let old: serde_json::Value = serde_json::from_str(&v.identity).map_err(|_| Error::Storage)?;
    let f = current.facts();
    if old["connectionId"].as_str() != Some(&f.connection_id)
        || old["profileId"].as_str() != Some(&f.profile_id)
        || old["modelId"].as_str() != Some(&f.model_id)
        || f.contract_revision <= old["contractRevision"].as_i64().ok_or(Error::Storage)?
        || f.profile_revision < old["profileRevision"].as_i64().ok_or(Error::Storage)?
        || bound.input_upper() < v.input
        || bound.max_total_output() < v.output
        || bound.total() < v.actual
    {
        return Err(Error::GateClosed);
    }
    Ok(())
}
impl ResourceLedger {
    pub async fn prepare_overrun_review(
        &self,
        id: &str,
        corrected: &RequestIdentity,
        bound: ReservationBound,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<OverrunReview, Error> {
        uuid(id)?;
        session.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let review = self
            .prepare_overrun_review_in(&mut tx, id, corrected, bound, session, reading)
            .await?;
        tx.commit().await.map_err(storage)?;
        Ok(review)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare_overrun_review_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        corrected: &RequestIdentity,
        bound: ReservationBound,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<OverrunReview, Error> {
        uuid(id)?;
        session.check_owner(self)?;
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let v = violation_in(tx, id).await?;
        check_correction(&v, corrected, bound)?;
        check_contract_floor_in(tx, corrected).await?;
        let review = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_overrun_reviews(id,execution_id,session_id,created_mono,expires_mono,usage_revision,violation_revision,identity,input_upper,output_upper,reservation_total,bound_evidence) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)").bind(&review).bind(id).bind(session.review_session()).bind(created).bind(expires).bind(v.usage_revision).bind(v.violation_revision).bind(corrected.encode()?).bind(bound.input_upper()).bind(bound.max_total_output()).bind(bound.total()).bind(super::executions::evidence_name(bound.evidence())).execute(&mut **tx).await.map_err(storage)?;
        Ok(OverrunReview {
            review_id: review,
            execution_id: id.into(),
            actual: v.actual.to_string(),
            corrected_reservation: bound.total().to_string(),
        })
    }
    pub async fn approve_overrun_review(
        &self,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<OverrunApprovalReceipt, Error> {
        uuid(command)?;
        uuid(review)?;
        session.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let receipt = self
            .approve_overrun_review_in(&mut tx, command, review, current, session, reading)
            .await?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn approve_overrun_review_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<OverrunApprovalReceipt, Error> {
        uuid(command)?;
        uuid(review)?;
        session.check_owner(self)?;
        let semantic = serde_json::json!({"reviewId":review}).to_string();
        if let Some(receipt) = self
            .overrun_approval_receipt_in(tx, command, review)
            .await?
        {
            return Ok(receipt);
        }
        let q = sqlx::query("SELECT * FROM resource_overrun_reviews WHERE id=?")
            .bind(review)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let now = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        if q.get::<String, _>("session_id") != session.review_session()
            || now < q.get::<i64, _>("created_mono")
            || now >= q.get::<i64, _>("expires_mono")
            || q.get::<String, _>("identity") != current.encode()?
        {
            return Err(Error::GateClosed);
        }
        let id: String = q.get("execution_id");
        let v = violation_in(tx, &id).await?;
        if v.usage_revision != q.get::<i64, _>("usage_revision")
            || v.violation_revision != q.get::<i64, _>("violation_revision")
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        check_contract_floor_in(tx, current).await?;
        sqlx::query("INSERT INTO resource_overrun_acks(review_id,execution_id,violation_revision,command_id) VALUES(?,?,?,?)").bind(review).bind(&id).bind(v.violation_revision).bind(command).execute(&mut **tx).await.map_err(storage)?;
        let receipt = OverrunApprovalReceipt {
            execution_id: id,
            violation_revision: v.violation_revision,
        };
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'ApproveOverrun',?,?)").bind(command).bind(semantic).bind(serde_json::to_string(&receipt).map_err(|_|Error::Storage)?).execute(&mut **tx).await.map_err(storage)?;
        Ok(receipt)
    }
    pub(crate) async fn check_overrun_clock_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        super::clock::check_clock_in(tx, session, reading.utc_ms).await?;
        if session.observed_reading() != Some(reading) {
            return Err(Error::StaleBudgetSnapshot);
        }
        Ok(())
    }
    pub(crate) async fn overrun_approval_receipt(
        &self,
        command: &str,
        review: &str,
    ) -> Result<Option<OverrunApprovalReceipt>, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let result = self
            .overrun_approval_receipt_in(&mut tx, command, review)
            .await?;
        tx.rollback().await.map_err(storage)?;
        Ok(result)
    }
    pub(crate) async fn overrun_approval_receipt_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        review: &str,
    ) -> Result<Option<OverrunApprovalReceipt>, Error> {
        uuid(command)?;
        uuid(review)?;
        let semantic = serde_json::json!({"reviewId":review}).to_string();
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        {
            return if operation == "ApproveOverrun" && request == semantic {
                serde_json::from_str(&receipt)
                    .map(Some)
                    .map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        Ok(None)
    }
}
