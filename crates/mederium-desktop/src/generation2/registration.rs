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
        memory: bool,
    ) -> Result<bool, Error> {
        if uuid::Uuid::parse_str(command).is_err() || agent.id.is_empty() || agent.revision != 0 {
            return Err(Error::InvalidInput);
        }
        let agent = catalog::normalize_agent(agent)?;
        // Keep the pre-#211 fingerprint for the requests it represented.
        let bytes = if memory {
            serde_json::to_vec(&(&agent, assess, memory))
        } else {
            serde_json::to_vec(&(&agent, assess))
        }
        .map_err(|_| Error::Storage)?;
        let request = json!({"fingerprint":format!("{:x}",Sha256::digest(bytes))}).to_string();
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
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let current_world: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM worlds WHERE singleton=1 AND id=?)")
                .bind(&agent.world_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if !current_world {
            return Err(Error::Conflict);
        }
        catalog::write_record(&mut tx, Table::Agent, &agent).await?;
        management::register_agent(&mut tx, &agent).await?;
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'RegisterResident',?,?)")
            .bind(command).bind(request).bind(json!({"agentId":agent.id}).to_string()).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(false)
    }
}
