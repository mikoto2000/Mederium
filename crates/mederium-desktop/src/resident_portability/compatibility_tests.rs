use super::*;
use crate::resident_transfer::{
    DestinationGuard, EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot, PackageCopy,
    ProjectedEvent, Projection, RetainedBlock, H1_REVISION, H1_SELECTION,
};
use mederium_domain::memory::MemoryUnits;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[test]
fn reexport_after_a_low_numbered_destination_turn_keeps_the_original_h1_boundary() {
    let source = ExperienceOrigin {
        store_id: Uuid::new_v4(),
        world_id: Uuid::new_v4(),
        place_id: Uuid::new_v4(),
        resident_id: Uuid::new_v4(),
        turn_id: Uuid::new_v4(),
    };
    let source_world = source.world_id;
    let source_experience = source.turn_id;
    let text = "元で保持した記憶";
    let heading = "[E1007] ";
    let canonical = format!("{heading}{text}");
    let original = H1Snapshot {
        revision: H1_REVISION.into(),
        selection: H1_SELECTION.into(),
        compacted_through: 1009,
        high_water: 1009,
        blocks: vec![RetainedBlock {
            position: 1007,
            id: "E1007".into(),
            byte_range: heading.len()..canonical.len(),
            checksum: Sha256::digest(text.as_bytes()).into(),
            origin: source,
            events: vec![EventOrigin {
                event_id: Uuid::new_v4(),
                sequence: 1,
                speaker: Some("元の話者".into()),
            }],
        }],
        recent: vec![],
        canonical,
    };
    let capacity = MemoryUnits::new(6000);
    let source_file = MemoryEntries::from_h1(b"{}".to_vec().into(), &original, capacity).unwrap();
    let mut destination = source_file.decode_h1(capacity).unwrap();
    let native_turn_in_destination = (3, Uuid::new_v4());
    let new_position = destination.high_water + 1;
    let destination_world = Uuid::new_v4();
    destination.recent.push(ExperienceTurn {
        position: new_position,
        origin: ExperienceOrigin {
            store_id: Uuid::new_v4(),
            world_id: destination_world,
            place_id: Uuid::new_v4(),
            resident_id: Uuid::new_v4(),
            turn_id: native_turn_in_destination.1,
        },
        events: vec![ProjectedEvent {
            origin: EventOrigin {
                event_id: Uuid::new_v4(),
                sequence: 2,
                speaker: None,
            },
            visibility: Projection::SelfOnly,
            text: "受入後の最初の本人経験".into(),
        }],
    });
    destination.high_water = new_position;
    assert_ne!(new_position, native_turn_in_destination.0);

    let mut reexport =
        MemoryEntries::from_h1(b"{}".to_vec().into(), &destination, capacity).unwrap();
    let decoded = reexport.decode_h1(capacity).unwrap();
    assert_eq!(decoded.compacted_through, 1009);
    assert_eq!(decoded.high_water, 1010);
    assert_eq!(decoded.canonical, original.canonical);
    assert_eq!(decoded.blocks[0].origin.world_id, source_world);
    assert_eq!(decoded.blocks[0].origin.turn_id, source_experience);
    assert_eq!(decoded.recent.len(), 1);
    assert_eq!(decoded.recent[0].origin.world_id, destination_world);
    assert_eq!(
        decoded.recent[0].origin.turn_id,
        native_turn_in_destination.1
    );
    assert_eq!(decoded.recent[0].events[0].text, "受入後の最初の本人経験");
    assert!(source_file.decode_h1(capacity).unwrap().recent.is_empty());

    let old_index = std::str::from_utf8(&reexport.index).unwrap();
    reexport.index = old_index
        .replacen('{', "{\"sourceWorldTokenUsage\":123,", 1)
        .into_bytes()
        .into();
    assert!(reexport.decode_h1(capacity).is_err());
    assert_eq!(
        source_file.decode_h1(capacity).unwrap().canonical,
        original.canonical
    );
}

