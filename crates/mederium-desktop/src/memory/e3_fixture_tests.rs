//! Offline attestation of materialized E3 state with the production selector.
//! The test database has no connection to the worker or to an inference service.
use super::*;
use crate::{
    experiment::admission::FixedSummary, memory::payload::summary_request,
    resource_model::ReasoningMode, resource_payload::FrozenResourcePayload,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fixture {
    material: FixedSummary,
    context: Context,
    experiences: Vec<String>,
    parent: Option<String>,
    frontier: i64,
    revision: i64,
    selected_through: i64,
    capacity: [i64; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    name: String,
    soul: String,
    world: String,
    place: String,
    participants: Vec<String>,
}

fn load(material: FixedSummary, root: &std::path::Path) -> Fixture {
    let (name, sha256) = match material {
        FixedSummary::P1 => (
            "P1",
            "9735e3971f7a88a431108f7c3c9ddf4e3765fa3146dc31bd668907cf731cbfc2",
        ),
        FixedSummary::P2 => (
            "P2",
            "4c65a59f0d4637ce1f1a21d82c05bc63cdf4a929db3d5cb728df8b7a1ab34a7a",
        ),
        FixedSummary::P3 => (
            "P3",
            "41239fb402cc09414ace39f8a274feda1c691ef6748163d2f49476e68549b31c",
        ),
        FixedSummary::P3Capacity => unreachable!(),
    };
    let json = std::fs::read_to_string(root.join(format!("{name}.json"))).unwrap();
    assert_eq!(hash(&json), sha256);
    let fixture: Fixture = serde_json::from_str(&json).unwrap();
    assert_eq!(fixture.material, material);
    fixture
}

async fn add_experience(tx: &mut Transaction<'_, Sqlite>, agent: &str, turn: usize, text: &str) {
    let id = format!("e3-turn-{turn}");
    let event = format!("e3-event-{turn}");
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')")
        .bind(&id).bind(turn as i64).execute(&mut **tx).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(agent)
        .bind(&id)
        .execute(&mut **tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Place','UtterancePublished',?)")
        .bind(&event).bind(&id).bind(agent).bind(serde_json::json!({"text":text}).to_string()).execute(&mut **tx).await.unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(agent)
        .bind(&event)
        .execute(&mut **tx)
        .await
        .unwrap();
}

async fn install_head(tx: &mut Transaction<'_, Sqlite>, agent: &str, fixture: &Fixture) {
    let Some(parent) = &fixture.parent else {
        assert_eq!(fixture.revision, 0);
        assert_eq!(fixture.frontier, 0);
        return;
    };
    // A source row needs a job FK. A fresh inert fixture marker carries no past
    // job ID, authority, attempts, approval or ledger state.
    sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status)
                 VALUES('e3-fixture-parent',?,?,0,?,'{}',?,'Superseded')")
        .bind(agent).bind(fixture.revision).bind(fixture.frontier)
        .bind(hash(parent)).execute(&mut **tx).await.unwrap();
    sqlx::query(
        "INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash)
                 VALUES('e3-fixture-source','e3-fixture-parent',0,'PreviousSummary',0,?,?)",
    )
    .bind(parent)
    .bind(hash(parent))
    .execute(&mut **tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO memory_heads VALUES(?,?, 'e3-fixture-source',?)")
        .bind(agent)
        .bind(fixture.revision)
        .bind(fixture.frontier)
        .execute(&mut **tx)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires frozen synthetic E3 fixture files"]
async fn fresh_logical_state_produces_frozen_astra_wires() {
    let root = std::path::PathBuf::from(std::env::var_os("MEDERIUM_E3_FIXTURES").unwrap());
    for material in [FixedSummary::P1, FixedSummary::P2, FixedSummary::P3] {
        let fixture = load(material, &root);
        let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
        let mut catalog = store.catalog().await.unwrap();
        let mut world = catalog.world.take().unwrap();
        world.markdown = fixture.context.world.clone();
        store.save_world(world).await.unwrap();
        let mut place = catalog.place.take().unwrap();
        place.markdown = fixture.context.place.clone();
        store.save_place(place).await.unwrap();
        let mut agent = catalog.agents.remove(0);
        assert_eq!(fixture.context.participants, [fixture.context.name.clone()]);
        agent.name = fixture.context.name.clone();
        agent.markdown = fixture.context.soul.clone();
        store.save_agent(agent.clone()).await.unwrap();
        let pool = &store.resources().pool;
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("UPDATE memberships SET present=1 WHERE agent_id=?")
            .bind(&agent.id)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version)
                     VALUES(?,1,'Provisional',?,?,'resident-memory-capacity-v1')
                     ON CONFLICT(agent_id) DO UPDATE SET short_capacity=excluded.short_capacity,long_capacity=excluded.long_capacity")
            .bind(&agent.id).bind(fixture.capacity[0]).bind(fixture.capacity[1])
            .execute(&mut *tx).await.unwrap();
        install_head(&mut tx, &agent.id, &fixture).await;
        // This offline provider fixture has a small registered max output.
        // The capacity selector does not use that value, and the final native
        // adapter serialization below uses the approved 8,000-token limit.
        let options = MemoryJobOptions {
            token_pressure: false,
            mode: "Native".into(),
            context_limit: 4096,
            target_tokens: 128,
            output_limit: 512,
            measurement_method: "OpenAIExactInputTokens".into(),
            max_depth: 8,
            max_steps: 128,
        };
        for (index, text) in fixture.experiences.iter().enumerate() {
            let turn = index + 1;
            add_experience(&mut tx, &agent.id, turn, text).await;
            if material == FixedSummary::P3 && turn == 372 {
                let mut usage = 0;
                for earlier in 168..=372 {
                    usage += measure_turn_in(&mut tx, &agent.id, &format!("e3-turn-{earlier}"))
                        .await
                        .unwrap()
                        .get();
                }
                assert_eq!(usage, 7949);
                assert_eq!(
                    measure_summary_in(&mut tx, fixture.parent.as_deref().unwrap())
                        .await
                        .unwrap()
                        .get(),
                    2908
                );
            }
            if material == FixedSummary::P3 && [372, 373].contains(&turn) {
                assert!(capture_job_in(&mut tx, "early", &agent.id, &options, None)
                    .await
                    .unwrap()
                    .is_none());
            }
        }
        let job = capture_job_in(&mut tx, "new-job", &agent.id, &options, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(job.compacted_through, fixture.selected_through);
        assert_eq!(job.expected_head_revision, fixture.revision);
        assert_eq!(job.long_capacity().unwrap().get(), 4000);
        let ranges = job
            .sources
            .iter()
            .map(|source| MemoryRange {
                source_id: source.id.clone(),
                start: 0,
                end: source.text.len(),
            })
            .collect::<Vec<_>>();
        let attest = |retry| {
            let draft = summary_request(&job, &ranges, "offline", 512, Some(0), retry).unwrap();
            let mut wire =
                FrozenResourcePayload::for_summary("gpt-6.3-astra", 8000, &draft.input).unwrap();
            wire.apply_reasoning(ReasoningMode::Low).unwrap();
            wire.payload_sha256().to_string()
        };
        assert_eq!(attest(false), material.generation_sha());
        if material == FixedSummary::P3 {
            assert_eq!(
                attest(true),
                "42f965800e4c8c80db991e0dec8598181f0889af6098d9505f41ca91b5832b6e"
            );
        }
        tx.rollback().await.unwrap();
    }
}
