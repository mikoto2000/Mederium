//! Fixed result categories only. Primary usage facts are saved before this
//! diagnostic; it cannot rewrite accounting or authorize another dispatch.
use super::*;
use crate::response_contract::ResultFailure;

#[cfg(test)]
mod tests;

fn code(failure: ResultFailure) -> &'static str {
    match failure {
        ResultFailure::PurposeContract | ResultFailure::DecisionContract(_) => "PurposeContract",
        ResultFailure::Missing => "Missing",
        ResultFailure::CredentialEcho => "CredentialEcho",
        ResultFailure::HttpStatus => "HttpStatus",
        ResultFailure::Malformed => "Malformed",
        ResultFailure::Truncated => "Truncated",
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
        tx.commit().await.map_err(storage)
    }
}
