//! Observed activity compatibility is separate from authorization to dispatch.
use crate::{
    response_contract::{ParsedResponse, UsageEvidence},
    storage::SqliteStore,
};
use mederium_domain::Error;
use serde::Serialize;
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionMethodView {
    pub profile_id: String,
    pub requests: bool,
    pub tokens: bool,
    pub reason: String,
}
impl SqliteStore {
    pub(crate) async fn record_method_failure_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
    ) -> Result<(), Error> {
        Self::record_method_evidence_in(
            tx,
            execution,
            &ParsedResponse {
                reported_fee_nano_usd: None,
                result: Err(crate::response_contract::ResultFailure::Missing),
                usage: UsageEvidence::Missing,
                unsupported_billing: false,
                billing_rejection: Default::default(),
            },
        )
        .await
    }
    pub(crate) async fn record_method_evidence_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
        response: &ParsedResponse,
    ) -> Result<(), Error> {
        let row=sqlx::query("SELECT profile_id,json_extract(snapshot_json,'$.profile.revision'),json_extract(snapshot_json,'$.connection.revision'),contract_revision,json_extract(snapshot_json,'$.count_execution') IS NOT NULL FROM native_execution_bindings WHERE execution_id=? AND json_extract(snapshot_json,'$.purpose')='ConnectionTest' AND json_extract(snapshot_json,'$.count_for') IS NULL").bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
        let Some(row) = row else {
            return Ok(());
        };
        let success = response
            .result
            .as_ref()
            .is_ok_and(|text| crate::purpose_contract::parse_decision(text).is_ok());
        let valid_usage = matches!(response.usage, UsageEvidence::Complete(_));
        let failed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM native_token_bound_failures WHERE execution_id=?)",
        )
        .bind(execution)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        let safe: bool = row.get::<bool, _>(4) && !failed;
        let tokens = success && valid_usage && safe;
        let reason = if !success {
            "InferenceOrFormatFailed"
        } else if !valid_usage {
            "UsageUnavailable"
        } else if !safe {
            "TokenBoundUnproven"
        } else {
            "VerifiedUsageAndBound"
        };
        sqlx::query("INSERT INTO connection_method_evidence VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(profile_id) DO UPDATE SET execution_id=excluded.execution_id,profile_revision=excluded.profile_revision,connection_revision=excluded.connection_revision,contract_revision=excluded.contract_revision,requests=excluded.requests,tokens=excluded.tokens,reason=excluded.reason").bind(row.get::<String,_>(0)).bind(execution).bind(row.get::<i64,_>(1)).bind(row.get::<i64,_>(2)).bind(row.get::<i64,_>(3)).bind(success).bind(tokens).bind(reason).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }
    pub async fn connection_methods(&self) -> Result<Vec<ConnectionMethodView>, Error> {
        let rows=sqlx::query("SELECT e.profile_id,e.requests,e.tokens,e.reason FROM connection_method_evidence e JOIN model_profiles p ON p.id=e.profile_id JOIN connections c ON c.id=p.connection_id WHERE p.revision=e.profile_revision AND c.revision=e.connection_revision AND e.contract_revision=(SELECT max(revision) FROM model_contract_versions WHERE profile_id=e.profile_id)").fetch_all(&self.pool).await.map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|row| ConnectionMethodView {
                profile_id: row.get(0),
                requests: row.get(1),
                tokens: row.get(2),
                reason: row.get(3),
            })
            .collect())
    }
    pub(crate) async fn check_activity_method_in(
        tx: &mut Transaction<'_, Sqlite>,
        profile: &str,
        unit: mederium_domain::budget::BudgetUnit,
    ) -> Result<(), Error> {
        use mederium_domain::budget::BudgetUnit;
        if unit == BudgetUnit::MoneyNanoUsd {
            return Err(Error::GateClosed);
        }
        let row=sqlx::query("SELECT e.requests,e.tokens FROM connection_method_evidence e JOIN model_profiles p ON p.id=e.profile_id JOIN connections c ON c.id=p.connection_id WHERE e.profile_id=? AND p.revision=e.profile_revision AND c.revision=e.connection_revision AND e.contract_revision=(SELECT max(revision) FROM model_contract_versions WHERE profile_id=e.profile_id)").bind(profile).fetch_optional(&mut **tx).await.map_err(storage)?;
        if let Some(row) = row {
            if !row.get::<bool, _>(if unit == BudgetUnit::Tokens { 1 } else { 0 }) {
                return Err(Error::GateClosed);
            }
        }
        // Existing verified contracts retain their old exact-count path. No new
        // heuristic token proof is invented when a profile has not yet been tested.
        Ok(())
    }
}
