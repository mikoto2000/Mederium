//! Fixed result categories only. Primary usage facts are saved before this
//! diagnostic; it cannot rewrite accounting or authorize another dispatch.
use super::*;
use crate::response_contract::ResultFailure;

#[cfg(test)]
mod tests;

fn code(failure: ResultFailure) -> &'static str {
    match failure {
        ResultFailure::PurposeContract
        | ResultFailure::DecisionContract(_)
        | ResultFailure::MemoryTraitContract(_) => "PurposeContract",
        ResultFailure::Missing => "Missing",
        ResultFailure::CredentialEcho => "CredentialEcho",
        ResultFailure::HttpStatus | ResultFailure::ContextLengthExceeded => "HttpStatus",
        ResultFailure::Malformed => "Malformed",
        ResultFailure::Truncated | ResultFailure::OutputTokenLimitReached(_) => "Truncated",
        ResultFailure::ToolRequested => "ToolRequested",
        ResultFailure::Refused => "Refused",
        ResultFailure::Empty => "Empty",
        ResultFailure::Unsupported => "Unsupported",
    }
}

impl ResourceLedger {
    pub(crate) async fn record_result_failure(
        &self,
        claim: &ResourceDispatchClaim,
        failure: ResultFailure,
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let result: Option<String> =
            sqlx::query_scalar("SELECT status FROM resource_result_facts WHERE execution_id=?")
                .bind(claim.execution_id())
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if !matches!(result.as_deref(), Some("Invalid" | "Missing")) {
            return Err(Error::GateClosed);
        }
        let previous: Option<String> =
            sqlx::query_scalar("SELECT failure FROM resource_result_failures WHERE execution_id=?")
                .bind(claim.execution_id())
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        let previous_failure_seen = previous.is_some();
        if let Some(previous) = previous {
            if previous != code(failure) {
                return Err(Error::Conflict);
            }
        } else {
            sqlx::query("INSERT INTO resource_result_failures VALUES(?,?)")
                .bind(claim.execution_id())
                .bind(code(failure))
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        if let ResultFailure::DecisionContract(detail) = failure {
            let next = (detail.code.value(), detail.field.map(|field| field.value()));
            let previous: Option<(String, Option<String>)> = sqlx::query_as(
                "SELECT code,field FROM resource_decision_failures WHERE execution_id=?",
            )
            .bind(claim.execution_id())
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if let Some((code, field)) = previous {
                if (code.as_str(), field.as_deref()) != next {
                    return Err(Error::Conflict);
                }
            } else {
                sqlx::query("INSERT INTO resource_decision_failures VALUES(?,?,?)")
                    .bind(claim.execution_id())
                    .bind(next.0)
                    .bind(next.1)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        if let ResultFailure::MemoryTraitContract(detail) = failure {
            let next = (detail.code.value(), detail.axis.map(|axis| axis.value()));
            let previous: Option<(String, Option<String>)> = sqlx::query_as(
                "SELECT code,axis FROM resource_memory_trait_failures WHERE execution_id=?",
            )
            .bind(claim.execution_id())
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if let Some((code, axis)) = previous {
                if (code.as_str(), axis.as_deref()) != next {
                    return Err(Error::Conflict);
                }
            } else {
                sqlx::query("INSERT INTO resource_memory_trait_failures VALUES(?,?,?)")
                    .bind(claim.execution_id())
                    .bind(next.0)
                    .bind(next.1)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        if let ResultFailure::OutputTokenLimitReached(evidence) = failure {
            let next = (evidence.basis.value(), i64::from(evidence.sent_limit));
            let previous: Option<(String, i64)> = sqlx::query_as(
                "SELECT basis,sent_limit FROM resource_decision_output_limits WHERE execution_id=?",
            )
            .bind(claim.execution_id())
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if let Some((basis, sent_limit)) = previous {
                if (basis.as_str(), sent_limit) != next {
                    return Err(Error::Conflict);
                }
            } else if result.as_deref() != Some("Invalid") || previous_failure_seen {
                return Err(Error::Conflict);
            } else {
                sqlx::query("INSERT INTO resource_decision_output_limits VALUES(?,?,?)")
                    .bind(claim.execution_id())
                    .bind(next.0)
                    .bind(next.1)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        if failure == ResultFailure::Truncated
            && sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM resource_decision_output_limits WHERE execution_id=?)",
            )
            .bind(claim.execution_id())
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?
        {
            return Err(Error::Conflict);
        }
        tx.commit().await.map_err(storage)
    }
}
