//! SQLite runtime details are owned by the scene, independently of the UI selection.
use super::*;

pub(super) fn catalog_scope(
    catalog: &crate::catalog::Catalog,
) -> Result<Option<ObservationScope>, Error> {
    match (&catalog.world, &catalog.place) {
        (Some(world), Some(place)) if world.id == place.world_id => {
            ObservationScope::parse(&world.id, &place.id).map(Some)
        }
        (_, None) => Ok(None),
        _ => Err(Error::InvariantViolation),
    }
}

pub(super) async fn read(
    store: &Generation2Store,
    scope: Option<&ObservationScope>,
) -> Result<(i64, Option<Error>), Error> {
    let row: Option<(i64, Option<String>)> = sqlx::query_as(
        "SELECT r.run_generation,r.stop_reason FROM observation_runtime_details r
         JOIN places p ON p.id=r.place_id WHERE p.world_id=? AND p.id=?",
    )
    .bind(scope.map(|s| s.world_id.as_str()))
    .bind(scope.map(|s| s.place_id.as_str()))
    .fetch_optional(&store.resources().pool)
    .await
    .map_err(storage)?;
    match row {
        Some((generation, reason)) => Ok((
            generation,
            reason.as_deref().map(reason_from_code).transpose()?,
        )),
        None => Ok((0, None)),
    }
}

