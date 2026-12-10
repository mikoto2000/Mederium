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
    pub recovery: PlayerMemoryRecovery,
}
#[derive(Serialize)]
pub enum PlayerMemoryRecovery {
    SettingsChanged,
    MethodUpdated,
    PreviousMethodWithProgress,
    ReplanNeeded,
    Incomplete,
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
    pub usage_revision: i64,
}
pub(super) struct AdministrationProjection {
    pub credential_states: Vec<PlayerCredentialState>,
    pub memory_notices: Vec<PlayerMemoryNotice>,
    pub accounting_executions: Vec<PlayerAccountingExecution>,
    pub recovery_response_check_connection_ids: Vec<String>,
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
    let mut recovery_response_check_connection_ids = Vec::new();
    for connection in &catalog.connections {
        if catalog
            .profiles
            .iter()
            .any(|profile| profile.connection_id == connection.id)
        {
            match crate::resource_ledger::ResourceLedger::connection_ready_in(tx, &connection.id)
                .await
            {
                Err(Error::GateClosed) => {
                    recovery_response_check_connection_ids.push(connection.id.clone())
                }
                Err(error) => return Err(error),
                Ok(_) => {}
            }
        }
        credential_states.push(PlayerCredentialState {
            connection_id: connection.id.clone(),
            metadata: crate::credential_commands::credential_state_in(tx, &connection.id).await?,
        });
    }
    let memory_notices = sqlx::query(
        "WITH notices AS (
          SELECT j.id,j.agent_id,j.status,j.failure,j.rowid AS seq,
            j.context_json->>'prompt_revision' = ? AS previous_method,
            (j.context_json->>'agent_revision' IS NOT a.revision
             OR j.context_json->>'world_revision' IS NOT w.revision
             OR j.context_json->>'place' IS NOT l.data->>'markdown'
             OR j.context_json->>'profile_id' IS NOT a.model_profile_id
             OR j.context_json->>'profile_revision' IS NOT p.revision
             OR j.context_json->>'contract_revision' IS NOT (
                SELECT max(v.revision) FROM resource_token_model_versions v
                WHERE v.profile_id=a.model_profile_id)
             OR j.context_json->'options'->>'mode' IS NOT (
                SELECT mode FROM inference_mode WHERE singleton=1)) AS settings_changed
          FROM memory_jobs j JOIN agents a ON a.id=j.agent_id JOIN worlds w ON w.id=a.world_id
          LEFT JOIN places l ON l.world_id=w.id
          LEFT JOIN model_profiles p ON p.id=a.model_profile_id
          WHERE j.status NOT IN ('Committed','Superseded')
         )
         SELECT id,agent_id,status,settings_changed,previous_method,
           previous_method AND EXISTS(
             SELECT 1 FROM memory_steps s WHERE s.job_id=notices.id AND (
               s.status='Accepted' OR (
                 s.status='Prepared' AND EXISTS(
                   SELECT 1 FROM memory_candidates c
                   JOIN resource_effective_usage u ON u.execution_id=c.execution_id
                   WHERE c.execution_id=s.selected_execution_id AND u.total IS NOT NULL
                     AND NOT EXISTS(
                       SELECT 1 FROM resource_required_accounts a
                       WHERE a.execution_id=u.execution_id AND NOT EXISTS(
                         SELECT 1 FROM resource_account_versions v
                         WHERE v.execution_id=a.execution_id AND v.account=a.account
                           AND v.usage_revision=u.revision
                     )
                   )
                 )
               )
             )
           ) AS previous_progress
         FROM notices
         WHERE settings_changed OR failure IS NOT NULL OR status NOT IN ('Ready','Preparing','Running')
         ORDER BY seq DESC LIMIT 100",
    )
    .bind(crate::memory::LEGACY_RESOURCE_SUMMARY_REVISION)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?
    .into_iter()
    .map(|row| PlayerMemoryNotice {
        agent_id: row.get("agent_id"),
        job_id: row.get("id"),
        recovery: if row.get("settings_changed") {
            PlayerMemoryRecovery::SettingsChanged
        } else if matches!(row.get::<&str, _>("status"), "NoProgress" | "ConfigurationBlocked") {
            PlayerMemoryRecovery::ReplanNeeded
        } else if row.get::<Option<bool>, _>("previous_method") == Some(true) {
            if row.get("previous_progress") {
                PlayerMemoryRecovery::PreviousMethodWithProgress
            } else {
                PlayerMemoryRecovery::MethodUpdated
            }
        } else {
            PlayerMemoryRecovery::Incomplete
        },
        status: row.get("status"),
    })
    .collect();
    let rows=sqlx::query("SELECT e.id,e.identity,e.scope,u.total,u.evidence,COALESCE(u.revision,0) usage_revision,EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) unsent,EXISTS(SELECT 1 FROM resource_dispatch_claims d WHERE d.execution_id=e.id) claimed,EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)) unsettled FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id ORDER BY CASE WHEN NOT unsent AND claimed AND u.total IS NULL THEN 0 WHEN NOT unsent AND u.total IS NOT NULL AND unsettled THEN 1 ELSE 3 END,e.created_ms DESC,e.rowid DESC LIMIT 100").fetch_all(&mut **tx).await.map_err(storage)?;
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
            usage_revision: row.get("usage_revision"),
        });
    }
    Ok(AdministrationProjection {
        credential_states,
        memory_notices,
        accounting_executions,
        recovery_response_check_connection_ids,
    })
}
