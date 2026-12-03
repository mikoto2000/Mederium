//! Generation-2 diagnostics. Every query uses the existing read-only pool.
use super::*;
use sqlx::{Sqlite, Transaction};
pub(super) async fn validate_generation(pool: &SqlitePool) -> Result<(), Error> {
    let marker: (i64, i64) = sqlx::query_as(
        "SELECT generation,logical_version FROM product_generation WHERE singleton=1",
    )
    .fetch_one(pool)
    .await
    .map_err(storage)?;
    let installed: Vec<(i64, i64, String)> =
        sqlx::query_as("SELECT generation,version,source FROM resource_schema ORDER BY version")
            .fetch_all(pool)
            .await
            .map_err(storage)?;
    if marker != (2, 1)
        || installed.len() != crate::resource_ledger::SCHEMAS.len()
        || installed
            .iter()
            .zip(crate::resource_ledger::SCHEMAS)
            .enumerate()
            .any(|(index, (row, source))| row != &(2, (index + 1) as i64, source.to_owned()))
    {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub(super) async fn energy_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<(String, Option<InspectorEnergy>), Error> {
    let row=sqlx::query("SELECT r.state,a.stamina_level,e.capacity,e.raw,e.held,k.kind FROM resource_residents r LEFT JOIN resident_assessments a ON a.agent_id=r.agent_id LEFT JOIN resident_energy e ON e.agent_id=r.agent_id LEFT JOIN current_activity_kinds k ON k.agent_id=r.agent_id WHERE r.agent_id=?").bind(agent).fetch_one(&mut **tx).await.map_err(storage)?;
    let state: String = row.get("state");
    if state != "Assessed" {
        return Ok((state, None));
    }
    let level: u8 = row
        .try_get::<i64, _>("stamina_level")
        .map_err(storage)?
        .try_into()
        .map_err(|_| Error::Storage)?;
    let energy = mederium_domain::resources::energy::Energy::restore_assessed(
        mederium_domain::resources::energy::StaminaLevel::new(level)?,
        row.try_get("capacity").map_err(storage)?,
        row.try_get("raw").map_err(storage)?,
        row.try_get("held").map_err(storage)?,
    )?;
    Ok((
        state,
        Some(InspectorEnergy {
            stamina_level: level,
            capacity: energy.capacity().to_string(),
            raw: energy.raw().to_string(),
            held: energy.held().to_string(),
            available: energy.available().to_string(),
            fatigue: energy.fatigue().label(),
            activity_kind: row.get("kind"),
        }),
    ))
}
pub(super) async fn budget_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    agent: &str,
) -> Result<serde_json::Value, Error> {
    let world=sqlx::query("SELECT s.mode,s.capacity,s.revision,s.current_period,p.consumed,p.held,(SELECT COALESCE(sum(held),0) FROM world_token_periods old WHERE old.world_id=s.world_id) retained_holds FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period WHERE s.world_id=?").bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.map(|r|serde_json::json!({"mode":r.get::<String,_>("mode"),"limit":r.get::<Option<i64>,_>("capacity").map(|n|n.to_string()),"revision":r.get::<i64,_>("revision"),"periodId":r.get::<String,_>("current_period"),"consumed":r.get::<i64,_>("consumed").to_string(),"held":r.get::<i64,_>("held").to_string(),"retainedHolds":r.get::<i64,_>("retained_holds").to_string()}));
    let rows=sqlx::query("SELECT e.id,e.scope,e.purpose,json_extract(e.identity,'$.connectionName') connection_name,json_extract(e.identity,'$.modelId') model_id,json_extract(e.identity,'$.modelName') model_name,e.reservation_total,u.status,u.total,COALESCE(u.revision,0) usage_revision FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.agent_id=? ORDER BY e.created_ms DESC,e.rowid DESC LIMIT 51").bind(agent).fetch_all(&mut **tx).await.map_err(storage)?;
    let truncated = rows.len() > 50;
    let executions:Vec<_>=rows.into_iter().take(50).map(|r|serde_json::json!({"executionId":r.get::<String,_>("id"),"scope":r.get::<String,_>("scope"),"purpose":r.get::<String,_>("purpose"),"connectionName":r.get::<String,_>("connection_name"),"modelId":r.get::<String,_>("model_id"),"modelName":r.get::<String,_>("model_name"),"reservation":r.get::<i64,_>("reservation_total").to_string(),"usageState":r.get::<Option<String>,_>("status"),"total":r.get::<Option<i64>,_>("total").map(|n|n.to_string()),"usageRevision":r.get::<i64,_>("usage_revision")})).collect();
    Ok(serde_json::json!({"world":world,"executions":executions,"executionsTruncated":truncated}))
}
pub(super) async fn step_accounts_in(
    tx: &mut Transaction<'_, Sqlite>,
    step: &str,
) -> Result<(Vec<InspectorAccount>, bool), Error> {
    let rows=sqlx::query("SELECT e.id,a.account,e.reservation_total,CASE a.account WHEN 'World' THEN w.accounted WHEN 'Energy' THEN n.accounted WHEN 'ConnectionTest' THEN p.accounted END accounted,CASE a.account WHEN 'World' THEN w.held WHEN 'Energy' THEN n.held WHEN 'ConnectionTest' THEN p.held END held,CASE WHEN EXISTS(SELECT 1 FROM resource_unsent_receipts z WHERE z.execution_id=e.id) THEN 'Unsent' WHEN u.total IS NULL THEN 'Unknown' WHEN EXISTS(SELECT 1 FROM resource_account_versions v WHERE v.execution_id=e.id AND v.account=a.account AND v.usage_revision=u.revision) THEN 'Settled' ELSE 'PendingSettlement' END state FROM memory_attempts m JOIN resource_executions e ON e.id=m.execution_id JOIN resource_required_accounts a ON a.execution_id=e.id LEFT JOIN resource_effective_usage u ON u.execution_id=e.id LEFT JOIN resource_world_account_state w ON w.execution_id=e.id LEFT JOIN resource_energy_account_state n ON n.execution_id=e.id LEFT JOIN resource_probe_holds p ON p.execution_id=e.id WHERE m.step_id=? ORDER BY m.generation,a.account LIMIT 641").bind(step).fetch_all(&mut **tx).await.map_err(storage)?;
    let truncated = rows.len() > 640;
    let accounts = rows
        .into_iter()
        .take(640)
        .map(|r| InspectorAccount {
            execution_id: r.get("id"),
            account: r.get("account"),
            reserved: r.get::<i64, _>("reservation_total").to_string(),
            accounted: r.get::<Option<i64>, _>("accounted").map(|n| n.to_string()),
            held: r.get::<Option<i64>, _>("held").map(|n| n.to_string()),
            state: r.get("state"),
        })
        .collect();
    Ok((accounts, truncated))
}
