use mederium_desktop::resource_ledger::{ResourceLedger, WorldConfiguration};
use mederium_domain::{
    resources::world::{Cycle, Policy},
    Error,
};
const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const C1: &str = "22222222-2222-4222-8222-222222222221";
const C2: &str = "22222222-2222-4222-8222-222222222222";
#[tokio::test]
async fn an_empty_resource_marker_is_not_permission_to_install_into_a_foreign_database() {
    let path =
        std::env::temp_dir().join(format!("mederium-empty-marker-{}.db", uuid::Uuid::new_v4()));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TABLE resource_schema(generation INTEGER NOT NULL,version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT; CREATE TABLE foreign_payload(value INTEGER NOT NULL) STRICT; INSERT INTO foreign_payload VALUES(41);").execute(&pool).await.unwrap();
    let opened = ResourceLedger::open(&path).await;
    let rejected = matches!(opened, Err(Error::Conflict));
    if let Ok(ledger) = opened {
        ledger.close().await;
    }
    let payload: i64 = sqlx::query_scalar("SELECT value FROM foreign_payload")
        .fetch_one(&pool)
        .await
        .unwrap();
    let tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name LIKE 'resource_%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    pool.close().await;
    std::fs::remove_file(path).unwrap();
    assert!(rejected);
    assert_eq!(payload, 41);
    assert_eq!(tables, 1);
}
#[tokio::test]
async fn changed_recorded_sql_source_is_rejected_without_rewriting_it() {
    let path = std::env::temp_dir().join(format!(
        "mederium-source-mismatch-{}.db",
        uuid::Uuid::new_v4()
    ));
    ResourceLedger::open(&path).await.unwrap().close().await;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("UPDATE resource_schema SET source='changed-source' WHERE version=1")
        .execute(&pool)
        .await
        .unwrap();
    let opened = ResourceLedger::open(&path).await;
    let rejected = matches!(opened, Err(Error::Conflict));
    if let Ok(ledger) = opened {
        ledger.close().await;
    }
    let source: String = sqlx::query_scalar("SELECT source FROM resource_schema WHERE version=1")
        .fetch_one(&pool)
        .await
        .unwrap();
    pool.close().await;
    std::fs::remove_file(path).unwrap();
    assert!(rejected);
    assert_eq!(source, "changed-source");
}
#[tokio::test]
async fn an_unknown_future_schema_version_is_rejected_without_downgrading_its_history() {
    let path = std::env::temp_dir().join(format!(
        "mederium-future-resource-{}.db",
        uuid::Uuid::new_v4()
    ));
    ResourceLedger::open(&path).await.unwrap().close().await;
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_schema")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO resource_schema(generation,version,source) VALUES(2,999,'future-source')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let opened = ResourceLedger::open(&path).await;
    let rejected = matches!(opened, Err(Error::Conflict));
    if let Ok(ledger) = opened {
        ledger.close().await;
    }
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_schema")
        .fetch_one(&pool)
        .await
        .unwrap();
    let future: String = sqlx::query_scalar("SELECT source FROM resource_schema WHERE version=999")
        .fetch_one(&pool)
        .await
        .unwrap();
    pool.close().await;
    std::fs::remove_file(path).unwrap();
    assert!(rejected);
    assert_eq!(after, before + 1);
    assert_eq!(future, "future-source");
}
#[tokio::test]
async fn an_upgrade_failure_rolls_back_new_tables_and_metadata_then_can_resume_once() {
    let path = std::env::temp_dir().join(format!(
        "mederium-resource-bootstrap-{}.db",
        uuid::Uuid::new_v4()
    ));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TABLE resource_schema(generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT;").execute(&pool).await.unwrap();
    for (i, source) in [
        include_str!("../schema/resources_0001.sql"),
        include_str!("../schema/resources_0002.sql"),
        include_str!("../schema/resources_0003.sql"),
        include_str!("../schema/resources_0004.sql"),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::raw_sql(source).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO resource_schema(generation,version,source) VALUES(2,?,?)")
            .bind((i + 1) as i64)
            .bind(source)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::raw_sql("CREATE TRIGGER stop_resource_upgrade BEFORE INSERT ON resource_schema WHEN NEW.version=6 BEGIN SELECT RAISE(ABORT,'fixture-bootstrap'); END;").execute(&pool).await.unwrap();
    let opened = ResourceLedger::open(&path).await;
    let rejected = matches!(opened, Err(Error::Storage));
    if let Ok(ledger) = opened {
        ledger.close().await;
    }
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_schema")
        .fetch_one(&pool)
        .await
        .unwrap();
    let partial:i64=sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('resource_executions','resource_usage_facts')").fetch_one(&pool).await.unwrap();
    sqlx::raw_sql("DROP TRIGGER stop_resource_upgrade;")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let recovered = ResourceLedger::open(&path).await.unwrap();
    assert!(recovered.world(WORLD).await.unwrap().is_none());
    recovered.close().await;
    std::fs::remove_file(path).unwrap();
    assert!(rejected);
    assert_eq!(versions, 4);
    assert_eq!(partial, 0);
}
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

#[tokio::test]
async fn trusted_adjacent_calendar_update_opens_exactly_one_fresh_period() {
    use mederium_domain::budget::{ClockReading, ClockStatus};
    let ledger = ResourceLedger::memory().await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0
                }
            )
            .await
            .unwrap(),
        ClockStatus::Trusted
    );
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 86_400_000,
                    monotonic_ms: 86_399_000
                }
            )
            .await
            .unwrap(),
        ClockStatus::Trusted
    );
    let next = ledger.world(WORLD).await.unwrap().unwrap();
    assert_ne!(next.period_id, first.period_id);
    assert_eq!(
        (next.starts_ms, next.ends_ms, next.consumed, next.held),
        (86_400_000, Some(172_800_000), 0, 0)
    );
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 86_400_000,
                monotonic_ms: 86_399_000,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        next.period_id
    );
}
#[tokio::test]
async fn clock_anomaly_is_sticky_and_stale_session_cannot_replace_the_anchor() {
    use mederium_domain::budget::{ClockReading, ClockReview, ClockStatus};
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    let mut stale = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    assert!(ledger
        .observe_clock(
            &mut stale,
            ClockReading {
                utc_ms: 1001,
                monotonic_ms: 1
            }
        )
        .await
        .is_err());
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 999,
                    monotonic_ms: 1
                }
            )
            .await
            .unwrap(),
        ClockStatus::Review(ClockReview::Backward)
    );
    ledger
        .configure(
            C2,
            WORLD,
            1,
            config(Policy::capped(1000, Cycle::Manual).unwrap(), Cycle::Manual),
            1000,
        )
        .await
        .unwrap();
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 2000,
                    monotonic_ms: 1000
                }
            )
            .await
            .unwrap(),
        ClockStatus::Review(ClockReview::Backward)
    );
}
#[tokio::test]
async fn skipped_calendar_periods_require_review_without_accumulating_grants() {
    use mederium_domain::budget::{ClockReading, ClockReview, ClockStatus};
    let ledger = ResourceLedger::memory().await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 259_200_000,
                    monotonic_ms: 259_199_000
                }
            )
            .await
            .unwrap(),
        ClockStatus::Review(ClockReview::PeriodGap)
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
}
#[tokio::test]
async fn manual_period_never_renews_from_elapsed_time_or_pending_cycle_edit() {
    use mederium_domain::budget::ClockReading;
    let ledger = ResourceLedger::memory().await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Manual).unwrap(), Cycle::Manual),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .configure(
            C2,
            WORLD,
            1,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 259_200_000,
                monotonic_ms: 259_199_000,
            },
        )
        .await
        .unwrap();
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!(view.period_id, first.period_id);
    assert_eq!(view.effective_cycle, Cycle::Manual);
}

