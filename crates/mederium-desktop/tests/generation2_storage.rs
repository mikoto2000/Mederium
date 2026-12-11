use mederium_desktop::{
    catalog::{AgentDto, WorldDto},
    generation2::Generation2Store,
    resource_ledger::ResidentAssessmentState,
};
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const AGENT: &str = "33333333-3333-4333-8333-333333333333";
fn world() -> WorldDto {
    WorldDto {
        id: WORLD.into(),
        name: "world".into(),
        markdown: "immutable world".into(),
        revision: 0,
        interval_seconds: 180,
        short_memory_capacity: 12000,
        long_memory_capacity: 6000,
    }
}
fn agent() -> AgentDto {
    AgentDto {
        id: AGENT.into(),
        world_id: WORLD.into(),
        name: "resident".into(),
        markdown: "immutable soul".into(),
        revision: 0,
        model_profile_id: None,
        icon_data_url: None,
    }
}

#[tokio::test]
async fn fresh_product_catalog_and_pending_resources_share_one_atomic_database() {
    let dir = std::env::temp_dir().join(format!("mederium-g2-{}", uuid::Uuid::new_v4()));
    let product = Generation2Store::open(&dir).await.unwrap();
    assert!(!product.legacy_data_present());
    assert_eq!(product.lifecycle().await.unwrap(), "Paused");
    product.save_world(world()).await.unwrap();
    let path = dir.join("generation-2/mederium.db");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let old_reservation_tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sqlite_schema WHERE type='table'
         AND name IN ('resource_world_holds', 'resource_energy_holds')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(old_reservation_tables, 0);
    sqlx::raw_sql("CREATE TRIGGER fail_pending BEFORE INSERT ON resource_residents BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&pool).await.unwrap();
    assert!(product.save_agent(agent()).await.is_err());
    assert!(product.catalog().await.unwrap().agents.is_empty());
    assert!(product
        .resources()
        .resource_resident(AGENT)
        .await
        .unwrap()
        .is_none());
    sqlx::raw_sql("DROP TRIGGER fail_pending;")
        .execute(&pool)
        .await
        .unwrap();
    product.save_agent(agent()).await.unwrap();
    assert_eq!(product.catalog().await.unwrap().agents.len(), 1);
    let resident = product
        .resources()
        .resource_resident(AGENT)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resident.state, ResidentAssessmentState::Pending);
    assert!(resident.energy.is_none());
    for (statement, id) in [
        (
            "UPDATE agents SET data=json_set(data,'$.markdown','changed') WHERE id=?",
            AGENT,
        ),
        (
            "UPDATE worlds SET data=json_set(data,'$.markdown','changed') WHERE id=?",
            WORLD,
        ),
    ] {
        assert_eq!(
            sqlx::query(statement)
                .bind(id)
                .execute(&pool)
                .await
                .unwrap()
                .rows_affected(),
            1
        );
    }
    let catalog = product.catalog().await.unwrap();
    assert_eq!(catalog.world.unwrap().markdown, "changed");
    let mut renamed = catalog.agents.into_iter().next().unwrap();
    assert_eq!(renamed.markdown, "changed");
    assert!(
        sqlx::query("UPDATE resource_residents SET world_id=? WHERE agent_id=?")
            .bind("99999999-9999-4999-8999-999999999999")
            .bind(AGENT)
            .execute(&pool)
            .await
            .is_err()
    );
    renamed.name = "renamed".into();
    product.save_agent(renamed).await.unwrap();
    assert_eq!(product.catalog().await.unwrap().agents[0].name, "renamed");
    assert_eq!(
        product
            .resources()
            .resource_resident(AGENT)
            .await
            .unwrap()
            .unwrap()
            .revision,
        1
    );
    let legacy:i64=sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name IN ('budget_accounts','executions','reservations','usage_entries','money_policy','activity_budget_settings')").fetch_one(&pool).await.unwrap();
    assert_eq!(legacy, 0);
    pool.close().await;
    product.close().await;
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(dir.join("generation-2/mederium.lock")).unwrap();
    std::fs::remove_dir(dir.join("generation-2")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[tokio::test]
async fn a_future_generation2_schema_is_refused_without_reset_or_legacy_fallback() {
    let dir = std::env::temp_dir().join(format!("mederium-g2-future-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mederium.db"), b"old untouched").unwrap();
    Generation2Store::open(&dir).await.unwrap().close().await;
    let path = dir.join("generation-2/mederium.db");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_schema VALUES(2,999,'future schema')")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    assert!(matches!(
        Generation2Store::open(&dir).await,
        Err(mederium_domain::Error::Conflict)
    ));
    assert_eq!(
        std::fs::read(dir.join("mederium.db")).unwrap(),
        b"old untouched"
    );
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let future: String = sqlx::query_scalar("SELECT source FROM resource_schema WHERE version=999")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(future, "future schema");
    pool.close().await;
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(dir.join("generation-2/mederium.lock")).unwrap();
    std::fs::remove_dir(dir.join("generation-2")).unwrap();
    std::fs::remove_file(dir.join("mederium.db")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[tokio::test]
async fn legacy_files_are_only_noticed_and_cannot_be_opened_copied_or_used_as_fallback() {
    let dir = std::env::temp_dir().join(format!("mederium-g2-legacy-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["mederium.db", "mederium.db-wal", "mederium.db-shm"] {
        std::fs::write(dir.join(name), b"not sqlite: old data must remain").unwrap();
    }
    let product = Generation2Store::open(&dir).await.unwrap();
    assert!(product.legacy_data_present());
    assert!(product.catalog().await.unwrap().world.is_none());
    assert!(Generation2Store::open(&dir).await.is_err());
    product.close().await;
    for name in ["mederium.db", "mederium.db-wal", "mederium.db-shm"] {
        assert_eq!(
            std::fs::read(dir.join(name)).unwrap(),
            b"not sqlite: old data must remain"
        );
    }
    let reopened = Generation2Store::open(&dir).await.unwrap();
    assert_eq!(reopened.lifecycle().await.unwrap(), "Paused");
    reopened.close().await;
    std::fs::remove_file(dir.join("generation-2/mederium.db")).unwrap();
    std::fs::remove_file(dir.join("generation-2/mederium.lock")).unwrap();
    std::fs::remove_dir(dir.join("generation-2")).unwrap();
    for name in ["mederium.db", "mederium.db-wal", "mederium.db-shm"] {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}
