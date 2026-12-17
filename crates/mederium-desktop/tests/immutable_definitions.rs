#[path = "support/world_retirement_migration.rs"]
mod world_retirement_migration;

use mederium_desktop::{
    generation2::Generation2Store, resource_management::ResourceChange as Change,
};
use mederium_domain::Error;

#[tokio::test]
async fn catalog_can_write_definitions_and_metadata_and_place() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(mederium_desktop::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let agent = catalog.agents[0].clone();
    let mut changed_world = world.clone();
    changed_world.markdown.push_str("\nreplacement world");
    store.save_world(changed_world.clone()).await.unwrap();
    let mut changed_agent = agent.clone();
    changed_agent.markdown.push_str("\nreplacement soul");
    store.save_agent(changed_agent.clone()).await.unwrap();
    let mut renamed_world = changed_world.clone();
    renamed_world.revision += 1;
    renamed_world.name = "表示名だけ".into();
    store.save_world(renamed_world).await.unwrap();
    let mut renamed_agent = changed_agent.clone();
    renamed_agent.revision += 1;
    renamed_agent.name = "別の表示名".into();
    store.save_agent(renamed_agent).await.unwrap();
    let mut place = catalog.place.unwrap();
    place.markdown.push_str("\n雨が降っている。");
    store.save_place(place.clone()).await.unwrap();
    let after = store.catalog().await.unwrap();
    assert_eq!(after.world.unwrap().markdown, changed_world.markdown);
    assert_eq!(after.agents[0].markdown, changed_agent.markdown);
    assert_eq!(after.agents[0].name, "別の表示名");
    assert_eq!(after.place.unwrap().markdown, place.markdown);
}

#[tokio::test]
async fn management_rejects_registered_and_pending_initial_body_replacement() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(mederium_desktop::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let mut world = catalog.world.unwrap();
    world.markdown.push_str("\nnot allowed");
    assert_eq!(
        store
            .accept_resource_change("change-world", Change::World(world), 1, 1)
            .await,
        Err(Error::Conflict)
    );
    let mut agent = catalog.agents[0].clone();
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    agent.markdown = "draft edited before confirmation".into();
    store
        .accept_resource_change("register", Change::Agent(agent.clone()), 0, 0)
        .await
        .unwrap();
    let mut direct_replacement = agent.clone();
    direct_replacement.markdown = "different soul through direct DTO".into();
    assert_eq!(
        store.save_agent(direct_replacement).await,
        Err(Error::Conflict)
    );
    let mut replacement = agent.clone();
    replacement.revision = 1;
    replacement.markdown = "different pending soul".into();
    assert_eq!(
        store
            .accept_resource_change("replace-pending", Change::Agent(replacement), 1, 0)
            .await,
        Err(Error::Conflict)
    );
    store.apply_resource_management_boundary().await.unwrap();
    let saved = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|a| a.id == agent.id)
        .unwrap();
    assert_eq!(saved.markdown, agent.markdown);
}

