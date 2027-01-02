use super::*;
use crate::{
    resident_transfer::{
        DefinitionPackage, DestinationGuard, PackageCopy, ResidentDefinition, ResidentIntake,
        ResidentOrigin,
    },
    resource_driver::{ResourceControl, ResourceDriver},
    resource_management::ResourceChange,
    runtime::{SystemClock, SystemRandom},
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

fn fixture_destination(world: &WorldDto, place: &PlaceDto) -> DestinationGuard {
    DestinationGuard {
        world_id: world.id.clone(),
        world_revision: 1,
        place_id: place.id.clone(),
        place_revision: 1,
    }
}

fn fixture_world(name: &str) -> (WorldDto, PlaceDto) {
    let world = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: name.into(),
        markdown: "世界".into(),
        revision: 0,
        interval_seconds: 180,
    };
    let place = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world.id.clone(),
        name: name.into(),
        revision: 0,
        markdown: "場".into(),
    };
    (world, place)
}

#[tokio::test]
async fn independent_registration_reopens_then_world_placement_grants_participation_atomically() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let id = Uuid::new_v4().to_string();
    let operation = Uuid::new_v4();
    let request = || {
        serde_json::from_value(json!({
            "id": id, "revision": 0, "name": "合成住人", "markdown": "本人のSOUL",
            "iconDataUrl": null, "modelProfileId": null,
        }))
        .unwrap()
    };
    let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    driver
        .save_managed_resident(operation, request(), &driver.operation_context())
        .await
        .unwrap();
    let snapshot = store.player_snapshot().await.unwrap();
    assert!(snapshot.catalog.agents.is_empty());
    assert!(snapshot.observation_worlds.is_empty());
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;

    let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let context = driver.operation_context();
    driver
        .save_managed_resident(operation, request(), &context)
        .await
        .unwrap();
    let snapshot = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(snapshot["managedResidents"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot["managedResidents"][0]["definition"]["id"], id);
    assert_eq!(
        snapshot["managedResidents"][0]["worldId"],
        serde_json::Value::Null
    );
    assert_eq!(snapshot["managedResidents"][0]["present"], false);

    let (world, place) = fixture_world("居間");
    let (other, other_place) = fixture_world("居間");
    store.save_world(world.clone()).await.unwrap();
    store
        .create_observation_world(other.clone(), other_place.clone(), || Ok(()))
        .await
        .unwrap();
    let membership = MembershipChange::World {
        world_id: world.id.clone(),
        world_revision: 1,
    };
    let assign = Uuid::new_v4();
    driver
        .change_resident_membership(assign, &id, 1, &membership, &context)
        .await
        .unwrap();
    driver
        .change_resident_membership(assign, &id, 1, &membership, &context)
        .await
        .unwrap();
    assert_eq!(
        driver
            .change_resident_membership(assign, &id, 2, &MembershipChange::Unassign, &context)
            .await,
        Err(Error::Conflict)
    );
    store.save_place(place.clone()).await.unwrap();
    let pool = &store.resources().pool;
    assert!(
        sqlx::query("UPDATE memberships SET present=1 WHERE agent_id=?")
            .bind(&id)
            .execute(pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("INSERT INTO resident_placements VALUES(?,?)")
        .bind(&id)
        .bind(&other_place.id)
        .execute(pool)
        .await
        .is_err());
    // A place in another world is chosen as one atomic change: membership
    // and placement move together, and placement is the participation intent.
    let cross_world_place = MembershipChange::Place {
        destination: fixture_destination(&other, &other_place),
    };
    driver
        .change_resident_membership(Uuid::new_v4(), &id, 2, &cross_world_place, &context)
        .await
        .unwrap();
    let destination: (String, bool, Option<String>, i64) = sqlx::query_as(
        "SELECT a.world_id,m.present,p.place_id,a.revision FROM agents a
         JOIN memberships m ON m.agent_id=a.id LEFT JOIN resident_placements p ON p.agent_id=a.id
         WHERE a.id=?",
    )
    .bind(&id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(destination, (other.id.clone(), true, Some(other_place.id.clone()), 3));
    // Repeating the same destination is refused instead of writing a change.
    assert_eq!(
        driver
            .change_resident_membership(
                Uuid::new_v4(),
                &id,
                3,
                &cross_world_place,
                &context
            )
            .await,
        Err(Error::Conflict)
    );
    // Direct database writes still cannot break the world/place pairing.
    assert!(sqlx::query("INSERT INTO resident_placements VALUES(?,?)")
        .bind(&id)
        .bind(&place.id)
        .execute(pool)
        .await
        .is_err());
    // Leaving the world records the departure from the placed place.
    driver
        .change_resident_membership(
            Uuid::new_v4(),
            &id,
            3,
            &MembershipChange::Unassign,
            &context
        )
        .await
        .unwrap();
    let destination: (Option<String>, bool, Option<String>, i64) = sqlx::query_as(
        "SELECT a.world_id,m.present,p.place_id,a.revision FROM agents a
         JOIN memberships m ON m.agent_id=a.id LEFT JOIN resident_placements p ON p.agent_id=a.id
         WHERE a.id=?",
    )
    .bind(&id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(destination, (None, false, None, 4));
    let departure: String = sqlx::query_scalar(
        "SELECT p.place_id FROM publication_pending q JOIN publication_places p USING(sequence)
         WHERE q.subject_agent_id=? AND q.kind='AgentLeft'",
    )
    .bind(&id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(departure, other_place.id);
    let sent: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(sent, 0);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn last_place_and_world_deletion_preserve_private_experience_and_original_scope() {
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store
        .register_samples(catalog::sample_draft())
        .await
        .unwrap();
    let original = store.catalog().await.unwrap();
    let world = original.world.unwrap();
    let place = original.place.unwrap();
    let agent = &original.agents[0];
    let pool = &store.resources().pool;
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
        .execute(pool)
        .await
        .unwrap();
    let (other_world, other_place) = fixture_world("削除対象外");
    store
        .create_observation_world(other_world.clone(), other_place.clone(), || Ok(()))
        .await
        .unwrap();
    let mut world_edit = world.clone();
    world_edit.name = "削除する世界の名前".into();
    let mut place_edit = place.clone();
    place_edit.markdown = "削除する場の本文".into();
    let mut other_place_edit = other_place.clone();
    other_place_edit.revision = 1;
    other_place_edit.markdown = "残す場の本文".into();
    for change in [
        ResourceChange::World(world_edit),
        ResourceChange::Place(place_edit),
        ResourceChange::Place(other_place_edit.clone()),
    ] {
        store
            .accept_resource_change(&Uuid::new_v4().to_string(), change, 1, 1)
            .await
            .unwrap();
        store.apply_resource_management_boundary().await.unwrap();
    }
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let management_counts = |target: String| async move {
        sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT (SELECT count(*) FROM management_targets WHERE target=?1),
                    (SELECT count(*) FROM pending_commands WHERE target=?1),
                    (SELECT count(*) FROM management_target_scopes WHERE target=?1)",
        )
        .bind(target)
        .fetch_one(pool)
        .await
        .unwrap()
    };
    let world_target = format!("world:{}", world.id);
    let place_target = format!("place:{}", place.id);
    assert_eq!(management_counts(world_target.clone()).await, (1, 1, 1));
    assert_eq!(management_counts(place_target.clone()).await, (1, 1, 1));
    let mut metadata = agent.clone();
    metadata.name = "編集した住人".into();
    store
        .accept_resource_change(
            &Uuid::new_v4().to_string(),
            ResourceChange::Agent(metadata),
            agent.revision,
            agent.revision,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    sqlx::query("UPDATE memberships SET present=1 WHERE agent_id=?")
        .bind(&agent.id)
        .execute(pool)
        .await
        .unwrap();
    let turn = Uuid::new_v4();
    let event = Uuid::new_v4();
    sqlx::query("INSERT INTO simulation_turns VALUES(?,8,?,'[]','spoken',NULL)")
        .bind(turn.to_string())
        .bind(json!({"worldId":world.id,"placeId":place.id}).to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
        VALUES(?,?,'Place','UtterancePublished',json_object('text','合成発話'))",
    )
    .bind(event.to_string())
    .bind(turn.to_string())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent.id)
        .bind(turn.to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&agent.id)
        .bind(event.to_string())
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(store.player_snapshot().await.unwrap().timeline.len(), 1);
    // The garden uses explicit IDs while observation remains in the original place.
    use super::garden_management::GardenTarget;
    let garden_world = GardenTarget {
        world_id: world.id.clone(),
        place_id: None,
    };
    let garden_place = GardenTarget {
        world_id: world.id.clone(),
        place_id: Some(place.id.clone()),
    };
    let other_garden = GardenTarget {
        world_id: other_world.id.clone(),
        place_id: Some(other_place.id.clone()),
    };
    let place_detail =
        serde_json::to_value(store.garden_detail(&garden_place).await.unwrap().unwrap()).unwrap();
    assert_eq!(place_detail["place"]["revision"], place.revision);
    let resident = place_detail["residents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == agent.id)
        .unwrap();
    assert_eq!(resident["placeId"], place.id);
    assert_eq!(resident["present"], true);
    assert!(resident.get("markdown").is_none());
    let other_before =
        serde_json::to_value(store.garden_detail(&other_garden).await.unwrap().unwrap()).unwrap();
    let target = DestinationGuard {
        world_id: world.id.clone(),
        world_revision: world.revision,
        place_id: place.id.clone(),
        place_revision: place.revision,
    };
    assert_eq!(
        store.delete_place(&target, || Err(Error::GateClosed)).await,
        Err(Error::GateClosed)
    );
    assert_eq!(management_counts(place_target.clone()).await, (1, 1, 1));
    sqlx::query(
        "CREATE TRIGGER fixture_reject_place_delete BEFORE DELETE ON places
         BEGIN SELECT RAISE(ABORT,'fixture rollback'); END",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        store.delete_place(&target, || Ok(())).await,
        Err(Error::Storage)
    );
    assert_eq!(
        serde_json::to_value(store.garden_detail(&garden_place).await.unwrap().unwrap()).unwrap(),
        place_detail,
    );
    assert_eq!(management_counts(place_target.clone()).await, (1, 1, 1));
    sqlx::query("DROP TRIGGER fixture_reject_place_delete")
        .execute(pool)
        .await
        .unwrap();
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    driver
        .delete_place_scoped(&target, &driver.operation_context())
        .await
        .unwrap();
    assert!(store.garden_detail(&garden_place).await.unwrap().is_none());
    let world_detail =
        serde_json::to_value(store.garden_detail(&garden_world).await.unwrap().unwrap()).unwrap();
    assert_eq!(world_detail["placeCount"], 0);
    let formerly_placed = world_detail["residents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == agent.id)
        .unwrap();
    assert!(formerly_placed["placeId"].is_null());
    assert_eq!(formerly_placed["present"], false);
    assert_eq!(management_counts(place_target).await, (0, 0, 0));
    assert_eq!(management_counts(world_target.clone()).await, (1, 1, 1));
    let snapshot = store.player_snapshot().await.unwrap();
    assert!(snapshot.catalog.place.is_none() && snapshot.timeline.is_empty());
    assert_eq!(snapshot.managed_residents.len(), 3);
    assert_eq!(snapshot.catalog.world.unwrap().id, world.id);
    assert!(store
        .observation_history(&world.id, &place.id, "99")
        .await
        .is_err());
    driver
        .delete_world_scoped(
            &world.id,
            world.revision,
            &world.name,
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert!(store.garden_detail(&garden_world).await.unwrap().is_none());
    assert_eq!(
        serde_json::to_value(store.garden_detail(&other_garden).await.unwrap().unwrap()).unwrap(),
        other_before,
    );
    assert_eq!(management_counts(world_target).await, (0, 0, 0));
    assert_eq!(
        management_counts(format!("agent:{}", agent.id)).await,
        (1, 1, 0)
    );
    assert_eq!(
        management_counts(format!("place:{}", other_place.id)).await,
        (1, 1, 1),
    );
    let other_definition: (String, String) = sqlx::query_as(
        "SELECT w.data->>'markdown',p.data->>'markdown'
         FROM worlds w JOIN places p ON p.world_id=w.id WHERE w.id=? AND p.id=?",
    )
    .bind(&other_world.id)
    .bind(&other_place.id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        other_definition,
        (other_world.markdown, other_place_edit.markdown)
    );
    let snapshot = store.player_snapshot().await.unwrap();
    assert!(snapshot.catalog.world.is_none() && snapshot.catalog.agents.is_empty());
    assert_eq!(snapshot.managed_residents.len(), 3);
    let saved: (Option<String>, bool, String, i64, String, String) = sqlx::query_as(
        "SELECT a.world_id,m.present,a.data->>'markdown',e.position,o.world_id,o.place_id
         FROM agents a JOIN memberships m ON a.id=m.agent_id
         JOIN resident_memory_events e ON e.agent_id=a.id
         JOIN observation_turn_origins o ON o.turn_id=e.turn_id WHERE a.id=?",
    )
    .bind(&agent.id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        saved,
        (
            None,
            false,
            agent.markdown.clone(),
            8,
            world.id.clone(),
            place.id
        )
    );
    assert!(sqlx::query(
        "UPDATE agents SET world_id=?1,data=json_set(data,'$.worldId',?1) WHERE id=?2"
    )
    .bind(&world.id)
    .bind(&agent.id)
    .execute(pool)
    .await
    .is_err());
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(pool)
        .await
        .unwrap()
        .is_empty());

    let (replacement, next_place) = fixture_world("別の世界");
    store
        .create_observation_world(replacement.clone(), next_place.clone(), || Ok(()))
        .await
        .unwrap();
    let version: i64 = sqlx::query_scalar("SELECT revision FROM agents WHERE id=?")
        .bind(&agent.id)
        .fetch_one(pool)
        .await
        .unwrap();
    store
        .change_resident_membership(
            Uuid::new_v4(),
            &agent.id,
            version,
            &MembershipChange::World {
                world_id: replacement.id.clone(),
                world_revision: 1,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    store
        .change_resident_membership(
            Uuid::new_v4(),
            &agent.id,
            version + 1,
            &MembershipChange::Place {
                destination: fixture_destination(&replacement, &next_place),
            },
            || Ok(()),
        )
        .await
        .unwrap();
    let next = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_turns VALUES(?,200,?,'[]','spoken',NULL)")
        .bind(&next)
        .bind(json!({"worldId":replacement.id,"placeId":next_place.id}).to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent.id)
        .bind(&next)
        .execute(pool)
        .await
        .unwrap();
    let positions: Vec<i64> = sqlx::query_scalar(
        "SELECT position FROM resident_memory_turns WHERE agent_id=? ORDER BY position",
    )
    .bind(&agent.id)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(positions, [8, 9]);
    assert!(store.player_snapshot().await.unwrap().timeline.is_empty());
}

#[tokio::test]
async fn shared_intake_creates_only_unaffiliated_residents_even_in_world_creation_transaction() {
    let store = Generation2Store::memory().await.unwrap();
    let pool = &store.resources().pool;
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
        .execute(pool)
        .await
        .unwrap();
    for create_world in [false, true] {
        let package = DefinitionPackage {
            origin: ResidentOrigin {
                store_id: Uuid::new_v4(),
                world_id: Uuid::new_v4(),
                place_id: Some(Uuid::new_v4()),
                resident_id: Uuid::new_v4(),
            },
            package_id: Uuid::new_v4(),
            fingerprint: [3; 32],
            definition: ResidentDefinition {
                name: "同名".into(),
                soul: "定義".into(),
                icon_data_url: None,
            },
        };
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        if create_world {
            let (world, place) = fixture_world("同梱");
            catalog::write_record(&mut tx, Table::World, &world)
                .await
                .unwrap();
            catalog::write_record(&mut tx, Table::Place, &place)
                .await
                .unwrap();
        }
        let operation = Uuid::new_v4();
        let accepted = super::resident_transfer::accept_unaffiliated_in(
            &mut tx,
            operation,
            ResidentIntake::Definition(&package),
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
        assert_eq!((accepted.world_id, accepted.place_id), (None, None));
        tx.commit().await.unwrap();
        let location: (Option<String>, Option<String>, bool) = sqlx::query_as(
            "SELECT a.world_id,p.place_id,m.present FROM agents a JOIN memberships m ON m.agent_id=a.id
             LEFT JOIN resident_placements p ON p.agent_id=a.id WHERE a.id=?",
        ).bind(&accepted.resident_id).fetch_one(pool).await.unwrap();
        assert_eq!(location, (None, None, false));
    }
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM worlds),(SELECT count(*) FROM places),(SELECT count(*) FROM resource_executions)",
    ).fetch_one(pool).await.unwrap();
    assert_eq!(counts, (1, 1, 0));
}

#[tokio::test]
async fn placed_residents_awaiting_invitation_become_participating_on_upgrade() {
    use crate::resource_ledger::SCHEMAS;
    use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};

    let directory = std::env::temp_dir().join(format!("mederium-membership-upgrade-{}", Uuid::new_v4()));
    let generation = directory.join("generation-2");
    std::fs::create_dir_all(&generation).unwrap();
    let path = generation.join("mederium.db");
    let mut old = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(false),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TABLE resource_schema(generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT")
        .execute(&mut old).await.unwrap();
    for (index, &source) in SCHEMAS[..82].iter().enumerate() {
        sqlx::raw_sql(source).execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
            .bind(index as i64 + 1)
            .bind(source)
            .execute(&mut old)
            .await
            .unwrap();
    }
    let store_id = Uuid::new_v4();
    sqlx::query("INSERT INTO resource_store_identity VALUES(1,?)")
        .bind(store_id.to_string())
        .execute(&mut old)
        .await
        .unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
        .execute(&mut old)
        .await
        .unwrap();
    let world = Uuid::new_v4().to_string();
    let place = Uuid::new_v4().to_string();
    let waiting = Uuid::new_v4().to_string();
    let joined = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO worlds VALUES(?,1,1,?)")
        .bind(&world)
        .bind(json!({"id":world,"revision":1,"name":"世界","markdown":"世界","intervalSeconds":180}).to_string())
        .execute(&mut old).await.unwrap();
    sqlx::query("INSERT INTO places VALUES(?,1,?,?)")
        .bind(&place)
        .bind(&world)
        .bind(json!({"id":place,"worldId":world,"revision":1,"name":"場","markdown":"場"}).to_string())
        .execute(&mut old).await.unwrap();
    for (id, name, present) in [(&waiting, "待ち", 0), (&joined, "参加", 1)] {
        sqlx::query("INSERT INTO agents VALUES(?,1,?,NULL,?)")
            .bind(id)
            .bind(&world)
            .bind(json!({"id":id,"worldId":world,"revision":1,"name":name,"markdown":name,"modelProfileId":null}).to_string())
            .execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO resident_placements VALUES(?,?)")
            .bind(id)
            .bind(&place)
            .execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO memberships VALUES(?,?,1)")
            .bind(id)
            .bind(present)
            .execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO management_targets VALUES(?,1,1,?,?)")
            .bind(format!("membership:{id}"))
            .bind(json!({"kind":"Member","value":{"agentId":id,"present":present==1,"revision":1}}).to_string())
            .bind(json!({"kind":"Member","value":{"agentId":id,"present":present==1,"revision":1}}).to_string())
            .execute(&mut old).await.unwrap();
    }
    old.close().await.unwrap();

    let store = Generation2Store::open(&directory).await.unwrap();
    let pool = &store.resources().pool;
    let waiting_state: (bool, i64) = sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
        .bind(&waiting).fetch_one(pool).await.unwrap();
    assert_eq!(waiting_state, (true, 2));
    let joined_state: (bool, i64) = sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
        .bind(&joined).fetch_one(pool).await.unwrap();
    assert_eq!(joined_state, (true, 1));
    let kept: (String, String) = sqlx::query_as("SELECT l.place_id,a.data->>'name' FROM agents a JOIN resident_placements l ON l.agent_id=a.id WHERE a.id=?")
        .bind(&waiting).fetch_one(pool).await.unwrap();
    assert_eq!(kept, (place.clone(), "待ち".into()));
    let preview: String = sqlx::query_scalar("SELECT preview FROM management_targets WHERE target=?")
        .bind(format!("membership:{waiting}"))
        .fetch_one(pool).await.unwrap();
    assert_eq!(serde_json::from_str::<serde_json::Value>(&preview).unwrap()["value"]["present"], json!(true));
    let sent: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(pool).await.unwrap();
    assert_eq!(sent, 0);
    store.close().await;
    std::fs::remove_dir_all(directory).unwrap();
}
