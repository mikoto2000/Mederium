//! Bounded, read-only recovery metadata. No vault, prompt or private response.
use super::*;
use sqlx::{Sqlite, Transaction};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCredentialState {
    pub connection_id: String,
    pub metadata: crate::credential_commands::CredentialState,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerMemoryNotice {
    pub agent_id: String,
    pub job_id: String,
    pub status: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAccountingExecution {
    pub execution_id: String,
    pub connection_name: String,
    pub model_id: String,
    pub model_name: String,
    pub scope: String,
    pub status: &'static str,
    pub input: Option<String>,
    pub output: Option<String>,
    pub total: Option<String>,
    pub held: String,
    pub reservation: Option<String>,
    pub usage_revision: i64,
    pub overrun_review_required: bool,
}
pub(super) struct AdministrationProjection {
    pub credential_states: Vec<PlayerCredentialState>,
    pub memory_notices: Vec<PlayerMemoryNotice>,
    pub accounting_executions: Vec<PlayerAccountingExecution>,
}
fn named(value: &serde_json::Value, key: &str) -> Result<String, Error> {
    value[key].as_str().map(str::to_owned).ok_or(Error::Storage)
}
fn tokens(value: &serde_json::Value, key: &str) -> Result<Option<String>, Error> {
    match &value[key] {
        serde_json::Value::Null => Ok(None),
        part => part["tokens"]
            .as_i64()
            .filter(|n| *n >= 0)
            .map(|n| Some(n.to_string()))
            .ok_or(Error::Storage),
    }
}
pub(super) async fn project_in(
    tx: &mut Transaction<'_, Sqlite>,
    catalog: &PlayerCatalog,
) -> Result<AdministrationProjection, Error> {
    let mut credential_states = Vec::new();
    for connection in &catalog.connections {
        credential_states.push(PlayerCredentialState {
            connection_id: connection.id.clone(),
            metadata: crate::credential_commands::credential_state_in(tx, &connection.id).await?,
        });
    }
    let memory_notices=sqlx::query("SELECT id,agent_id,status FROM memory_jobs WHERE status NOT IN ('Committed','Superseded') AND (failure IS NOT NULL OR status NOT IN ('Ready','Preparing','Running')) ORDER BY rowid DESC LIMIT 100").fetch_all(&mut **tx).await.map_err(storage)?.into_iter().map(|r|PlayerMemoryNotice{agent_id:r.get("agent_id"),job_id:r.get("id"),status:r.get("status")}).collect();
    let rows=sqlx::query("SELECT e.id,e.identity,e.scope,e.reservation_total,u.total,u.evidence,COALESCE(u.revision,0) usage_revision,CASE e.scope WHEN 'World' THEN w.held WHEN 'ConnectionTest' THEN p.held END held,EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) unsent,EXISTS(SELECT 1 FROM resource_dispatch_claims d WHERE d.execution_id=e.id) claimed,EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)) unsettled,EXISTS(SELECT 1 FROM resource_usage_versions v WHERE v.execution_id=e.id AND e.scope='World' AND v.revision>COALESCE((SELECT max(a.violation_revision) FROM resource_overrun_acks a WHERE a.execution_id=e.id),0) AND (v.total>e.reservation_total OR json_extract(v.evidence,'$.input.tokens')>e.input_upper OR json_extract(v.evidence,'$.output.tokens')>e.output_upper)) overrun_review_required FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id LEFT JOIN resource_world_holds w ON w.execution_id=e.id LEFT JOIN resource_probe_holds p ON p.execution_id=e.id ORDER BY CASE WHEN NOT unsent AND claimed AND u.total IS NULL THEN 0 WHEN NOT unsent AND u.total IS NOT NULL AND unsettled THEN 1 WHEN overrun_review_required THEN 2 ELSE 3 END,e.created_ms DESC,e.rowid DESC LIMIT 100").fetch_all(&mut **tx).await.map_err(storage)?;
    let mut accounting_executions = Vec::new();
    for row in rows {
        let identity: serde_json::Value = decode(row.get("identity"))?;
        let evidence = row
            .get::<Option<String>, _>("evidence")
            .map(decode::<serde_json::Value>)
            .transpose()?;
        let total: Option<i64> = row.get("total");
        let status = if row.get::<bool, _>("unsent") {
            "Unsent"
        } else if total.is_some() && row.get::<bool, _>("unsettled") {
            "PendingSettlement"
        } else if total.is_some() {
            "Known"
        } else if row.get::<bool, _>("claimed") {
            "Unknown"
        } else {
            "Reserved"
        };
        // Missing hold state is corruption, never a fabricated zero balance.
        let held = row.get::<Option<i64>, _>("held").ok_or(Error::Storage)?;
        accounting_executions.push(PlayerAccountingExecution {
            execution_id: row.get("id"),
            connection_name: named(&identity, "connectionName")?,
            model_id: named(&identity, "modelId")?,
            model_name: named(&identity, "modelName")?,
            scope: row.get("scope"),
            status,
            input: evidence
                .as_ref()
                .map(|v| tokens(v, "input"))
                .transpose()?
                .flatten(),
            output: evidence
                .as_ref()
                .map(|v| tokens(v, "output"))
                .transpose()?
                .flatten(),
            total: total.map(|n| n.to_string()),
            held: held.to_string(),
            reservation: row
                .get::<Option<i64>, _>("reservation_total")
                .map(|n| n.to_string()),
            usage_revision: row.get("usage_revision"),
            overrun_review_required: row.get("overrun_review_required"),
        });
    }
    Ok(AdministrationProjection {
        credential_states,
        memory_notices,
        accounting_executions,
    })
}
