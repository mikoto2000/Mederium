use super::*;
use crate::storage::SqliteStore;
use sqlx::{Sqlite, Transaction};

pub(super) async fn validate_execution(
    tx: &mut Transaction<'_, Sqlite>,
    job: &MemoryJob,
    execution: &str,
) -> Result<(), Error> {
    if job.context.prompt_revision == RESOURCE_SUMMARY_REVISION {
        let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions e JOIN resource_dispatch_claims d ON d.execution_id=e.id JOIN resource_header_facts h ON h.execution_id=e.id JOIN resource_communication_facts c ON c.execution_id=e.id JOIN resource_result_facts f ON f.execution_id=e.id JOIN (SELECT execution_id,job_id,step_id FROM resource_memory_wave_executions UNION ALL SELECT x.execution_id,q.job_id,x.step_id FROM resource_memory_recovery_executions x JOIN resource_memory_recovery_approvals q ON q.review_id=x.review_id) w ON w.execution_id=e.id JOIN memory_attempts a ON a.execution_id=e.id JOIN memory_steps s ON s.id=a.step_id AND s.selected_execution_id=a.execution_id WHERE e.id=? AND e.agent_id=? AND e.purpose='Summary' AND w.job_id=? AND w.step_id=s.id AND s.job_id=w.job_id AND h.http_status BETWEEN 200 AND 299 AND c.status='Response' AND f.status='Valid' AND json_extract(e.identity,'$.memoryRevision')=?)").bind(execution).bind(&job.agent_id).bind(&job.id).bind(job.expected_head_revision).fetch_one(&mut **tx).await.map_err(storage)?;
        return if valid {
            Ok(())
        } else {
            Err(Error::GateClosed)
        };
    }
    let fact: (String, String) =
        sqlx::query_as("SELECT transport_status,result_status FROM executions WHERE id=?")
            .bind(execution)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if fact.0 != "Responded" {
        return Err(Error::GateClosed);
    }
    if job.options().mode == "Native" {
        let owned:i64=sqlx::query_scalar("SELECT count(*) FROM native_execution_bindings WHERE execution_id=? AND json_extract(snapshot_json,'$.purpose')='Summary' AND json_extract(snapshot_json,'$.owner.agentId')=?")
            .bind(execution).bind(&job.agent_id).fetch_one(&mut **tx).await.map_err(storage)?;
        if fact.1 != "Valid" || owned != 1 {
            return Err(Error::GateClosed);
        }
    } else {
        let reservations: Vec<(String, String)> =
            sqlx::query_as("SELECT account_id,state FROM reservations WHERE execution_id=?")
                .bind(execution)
                .fetch_all(&mut **tx)
                .await
                .map_err(storage)?;
        if reservations.len() != 1
            || reservations[0] != (format!("mock:{}", job.agent_id), "Settled".into())
        {
            return Err(Error::GateClosed);
        }
        sqlx::query(
            "UPDATE executions SET result_status='Valid',usage_status='Complete' WHERE id=?",
        )
        .bind(execution)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }
    Ok(())
}
impl SqliteStore {
    /// Durable before post-generation token measurement. No staging success,
    /// head update, or authorization to send the request again is implied.
    pub async fn record_memory_candidate(
        &self,
        lease: &MemoryAttempt,
        text: &str,
    ) -> Result<(), Error> {
        if !lease.fresh || text.trim().is_empty() || text.len() > 1024 * 1024 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let job = snapshot::job_in(&mut tx, &lease.job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        let step = steps::step_in(&mut tx, &lease.step_id).await?;
        if step.job_generation != job.generation {
            return Err(Error::Conflict);
        }
        let selected: Option<String> =
            sqlx::query_scalar("SELECT selected_execution_id FROM memory_steps WHERE id=?")
                .bind(&step.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(&job.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if job.generation != lease.job_generation
            || step.generation != lease.step_generation
            || selected.as_deref() != Some(&lease.execution_id)
            || !matches!(status.as_str(), "Running" | "BudgetWaiting")
        {
            return Err(Error::Conflict);
        }
        let prior: Option<String> =
            sqlx::query_scalar("SELECT content_hash FROM memory_candidates WHERE execution_id=?")
                .bind(&lease.execution_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == hash(text) {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        if step.status != "Prepared" {
            return Err(Error::Conflict);
        }
        validate_execution(&mut tx, &job, &lease.execution_id).await?;
        sqlx::query("INSERT INTO memory_candidates VALUES(?,?,?)")
            .bind(&lease.execution_id)
            .bind(text)
            .bind(hash(text))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    /// Restores only postprocessing rights, never send rights, for saved text.
    pub async fn resume_memory_candidate(
        &self,
        step_id: &str,
    ) -> Result<Option<MemoryCandidate>, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let step = steps::step_in(&mut tx, step_id).await?;
        let job = snapshot::job_in(&mut tx, &step.job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        if step.job_generation != job.generation {
            let approved:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_generation_receipts WHERE job_id=? AND new_generation=? AND postprocess_step_id=?)").bind(&job.id).bind(job.generation).bind(&step.id).fetch_one(&mut *tx).await.map_err(storage)?;
            if !approved {
                return Err(Error::Conflict);
            }
        }
        let state: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(&job.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if step.status != "Prepared"
            || !matches!(
                state.as_str(),
                "Running" | "BudgetWaiting" | "ResultMissing"
            )
        {
            return Ok(None);
        }
        let candidate:Option<(String,String,String)>=sqlx::query_as("SELECT c.execution_id,c.text,c.content_hash FROM memory_candidates c JOIN memory_steps s ON s.selected_execution_id=c.execution_id WHERE s.id=?")
            .bind(step_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let Some((execution_id, text, content_hash)) = candidate else {
            return Ok(None);
        };
        if hash(&text) != content_hash {
            return Err(Error::Storage);
        }
        validate_execution(&mut tx, &job, &execution_id).await?;
        sqlx::query("UPDATE memory_jobs SET status='Running',failure=NULL WHERE id=?")
            .bind(&job.id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let attempt = MemoryAttempt {
            job_id: job.id,
            step_id: step.id,
            execution_id,
            job_generation: job.generation,
            step_generation: step.generation,
            fresh: false,
            postprocess: true,
        };
        tx.commit().await.map_err(storage)?;
        Ok(Some(MemoryCandidate { text, attempt }))
    }
}
