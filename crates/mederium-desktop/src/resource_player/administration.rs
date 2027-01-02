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
    pub failure: Option<&'static str>,
    pub recovery: PlayerMemoryRecovery,
}
#[derive(Serialize)]
pub enum PlayerMemoryRecovery {
    SettingsChanged,
    ReplanNeeded,
    Incomplete,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAccountingExecution {
    pub execution_id: String,
    pub world_id: Option<String>,
    pub world_name: Option<String>,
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
macro_rules! accounting_query {
    ($suffix:literal) => {
        concat!("WITH facts AS (
    SELECT e.id,e.identity,e.scope,e.world_id AS request_world,e.created_ms,e.rowid AS sequence,
                CASE WHEN e.scope='World' THEN e.world_id END AS world_id,
                w.data->>'name' AS world_name,u.total,u.evidence,COALESCE(u.revision,0) usage_revision,
                EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) unsent,
                EXISTS(SELECT 1 FROM resource_dispatch_claims d WHERE d.execution_id=e.id) claimed,
                EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(
                    SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id
                      AND v.account=a.account AND v.usage_revision=u.revision)) unsettled
         FROM resource_executions e
         LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
         LEFT JOIN worlds w ON e.scope='World' AND w.id=e.world_id
)", $suffix)
    };
}

pub(super) async fn project_in(
    tx: &mut Transaction<'_, Sqlite>,
    catalog: &PlayerCatalog,
    recovery_targets: &[&str],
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
    let memory_notices = memory_notice_rows_in(tx, None, None, 100)
        .await?
        .into_iter()
        .map(|row| PlayerMemoryNotice {
            agent_id: row.get("agent_id"),
            job_id: row.get("id"),
            recovery: if row.get("settings_changed") {
                PlayerMemoryRecovery::SettingsChanged
            } else if matches!(
                row.get::<&str, _>("status"),
                "NoProgress" | "ConfigurationBlocked"
            ) {
                PlayerMemoryRecovery::ReplanNeeded
            } else {
                PlayerMemoryRecovery::Incomplete
            },
            status: row.get("status"),
            failure: match row.get::<Option<&str>, _>("failure") {
                Some("MemorySourceRangeLimit") => Some("MemorySourceRangeLimit"),
                _ => None,
            },
        })
        .collect();
    // Keep exact recovery destinations in the projection even behind a full history.
    let required = serde_json::to_string(recovery_targets).map_err(|_| Error::Storage)?;
    let query = accounting_query!(
        "        SELECT * FROM facts
        ORDER BY CASE WHEN id IN (SELECT value FROM json_each(?)) THEN -1
                      WHEN NOT unsent AND total IS NOT NULL AND unsettled THEN 0
                      WHEN NOT unsent AND claimed AND total IS NULL THEN 1 ELSE 3 END,
                 created_ms DESC,sequence DESC LIMIT ?"
    );
    let accounting_executions = sqlx::query(query)
        .bind(required)
        .bind(100 + recovery_targets.len() as i64)
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?
        .into_iter()
        .map(accounting_execution)
        .collect::<Result<_, _>>()?;
    Ok(AdministrationProjection {
        credential_states,
        memory_notices,
        accounting_executions,
        recovery_response_check_connection_ids,
    })
}

fn accounting_execution(row: sqlx::sqlite::SqliteRow) -> Result<PlayerAccountingExecution, Error> {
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
    Ok(PlayerAccountingExecution {
        execution_id: row.get("id"),
        world_id: row.get("world_id"),
        world_name: row.get("world_name"),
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
    })
}

#[cfg(any(feature = "app-shell", test))]
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UsageReviewQuery {
    /// `None` lists world-independent ConnectionTest records that need
    /// recovery (unknown usage or pending settlement).
    pub world_id: Option<String>,
    pub page: u32,
}

#[cfg(any(feature = "app-shell", test))]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UsageReviewPage {
    pub executions: Vec<PlayerAccountingExecution>,
    pub has_more: bool,
}

#[cfg(any(feature = "app-shell", test))]
pub(crate) async fn usage_review_page(
    ledger: &crate::resource_ledger::ResourceLedger,
    input: &UsageReviewQuery,
) -> Result<UsageReviewPage, Error> {
    if let Some(world) = &input.world_id {
        mederium_domain::configuration::WorldId::parse(world)?;
    }
    const PAGE: i64 = 20;
    let query = accounting_query!(
        "         SELECT * FROM facts
         WHERE (request_world=? OR (? IS NULL AND request_world IS NULL)) AND NOT unsent
            AND ((claimed AND total IS NULL) OR (total IS NOT NULL AND unsettled))
            AND NOT EXISTS(SELECT 1 FROM retired_worlds WHERE id=request_world)
         ORDER BY created_ms DESC,sequence DESC LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query(query)
        .bind(input.world_id.as_deref())
        .bind(input.world_id.as_deref())
        .bind(PAGE + 1)
        .bind(i64::from(input.page) * PAGE)
        .fetch_all(&ledger.pool)
        .await
        .map_err(storage)?;
    Ok(UsageReviewPage {
        has_more: rows.len() > PAGE as usize,
        executions: rows
            .into_iter()
            .take(PAGE as usize)
            .map(accounting_execution)
            .collect::<Result<_, _>>()?,
    })
}

async fn memory_notice_rows_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: Option<&str>,
    place: Option<&str>,
    limit: i64,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, Error> {
    sqlx::query(
        "WITH notices AS (
          SELECT j.id,j.agent_id,j.status,j.failure,j.rowid AS seq,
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
          LEFT JOIN resident_placements rp ON rp.agent_id=a.id
          LEFT JOIN places l ON l.id=rp.place_id
          LEFT JOIN model_profiles p ON p.id=a.model_profile_id
          WHERE ((?3 IS NULL AND w.singleton=1) OR (a.world_id=?3 AND l.id=?4))
            AND j.status NOT IN ('Committed','Superseded') AND j.context_json->>'prompt_revision' IN (?1, ?2)
         )
         SELECT id,agent_id,status,failure,settings_changed
         FROM notices
         WHERE (settings_changed OR failure IS NOT NULL OR status NOT IN ('Ready','Preparing','Running'))
           AND (?3 IS NULL OR (
                (settings_changed OR status IN ('ResultMissing','NoProgress','LimitReached','ConfigurationBlocked'))
                AND EXISTS(
                    SELECT 1 FROM memberships m WHERE m.agent_id=notices.agent_id AND m.present=1
                )
           ))
         ORDER BY seq DESC LIMIT ?5",
    )
    .bind(crate::memory::RESOURCE_SUMMARY_REVISION)
    .bind(crate::memory::h1::REVISION)
    .bind(world)
    .bind(place)
    .bind(limit)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)
}

#[cfg(any(
    test,
    all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
))]
// Match the observation panel's blocking notices. Other notices, such as a
// budget wait with unchanged settings, still belong in Management.
pub(crate) async fn memory_review_needed_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &mederium_domain::configuration::ObservationScope,
) -> Result<bool, Error> {
    Ok(!memory_notice_rows_in(
        tx,
        Some(scope.world_id.as_str()),
        Some(scope.place_id.as_str()),
        1,
    )
    .await?
    .is_empty())
}