#[tokio::test]
async fn sqlite_body_updates_survive_reopening() {
    let path = std::env::temp_dir().join(format!("mederium-immutable-{}", uuid::Uuid::new_v4()));
    let store = Generation2Store::open(&path).await.unwrap();
    store
        .register_samples(mederium_desktop::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let agent = catalog.agents[0].clone();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(path.join("generation-2/mederium.db")),
    )
    .await
    .unwrap();
    // Reconstruct the prior version of the product schema around existing rows.
    let prior_schema = include_str!("../schema/resources_0015.sql");
    let offset = prior_schema
        .find("CREATE TRIGGER immutable_world_markdown_update")
        .unwrap();
    let (triggers, _) = prior_schema[offset..]
        .split_once("CREATE TABLE current_activity_kinds")
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    world_retirement_migration::rewind_world_retirement(&mut tx).await;
    sqlx::raw_sql(triggers).execute(&mut *tx).await.unwrap();
    sqlx::raw_sql("DROP TRIGGER resource_resident_identity_immutable; CREATE TRIGGER resource_resident_source_immutable BEFORE UPDATE OF agent_id,world_id,soul_sha256,empty_soul ON resource_residents BEGIN SELECT RAISE(ABORT,'ResidentSourceImmutable'); END;")
        .execute(&mut *tx).await.unwrap();
    sqlx::raw_sql("DROP TABLE memory_capacity_retries; DROP TABLE memory_capacity_legacy_jobs; DROP TABLE resident_memory_traits; DROP TABLE memory_summary_capacity; DROP TABLE memory_turn_capacity; UPDATE worlds SET data=json_set(data,'$.memoryTurns',100,'$.compressionPercent',20); DROP TABLE resource_memory_trait_failures; DROP TABLE resource_decision_output_limits; DROP TABLE resource_decision_corrections; DROP TABLE resource_decision_failures; DROP TABLE resource_generation_timings; DROP TABLE resource_generation_timeouts; DROP VIEW active_model_profiles; DROP TABLE speech_energy_debits; DROP TABLE retired_model_profiles; DROP TABLE memory_h1_commits; DROP TABLE memory_h1_reset_required; DROP TABLE memory_h1_results; DELETE FROM resource_schema WHERE version>=36")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    store.close().await;

    let migrated = Generation2Store::open(&path).await.unwrap();
    let preserved = migrated.catalog().await.unwrap();
    assert_eq!(preserved.world.unwrap().markdown, world.markdown);
    assert_eq!(preserved.agents[0].markdown, agent.markdown);
    let capacity: (String, i64, i64) = sqlx::query_as(
        "SELECT origin,short_capacity,long_capacity FROM resident_memory_traits WHERE agent_id=?",
    )
    .bind(&agent.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(capacity, ("Provisional".into(), 12_000, 6_000));
    let evaluations: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resource_executions WHERE purpose='MemoryTraits'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(evaluations, 0);
    let restrictions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sqlite_schema WHERE type='trigger' AND name GLOB 'immutable_*_markdown_*'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(restrictions, 0);
    for (update, id) in [
        (
            "UPDATE worlds SET data=json_set(data,'$.markdown','replaced') WHERE id=?",
            &world.id,
        ),
        (
            "UPDATE agents SET data=json_set(data,'$.markdown','replaced') WHERE id=?",
            &agent.id,
        ),
    ] {
        sqlx::query(update).bind(id).execute(&pool).await.unwrap();
    }
    pool.close().await;
    migrated.close().await;
    let reopened = Generation2Store::open(&path).await.unwrap();
    let saved = reopened.catalog().await.unwrap();
    assert_eq!(saved.world.unwrap().markdown, "replaced");
    assert_eq!(saved.agents[0].markdown, "replaced");
    reopened.close().await;
    cleanup(&path);
}

#[tokio::test]
async fn soul_change_and_metadata_rename_preserve_experiences_memory_and_activity() {
    // Persisted current-G2 history only; this is not a C5 normal turn.
    let directory =
        std::env::temp_dir().join(format!("mederium-immutable-{}", uuid::Uuid::new_v4()));
    let store = Generation2Store::open(&directory).await.unwrap();
    store
        .register_samples(mederium_desktop::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let agent = catalog.agents[0].clone();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(directory.join("generation-2/mederium.db"))
            .foreign_keys(true),
    )
    .await
    .unwrap();
    let turn = uuid::Uuid::new_v4().to_string();
    let event = uuid::Uuid::new_v4().to_string();
    let archive = serde_json::json!({"worldId":agent.world_id,"sourceHash":"a".repeat(64),"agents":[{"id":agent.id,"name":agent.name}]}).to_string();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome,terminal_result) VALUES(?,1,?,?,'silent','{}')")
        .bind(&turn).bind(archive).bind(serde_json::json!([agent.id]).to_string()).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Self','DecisionRecorded',?)")
        .bind(&event).bind(&turn).bind(&agent.id).bind(serde_json::json!({"wants":false,"desire":0,"reason":"PRIVATE-FIXTURE-REASON"}).to_string()).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent.id)
        .bind(&turn)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&agent.id)
        .bind(&event)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO current_activities VALUES(?,'庭を眺めている',?)")
        .bind(&agent.id)
        .bind(&turn)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO current_activity_kinds VALUES(?,'NORMAL',?)")
        .bind(&agent.id)
        .bind(&turn)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT OR IGNORE INTO memory_heads(agent_id) VALUES(?)")
        .bind(&agent.id)
        .execute(&pool)
        .await
        .unwrap();
    let before = durable_state(&pool).await;
    let mut bad = agent.clone();
    bad.markdown.push_str("different");
    store.save_agent(bad).await.unwrap();
    let mut renamed = store.catalog().await.unwrap().agents.remove(0);
    renamed.name = "新しい表示名".into();
    store.save_agent(renamed).await.unwrap();
    assert_eq!(durable_state(&pool).await, before);
    assert!(
        !serde_json::to_string(&store.player_snapshot().await.unwrap())
            .unwrap()
            .contains("PRIVATE-FIXTURE-REASON")
    );
    pool.close().await;
    store.close().await;
    cleanup(&directory);
}