#[tokio::test]
async fn initial_confirmation_time_is_kept_as_the_first_clock_high_water() {
    use mederium_domain::budget::{ClockReading, ClockReview, ClockStatus};
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    assert_eq!(clock.high_water_ms(), Some(1000));
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 999,
                    monotonic_ms: 0
                }
            )
            .await
            .unwrap(),
        ClockStatus::Review(ClockReview::Backward)
    );
}

#[tokio::test]
async fn clock_persistence_reanchors_only_without_a_calendar_grant() {
    use mederium_domain::budget::{ClockReading, ClockReview, ClockStatus};
    let path = std::env::temp_dir().join(format!(
        "mederium-clock-restart-{}.db",
        uuid::Uuid::new_v4()
    ));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger.close().await;
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 100_000,
                    monotonic_ms: 0
                }
            )
            .await
            .unwrap(),
        ClockStatus::Trusted
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
    ledger.close().await;
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 86_400_000,
                    monotonic_ms: 0
                }
            )
            .await
            .unwrap(),
        ClockStatus::Review(ClockReview::Unobserved)
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn clock_persistence_failure_rolls_back_the_new_period_and_actor_anchor() {
    use mederium_domain::budget::ClockReading;
    let path =
        std::env::temp_dir().join(format!("mederium-clock-atomic-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    let revision = clock.revision();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER stop_clock_write BEFORE UPDATE ON resource_clock BEGIN SELECT RAISE(ABORT,'fixture-clock-write'); END").execute(&pool).await.unwrap();
    assert_eq!(
        ledger
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 86_400_000,
                    monotonic_ms: 86_399_000
                }
            )
            .await,
        Err(Error::Storage)
    );
    assert_eq!(clock.revision(), revision);
    assert_eq!(clock.high_water_ms(), Some(1000));
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM world_token_periods")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn native_calendar_period_uses_the_confirmed_iana_timezone_through_dst() {
    let ledger = ResourceLedger::memory().await.unwrap();
    let mut configuration = config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily);
    configuration.timezone = "America/New_York".into();
    let instant = "2026-03-08T12:00:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_millisecond();
    ledger
        .configure(C1, WORLD, 0, configuration, instant)
        .await
        .unwrap();
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!(view.ends_ms.unwrap() - view.starts_ms, 23 * 60 * 60 * 1000);
    assert_eq!(view.effective_timezone, "America/New_York");
}

