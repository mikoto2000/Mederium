//! Registration consent is consumed by its first native call, never on replay.
use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};
impl Generation2Store {
    pub(crate) async fn register_resident_once(
        &self,
        command: &str,
        agent: AgentDto,
        assess: bool,
    ) -> Result<bool, Error> {
        if uuid::Uuid::parse_str(command).is_err() || agent.id.is_empty() || agent.revision != 0 {
            return Err(Error::InvalidInput);
        }
        let agent = catalog::normalize_agent(agent)?;
        let request=json!({"fingerprint":format!("{:x}",Sha256::digest(serde_json::to_vec(&(&agent,assess)).map_err(|_|Error::Storage)?))}).to_string();
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((operation, prior)) = sqlx::query_as::<_, (String, String)>(
            "SELECT operation,request FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return if operation == "RegisterResident" && prior == request {
                Ok(true)
            } else {
                Err(Error::Conflict)
            };
        }
        SqliteStore::ensure_budget_stopped_in(&mut tx).await?;
        catalog::write_record(&mut tx, Table::Agent, &agent).await?;
        management::register_agent(&mut tx, &agent).await?;
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'RegisterResident',?,?)")
            .bind(command).bind(request).bind(json!({"agentId":agent.id}).to_string()).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(false)
    }
}
