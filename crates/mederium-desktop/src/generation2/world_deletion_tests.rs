use super::*;
use crate::catalog::sample_draft;

#[tokio::test]
async fn deleting_an_unselected_world_preserves_the_selected_checkpoint() {
    use super::garden_management::GardenTarget;

    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0,opened_once=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let before = store.catalog().await.unwrap();
    let mut world = before.world.clone().unwrap();
    let mut place = before.place.clone().unwrap();
    world.id = uuid::Uuid::new_v4().to_string();
    world.revision = 0;
    place.id = uuid::Uuid::new_v4().to_string();
    place.revision = 0;
    place.world_id = world.id.clone();
    store
        .create_observation_world(world.clone(), place.clone(), || Ok(()))
        .await
        .unwrap();

    let target = GardenTarget {
        world_id: world.id.clone(),
        place_id: None,
    };
    let original = store.garden_detail(&target).await.unwrap().unwrap();
    let mut replacement = place.clone();
    replacement.id = uuid::Uuid::new_v4().to_string();
    sqlx::query("DELETE FROM places WHERE id=?")
        .bind(&place.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .create_observation_place(&world.id, 1, replacement, || Ok(()))
        .await
        .unwrap();
    let current = store.garden_detail(&target).await.unwrap().unwrap();
    assert_eq!(original.place_count, current.place_count);
    assert_eq!(
        store
            .delete_garden_target(&original.deletion, || Ok(()))
            .await,
        Err(Error::Conflict),
    );
    assert_eq!(
        store
            .delete_garden_target(&current.deletion, || Ok(()))
            .await,
        Ok(false),
    );
    assert!(store.garden_detail(&target).await.unwrap().is_none());
    let after = store.catalog().await.unwrap();
    assert_eq!(before.world.unwrap().id, after.world.unwrap().id);
    assert_eq!(before.place.unwrap().id, after.place.unwrap().id);
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT opened_once FROM checkpoint WHERE singleton=1")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn managed_place_deletion_keeps_its_checkpoint_and_accounting_guards() {
    use super::garden_management::GardenTarget;
    use crate::resource_driver::{ResourceControl, ResourceDriver};
    use crate::runtime::{SystemClock, SystemRandom};
    use std::sync::Arc;

    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    let before = store.catalog().await.unwrap();
    let mut place = before.place.clone().unwrap();
    place.id = uuid::Uuid::new_v4().to_string();
    place.revision = 0;
    store
        .create_observation_place(&place.world_id, 1, place.clone(), || Ok(()))
        .await
        .unwrap();
    let target = GardenTarget {
        world_id: place.world_id.clone(),
        place_id: Some(place.id.clone()),
    };
    let detail = store.garden_detail(&target).await.unwrap().unwrap();
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let context = driver.operation_context();
    let pool = &store.resources().pool;
    sqlx::query("UPDATE place_checkpoints SET lifecycle='Running',run_intent=1 WHERE place_id=?")
        .bind(&place.id)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        driver
            .delete_garden_target(&detail.deletion, &context)
            .await,
        Err(Error::Conflict),
    );
    sqlx::query("UPDATE place_checkpoints SET lifecycle='Stopped',run_intent=0 WHERE place_id=?")
        .bind(&place.id)
        .execute(pool)
        .await
        .unwrap();
    let connection = uuid::Uuid::new_v4().to_string();
    store
        .save_connection(catalog::ConnectionDto {
            id: connection.clone(),
            revision: 0,
            name: "fixture".into(),
            url: "https://fixture.invalid/v1".into(),
            auth_mode: "none".into(),
        })
        .await
        .unwrap();
    let request = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO resource_model_list_claims VALUES(?,?,1,'fixture',1,?,NULL)")
        .bind(&request)
        .bind(&connection)
        .bind(&place.world_id)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        driver
            .delete_garden_target(&detail.deletion, &context)
            .await,
        Err(Error::WorldDeletionMetadataUnknown),
    );
    let probe =
        crate::test_support::pending_probe_for_world(&store, &connection, &place.world_id).await;
    probe.claim(&store).await;
    sqlx::query("INSERT INTO resource_model_list_outcomes VALUES(?,'Completed',200,1)")
        .bind(&request)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        driver
            .delete_garden_target(&detail.deletion, &context)
            .await,
        Err(Error::AccountingReviewRequired),
    );
    assert!(store.garden_detail(&target).await.unwrap().is_some());
    assert_eq!(
        store.catalog().await.unwrap().place.unwrap().id,
        before.place.unwrap().id
    );
    let other_driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    assert_eq!(
        other_driver
            .delete_garden_target(&detail.deletion, &context)
            .await,
        Err(Error::GateClosed),
    );
}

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
    use crate::resource_management::ResourceChange;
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
    let place = old.place.as_ref().unwrap();
    let mut world_edit = world.clone();
    world_edit.name = "削除対象の世界名".into();
    let mut place_edit = place.clone();
    place_edit.markdown = "削除対象の場の本文".into();
    for (id, change) in [
        ("fixture-world-edit", ResourceChange::World(world_edit)),
        ("fixture-place-edit", ResourceChange::Place(place_edit)),
    ] {
        store
            .accept_resource_change(id, change, 1, 1)
            .await
            .unwrap();
        store.apply_resource_management_boundary().await.unwrap();
    }
    let pool = &store.resources().pool;
    let definition_counts = || async {
        sqlx::query_as::<_, (i64, i64)>(
            "SELECT
                (SELECT count(*) FROM management_targets WHERE target IN ('world:'||?1,'place:'||?2)),
                (SELECT count(*) FROM pending_commands WHERE id IN ('fixture-world-edit','fixture-place-edit'))",
        )
        .bind(&world.id)
        .bind(&place.id)
        .fetch_one(pool)
        .await
        .unwrap()
    };
    assert_eq!(definition_counts().await, (2, 2));
    sqlx::query(
        "CREATE TRIGGER fixture_abort_retirement BEFORE UPDATE OF singleton ON worlds
         WHEN NEW.singleton IS NULL BEGIN SELECT RAISE(ABORT,'fixture'); END",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .delete_world(&world.id, world.revision + 1, || Ok(()))
            .await,
        Err(Error::Storage),
    );
    assert_eq!(definition_counts().await, (2, 2));
    sqlx::query("DROP TRIGGER fixture_abort_retirement")
        .execute(pool)
        .await
        .unwrap();
    store
        .delete_world(&world.id, world.revision + 1, || Ok(()))
        .await
        .unwrap();
    assert_eq!(definition_counts().await, (0, 0));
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

