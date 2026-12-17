use super::*;
use crate::catalog::sample_draft;

#[tokio::test]
async fn stopped_world_deletion_keeps_app_settings_and_gives_the_next_samples_fresh_ids() {
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let old = store.catalog().await.unwrap();
    let world = old.world.unwrap();
    let connection = catalog::ConnectionDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "fixture connection".into(),
        url: "https://fixture.invalid/v1".into(),
        auth_mode: "none".into(),
        revision: 0,
    };
    store.save_connection(connection.clone()).await.unwrap();
    assert_eq!(
        store
            .delete_world(&world.id, world.revision, || Ok(()))
            .await,
        Err(Error::GateClosed),
        "initial Paused is not an explicit Stop",
    );
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .delete_world(&world.id, world.revision + 1, || Ok(()))
            .await,
        Err(Error::Conflict),
    );
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO resource_model_list_claims VALUES(?,?,1,'fixture',1,?,NULL)")
        .bind(&id)
        .bind(&connection.id)
        .bind(&world.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .delete_world(&world.id, world.revision, || Ok(()))
            .await,
        Err(Error::WorldDeletionMetadataUnknown),
        "ambiguous model metadata dispatch must survive",
    );
    sqlx::query("INSERT INTO resource_model_list_outcomes VALUES(?,'Completed',200,1)")
        .bind(&id)
        .execute(&store.resources().pool)
        .await
        .unwrap();

    use crate::resource_ledger::{
        usage_report::UsageQuery, CommunicationFact, NativeOutcome, ResourceUsage, ResultFact,
    };
    use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
    let probe =
        crate::test_support::pending_probe_for_world(&store, &connection.id, &world.id).await;
    let claim = probe.claim(&store).await;
    assert_eq!(
        store
            .delete_world(&world.id, world.revision, || Ok(()))
            .await,
        Err(Error::AccountingReviewRequired),
    );
    store.resources().record_headers(&claim, 200).await.unwrap();
    let usage = ReportedUsage::new(Some(3), Some(4), None, None, Some(7)).unwrap();
    store
        .resources()
        .record_outcome(
            &claim,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: ResourceUsage::Normalized(
                    NormalizedUsage::resolve(Report::Valid(usage), None, None).unwrap(),
                ),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .delete_world(&world.id, world.revision, || Ok(()))
            .await,
        Err(Error::AccountingReviewRequired),
        "known usage is blocked until settled",
    );
    store
        .resources()
        .settle_token_probe(probe.execution_id())
        .await
        .unwrap();
    store
        .delete_world(&world.id, world.revision, || Ok(()))
        .await
        .unwrap();
    let history = store
        .resources()
        .usage_report(&UsageQuery {
            world_id: world.id.clone(),
            from_ms: "0".into(),
            to_ms: "2000".into(),
            connection_id: None,
            model_id: None,
            page: 0,
            page_size: 10,
        })
        .await
        .unwrap();
    assert_eq!(history.row_count, "2");
    assert_eq!(history.known_total, "7");
    assert!(history.rows.iter().all(|row| row.world_id == world.id));
    let empty = store.catalog().await.unwrap();
    assert!(empty.world.is_none() && empty.place.is_none() && empty.agents.is_empty());
    assert_eq!(empty.connections[0].id, connection.id);
    let historical_world: String =
        sqlx::query_scalar("SELECT world_id FROM resource_model_list_claims WHERE id=?")
            .bind(&id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(historical_world, world.id);

    store.register_samples(sample_draft()).await.unwrap();
    let new = store.catalog().await.unwrap();
    assert_ne!(new.world.unwrap().id, world.id);
    assert_ne!(new.place.unwrap().id, old.place.unwrap().id);
    assert!(new
        .agents
        .iter()
        .all(|agent| old.agents.iter().all(|prior| agent.id != prior.id)));
}

#[tokio::test]
async fn deletion_rolls_back_on_failure_and_reopen_only_sees_the_retired_id() {
    let directory =
        std::env::temp_dir().join(format!("mederium-world-deletion-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let store = Generation2Store::open(&directory).await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let world = store.catalog().await.unwrap().world.unwrap();
    sqlx::raw_sql(
        "UPDATE checkpoint SET lifecycle='Stopped';
         CREATE TRIGGER fixture_fail_retirement BEFORE UPDATE OF singleton ON worlds
            WHEN NEW.singleton IS NULL BEGIN SELECT RAISE(ABORT,'fixture'); END;",
    )
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .delete_world(&world.id, world.revision, || Ok(()))
            .await,
        Err(Error::Storage)
    );
    let unchanged = store.catalog().await.unwrap();
    assert_eq!(unchanged.world.unwrap().markdown, world.markdown);
    assert_eq!(unchanged.agents.len(), 3);
    assert!(unchanged.place.is_some());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM world_purge_guard")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    sqlx::query("DROP TRIGGER fixture_fail_retirement")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    store
        .delete_world(&world.id, world.revision, || Ok(()))
        .await
        .unwrap();
    store.close().await;
    let reopened = Generation2Store::open(&directory).await.unwrap();
    let catalog = reopened.catalog().await.unwrap();
    assert!(catalog.world.is_none() && catalog.place.is_none() && catalog.agents.is_empty());
    let (intent, stored): (i64, String) =
        sqlx::query_as("SELECT c.run_intent,w.data FROM checkpoint c JOIN worlds w ON w.id=?")
            .bind(&world.id)
            .fetch_one(&reopened.resources().pool)
            .await
            .unwrap();
    assert_eq!(intent, 0);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stored).unwrap(),
        serde_json::json!({"id":world.id, "revision":world.revision})
    );
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&reopened.resources().pool)
        .await
        .unwrap()
        .is_empty());
    reopened.close().await;
    assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
    for name in ["mederium.db", "mederium.lock"] {
        std::fs::remove_file(directory.join("generation-2").join(name)).unwrap();
    }
    std::fs::remove_dir(directory.join("generation-2")).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[tokio::test]
async fn scoped_double_delete_and_preexisting_writes_cannot_reach_a_new_world() {
    use crate::{
        resource_driver::{ResourceControl, ResourceDriver},
        resource_management::ResourceChange,
        runtime::{SystemClock, SystemRandom},
    };
    use std::sync::Arc;
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    let world = store.catalog().await.unwrap().world.unwrap();
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let original = driver.operation_context();
    let (first, second) = tokio::join!(
        driver.delete_world_scoped(&world.id, world.revision, &world.name, &original),
        driver.delete_world_scoped(&world.id, world.revision, &world.name, &original),
    );
    assert_eq!(usize::from(first.is_ok()) + usize::from(second.is_ok()), 1);
    driver
        .register_samples_with_context(sample_draft(), Some(&driver.operation_context()))
        .await
        .unwrap();
    let next = store.catalog().await.unwrap().world.unwrap();
    assert_ne!(world.id, next.id);
    let stale = serde_json::from_value(serde_json::json!({
        "worldId": world.id, "operationContext": original
    }))
    .unwrap();
    assert_eq!(
        driver
            .accept_change_scoped(
                "stale-theme",
                ResourceChange::Theme {
                    text: "old theme".into()
                },
                0,
                0,
                Some(stale)
            )
            .await,
        Err(Error::Conflict),
    );
    assert!(!driver.status().await.run_intent);
}
