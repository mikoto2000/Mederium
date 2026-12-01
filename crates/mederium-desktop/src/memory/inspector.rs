//! Compiled only into the separate developer build. All queries are read-only.
use super::*;
use crate::{catalog::AgentDto, storage::SqliteStore};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Row, SqlitePool,
};
use std::path::Path;

pub struct MemoryInspector {
    pool: SqlitePool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorAgent {
    pub id: String,
    pub name: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorExperience {
    pub sequence: i64,
    pub turn_number: i64,
    pub kind: String,
    pub text: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorSource {
    pub id: String,
    pub ordinal: i64,
    pub kind: String,
    pub turn_number: i64,
    pub text: String,
    pub byte_length: i64,
    pub truncated: bool,
    pub producer_step_id: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorJob {
    pub max_steps: u16,
    pub max_depth: u8,
    pub max_measurements: u16,
    pub id: String,
    pub generation: i64,
    pub status: String,
    pub started_steps: i64,
    pub failure: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorStep {
    pub id: String,
    pub job_generation: i64,
    pub attempt_generation: i64,
    pub depth: i64,
    pub status: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorDetail {
    pub budget_diagnostics: serde_json::Value,
    pub agent_id: String,
    pub name: String,
    pub soul: String,
    pub energy: u8,
    pub recorded_activity: String,
    pub summary: String,
    pub head_revision: i64,
    pub compacted_through: i64,
    pub retained_turns: i64,
    pub experiences: Vec<InspectorExperience>,
    pub jobs: Vec<InspectorJob>,
    pub selected_job_id: Option<String>,
    pub sources: Vec<InspectorSource>,
    pub steps: Vec<InspectorStep>,
    pub next_experience_sequence: Option<i64>,
    pub next_source_ordinal: Option<i64>,
    pub steps_truncated: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorAttempt {
    pub execution_id: String,
    pub generation: i64,
    pub job_generation: i64,
    pub state: String,
    pub failure: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorFee {
    pub execution_id: String,
    pub account_id: String,
    pub unit: String,
    pub reserved: String,
    pub accounted: String,
    pub held: String,
    pub state: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorStepDetail {
    pub id: String,
    pub ranges: Vec<MemoryRange>,
    pub input: String,
    pub output: Option<String>,
    pub attempts: Vec<InspectorAttempt>,
    pub fees: Vec<InspectorFee>,
    pub fees_truncated: bool,
}

impl MemoryInspector {
    pub async fn open_read_only(path: &Path) -> Result<Self, Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .after_connect(|connection, _| {
                Box::pin(async move {
                    sqlx::query("PRAGMA query_only=ON")
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(path)
                    .read_only(true)
                    .create_if_missing(false),
            )
            .await
            .map_err(storage)?;
        Ok(Self { pool })
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
    pub async fn agents(&self) -> Result<Vec<InspectorAgent>, Error> {
        crate::profile::measure(
            crate::profile::Operation::SqliteRead,
            crate::profile::Ids::default(),
            async {
                let rows: Vec<(String, String)> = sqlx::query_as(
                    "SELECT id,json_extract(data,'$.name') FROM agents ORDER BY id LIMIT 1000",
                )
                .fetch_all(&self.pool)
                .await
                .map_err(storage)?;
                Ok(rows
                    .into_iter()
                    .map(|(id, name)| InspectorAgent { id, name })
                    .collect())
            },
        )
        .await
    }
    pub async fn detail(
        &self,
        agent: &str,
        job_id: Option<&str>,
        source_after: Option<i64>,
        experience_after: i64,
    ) -> Result<InspectorDetail, Error> {
        crate::profile::measure(crate::profile::Operation::MemoryRead, crate::profile::Ids::agent(agent), async {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let data: String = sqlx::query_scalar("SELECT data FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let owner: AgentDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
        let mode: String = sqlx::query_scalar("SELECT mode FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let energy = if mode == "Native" {
            let account:Option<String>=sqlx::query_scalar("SELECT account_id FROM budget_account_definitions WHERE agent_id=? AND owner_kind='agent' AND active=1").bind(agent).fetch_optional(&mut *tx).await.map_err(storage)?;
            if let Some(account) = account {
                SqliteStore::current_period_in(&mut tx, &account)
                    .await?
                    .balance
                    .energy()
            } else {
                0
            }
        } else {
            let budget: Option<(i64, i64, i64, i64)> = sqlx::query_as(
                "SELECT base_capacity,grant_total,consumed,held FROM budget_accounts WHERE id=?",
            )
            .bind(format!("mock:{agent}"))
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if let Some((base, granted, consumed, held)) = budget {
                mederium_domain::energy(base, granted, consumed, held, 0)?
            } else {
                0
            }
        };
        let head = snapshot::head_in(&mut tx, agent).await?;
        let retained_turns:i64=sqlx::query_scalar("SELECT count(*) FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=? AND t.number>? AND t.outcome IS NOT NULL").bind(agent).bind(head.compacted_through).fetch_one(&mut *tx).await.map_err(storage)?;
        let checkpoint: String =
            sqlx::query_scalar("SELECT lifecycle FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let rows=sqlx::query("SELECT e.sequence,t.number,e.visibility,e.kind,e.payload FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id JOIN simulation_turns t ON t.id=e.turn_id WHERE x.agent_id=? AND t.number>? AND e.sequence>? AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied'))) ORDER BY e.sequence LIMIT 101")
            .bind(agent).bind(head.compacted_through).bind(experience_after).bind(agent).fetch_all(&mut *tx).await.map_err(storage)?;
        let more_experiences = rows.len() > 100;
        let experiences = rows
            .into_iter()
            .take(100)
            .map(|r| {
                Ok(InspectorExperience {
                    sequence: r.get(0),
                    turn_number: r.get(1),
                    kind: r.get(3),
                    text: snapshot::project(
                        &r.get::<String, _>(2),
                        &r.get::<String, _>(3),
                        &r.get::<String, _>(4),
                    )?,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let next_experience_sequence = if more_experiences {
            experiences.last().map(|e| e.sequence)
        } else {
            None
        };
        let jobs = sqlx::query("SELECT j.id,j.generation,j.status,j.started_steps,j.failure,j.context_json,(SELECT max_steps FROM memory_generation_receipts r WHERE r.job_id=j.id AND r.new_generation=j.generation) FROM memory_jobs j WHERE j.agent_id=? ORDER BY j.rowid DESC LIMIT 100")
            .bind(agent).fetch_all(&mut *tx).await.map_err(storage)?
            .into_iter().map(|r| {
                let context: MemoryContext = serde_json::from_str(&r.get::<String,_>(5)).map_err(|_| Error::Storage)?;
                let continued: Option<u16> = r.try_get(6).map_err(storage)?;
                Ok(InspectorJob { id:r.get(0),generation:r.get(1),status:r.get(2),started_steps:r.get(3),failure:r.get(4),
                    max_steps:continued.unwrap_or(context.options.max_steps),max_depth:context.options.max_depth,max_measurements:1024 })
            }).collect::<Result<Vec<_>,Error>>()?;
        let selected = if let Some(id) = job_id {
            let owned: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM memory_jobs WHERE id=? AND agent_id=?)",
            )
            .bind(id)
            .bind(agent)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if !owned {
                return Err(Error::InvalidInput);
            }
            Some(id.to_owned())
        } else {
            jobs.first().map(|j| j.id.clone())
        };
        let mut sources = vec![];
        let mut steps = vec![];
        let mut next_source_ordinal = None;
        let mut steps_truncated = false;
        if let Some(job) = &selected {
            let rows=sqlx::query("SELECT id,ordinal,kind,turn_number,substr(text,1,16384),length(CAST(text AS BLOB)),producer_step_id FROM memory_sources WHERE job_id=? AND ordinal>? ORDER BY ordinal LIMIT 101").bind(job).bind(source_after.unwrap_or(-1)).fetch_all(&mut *tx).await.map_err(storage)?;
            let more_sources = rows.len() > 100;
            sources = rows
                .into_iter()
                .take(100)
                .map(|r| {
                    let text: String = r.get(4);
                    let byte_length: i64 = r.get(5);
                    InspectorSource {
                        id: r.get(0),
                        ordinal: r.get(1),
                        kind: r.get(2),
                        turn_number: r.get(3),
                        truncated: byte_length > text.len() as i64,
                        text,
                        byte_length,
                        producer_step_id: r.get(6),
                    }
                })
                .collect();
            if more_sources {
                next_source_ordinal = sources.last().map(|s| s.ordinal);
            }
            let rows=sqlx::query("SELECT id,job_generation,generation,depth,status FROM memory_steps WHERE job_id=? ORDER BY ordinal DESC LIMIT 129").bind(job).fetch_all(&mut *tx).await.map_err(storage)?;
            steps_truncated = rows.len() > 128;
            steps = rows
                .into_iter()
                .take(128)
                .map(|r| InspectorStep {
                    id: r.get(0),
                    job_generation: r.get(1),
                    attempt_generation: r.get(2),
                    depth: r.get(3),
                    status: r.get(4),
                })
                .collect();
        }
        // Closed, read-only diagnostic projection. Never return raw snapshots,
        // provider data, keys, credential references or authentication state.
        let rows=sqlx::query("SELECT account_id,unit,active FROM budget_account_definitions WHERE agent_id=? AND owner_kind='agent' ORDER BY active DESC,account_id LIMIT 129").bind(agent).fetch_all(&mut *tx).await.map_err(storage)?;
        let accounts_truncated = rows.len() > 128;
        let mut accounts = Vec::new();
        for row in rows.into_iter().take(128) {
            let id: String = row.get(0);
            let b = SqliteStore::current_period_in(&mut tx, &id).await?.balance;
            accounts.push(serde_json::json!({"id":id,"unit":row.get::<String,_>(1),"active":row.get::<bool,_>(2),"capacity":b.capacity().to_string(),"granted":b.granted().to_string(),"consumed":b.consumed().to_string(),"held":b.held().to_string(),"carriedHolds":b.carried_holds().to_string(),"available":b.available()?.to_string(),"energy":b.energy()}));
        }
        let policy: Option<String> =
            sqlx::query_scalar("SELECT mode FROM money_policies WHERE world_id=?")
                .bind(&owner.world_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        let adapter:Option<String>=sqlx::query_scalar("SELECT json_extract(spec_json,'$.adapter') FROM model_contract_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1").bind(&owner.model_profile_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let method: Option<(bool, bool, String)> = sqlx::query_as(
            "SELECT requests,tokens,reason FROM connection_method_evidence WHERE profile_id=?",
        )
        .bind(&owner.model_profile_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let fees=sqlx::query("SELECT execution_id,source,amount_nano_usd,reason FROM fee_facts WHERE agent_id=? ORDER BY occurred_ms DESC,revision DESC LIMIT 51").bind(agent).fetch_all(&mut *tx).await.map_err(storage)?;
        let fees_truncated = fees.len() > 50;
        let fees:Vec<_>=fees.into_iter().take(50).map(|r|serde_json::json!({"executionId":r.get::<String,_>(0),"source":r.get::<String,_>(1),"amountNanoUsd":r.get::<Option<i64>,_>(2).map(|n|n.to_string()),"reason":r.get::<String,_>(3)})).collect();
        let budget_diagnostics = serde_json::json!({"accounts":accounts,"accountsTruncated":accounts_truncated,"moneyPolicy":policy.unwrap_or_else(||"Unconfigured".into()),"adapter":adapter,"connectionMethodEvidence":method,"fees":fees,"feesTruncated":fees_truncated});
        tx.commit().await.map_err(storage)?;
        Ok(InspectorDetail {
            budget_diagnostics,
            agent_id: owner.id,
            name: owner.name,
            soul: owner.markdown,
            energy,
            recorded_activity: checkpoint,
            summary: head.summary,
            head_revision: head.revision,
            compacted_through: head.compacted_through,
            retained_turns,
            experiences,
            jobs,
            selected_job_id: selected,
            sources,
            steps,
            next_experience_sequence,
            next_source_ordinal,
            steps_truncated,
        })
    }).await
    }
    pub async fn step(&self, id: &str) -> Result<InspectorStepDetail, Error> {
        crate::profile::measure(crate::profile::Operation::MemoryRead, crate::profile::Ids::default(), async {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let step = steps::step_in(&mut tx, id).await?;
        let output:Option<String>=sqlx::query_scalar("SELECT COALESCE((SELECT text FROM memory_sources WHERE id=s.output_source_id),(SELECT text FROM memory_candidates WHERE execution_id=s.selected_execution_id)) FROM memory_steps s WHERE id=?").bind(id).fetch_one(&mut *tx).await.map_err(storage)?;
        let attempts=sqlx::query("SELECT execution_id,generation,job_generation,state,failure FROM memory_attempts WHERE step_id=? ORDER BY generation DESC LIMIT 128").bind(id).fetch_all(&mut *tx).await.map_err(storage)?.into_iter().map(|r|InspectorAttempt{execution_id:r.get(0),generation:r.get(1),job_generation:r.get(2),state:r.get(3),failure:r.get(4)}).collect();
        let rows=sqlx::query("SELECT r.execution_id,r.account_id,r.reserved_amount,r.accounted_total,r.held_remaining,r.state,COALESCE(d.unit,'requests') FROM reservations r JOIN memory_attempts a ON a.execution_id=r.execution_id LEFT JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE a.step_id=? ORDER BY a.generation,r.account_id LIMIT 641").bind(id).fetch_all(&mut *tx).await.map_err(storage)?;
        let fees_truncated = rows.len() > 640;
        let fees = rows
            .into_iter()
            .take(640)
            .map(|r| InspectorFee {
                execution_id: r.get(0),
                account_id: r.get(1),
                unit: r.get(6),
                reserved: r.get::<i64, _>(2).to_string(),
                accounted: r.get::<i64, _>(3).to_string(),
                held: r.get::<i64, _>(4).to_string(),
                state: r.get(5),
            })
            .collect();
        tx.commit().await.map_err(storage)?;
        Ok(InspectorStepDetail {
            id: step.id,
            ranges: step.ranges,
            input: step.input,
            output,
            attempts,
            fees,
            fees_truncated,
        })
    }).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::SqliteStore;
    #[tokio::test]
    async fn inspector_reads_existing_private_data_but_the_connection_cannot_write() {
        let path =
            std::env::temp_dir().join(format!("mederium-inspector-{}.db", uuid::Uuid::new_v4()));
        let store = SqliteStore::open(&path).await.unwrap();
        store.load_samples().await.unwrap();
        let agent = store.catalog().await.unwrap().agents.remove(0);
        let context = MemoryContext {
            options: MemoryJobOptions::mock(false),
            name: agent.name.clone(),
            soul: agent.markdown.clone(),
            world: "fixture".into(),
            place: "fixture".into(),
            participants: vec![],
            agent_revision: 1,
            world_revision: 1,
            profile_id: None,
            profile_revision: None,
            contract_revision: None,
            contract_semantics: None,
            prompt_revision: SUMMARY_REVISION.into(),
        };
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,generation,started_steps,status,failure) VALUES('fixture-job',?,0,0,0,?,'fixture',2,3,'LimitReached','MemoryLimitReached')")
            .bind(&agent.id).bind(serde_json::to_string(&context).unwrap()).execute(&store.pool).await.unwrap();
        sqlx::query("INSERT INTO memory_generation_receipts VALUES('fixture-command','fixture-job',1,2,3,0,8,0,NULL,'[]','fixture')").execute(&store.pool).await.unwrap();
        store.close().await;
        let inspector = MemoryInspector::open_read_only(&path).await.unwrap();
        assert_eq!(inspector.agents().await.unwrap().len(), 3);
        let logdir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let run = crate::profile::ProfileRun::start(&logdir, true).unwrap();
        let detail = run
            .profile()
            .measure(
                crate::profile::Operation::Snapshot,
                crate::profile::Ids::agent(&agent.id),
                inspector.detail(&agent.id, None, None, 0),
            )
            .await
            .unwrap();
        run.finish();
        let log = std::fs::read_to_string(logdir.join("profile-0.jsonl")).unwrap();
        assert!(log.contains("\"operation\":\"memoryRead\""));
        assert!(!log.contains(&agent.markdown));
        assert!(!log.contains("LimitReached"));
        std::fs::remove_dir_all(logdir).unwrap();
        assert!(detail.budget_diagnostics["accounts"].is_array());
        assert_eq!(detail.soul, agent.markdown);
        assert_eq!(detail.jobs[0].status, "LimitReached");
        assert_eq!(detail.jobs[0].started_steps, 3);
        assert_eq!(detail.jobs[0].max_steps, 8);
        assert_eq!(detail.jobs[0].max_depth, 16);
        assert_eq!(detail.jobs[0].max_measurements, 1024);
        assert!(sqlx::query("UPDATE agents SET revision=revision+1")
            .execute(&inspector.pool)
            .await
            .is_err());
        assert!(sqlx::query("DELETE FROM agents")
            .execute(&inspector.pool)
            .await
            .is_err());
        inspector.close().await;
        let reopened = SqliteStore::open(&path).await.unwrap();
        assert_eq!(reopened.catalog().await.unwrap().agents.len(), 3);
        reopened.close().await;
        std::fs::remove_file(path).unwrap();
    }
}
