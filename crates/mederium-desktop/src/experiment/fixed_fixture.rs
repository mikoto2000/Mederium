//! Bounded logical seed for the three signed E3 fixture phases.
use super::*;
use admission::FixedSummary;
use sqlx::{Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Fixture {
    pub(crate) material: FixedSummary,
    pub(crate) context: Context,
    pub(crate) experiences: Vec<String>,
    pub(crate) parent: Option<String>,
    pub(crate) frontier: i64,
    pub(crate) revision: i64,
    pub(crate) selected_through: i64,
    pub(crate) capacity: [i64; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Context {
    pub(crate) name: String,
    pub(crate) soul: String,
    pub(crate) world: String,
    pub(crate) place: String,
    pub(crate) participants: Vec<String>,
}

pub(crate) async fn add_experience(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    turn: usize,
    text: &str,
) -> Result<(), Error> {
    let id = format!("e3-turn-{turn}");
    let event = format!("e3-event-{turn}");
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')")
        .bind(&id).bind(turn as i64).execute(&mut **tx).await.map_err(storage)?;
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(agent)
        .bind(&id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Place','UtterancePublished',?)")
        .bind(&event).bind(&id).bind(agent).bind(serde_json::json!({"text":text}).to_string()).execute(&mut **tx).await.map_err(storage)?;
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(agent)
        .bind(&event)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(crate) async fn install_head(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    fixture: &Fixture,
) -> Result<(), Error> {
    let Some(parent) = &fixture.parent else {
        return Ok(());
    };
    // A source row needs a job FK. A fresh inert fixture marker carries no past
    // job ID, authority, attempts, approval or ledger state.
    sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status)
                 VALUES('e3-fixture-parent',?,?,0,?,'{}',?,'Superseded')")
        .bind(agent).bind(fixture.revision).bind(fixture.frontier)
        .bind(hash(parent)).execute(&mut **tx).await.map_err(storage)?;
    sqlx::query(
        "INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash)
                 VALUES('e3-fixture-source','e3-fixture-parent',0,'PreviousSummary',0,?,?)",
    )
    .bind(parent)
    .bind(hash(parent))
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query("INSERT INTO memory_heads VALUES(?,?, 'e3-fixture-source',?)")
        .bind(agent)
        .bind(fixture.revision)
        .bind(fixture.frontier)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

impl Fixture {
    pub(crate) fn parse(material: FixedSummary, json: &str) -> Result<Self, Error> {
        let sha256 = match material {
            FixedSummary::P1 => "9735e3971f7a88a431108f7c3c9ddf4e3765fa3146dc31bd668907cf731cbfc2",
            FixedSummary::P2 => "4c65a59f0d4637ce1f1a21d82c05bc63cdf4a929db3d5cb728df8b7a1ab34a7a",
            FixedSummary::P3 | FixedSummary::P3Capacity => {
                "41239fb402cc09414ace39f8a274feda1c691ef6748163d2f49476e68549b31c"
            }
        };
        if hash(json) != sha256 {
            return Err(Error::InvalidInput);
        }
        let fixture: Self = serde_json::from_str(json).map_err(|_| Error::InvalidInput)?;
        let stored = if material == FixedSummary::P3Capacity {
            FixedSummary::P3
        } else {
            material
        };
        if fixture.material != stored
            || fixture.experiences.len() as i64 != material.turn()
            || !(fixture.frontier < fixture.selected_through
                && fixture.selected_through <= material.turn())
        {
            return Err(Error::InvalidInput);
        }
        Ok(fixture)
    }

    pub(super) fn matches(&self, definitions: &Definitions) -> bool {
        let [agent] = definitions.agents.as_slice() else {
            return false;
        };
        self.context.name == agent.name
            && self.context.soul == agent.markdown
            && self.context.world == definitions.world.markdown
            && self.context.place == definitions.place.markdown
            && self.context.participants.as_slice() == [agent.name.as_str()]
    }

    pub(super) async fn install(&self, driver: &Driver) -> Result<(), Error> {
        let store = driver.store();
        let catalog = store.catalog().await?;
        let [agent] = catalog.agents.as_slice() else {
            return Err(Error::InvalidInput);
        };
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let (capacity, long): (i64, i64) = sqlx::query_as(
            "SELECT short_capacity,long_capacity FROM resident_memory_traits WHERE agent_id=?",
        )
        .bind(&agent.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if [capacity, long] != self.capacity {
            return Err(Error::GateClosed);
        }
        install_head(&mut tx, &agent.id, self).await?;
        for (index, text) in self.experiences.iter().enumerate() {
            add_experience(&mut tx, &agent.id, index + 1, text).await?;
        }
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires frozen synthetic E3 fixture files"]
    async fn worker_prepares_only_the_new_fixed_trial() {
        let dir = std::path::PathBuf::from(std::env::var_os("MEDERIUM_E3_FIXTURES").unwrap());
        for (material, name) in [
            (FixedSummary::P1, "P1"),
            (FixedSummary::P2, "P2"),
            (FixedSummary::P3, "P3"),
            (FixedSummary::P3Capacity, "P3"),
        ] {
            let raw = std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap();
            assert!(Fixture::parse(material, &(raw.clone() + " ")).is_err());
            let source = Fixture::parse(material, &raw).unwrap();
            let trial_id = Uuid::new_v4();
            let mut worker = Worker {
                trial: Trial::create(Uuid::new_v4(), trial_id).unwrap(),
                trial_id,
                owner_epoch: Uuid::new_v4(),
                started: std::time::Instant::now(),
                revision: 0,
                driver: None,
                blocked: false,
                initialization: None,
                running: None,
            };
            let world = Uuid::new_v4();
            let defs = json!({"contractVersion": PRODUCT_CONTRACT,
                "world":{"id":world,"name":"E3","revision":0,"intervalSeconds":180,"markdown":source.context.world},
                "place":{"id":Uuid::new_v4(),"worldId":world,"name":"E3","revision":0,"markdown":source.context.place},
                "agents":[{"id":Uuid::new_v4(),"worldId":world,"name":source.context.name,"revision":0,
                           "markdown":source.context.soul,"modelProfileId":null,"iconDataUrl":null}]
            });
            let profile = Uuid::new_v4();
            let request: Initialize = serde_json::from_value(json!({
                "fixedFixture":raw,
                "definitionsDigest":hash(&defs.to_string()),"settingsVersion":1,
                "approvalRef":Uuid::new_v4(),"definitions":defs,"fakeSettings":null,
                "httpsPlan":{"planDigest":"a".repeat(64),"phases":[{"target":material.turn(),
                    "grantDigest":"b".repeat(64),"fixedSummary":material}]},
                "httpsSettings":{"worldTokenLimit":10000000,"models":[{
                    "connectionId":Uuid::new_v4(),"profileId":profile,"model":"fixture-astra-2026-01-01",
                    "route":"https://api.openai.com/v1","authMode":"bearer",
                    "contextLimit":50000,"maxOutputTokens":8000,"inputMethod":"OpenAIExactInputTokens",
                    "routePolicy":{"addresses":["127.0.0.1:443"]}
                }]}
            })).unwrap();
            let ack = Box::pin(worker.initialize(request, Uuid::new_v4(), "c".repeat(64)))
                .await
                .unwrap();
            assert_eq!(ack["state"], "Paused");
            let driver = worker.driver.as_ref().unwrap();
            let progress = driver.experiment_progress().await.unwrap();
            assert!(progress.ready_stopped);
            assert_eq!(progress.last_turn_number, Some(material.turn()));
            let store = driver.store();
            let agent = store.catalog().await.unwrap().agents.remove(0);
            assert_eq!(agent.model_profile_id, Some(profile.to_string()));
            let head: Option<(i64, i64, String)> = sqlx::query_as(
                "SELECT h.revision,h.compacted_through,s.text FROM memory_heads h
                 JOIN memory_sources s ON s.id=h.summary_source_id WHERE h.agent_id=?",
            )
            .bind(&agent.id)
            .fetch_optional(&store.resources().pool)
            .await
            .unwrap();
            assert_eq!(
                head,
                source
                    .parent
                    .map(|parent| (source.revision, source.frontier, parent))
            );
            let old_jobs: i64 =
                sqlx::query_scalar("SELECT count(*) FROM memory_jobs WHERE status!='Superseded'")
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
            assert_eq!(old_jobs, 0);
            let setup_purposes: Vec<String> =
                sqlx::query_scalar("SELECT purpose FROM resource_executions ORDER BY purpose")
                    .fetch_all(&store.resources().pool)
                    .await
                    .unwrap();
            assert_eq!(setup_purposes, ["MemoryTraits", "Stamina"]);
            let params = serde_json::value::to_raw_value(&json!({
                "id": Uuid::new_v4(), "version": 1,
            }))
            .unwrap();
            let denied = worker
                .fixed_summary(&Request {
                    protocol_version: VERSION,
                    trial_id,
                    operation_id: Uuid::new_v4(),
                    expected_revision: Some(1),
                    method: "runFixedSummary",
                    params: &params,
                })
                .await;
            assert_eq!(denied, Err("ReadinessBlocked"));
            let alias: https::Model = serde_json::from_value(json!({
                "connectionId":Uuid::new_v4(),"profileId":Uuid::new_v4(),"model":"gpt-6.3-astra",
                "route":"https://api.openai.com/v1","authMode":"bearer",
                "contextLimit":50000,"maxOutputTokens":8000,"inputMethod":"OpenAIExactInputTokens",
                "routePolicy":{"addresses":["127.0.0.1:443"]}
            }))
            .unwrap();
            // Exercise the real product registration guard without DNS or wire I/O.
            assert_eq!(
                alias.register(driver).await,
                Err(Error::ModelFixedSnapshotRequired)
            );
            worker.close().await;
        }
    }
}