async fn durable_state(pool: &sqlx::SqlitePool) -> Vec<String> {
    let mut rows = Vec::new();
    for query in [
        "SELECT json_array(id,number,snapshot,participant_ids,outcome,terminal_result) FROM simulation_turns ORDER BY number",
        "SELECT json_array(id,turn_id,subject_agent_id,visibility,kind,payload) FROM simulation_events ORDER BY sequence",
        "SELECT json_array(agent_id,turn_id) FROM experienced_turns ORDER BY agent_id,turn_id",
        "SELECT json_array(agent_id,event_id) FROM agent_experiences ORDER BY agent_id,event_id",
        "SELECT json_array(agent_id,revision,summary_source_id,compacted_through) FROM memory_heads ORDER BY agent_id",
        "SELECT json_array(agent_id,text,turn_id) FROM current_activities ORDER BY agent_id",
        "SELECT json_array(agent_id,kind,turn_id) FROM current_activity_kinds ORDER BY agent_id",
    ] {
        rows.extend(
            sqlx::query_scalar::<_, String>(query)
                .fetch_all(pool)
                .await
                .unwrap(),
        );
    }
    rows
}

fn cleanup(directory: &std::path::Path) {
    assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
    for name in ["mederium.db", "mederium.lock"] {
        std::fs::remove_file(directory.join("generation-2").join(name)).unwrap();
    }
    std::fs::remove_dir(directory.join("generation-2")).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[tokio::test]
async fn sample_draft_is_editable_before_atomic_registration_only() {
    let store = Generation2Store::memory().await.unwrap();
    let mut draft = mederium_desktop::catalog::sample_draft();
    assert!(store.catalog().await.unwrap().world.is_none());
    draft.world.markdown = "reviewed world\r\n".into();
    draft.agents[0].markdown = "reviewed soul\r\n".into();
    store.register_samples(draft.clone()).await.unwrap();
    let saved = store.catalog().await.unwrap();
    assert_eq!(saved.world.unwrap().markdown, draft.world.markdown);
    assert_eq!(saved.agents[0].markdown, draft.agents[0].markdown);
    draft.agents[0].markdown.push_str("overwrite");
    assert_eq!(store.register_samples(draft).await, Err(Error::Conflict));
}

#[tokio::test]
async fn invalid_sample_draft_leaves_no_partial_registration() {
    let store = Generation2Store::memory().await.unwrap();
    let mut draft = mederium_desktop::catalog::sample_draft();
    draft.agents[2].name.clear();
    assert_eq!(
        store.register_samples(draft).await,
        Err(Error::InvalidInput)
    );
    let catalog = store.catalog().await.unwrap();
    assert!(catalog.world.is_none() && catalog.place.is_none() && catalog.agents.is_empty());
}
