//! Native-only correction evidence for past accounting. No payload, remote
//! count, reservation constructor, HTTP source or dispatch authority is exposed.
use crate::resource_ledger::{NativeRequestFacts, RequestIdentity};
use mederium_domain::{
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
    })
}
