//! Compiled only into the separate developer build. All queries are read-only.
use super::*;
mod resources;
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
    pub energy: Option<InspectorEnergy>,
    pub assessment_state: String,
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
pub struct InspectorEnergy {
    pub stamina_level: u8,
    pub capacity: String,
    pub raw: String,
    pub available: String,
    pub fatigue: &'static str,
    pub activity_kind: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectorAccount {
    pub execution_id: String,
    pub account: String,
    pub accounted: Option<String>,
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
    pub accounts: Vec<InspectorAccount>,
    pub accounts_truncated: bool,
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
        if let Err(error) = resources::validate_generation(&pool).await {
            pool.close().await;
            return Err(error);
        }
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
                    "SELECT a.id,a.data->>'name' FROM agents a
                     WHERE NOT EXISTS(SELECT 1 FROM resident_deletions d WHERE d.agent_id=a.id)
                     ORDER BY a.id LIMIT 1000",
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
        let (name, soul, world): (String, String, Option<String>) = sqlx::query_as(
            "SELECT a.data->>'name',a.data->>'markdown',a.world_id FROM agents a
             WHERE a.id=? AND NOT EXISTS(SELECT 1 FROM resident_deletions d WHERE d.agent_id=a.id)",
        )
            .bind(agent)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let (assessment_state, energy) = resources::energy_in(&mut tx, agent).await?;
        let head = snapshot::head_in(&mut tx, agent).await?;
        let retained_turns:i64=sqlx::query_scalar("SELECT count(*) FROM resident_memory_turns r WHERE r.agent_id=? AND r.position>? AND r.outcome IS NOT NULL").bind(agent).bind(head.compacted_through).fetch_one(&mut *tx).await.map_err(storage)?;
        let checkpoint: String =
            sqlx::query_scalar("SELECT lifecycle FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let rows=sqlx::query("SELECT e.sequence,e.observation_number,e.visibility,e.kind,e.payload FROM resident_memory_events e WHERE e.agent_id=? AND e.position>? AND e.sequence>? AND ((e.visibility='Place' AND e.kind IN ('ThemeIntroduced','SceneIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')) OR (e.visibility='Self' AND e.subject_agent_id=? AND e.kind IN ('SpeakingIntentDeclared','SpeakingRightGranted','SpeakingRightDenied'))) ORDER BY e.sequence LIMIT 101")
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
        let budget_diagnostics = resources::budget_in(&mut tx, world.as_deref(), agent).await?;
        tx.commit().await.map_err(storage)?;
        Ok(InspectorDetail {
            budget_diagnostics,
            agent_id: agent.to_owned(),
            name,
            soul,
            energy,
            assessment_state,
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
        let output: Option<String> = sqlx::query_scalar(
            "SELECT COALESCE((SELECT text FROM memory_sources WHERE id=s.output_source_id),
                             (SELECT text FROM memory_candidates WHERE execution_id=s.selected_execution_id))
             FROM memory_steps s JOIN memory_jobs j ON j.id=s.job_id
             WHERE s.id=? AND NOT EXISTS(SELECT 1 FROM resident_deletions d WHERE d.agent_id=j.agent_id)",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(Error::InvalidInput)?;
        let step = steps::step_in(&mut tx, id).await?;
        let attempts=sqlx::query("SELECT execution_id,generation,job_generation,state,failure FROM memory_attempts WHERE step_id=? ORDER BY generation DESC LIMIT 128").bind(id).fetch_all(&mut *tx).await.map_err(storage)?.into_iter().map(|r|InspectorAttempt{execution_id:r.get(0),generation:r.get(1),job_generation:r.get(2),state:r.get(3),failure:r.get(4)}).collect();
        let (accounts, accounts_truncated) = resources::step_accounts_in(&mut tx, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(InspectorStepDetail {
            id: step.id,
            ranges: step.ranges,
            input: step.input,
            output,
            attempts,
            accounts,
            accounts_truncated,
        })
    }).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::sample_draft, generation2::Generation2Store};

    #[tokio::test]
    async fn deleted_resident_is_excluded_before_the_list_limit_and_from_details() {
        let directory = tempfile::tempdir().unwrap();
        let store = Generation2Store::open(directory.path()).await.unwrap();
        store.register_samples(sample_draft()).await.unwrap();
        let agents = store.catalog().await.unwrap().agents;
        let deleted = &agents[0];
        let survivor = &agents[1];
        let unaffiliated = &agents[2];
        assert!(deleted.id < survivor.id);
        let mut tx = store.resources().pool.begin().await.unwrap();
        sqlx::raw_sql(
            "UPDATE checkpoint SET lifecycle='Stopped',run_intent=0;
             WITH RECURSIVE fixture(n) AS (
                 SELECT 1 UNION ALL SELECT n+1 FROM fixture WHERE n<999
             )
             INSERT INTO agents(id,revision,world_id,data)
             SELECT printf('!fixture-%04d',n),1,NULL,
                    json_object('id',printf('!fixture-%04d',n),'revision',1,'name','合成住人')
             FROM fixture;",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,
                                     compacted_through,context_json,snapshot_hash,status)
             VALUES('deleted-fixture-job',?,0,0,0,'{}','fixture','Committed')",
        )
        .bind(&deleted.id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO memory_steps(id,job_id,ordinal,depth,ranges_json,input_hash)
             VALUES('deleted-fixture-step','deleted-fixture-job',0,1,'[]','fixture')",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO resource_commands VALUES('delete-fixture','DeleteResident','{}',
                                                  json_object('agentId',?))",
        )
        .bind(&deleted.id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("INSERT INTO resident_deletions VALUES(?,'delete-fixture',?)")
            .bind(&deleted.id)
            .bind(deleted.revision)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        store
            .change_resident_membership(
                uuid::Uuid::new_v4(),
                &unaffiliated.id,
                unaffiliated.revision,
                &crate::generation2::MembershipChange::Unassign,
                || Ok(()),
            )
            .await
            .unwrap();
        store.close().await;

        let inspector =
            MemoryInspector::open_read_only(&directory.path().join("generation-2/mederium.db"))
                .await
                .unwrap();
        let visible = inspector.agents().await.unwrap();
        assert_eq!(visible.len(), 1000);
        assert_eq!(visible.last().unwrap().id, survivor.id);
        assert!(visible.iter().all(|agent| agent.id != deleted.id));
        assert!(matches!(
            inspector.detail(&deleted.id, None, None, 0).await,
            Err(Error::InvalidInput)
        ));
        assert!(matches!(
            inspector.step("deleted-fixture-step").await,
            Err(Error::InvalidInput)
        ));
        let detail = inspector.detail(&survivor.id, None, None, 0).await.unwrap();
        assert_eq!(detail.agent_id, survivor.id);
        assert_eq!(detail.soul, survivor.markdown);
        let detail = inspector
            .detail(&unaffiliated.id, None, None, 0)
            .await
            .unwrap();
        assert_eq!(detail.soul, unaffiliated.markdown);
        assert!(detail.budget_diagnostics["world"].is_null());
        inspector.close().await;
    }

    #[tokio::test]
    async fn inspector_reads_existing_private_data_but_the_connection_cannot_write() {
        let directory =
            std::env::temp_dir().join(format!("mederium-inspector-{}", uuid::Uuid::new_v4()));
        let path = directory.join("generation-2/mederium.db");
        let store = Generation2Store::open(&directory).await.unwrap();
        store.register_samples(sample_draft()).await.unwrap();
        let agent = store.catalog().await.unwrap().agents.remove(0);
        let context = MemoryContext {
            capacity: None,
            options: MemoryJobOptions {
                token_pressure: false,
                mode: "Native".into(),
                context_limit: 8192,
                target_tokens: 512,
                output_limit: 512,
                measurement_method: "OpenAIExactInputTokens".into(),
                max_depth: 16,
                max_steps: 128,
            },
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
            prompt_revision: RESOURCE_SUMMARY_REVISION.into(),
            h1_candidates: Vec::new(),
            #[cfg(test)]
            initial_memory: None,
        };
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,generation,started_steps,status,failure) VALUES('fixture-job',?,0,0,0,?,'fixture',2,3,'LimitReached','MemoryLimitReached')")
            .bind(&agent.id).bind(serde_json::to_string(&context).unwrap()).execute(&store.resources().pool).await.unwrap();
        sqlx::query("INSERT INTO memory_generation_receipts(command_id,job_id,old_generation,new_generation,old_started_steps,old_measurements,max_steps,postprocess_step_id,old_frontier_json,fingerprint) VALUES('fixture-command','fixture-job',1,2,3,0,8,NULL,'[]','fixture')").execute(&store.resources().pool).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1 WHERE singleton=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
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
        assert!(detail.budget_diagnostics["executions"].is_array());
        assert!(detail.energy.is_none());
        assert_eq!(detail.assessment_state, "Pending");
        assert!(detail.budget_diagnostics.get("moneyPolicy").is_none());
        assert_eq!(detail.recorded_activity, "Running");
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
        let unchanged: (String, i64) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(&inspector.pool)
                .await
                .unwrap();
        assert_eq!(unchanged, ("Running".into(), 1));
        inspector.close().await;
        let reopened = Generation2Store::open(&directory).await.unwrap();
        assert_eq!(reopened.catalog().await.unwrap().agents.len(), 3);
        reopened.close().await;
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(directory.join("generation-2/mederium.lock")).unwrap();
        std::fs::remove_dir(directory.join("generation-2")).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
    #[tokio::test]
    async fn inspector_never_creates_or_upgrades_a_missing_or_foreign_store() {
        let path = std::env::temp_dir().join(format!(
            "mederium-foreign-inspector-{}.db",
            uuid::Uuid::new_v4()
        ));
        assert!(MemoryInspector::open_read_only(&path).await.is_err());
        assert!(!path.exists());
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true),
            )
            .await
            .unwrap();
        sqlx::query("CREATE TABLE sentinel(value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO sentinel VALUES('unchanged')")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        let before = std::fs::read(&path).unwrap();
        assert!(MemoryInspector::open_read_only(&path).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_file(path).unwrap();
    }
}
