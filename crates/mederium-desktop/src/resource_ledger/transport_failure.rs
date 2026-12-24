//! Native transport facts only. A validated NotDispatched observation is
//! distinct from a claimed attempt whose request/response may have been lost.
use super::*;
use crate::transport::{RequestEvidence, TransportError, TransportFailure};
use mederium_domain::resources::usage::{NormalizedUsage, Report};
fn reason(kind: TransportFailure) -> &'static str {
    match kind {
        TransportFailure::GateClosed => "GateClosed",
        TransportFailure::InvalidConfiguration => "InvalidConfiguration",
        TransportFailure::Connect => "Connect",
        TransportFailure::ConnectionInterrupted => "ConnectionInterrupted",
        TransportFailure::BodyRead => "BodyRead",
        TransportFailure::BodyIdleTimeout => "BodyIdleTimeout",
        TransportFailure::TotalTimeout => "TotalTimeout",
        TransportFailure::Cancelled => "Cancelled",
        TransportFailure::Redirect => "Redirect",
        TransportFailure::BodyTooLarge => "BodyTooLarge",
        TransportFailure::PeerMismatch => "PeerMismatch",
        TransportFailure::CredentialUnavailable => "CredentialUnavailable",
        TransportFailure::InputCredentialEcho => "InputCredentialEcho",
        TransportFailure::DispatchInvalidated => "DispatchInvalidated",
        TransportFailure::ProgressPersistence => "ProgressPersistence",
    }
}
impl ResourceLedger {
    /// Caller must have awaited/dropped the one native send future. This port
    /// accepts no raw error text, URLs, headers, credentials or zero usage.
    pub async fn record_transport_failure(
        &self,
        claim: &ResourceDispatchClaim,
        failure: &TransportError,
    ) -> Result<(), Error> {
        claim.check_owner(self)?;
        let id = claim.execution_id();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let header: Option<i64> = sqlx::query_scalar(
            "SELECT http_status FROM resource_header_facts WHERE execution_id=?",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let (evidence, status) = match failure.evidence {
            RequestEvidence::NotDispatched => {
                if header.is_some() {
                    return Err(Error::Conflict);
                }
                ("NotDispatched", None)
            }
            RequestEvidence::Unknown => {
                if let Some(status) = header {
                    ("ResponseHeaders", Some(status))
                } else {
                    ("Unknown", None)
                }
            }
            RequestEvidence::ResponseHeaders { status } => {
                if !(100..=599).contains(&status) || header.is_some_and(|h| h != i64::from(status))
                {
                    return Err(Error::Conflict);
                }
                ("ResponseHeaders", Some(i64::from(status)))
            }
        };
        let prior:Option<(String,String,Option<i64>)>=sqlx::query_as("SELECT evidence,reason,http_status FROM resource_transport_failures WHERE execution_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let expected = (evidence.to_owned(), reason(failure.kind).to_owned(), status);
        if let Some(prior) = prior {
            return if prior == expected {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let final_seen: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_communication_facts WHERE execution_id=?)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if final_seen {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO resource_transport_failures VALUES(?,?,?,?)")
            .bind(id)
            .bind(evidence)
            .bind(reason(failure.kind))
            .bind(status)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        if evidence == "NotDispatched" {
            Self::cancel_unsent_in(&mut tx, id).await?;
        } else {
            if let Some(status) = status {
                if header.is_none() {
                    sqlx::query("INSERT INTO resource_header_facts VALUES(?,?)")
                        .bind(id)
                        .bind(status)
                        .execute(&mut *tx)
                        .await
                        .map_err(storage)?;
                }
            }
            Self::write_outcome_in(
                &mut tx,
                id,
                NativeOutcome {
                    communication: CommunicationFact::Interrupted,
                    result: ResultFact::Missing,
                    usage: ResourceUsage::Normalized(NormalizedUsage::resolve(
                        Report::Missing,
                        None,
                        None,
                    )?),
                }
                .encode()?,
            )
            .await?;
        }
        tx.commit().await.map_err(storage)
    }
}
