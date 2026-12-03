//! Native-only correction evidence for past accounting. No payload, remote
//! count, reservation constructor, HTTP source or dispatch authority is exposed.
use crate::resource_ledger::{NativeRequestFacts, RequestIdentity};
use crate::{
    generation2::Generation2Store,
    resource_ledger::{OverrunApprovalReceipt, ResourceClockSession},
};
use mederium_domain::{
    budget::ClockReading,
    resources::usage::{BoundEvidence, ReservationBound},
    Error,
};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};

pub(crate) struct OverrunCorrection {
    pub identity: RequestIdentity,
    pub bound: ReservationBound,
    pub fingerprint: String,
    pub connection_name: String,
    pub model_name: String,
    pub connection_guarded: bool,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceOverrunReview {
    pub review_id: String,
    pub execution_id: String,
    pub connection_name: String,
    pub model_id: String,
    pub model_name: String,
    pub actual: String,
    pub corrected_reservation: String,
    pub connection_test_required: bool,
}
pub(crate) struct PreparedOverrunReview {
    owner: uuid::Uuid,
    review: ResourceOverrunReview,
    fingerprint: String,
}
impl PreparedOverrunReview {
    pub(crate) fn review(&self) -> &ResourceOverrunReview {
        &self.review
    }
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
impl Generation2Store {
    pub(crate) async fn prepare_resource_overrun_review(
        &self,
        execution: &str,
        clock: &ResourceClockSession,
        reading: ClockReading,
        still_current: impl Fn() -> bool + Send + Sync,
    ) -> Result<PreparedOverrunReview, Error> {
        if !still_current() {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.resources()
            .check_overrun_clock_in(&mut tx, clock, reading)
            .await?;
        let source = source_in(&mut tx, execution).await?;
        let quote = self
            .resources()
            .prepare_overrun_review_in(
                &mut tx,
                execution,
                &source.identity,
                source.bound,
                clock,
                reading,
            )
            .await?;
        if !still_current() {
            tx.rollback().await.map_err(storage)?;
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        Ok(PreparedOverrunReview {
            owner: self.resources().owner_instance(),
            fingerprint: source.fingerprint,
            review: ResourceOverrunReview {
                review_id: quote.review_id,
                execution_id: quote.execution_id,
                actual: quote.actual,
                corrected_reservation: quote.corrected_reservation,
                connection_name: source.connection_name,
                model_id: source.identity.facts().model_id.clone(),
                model_name: source.model_name,
                connection_test_required: source.connection_guarded,
            },
        })
    }
    pub(crate) async fn approve_resource_overrun_review(
        &self,
        command: &str,
        prepared: &PreparedOverrunReview,
        clock: &ResourceClockSession,
        reading: ClockReading,
        still_current: impl Fn() -> bool + Send + Sync,
    ) -> Result<OverrunApprovalReceipt, Error> {
        if prepared.owner != self.resources().owner_instance() || !still_current() {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        if let Some(receipt) = self
            .resources()
            .overrun_approval_receipt_in(&mut tx, command, &prepared.review.review_id)
            .await?
        {
            tx.rollback().await.map_err(storage)?;
            return Ok(receipt);
        }
        self.resources()
            .check_overrun_clock_in(&mut tx, clock, reading)
            .await?;
        let current = source_in(&mut tx, &prepared.review.execution_id).await?;
        if current.fingerprint != prepared.fingerprint {
            return Err(Error::GateClosed);
        }
        let receipt = self
            .resources()
            .approve_overrun_review_in(
                &mut tx,
                command,
                &prepared.review.review_id,
                &current.identity,
                clock,
                reading,
            )
            .await?;
        if !still_current() {
            tx.rollback().await.map_err(storage)?;
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
}
pub(crate) async fn source_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
) -> Result<OverrunCorrection, Error> {
    let id = uuid::Uuid::parse_str(execution).map_err(|_| Error::InvalidInput)?;
    if id.is_nil() || id.to_string() != execution {
        return Err(Error::InvalidInput);
    }
    let recorded: String =
        sqlx::query_scalar("SELECT identity FROM resource_executions WHERE id=? AND scope='World'")
            .bind(execution)
            .fetch_optional(&mut **tx)
            .await
            .map_err(|_| Error::Storage)?
            .ok_or(Error::InvalidInput)?;
    let original = RequestIdentity::from_recorded(&recorded)?;
    let old = original.facts();
    // Reuse the existing stopped, read-only model/route/key/mode snapshot.
    // Its connection guard is observed, never released or treated as ready.
    let current =
        crate::resource_probe::management_model_snapshot_in(tx, &old.profile_id, execution).await?;
    let model = &current.model;
    let profile = model.profile();
    let connection = model.connection();
    if profile.id != old.profile_id
        || connection.id != old.connection_id
        || profile.model_id != old.model_id
        || model.contract().revision() <= old.contract_revision
        || profile.revision < old.profile_revision
        || connection.revision < old.connection_revision
    {
        return Err(Error::GateClosed);
    }
    // This full confirmed envelope acknowledges past usage only. It is never
    // represented as a remote count or supplied to normal generation admission.
    let context = model.contract().context_limit();
    let output = i64::from(profile.max_output);
    let input = context.checked_sub(output).ok_or(Error::Overflow)?;
    let bound = ReservationBound::new(
        input,
        output,
        context,
        Some(BoundEvidence::VerifiedEnvelope),
    )?;
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&serde_json::json!({
                "historicalExecution":execution,
                "historicalIdentity":recorded,
                "currentSource":current.fingerprint,
                "input":input,"output":output,"total":bound.total()
            }))
            .map_err(|_| Error::Storage)?
        )
    );
    let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: connection.id.clone(),
        connection_name: connection.name.clone(),
        profile_id: profile.id.clone(),
        model_id: profile.model_id.clone(),
        model_name: model.model_name().into(),
        connection_revision: connection.revision,
        profile_revision: profile.revision,
        count_towards_world_budget: profile.count_towards_world_budget,
        contract_revision: model.contract().revision(),
        route_revision: current.route_revision,
        credential_revision: current.credential_revision,
        agent_revision: old.agent_revision,
        memory_revision: old.memory_revision,
        prompt_version: old.prompt_version.clone(),
        payload_sha256: old.payload_sha256.clone(),
        safety_sha256: fingerprint.clone(),
    })?;
    Ok(OverrunCorrection {
        identity,
        bound,
        fingerprint,
        connection_name: connection.name.clone(),
        model_name: model.model_name().into(),
        connection_guarded: current.guard_active,
    })
}
