//! Allowlisted usage evidence. No provider text, headers or credentials.
use crate::{
    response_contract::{ParsedResponse, ResultFailure, UsageEvidence},
    storage::SqliteStore,
};
use mederium_domain::{budget::Pricing, Error};
use serde_json::json;
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

impl SqliteStore {
    /// Native composition only: the caller must supply the execution's frozen
    /// tariff and transport evidence, never a model-selected account target.
    pub async fn record_inference_evidence(
        &self,
        execution: &str,
        revision: i64,
        response: &ParsedResponse,
        pricing: Pricing,
        transport_confirmed: bool,
    ) -> Result<(), Error> {
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::record_inference_evidence_in(
            &mut tx,
            execution,
            revision,
            response,
            pricing,
            transport_confirmed,
        )
        .await?;
        tx.commit().await.map_err(storage)
    }
    pub(crate) async fn record_inference_evidence_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
        revision: i64,
        response: &ParsedResponse,
        pricing: Pricing,
        transport_confirmed: bool,
    ) -> Result<(), Error> {
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let tokens = match response.usage {
            UsageEvidence::Complete(tokens) => Some(tokens),
            _ => None,
        };
        let money = if response.reported_fee_nano_usd.is_some() && transport_confirmed {
            response.reported_fee_nano_usd
        } else if response.unsupported_billing && pricing != Pricing::VerifiedNoCharge {
            None
        } else {
            pricing.settlement_money(transport_confirmed, tokens)?
        };
        let status = match response.usage {
            UsageEvidence::Missing => "missing",
            UsageEvidence::Invalid => "invalid",
            UsageEvidence::Complete(_) => "complete",
        };
        let result_status = if !transport_confirmed
            || response.result.as_ref().err() == Some(&ResultFailure::Missing)
        {
            "Missing"
        } else if response.result.is_ok() {
            "Valid"
        } else {
            "Invalid"
        };
        // Closed allowlist. Do not persist the reply, provider ID/error/headers,
        // private reasoning, credential bytes, or any credential fingerprint.
        let mut evidence = json!({"usage":status,"input":tokens.map(|t|t.input_tokens()),
            "output":tokens.map(|t|t.output_tokens()),
            "cachedInput":tokens.and_then(|t|t.cached_input_tokens()),
            "reasoningOutput":tokens.and_then(|t|t.reasoning_output_tokens()),
            "money":money,"transportConfirmed":transport_confirmed,
            "result":result_status,"unsupportedBilling":response.unsupported_billing});
        if let Err(failure) = response.result.as_ref() {
            evidence["resultFailure"] = json!(match failure {
                ResultFailure::PurposeContract => "PurposeContract",
                ResultFailure::Missing => "Missing",
                ResultFailure::CredentialEcho => "CredentialEcho",
                ResultFailure::HttpStatus => "HttpStatus",
                ResultFailure::Malformed => "Malformed",
                ResultFailure::Truncated => "Truncated",
                ResultFailure::ToolRequested => "ToolRequested",
                ResultFailure::Refused => "Refused",
                ResultFailure::Empty => "Empty",
                ResultFailure::Unsupported => "Unsupported",
            });
        }
        if response.unsupported_billing {
            evidence["billingRejection"] = json!(response.billing_rejection);
        }
        let evidence = evidence.to_string();
        let prior: Option<String> = sqlx::query_scalar(
            "SELECT evidence_json FROM inference_evidence WHERE execution_id=? AND revision=?",
        )
        .bind(execution)
        .bind(revision)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        if let Some(prior) = prior {
            return if same_recorded_evidence(&prior, &evidence) {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let last: i64 = sqlx::query_scalar(
            "SELECT COALESCE(max(revision),0) FROM inference_evidence WHERE execution_id=?",
        )
        .bind(execution)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if revision <= last {
            return Err(Error::Conflict);
        }
        let transport: Option<String> =
            sqlx::query_scalar("SELECT transport_status FROM executions WHERE id=?")
                .bind(execution)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        if !matches!(
            transport.as_deref(),
            Some("SendIntentRecorded" | "Interrupted" | "Responded")
        ) {
            return Err(Error::Conflict);
        }
        let accounts = sqlx::query("SELECT r.account_id,d.unit,d.scope FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.execution_id=? ORDER BY d.scope")
            .bind(execution).fetch_all(&mut **tx).await.map_err(storage)?;
        let scopes: std::collections::BTreeSet<String> =
            accounts.iter().map(|r| r.get(2)).collect();
        let uncapped:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_execution_bindings WHERE execution_id=? AND json_extract(snapshot_json,'$.money_policy.mode')='Uncapped')").bind(execution).fetch_one(&mut **tx).await.map_err(storage)?;
        if (accounts.len() != 5 || scopes.len() != 5)
            && !(uncapped && accounts.len() == 1 && scopes.contains("activity"))
        {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO inference_evidence VALUES(?,?,?)")
            .bind(execution)
            .bind(revision)
            .bind(evidence)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        if let Some(target) = money {
            let previous: Option<i64> = sqlx::query_scalar("SELECT target FROM execution_money_entries WHERE execution_id=? ORDER BY revision DESC LIMIT 1")
                .bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
            let delta = target
                .checked_sub(previous.unwrap_or(0))
                .ok_or(Error::Overflow)?;
            sqlx::query("INSERT INTO execution_money_entries VALUES(?,?,?,?)")
                .bind(execution)
                .bind(revision)
                .bind(target)
                .bind(delta)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        Self::record_fee_fact_in(
            tx,
            execution,
            revision,
            crate::fee_facts::FeeObservation {
                pricing,
                money,
                transport_confirmed,
                unsupported_billing: response.unsupported_billing,
                api_reported: response.reported_fee_nano_usd.is_some(),
            },
        )
        .await?;
        for account in accounts {
            let id: String = account.get(0);
            let unit: String = account.get(1);
            let target = match unit.as_str() {
                "money" => money,
                "tokens" => tokens.map(|t| t.total_tokens()).transpose()?,
                "requests" => transport_confirmed.then_some(1),
                _ => return Err(Error::Storage),
            };
            if let Some(target) = target {
                Self::settle_in(tx, execution, &id, revision, target).await?;
            } else {
                sqlx::query("UPDATE reservations SET state='Unknown' WHERE execution_id=? AND account_id=? AND state='Held'")
                    .bind(execution).bind(id).execute(&mut **tx).await.map_err(storage)?;
            }
        }
        let unknown: i64 = sqlx::query_scalar("SELECT count(*) FROM reservations WHERE execution_id=? AND state IN ('Held','Unknown')")
            .bind(execution).fetch_one(&mut **tx).await.map_err(storage)?;
        sqlx::query("UPDATE executions SET transport_status=CASE WHEN transport_status='Responded' THEN transport_status ELSE ? END,result_status=CASE WHEN result_status IN ('Pending','Missing') THEN ? ELSE result_status END,usage_status=? WHERE id=?")
            .bind(if transport_confirmed { "Responded" } else { "Interrupted" })
            .bind(result_status).bind(if unknown==0 { "Complete" } else { "Partial" })
            .bind(execution).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }
    /// The one execution fee, not the sum of four constraint ledgers.
    pub async fn execution_money_total(&self, execution: &str) -> Result<Option<i64>, Error> {
        sqlx::query_scalar("SELECT target FROM execution_money_entries WHERE execution_id=? ORDER BY revision DESC LIMIT 1")
            .bind(execution).fetch_optional(&self.pool).await.map_err(storage)
    }
}

// Older receipts omitted diagnostic categories. Compare every original fact,
// retaining the original receipt verbatim; never backfill a guessed category.
fn same_recorded_evidence(prior: &str, next: &str) -> bool {
    if prior == next {
        return true;
    }
    let (Ok(prior), Ok(mut next)) = (
        serde_json::from_str::<serde_json::Value>(prior),
        serde_json::from_str::<serde_json::Value>(next),
    ) else {
        return false;
    };
    if prior.get("billingRejection").is_none() {
        if let Some(object) = next.as_object_mut() {
            object.remove("billingRejection");
        }
    }
    if prior.get("resultFailure").is_none() {
        if let Some(object) = next.as_object_mut() {
            object.remove("resultFailure");
        }
    }
    prior == next
}

#[cfg(test)]
mod tests {
    use super::same_recorded_evidence;
    #[test]
    fn old_receipts_remain_idempotent_without_replacing_missing_diagnostics() {
        let old = r#"{"usage":"complete","money":null,"unsupportedBilling":true}"#;
        let new = r#"{"usage":"complete","money":null,"unsupportedBilling":true,"billingRejection":{"unknownUsage":true,"serviceTier":false,"output":false,"malformed":false}}"#;
        assert!(same_recorded_evidence(old, new));
        assert!(!same_recorded_evidence(old, &new.replace("null", "1")));
        assert!(!same_recorded_evidence(
            new,
            &new.replace("\"unknownUsage\":true", "\"unknownUsage\":false")
        ));
    }
}