#[tokio::test]
async fn unchanged_clock_review_keeps_a_stable_epoch_for_finite_approval() {
    use mederium_domain::budget::ClockReading;
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 999,
                monotonic_ms: 1,
            },
        )
        .await
        .unwrap();
    let revision = clock.revision();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 2000,
                monotonic_ms: 1000,
            },
        )
        .await
        .unwrap();
    assert_eq!(clock.revision(), revision);
    assert_eq!(clock.high_water_ms(), Some(1000));
}

#[tokio::test]
async fn explicit_manual_update_is_idempotent_and_applies_pending_calendar_settings() {
    use mederium_domain::budget::ClockReading;
    let ledger = ResourceLedger::memory().await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Manual).unwrap(), Cycle::Manual),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .configure(
            C2,
            WORLD,
            1,
            config(Policy::capped(200, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let command = "22222222-2222-4222-8222-222222222223";
    let receipt = ledger
        .renew_manual(
            command,
            WORLD,
            2,
            &mut clock,
            ClockReading {
                utc_ms: 2000,
                monotonic_ms: 1000,
            },
        )
        .await
        .unwrap();
    assert_eq!(receipt.previous_period_id, first.period_id);
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!(view.period_id, receipt.period_id);
    assert_eq!(
        (view.starts_ms, view.ends_ms, view.effective_cycle),
        (2000, Some(86_400_000), Cycle::Daily)
    );
    assert_eq!(
        ledger
            .renew_manual(
                command,
                WORLD,
                2,
                &mut clock,
                ClockReading {
                    utc_ms: 3000,
                    monotonic_ms: 2000
                }
            )
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        receipt.period_id
    );
}
#[tokio::test]
async fn manual_update_cannot_bypass_clock_review() {
    use mederium_domain::budget::ClockReading;
    let ledger = ResourceLedger::memory().await.unwrap();
    let first = ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 999,
                monotonic_ms: 1,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        ledger
            .renew_manual(
                C2,
                WORLD,
                1,
                &mut clock,
                ClockReading {
                    utc_ms: 2000,
                    monotonic_ms: 1000
                }
            )
            .await,
        Err(Error::GateClosed)
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
}

#[tokio::test]
async fn manual_update_discards_unused_capacity_but_keeps_old_usage_and_holds() {
    use mederium_domain::budget::ClockReading;
    let path =
        std::env::temp_dir().join(format!("mederium-manual-holds-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Manual).unwrap(), Cycle::Manual),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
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
    sqlx::query("UPDATE world_token_periods SET consumed=70,held=20 WHERE id=?")
        .bind(&first.period_id)
        .execute(&pool)
        .await
        .unwrap();
    ledger
        .renew_manual(
            C2,
            WORLD,
            1,
            &mut clock,
            ClockReading {
                utc_ms: 2000,
                monotonic_ms: 1000,
            },
        )
        .await
        .unwrap();
    let view = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((view.consumed, view.held), (0, 0));
    let original: (i64, i64) =
        sqlx::query_as("SELECT consumed,held FROM world_token_periods WHERE id=?")
            .bind(&first.period_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(original, (70, 20));
    let close: i64 =
        sqlx::query_scalar("SELECT closed_ms FROM resource_period_closures WHERE period_id=?")
            .bind(&first.period_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(close, 2000);
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn manual_receipt_failure_cannot_partially_renew_or_close_a_period() {
    use mederium_domain::budget::ClockReading;
    let path = std::env::temp_dir().join(format!(
        "mederium-manual-atomic-{}.db",
        uuid::Uuid::new_v4()
    ));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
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
    sqlx::raw_sql("CREATE TRIGGER stop_renewal_receipt BEFORE INSERT ON resource_commands BEGIN SELECT RAISE(ABORT,'fixture-receipt'); END").execute(&pool).await.unwrap();
    assert_eq!(
        ledger
            .renew_manual(
                C2,
                WORLD,
                1,
                &mut clock,
                ClockReading {
                    utc_ms: 2000,
                    monotonic_ms: 1000
                }
            )
            .await,
        Err(Error::Storage)
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM world_token_periods")
        .fetch_one(&pool)
        .await
        .unwrap();
    let closures: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_period_closures")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((count, closures), (1, 0));
    // The independently observed current clock fact is not a budget grant.
    assert_eq!(clock.high_water_ms(), Some(2000));
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn clock_gap_review_previews_only_one_current_period_and_approval_is_idempotent() {
    use mederium_domain::budget::{ClockReading, ClockStatus};
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 259_200_000,
                monotonic_ms: 259_199_000,
            },
        )
        .await
        .unwrap();
    let reading = ClockReading {
        utc_ms: 259_201_000,
        monotonic_ms: 259_200_000,
    };
    let review = ledger.prepare_clock_review(&clock, reading).await.unwrap();
    assert_eq!(review.grants.len(), 1);
    assert_eq!(review.grants[0].capacity.as_deref(), Some("100"));
    assert_eq!(
        (review.grants[0].starts_ms, review.grants[0].ends_ms),
        (259_200_000, Some(345_600_000))
    );
    let receipt = ledger
        .approve_clock_review(C2, &review.review_id, &mut clock, reading)
        .await
        .unwrap();
    assert_eq!(receipt.advanced_periods.len(), 1);
    assert_eq!(clock.status(), ClockStatus::Trusted);
    let period = ledger.world(WORLD).await.unwrap().unwrap().period_id;
    assert_eq!(
        ledger
            .approve_clock_review(
                C2,
                &review.review_id,
                &mut clock,
                ClockReading {
                    utc_ms: 259_202_000,
                    monotonic_ms: 259_201_000
                }
            )
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        period
    );
}
#[tokio::test]
async fn clock_review_is_invalidated_by_settings_changes() {
    use mederium_domain::budget::{ClockReading, ClockStatus};
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 999,
                monotonic_ms: 1,
            },
        )
        .await
        .unwrap();
    let reading = ClockReading {
        utc_ms: 2000,
        monotonic_ms: 1000,
    };
    let review = ledger.prepare_clock_review(&clock, reading).await.unwrap();
    assert!(review.grants.is_empty());
    ledger
        .configure(
            C2,
            WORLD,
            1,
            config(Policy::capped(500, Cycle::Manual).unwrap(), Cycle::Manual),
            1000,
        )
        .await
        .unwrap();
    assert_eq!(
        ledger
            .approve_clock_review(
                "22222222-2222-4222-8222-222222222223",
                &review.review_id,
                &mut clock,
                reading
            )
            .await,
        Err(Error::StaleBudgetSnapshot)
    );
    assert!(matches!(clock.status(), ClockStatus::Review(_)));
    let fresh = ledger.prepare_clock_review(&clock, reading).await.unwrap();
    ledger
        .approve_clock_review(
            "22222222-2222-4222-8222-222222222224",
            &fresh.review_id,
            &mut clock,
            reading,
        )
        .await
        .unwrap();
    assert_eq!(clock.status(), ClockStatus::Trusted);
}
#[tokio::test]
async fn clock_review_has_a_monotonic_expiry_and_cannot_cross_session_restart() {
    use mederium_domain::budget::ClockReading;
    let ledger = ResourceLedger::memory().await.unwrap();
    ledger
        .configure(C1, WORLD, 0, config(Policy::Uncapped, Cycle::Manual), 1000)
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 999,
                monotonic_ms: 1,
            },
        )
        .await
        .unwrap();
    let review = ledger
        .prepare_clock_review(
            &clock,
            ClockReading {
                utc_ms: 2000,
                monotonic_ms: 1000,
            },
        )
        .await
        .unwrap();
    let mut recovered = ledger.clock_session().await.unwrap();
    assert_eq!(
        ledger
            .approve_clock_review(
                C2,
                &review.review_id,
                &mut recovered,
                ClockReading {
                    utc_ms: 2000,
                    monotonic_ms: 1000
                }
            )
            .await,
        Err(Error::GateClosed)
    );
    assert_eq!(
        ledger
            .approve_clock_review(
                C2,
                &review.review_id,
                &mut clock,
                ClockReading {
                    utc_ms: 302_000,
                    monotonic_ms: 301_000
                }
            )
            .await,
        Err(Error::GateClosed)
    );
}

#[tokio::test]
async fn finite_clock_approval_keeps_old_consumption_and_unresolved_holds() {
    use mederium_domain::budget::ClockReading;
    let path =
        std::env::temp_dir().join(format!("mederium-clock-holds-{}.db", uuid::Uuid::new_v4()));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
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
    sqlx::query(
        "UPDATE world_token_periods SET consumed=70,held=20,revision=revision+1 WHERE id=?",
    )
    .bind(&first.period_id)
    .execute(&pool)
    .await
    .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 259_200_000,
                monotonic_ms: 259_199_000,
            },
        )
        .await
        .unwrap();
    let reading = ClockReading {
        utc_ms: 259_201_000,
        monotonic_ms: 259_200_000,
    };
    let review = ledger.prepare_clock_review(&clock, reading).await.unwrap();
    assert_eq!(review.grants[0].retained_holds, "20");
    ledger
        .approve_clock_review(C2, &review.review_id, &mut clock, reading)
        .await
        .unwrap();
    let original: (i64, i64) =
        sqlx::query_as("SELECT consumed,held FROM world_token_periods WHERE id=?")
            .bind(&first.period_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(original, (70, 20));
    let active = ledger.world(WORLD).await.unwrap().unwrap();
    assert_eq!((active.consumed, active.held), (0, 0));
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn clock_approval_receipt_failure_rolls_back_anchor_period_and_quote_claim() {
    use mederium_domain::budget::ClockReading;
    let path = std::env::temp_dir().join(format!(
        "mederium-clock-approval-atomic-{}.db",
        uuid::Uuid::new_v4()
    ));
    let ledger = ResourceLedger::open(&path).await.unwrap();
    let first = ledger
        .configure(
            C1,
            WORLD,
            0,
            config(Policy::capped(100, Cycle::Daily).unwrap(), Cycle::Daily),
            1000,
        )
        .await
        .unwrap();
    let mut clock = ledger.clock_session().await.unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    ledger
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 259_200_000,
                monotonic_ms: 259_199_000,
            },
        )
        .await
        .unwrap();
    let reading = ClockReading {
        utc_ms: 259_201_000,
        monotonic_ms: 259_200_000,
    };
    let review = ledger.prepare_clock_review(&clock, reading).await.unwrap();
    let epoch = clock.revision();
    let status = clock.status();
    let water = clock.high_water_ms();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER stop_clock_receipt BEFORE INSERT ON resource_commands BEGIN SELECT RAISE(ABORT,'fixture-clock-receipt'); END").execute(&pool).await.unwrap();
    assert_eq!(
        ledger
            .approve_clock_review(C2, &review.review_id, &mut clock, reading)
            .await,
        Err(Error::Storage)
    );
    assert_eq!(
        (clock.revision(), clock.status(), clock.high_water_ms()),
        (epoch, status, water)
    );
    assert_eq!(
        ledger.world(WORLD).await.unwrap().unwrap().period_id,
        first.period_id
    );
    let claimed: Option<String> =
        sqlx::query_scalar("SELECT approved_command_id FROM resource_clock_reviews WHERE id=?")
            .bind(&review.review_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(claimed.is_none());
    sqlx::query("DROP TRIGGER stop_clock_receipt")
        .execute(&pool)
        .await
        .unwrap();
    ledger
        .approve_clock_review(C2, &review.review_id, &mut clock, reading)
        .await
        .unwrap();
    pool.close().await;
    ledger.close().await;
    std::fs::remove_file(path).unwrap();
}