pub(super) async fn persist(
    store: &Generation2Store,
    scope: Option<&ObservationScope>,
    run: &WorldRun,
    reason: Option<Error>,
    advance: bool,
) -> Result<i64, Error> {
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(storage)?;
    let mut generation = 0;
    if let Some(scope) = scope {
        generation = sqlx::query_scalar(
            "INSERT INTO observation_runtime_details(place_id,run_generation,stop_reason)
             SELECT id,?,? FROM places WHERE world_id=? AND id=?
             ON CONFLICT(place_id) DO UPDATE SET
                run_generation=run_generation+excluded.run_generation,stop_reason=excluded.stop_reason,
                recovery_turn_id=CASE WHEN excluded.run_generation>0 THEN NULL ELSE recovery_turn_id END
             RETURNING run_generation",
        ).bind(advance).bind(reason.map(|code| format!("{code:?}")))
         .bind(scope.world_id.as_str()).bind(scope.place_id.as_str())
         .fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    }
    let changed = sqlx::query(
        "UPDATE checkpoint SET lifecycle=?,run_intent=? WHERE singleton=1 AND
         (? IS NULL OR EXISTS(SELECT 1 FROM selected_observation_place WHERE world_id=? AND id=?))",
    )
    .bind(run.state().value())
    .bind(run.run_intent())
    .bind(scope.map(|s| s.place_id.as_str()))
    .bind(scope.map(|s| s.world_id.as_str()))
    .bind(scope.map(|s| s.place_id.as_str()))
    .execute(&mut *tx)
    .await
    .map_err(storage)?
    .rows_affected();
    if changed != 1 {
        if advance {
            return Err(Error::GateClosed);
        }
        let Some(scope) = scope else {
            return Err(Error::InvariantViolation);
        };
        sqlx::query("UPDATE place_checkpoints SET lifecycle=?,run_intent=? WHERE place_id=?")
            .bind(run.state().value())
            .bind(run.run_intent())
            .bind(scope.place_id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
    }
    tx.commit().await.map_err(storage)?;
    Ok(generation)
}

fn reason_from_code(code: &str) -> Result<Error, Error> {
    match code {
        "InvalidInput" => Ok(Error::InvalidInput),
        "Overflow" => Ok(Error::Overflow),
        "Conflict" => Ok(Error::Conflict),
        "BudgetInsufficient" => Ok(Error::BudgetInsufficient),
        "StaleBudgetSnapshot" => Ok(Error::StaleBudgetSnapshot),
        "InvariantViolation" => Ok(Error::InvariantViolation),
        "AccountingReviewRequired" => Ok(Error::AccountingReviewRequired),
        "ConnectionResponseCheckRequired" => Ok(Error::ConnectionResponseCheckRequired),
        "AlreadySent" => Ok(Error::AlreadySent),
        "Storage" => Ok(Error::Storage),
        "CredentialUnavailable" => Ok(Error::CredentialUnavailable),
        "ConnectionAddressUnresolved" => Ok(Error::ConnectionAddressUnresolved),
        "ConnectionNetworkUnavailable" => Ok(Error::ConnectionNetworkUnavailable),
        "ConnectionRouteChanged" => Ok(Error::ConnectionRouteChanged),
        "ConnectionRouteBlocked" => Ok(Error::ConnectionRouteBlocked),
        "ConnectionTimedOut" => Ok(Error::ConnectionTimedOut),
        "RouteReviewExpired" => Ok(Error::RouteReviewExpired),
        "ModelListAuthenticationRejected" => Ok(Error::ModelListAuthenticationRejected),
        "ModelListEndpointNotFound" => Ok(Error::ModelListEndpointNotFound),
        "ModelListHttpRejected" => Ok(Error::ModelListHttpRejected),
        "ModelListResponseInvalid" => Ok(Error::ModelListResponseInvalid),
        "ModelListCommunicationFailed" => Ok(Error::ModelListCommunicationFailed),
        "GateClosed" => Ok(Error::GateClosed),
        "TurnCommunicationFailed" => Ok(Error::TurnCommunicationFailed),
        "TurnResponseIncomplete" => Ok(Error::TurnResponseIncomplete),
        "TurnResponseInvalid" => Ok(Error::TurnResponseInvalid),
        "TurnRetriesExhausted" => Ok(Error::TurnRetriesExhausted),
        "TurnRetryEndUnconfirmed" => Ok(Error::TurnRetryEndUnconfirmed),
        "TurnInterrupted" => Ok(Error::TurnInterrupted),
        "ModelVerificationRequired" => Ok(Error::ModelVerificationRequired),
        "ModelCapabilitiesChanged" => Ok(Error::ModelCapabilitiesChanged),
        "ModelContractMissing" => Ok(Error::ModelContractMissing),
        "ModelSourceRequired" => Ok(Error::ModelSourceRequired),
        "ModelInUse" => Ok(Error::ModelInUse),
        "ModelApiFormatInvalid" => Ok(Error::ModelApiFormatInvalid),
        "ModelReasoningUnavailable" => Ok(Error::ModelReasoningUnavailable),
        "SendingDisabled" => Ok(Error::SendingDisabled),
        "RouteApprovalRequired" => Ok(Error::RouteApprovalRequired),
        "WorldBudgetUnconfigured" => Ok(Error::WorldBudgetUnconfigured),
        "WorldDeletionPending" => Ok(Error::WorldDeletionPending),
        "WorldDeletionMetadataUnknown" => Ok(Error::WorldDeletionMetadataUnknown),
        "ModelFixedSnapshotRequired" => Ok(Error::ModelFixedSnapshotRequired),
        "ModelContractChanged" => Ok(Error::ModelContractChanged),
        "ProbeContextLimitRequired" => Ok(Error::ProbeContextLimitRequired),
        "RequestBodyTooLarge" => Ok(Error::RequestBodyTooLarge),
        "ModelContextExceeded" => Ok(Error::ModelContextExceeded),
        "ProviderContextExceeded" => Ok(Error::ProviderContextExceeded),
        "MemoryCapacityExceeded" => Ok(Error::MemoryCapacityExceeded),
        "MemoryConfigurationBlocked" => Ok(Error::MemoryConfigurationBlocked),
        "MemoryBackgroundExceedsContext" => Ok(Error::MemoryBackgroundExceedsContext),
        "MemoryContextStillTooLarge" => Ok(Error::MemoryContextStillTooLarge),
        "MemoryOrganizationFailed" => Ok(Error::MemoryOrganizationFailed),
        _ => Err(Error::InvariantViolation),
    }
}