#[tokio::test]
async fn purging_file_source_preserves_the_other_store_and_its_replay_receipt_after_reopen() {
    use crate::{
        catalog::sample_draft, generation2::Generation2Store, resource_ledger::WorldConfiguration,
    };
    use mederium_domain::resources::world::{Cycle, Policy};
    use serde_json::json;

    let scratch = tempfile::tempdir().unwrap();
    let source_path = scratch.path().join("A");
    let destination_path = scratch.path().join("B");
    let source = Generation2Store::open(&source_path).await.unwrap();
    let destination = Generation2Store::open(&destination_path).await.unwrap();
    source.register_samples(sample_draft()).await.unwrap();
    let world_id = Uuid::new_v4().to_string();
    destination
        .save_world(crate::catalog::WorldDto {
            id: world_id.clone(),
            name: "先の世界 B".into(),
            markdown: "B の定義".into(),
            interval_seconds: 180,
            revision: 0,
        })
        .await
        .unwrap();
    destination
        .save_place(crate::catalog::PlaceDto {
            id: Uuid::new_v4().to_string(),
            world_id: world_id.clone(),
            name: "B の場".into(),
            markdown: "B の場の定義".into(),
            revision: 0,
        })
        .await
        .unwrap();
    destination
        .save_agent(crate::catalog::AgentDto {
            id: Uuid::new_v4().to_string(),
            world_id,
            name: "B の既存住人".into(),
            markdown: "B の本人定義".into(),
            icon_data_url: None,
            model_profile_id: None,
            revision: 0,
        })
        .await
        .unwrap();

    let a = source.catalog().await.unwrap();
    let b = destination.catalog().await.unwrap();
    let world_a = a.world.unwrap();
    let place_a = a.place.unwrap();
    let resident_a = &a.agents[0];
    let world_b = b.world.unwrap();
    let place_b = b.place.unwrap();
    let resident_b = &b.agents[0];
    let pool_a = &source.resources().pool;
    let pool_b = &destination.resources().pool;

    let second_active_world =
        sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,?,1,?)")
            .bind(&world_b.id)
            .bind(world_b.revision)
            .bind(serde_json::to_string(&world_b).unwrap())
            .execute(pool_a)
            .await
            .unwrap_err();
    assert!(second_active_world
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation()));
    for pool in [pool_a, pool_b] {
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',opened_once=1 WHERE singleton=1")
            .execute(pool)
            .await
            .unwrap();
    }
    for (store, world, capacity) in [
        (&source, &world_a.id, 1000),
        (&destination, &world_b.id, 8000),
    ] {
        store
            .resources()
            .configure(
                &Uuid::new_v4().to_string(),
                world,
                0,
                WorldConfiguration {
                    policy: Policy::Capped {
                        capacity,
                        cycle: Cycle::Manual,
                    },
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 80,
                },
                1234,
            )
            .await
            .unwrap();
    }

    let turn_b = Uuid::new_v4().to_string();
    let event_b = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,3,?,?,'spoken')")
        .bind(&turn_b).bind(json!({"worldId":world_b.id,"placeId":place_b.id}).to_string())
        .bind(json!([resident_b.id]).to_string()).execute(pool_b).await.unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Place','UtterancePublished',?)")
        .bind(&event_b).bind(&turn_b).bind(&resident_b.id).bind(json!({"text":"B の発話"}).to_string())
        .execute(pool_b).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&resident_b.id)
        .bind(&turn_b)
        .execute(pool_b)
        .await
        .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&resident_b.id)
        .bind(&event_b)
        .execute(pool_b)
        .await
        .unwrap();

    let store_a: String =
        sqlx::query_scalar("SELECT id FROM resource_store_identity WHERE singleton=1")
            .fetch_one(pool_a)
            .await
            .unwrap();
    let file = encode_definition(
        &Uuid::new_v4().to_string(),
        &Definition::from_agent(resident_a).unwrap(),
        &DefinitionOrigin {
            source_store_id: store_a,
            source_world_id: world_a.id.clone(),
            source_place_id: Some(place_a.id.clone()),
            source_resident_id: resident_a.id.clone(),
        },
    )
    .unwrap();
    let package = decode_definition(&file).unwrap().into_shared().unwrap();
    let target = DestinationGuard {
        world_id: world_b.id.clone(),
        world_revision: world_b.revision,
        place_id: place_b.id,
        place_revision: place_b.revision,
    };
    let stale = DestinationGuard {
        world_id: world_a.id.clone(),
        world_revision: world_a.revision,
        place_id: place_a.id,
        place_revision: place_a.revision,
    };
    assert_eq!(
        destination
            .accept_definition_package(
                Uuid::new_v4(),
                &package,
                &stale,
                PackageCopy::Existing,
                || Ok(())
            )
            .await,
        Err(Error::Conflict),
    );
    let operation = Uuid::new_v4();
    let receipt = destination
        .accept_definition_package(operation, &package, &target, PackageCopy::Existing, || {
            Ok(())
        })
        .await
        .unwrap();
    let state = |store: &Generation2Store| {
        let pool = store.resources().pool.clone();
        let resident = resident_b.id.clone();
        let world = world_b.id.clone();
        let turn = turn_b.clone();
        async move {
            let state = sqlx::query_scalar::<_, String>(
                "SELECT json_object(
                     'residents', (SELECT count(*) FROM agents WHERE world_id=?2),
                     'original', (SELECT json(data) FROM agents WHERE id=?1),
                     'events', (SELECT json_group_array(json(payload)) FROM simulation_events WHERE turn_id=?3),
                     'memory', (SELECT json_group_array(event_id) FROM agent_experiences WHERE agent_id=?1),
                     'experienced', (SELECT json_group_array(turn_id) FROM experienced_turns WHERE agent_id=?1),
                     'budget', (SELECT json_array(id,capacity,consumed,held,revision) FROM world_token_periods WHERE world_id=?2),
                     'checkpoint', json((SELECT json_array(lifecycle,run_intent,opened_once) FROM checkpoint WHERE singleton=1))
                 )",
            ).bind(resident).bind(world).bind(turn).fetch_one(&pool).await.unwrap();
            serde_json::from_str::<serde_json::Value>(&state).unwrap()
        }
    };
    let before = state(&destination).await;
    assert_eq!(before["checkpoint"], json!(["Stopped", 0, 1]));
    assert_eq!(
        source
            .delete_world(&world_b.id, world_b.revision, || Ok(()))
            .await,
        Err(Error::Conflict)
    );
    assert_eq!(source.catalog().await.unwrap().agents.len(), a.agents.len());
    source
        .delete_world(&world_a.id, world_a.revision, || Ok(()))
        .await
        .unwrap();
    assert!(source.catalog().await.unwrap().agents.is_empty());
    source.close().await;
    assert_eq!(state(&destination).await, before);

    destination.close().await;
    let destination = Generation2Store::open(&destination_path).await.unwrap();
    assert_eq!(state(&destination).await, before);
    let replay = destination
        .accept_definition_package(operation, &package, &target, PackageCopy::Existing, || {
            Err(Error::GateClosed)
        })
        .await
        .unwrap();
    assert_eq!(replay, receipt);
    assert_eq!(state(&destination).await, before);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM world_token_periods WHERE world_id=?")
            .bind(&world_a.id)
            .fetch_one(&destination.resources().pool)
            .await
            .unwrap(),
        0,
    );
    destination.close().await;
}
