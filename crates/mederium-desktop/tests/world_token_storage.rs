use mederium_desktop::resource_ledger::{ResourceLedger, WorldConfiguration};
use mederium_domain::{
    resources::world::{Cycle, Policy},
    Error,
};
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const C1: &str = "22222222-2222-4222-8222-222222222221";
const C2: &str = "22222222-2222-4222-8222-222222222222";
fn config(policy: Policy, cycle: Cycle) -> WorldConfiguration {
    WorldConfiguration {
        policy,
        cycle,
        timezone: "UTC".into(),
        alert_enabled: true,
        alert_threshold: 20,
    }
}
#[tokio::test]
async fn confirmed_configuration_creates_one_calendar_period_and_manual_is_separate() {
    let ledger = ResourceLedger::memory().await.unwrap();
    assert!(ledger.world(WORLD).await.unwrap().is_none());
    assert_eq!(
        ledger
            .configure(
                C1,
                WORLD,
                0,
                config(Policy::Unconfirmed, Cycle::Daily),
                1000
            )
            .await,
        Err(Error::InvalidInput)
    );
    let receipt = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!(receipt.revision, 1);
    assert_eq!(view.starts_ms, 0);
    assert_eq!(view.ends_ms, Some(86_400_000));
    assert_eq!(view.effective_cycle, Cycle::Daily);
    assert_eq!(view.consumed, 0);
    assert_eq!(view.held, 0);
}
#[tokio::test]
async fn command_replay_does_not_reset_the_period_or_overwrite_new_settings() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let initial = config(Policy::Uncapped, Cycle::Manual);
    let receipt = ledger
        .configure(C1, WORLD, 0, initial.clone(), 1000)
        .await
        .unwrap();
    let changed = config(Policy::capped(50, Cycle::Daily).unwrap(), Cycle::Daily);
    let second = ledger.configure(C2, WORLD, 1, changed, 2000).await.unwrap();
    assert_eq!(second.period_id, receipt.period_id);
    assert_eq!(
        ledger.configure(C1, WORLD, 0, initial, 3000).await.unwrap(),
        receipt
    );
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!(view.revision, 2);
    assert_eq!(view.effective_cycle, Cycle::Manual);
    assert_eq!(view.ends_ms, None);
    assert_eq!(view.configuration.cycle, Cycle::Daily);
    assert_eq!(
        view.configuration.policy,
        Policy::capped(50, Cycle::Daily).unwrap()
    );
    assert_eq!(
        ledger
            .configure(C1, WORLD, 2, view.configuration, 2000)
            .await,
        Err(Error::Conflict)
    );
}
#[tokio::test]
async fn configuration_and_period_survive_reopen_without_creating_a_legacy_store() {
    let path = std::env::temp_dir().join(format!("mederium-resource-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let receipt = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(500, Cycle::Monthly).unwrap(), Cycle::Monthly),
            1_000,
        )
        .await
        .unwrap();
    ledger.close().await;
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!(view.period_id, receipt.period_id);
    assert_eq!(
        view.configuration.policy,
        Policy::capped(500, Cycle::Monthly).unwrap()
    );
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn a_foreign_database_is_rejected_without_installing_resource_tables() {
    let path = std::env::temp_dir().join(format!(
        "mederium-legacy-sentinel-{}.db",
        uuid::Uuid::new_v4()
    ));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true),
        )
        .await
        .unwrap();
    sqlx::query("CREATE TABLE sentinel(value TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO sentinel VALUES('preserve')")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    assert!(matches!(
        ResourceLedger::open(&path).await,
        Err(Error::Conflict)
    ));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .read_only(true),
        )
        .await
        .unwrap();
    let names: Vec<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(names, vec!["sentinel"]);
    let value: String = sqlx::query_scalar("SELECT value FROM sentinel")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(value, "preserve");
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn period_reference_cannot_cross_world_ownership() {
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-owner-{}.db",
        uuid::Uuid::new_v4()
    ));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Daily), 1000)
        .await
        .unwrap();
    let other = "11111111-1111-4111-8111-111111111112";
    let second = ledger
        .configure(C2, other, 0, config(Policy::Uncapped, Cycle::Daily), 1000)
        .await
        .unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    assert!(
        sqlx::query("UPDATE world_token_settings SET current_period=? WHERE world_id=?")
            .bind(second.period_id)
            .bind(WORLD)
            .execute(&pool)
            .await
            .is_err()
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