pub(super) async fn alternate_world_fixture(store: &Generation2Store) -> WorldDto {
    let world = WorldDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "合成世界B".into(),
        markdown: "世界B固有の設定".into(),
        revision: 1,
        interval_seconds: 180,
    };
    // Emulate a future live-world row in this isolated connection. The default
    // product schema still rejects this second legacy singleton value.
    sqlx::query("PRAGMA ignore_check_constraints=ON")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,1,2,?)")
        .bind(&world.id)
        .bind(serde_json::to_string(&world).unwrap())
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("PRAGMA ignore_check_constraints=OFF")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    world
}

#[tokio::test]
async fn scoped_purge_reaches_invalidation_with_another_live_world_present() {
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let world_a = store.catalog().await.unwrap().world.unwrap();
    let world_b = alternate_world_fixture(&store).await;
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    assert_eq!(
        store
            .delete_world(&world_a.id, world_a.revision, || Err(Error::GateClosed))
            .await,
        Err(Error::GateClosed)
    );
    let remaining: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM worlds WHERE id IN (?,?) AND singleton IS NOT NULL",
    )
    .bind(&world_a.id)
    .bind(&world_b.id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(remaining, 2);
}

#[tokio::test]
async fn scoped_purge_preserves_another_worlds_resident_memory_events_budget_and_checkpoint() {
    use mederium_domain::resources::world::{Cycle, Policy};
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let selected = store.catalog().await.unwrap();
    let world_a = selected.world.unwrap();
    let place_a = selected.place.unwrap();
    let world_b = WorldDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "世界B".into(),
        markdown: "世界B固有の設定".into(),
        revision: 0,
        interval_seconds: 180,
    };
    store.save_world(world_b.clone()).await.unwrap();
    let place_b = PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: world_b.id.clone(),
        name: "場B".into(),
        markdown: "場B固有の設定".into(),
        revision: 0,
    };
    let agent_b = AgentDto {
        icon_data_url: None,
        id: uuid::Uuid::new_v4().to_string(),
        world_id: world_b.id.clone(),
        name: "住人B".into(),
        markdown: "住人BのSOUL".into(),
        revision: 0,
        model_profile_id: None,
    };
    let mut tx = store.resources().pool.begin().await.unwrap();
    catalog::write_record(&mut tx, Table::Place, &place_b)
        .await
        .unwrap();
    catalog::write_record(&mut tx, Table::Agent, &agent_b)
        .await
        .unwrap();
    management::register_agent(&mut tx, &agent_b).await.unwrap();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('b-turn',1,?,?,'spoken')")
        .bind(serde_json::json!({"worldId":world_b.id,"placeId":place_b.id}).to_string())
        .bind(serde_json::json!([agent_b.id]).to_string())
        .execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES('b-event','b-turn',?,'Place','UtterancePublished','{\"text\":\"場Bの発話\"}')")
        .bind(&agent_b.id).execute(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO observation_bookmarks(event_sequence,place_id)
         SELECT sequence,? FROM simulation_events WHERE id='b-event'",
    )
    .bind(&place_b.id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
         VALUES('a-turn',2,json_object('worldId',?,'placeId',?),'[]','silent')",
    )
    .bind(&world_a.id)
    .bind(&place_a.id)
    .execute(&mut *tx)
    .await
    .unwrap();
    let sequence_a: i64 = sqlx::query_scalar(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
         VALUES('a-event','a-turn','Place','SilenceRecorded','{}') RETURNING sequence",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,'b-turn')")
        .bind(&agent_b.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,'b-event')")
        .bind(&agent_b.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql(
        "UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1;
         UPDATE place_checkpoints SET lifecycle='Paused',opened_once=1
         WHERE place_id NOT IN (SELECT id FROM selected_observation_place);",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO observation_bookmarks VALUES(?,?)")
        .bind(sequence_a)
        .bind(&place_a.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    store
        .resources()
        .configure(
            &uuid::Uuid::new_v4().to_string(),
            &world_b.id,
            0,
            crate::resource_ledger::WorldConfiguration {
                policy: Policy::Capped {
                    capacity: 901,
                    cycle: Cycle::Manual,
                },
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    sqlx::query("UPDATE world_token_periods SET consumed=11,held=9 WHERE world_id=?")
        .bind(&world_b.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    const QUERY: &str = "SELECT json_array(a.data,p.data,t.snapshot,e.payload, x.agent_id,m.turn_id,
                    s.mode,s.capacity,s.current_period,b.consumed,b.held,c.lifecycle,c.run_intent,c.opened_once)
                FROM agents a JOIN places p ON p.world_id=a.world_id
                JOIN agent_experiences x ON x.agent_id=a.id JOIN simulation_events e ON e.id=x.event_id
                JOIN simulation_turns t ON t.id=e.turn_id JOIN experienced_turns m ON m.agent_id=a.id AND m.turn_id=t.id
                JOIN world_token_settings s ON s.world_id=a.world_id
                JOIN world_token_periods b ON b.id=s.current_period
                JOIN place_checkpoints c ON c.place_id=p.id WHERE a.id=?";
    let read = |id: String| async {
        sqlx::query_scalar::<_, String>(QUERY)
            .bind(id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap()
    };
    let before = read(agent_b.id.clone()).await;
    assert_eq!(
        store
            .delete_world(&world_a.id, world_a.revision, || Err(Error::GateClosed))
            .await,
        Err(Error::GateClosed)
    );
    assert_eq!(read(agent_b.id.clone()).await, before);
    assert_eq!(store.catalog().await.unwrap().world.unwrap().id, world_a.id);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT event_sequence FROM observation_bookmarks WHERE place_id=?"
        )
        .bind(&place_a.id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        sequence_a
    );

    store
        .delete_world(&world_a.id, world_a.revision, || Ok(()))
        .await
        .unwrap();
    assert_eq!(read(agent_b.id).await, before);
    let bookmark_places =
        sqlx::query_scalar::<_, String>("SELECT place_id FROM observation_bookmarks")
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(bookmark_places, [place_b.id]);
    let retired: String = sqlx::query_scalar("SELECT id FROM retired_worlds")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(retired, world_a.id);
}

#[tokio::test]
async fn deleting_a_world_with_a_theme_applied_before_the_first_place_preserves_b() {
    use crate::resident_transfer::DestinationGuard;
    use crate::resource_management::ResourceChange;
    let store = Generation2Store::memory().await.unwrap();
    let new_world = |name: &str| WorldDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.into(),
        markdown: name.into(),
        revision: 0,
        interval_seconds: 180,
    };
    let new_place = |world: &WorldDto| PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        world_id: world.id.clone(),
        name: world.name.clone(),
        markdown: world.name.clone(),
        revision: 0,
    };
    let a = new_world("世界A");
    let b = new_world("世界B");
    let place_a = new_place(&a);
    let place_b = new_place(&b);
    store.save_world(a.clone()).await.unwrap();
    let apply_theme = |text: &'static str| {
        let store = &store;
        async move {
            let command = uuid::Uuid::new_v4().to_string();
            store
                .accept_resource_change(&command, ResourceChange::Theme { text: text.into() }, 0, 0)
                .await
                .unwrap();
            store.apply_resource_management_boundary().await.unwrap();
            command
        }
    };
    let theme_a = apply_theme("Aの先行テーマ").await;
    store.save_place(place_a.clone()).await.unwrap();
    store
        .create_observation_world(b.clone(), place_b.clone(), || Ok(()))
        .await
        .unwrap();
    let target = |world: &WorldDto, place: &PlaceDto| DestinationGuard {
        world_id: world.id.clone(),
        world_revision: 1,
        place_id: place.id.clone(),
        place_revision: 1,
    };
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .select_observation_scope(&target(&b, &place_b), || Ok(()))
        .await
        .unwrap();
    let theme_b = apply_theme("Bだけのテーマ").await;
    store
        .select_observation_scope(&target(&a, &place_a), || Ok(()))
        .await
        .unwrap();

    let themes = || async {
        sqlx::query_as::<_, (String, String)>(
            "SELECT q.command_id,p.place_id FROM publication_pending q
            JOIN publication_places p USING(sequence) WHERE q.command_id IN (?,?) ORDER BY q.text",
        )
        .bind(&theme_a)
        .bind(&theme_b)
        .fetch_all(&store.resources().pool)
        .await
        .unwrap()
    };
    assert_eq!(
        themes().await,
        [
            (theme_a.clone(), place_a.id.clone()),
            (theme_b.clone(), place_b.id.clone())
        ]
    );
    store.delete_world(&a.id, 1, || Ok(())).await.unwrap();
    assert_eq!(themes().await, [(theme_b, place_b.id.clone())]);
    store
        .select_observation_scope(&target(&b, &place_b), || Ok(()))
        .await
        .unwrap();
    assert_eq!(
        store.player_snapshot().await.unwrap().themes[0].text,
        "Bだけのテーマ"
    );
}
