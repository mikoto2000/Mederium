use super::*;
use mederium_domain::configuration::ObservationScope;
use uuid::Uuid;

#[tokio::test]
async fn observation_tree_projects_only_confirmed_active_participants() {
    use crate::resource_management::ResourceChange;
    use serde_json::json;

    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = create_roster_world(&store, catalog.world.as_ref().unwrap()).await;
    let place = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world.id,
        name: "同じ名前の庭".into(),
        markdown: "場の非公開設定".into(),
        revision: 0,
    };
    store.save_place(place.clone()).await.unwrap();
    let other = PlaceDto {
        id: Uuid::new_v4().to_string(),
        ..place.clone()
    };
    store.save_place(other.clone()).await.unwrap();
    let icon = synthetic_roster_icon();
    let resident = AgentDto {
        id: Uuid::new_v4().to_string(),
        world_id: place.world_id.clone(),
        name: "同名の住人".into(),
        markdown: "住人の非公開設定".into(),
        revision: 0,
        icon_data_url: Some(icon.clone()),
        ..catalog.agents[0].clone()
    };
    let waiting = AgentDto {
        id: Uuid::new_v4().to_string(),
        ..resident.clone()
    };
    store.save_agent(resident.clone()).await.unwrap();
    store.save_agent(waiting.clone()).await.unwrap();
    let pool = &store.resources().pool;
    let revision: i64 = sqlx::query_scalar("SELECT revision FROM memberships WHERE agent_id=?")
        .bind(&resident.id)
        .fetch_one(pool)
        .await
        .unwrap();

    let roster = |place_id: String| {
        let store = &store;
        async move {
            let snapshot = store.player_snapshot().await.unwrap();
            let worlds = serde_json::to_value(&snapshot.observation_worlds).unwrap();
            worlds
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|world| world["places"].as_array().unwrap())
                .find(|place| place["id"] == place_id)
                .unwrap()["participants"]
                .clone()
        }
    };
    let expected = json!([{"id": resident.id, "name": resident.name, "iconDataUrl": icon}]);
    let accept = |id, present, revision| {
        store.accept_resource_change(
            id,
            ResourceChange::Member {
                agent_id: resident.id.clone(),
                present,
                revision,
            },
            revision,
            revision,
        )
    };
    accept("join", true, revision).await.unwrap();
    assert_eq!(roster(place.id.clone()).await, json!([]));
    store.apply_resource_management_boundary().await.unwrap();
    assert!(roster(place.id.clone()).await == expected);
    assert_eq!(roster(other.id.clone()).await, json!([]));
    accept("leave", false, revision + 1).await.unwrap();
    assert!(roster(place.id.clone()).await == expected);
    store.apply_resource_management_boundary().await.unwrap();
    assert_eq!(roster(place.id.clone()).await, json!([]));

    // Move the placement while absent, then apply a new invitation.
    sqlx::query("UPDATE resident_placements SET place_id=? WHERE agent_id=?")
        .bind(&other.id)
        .bind(&resident.id)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(roster(other.id.clone()).await, json!([]));
    accept("rejoin", true, revision + 2).await.unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    assert!(roster(other.id.clone()).await == expected);
    assert_eq!(roster(place.id.clone()).await, json!([]));

    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(pool)
        .await
        .unwrap();
    store
        .select_observation_scope(
            &crate::resident_transfer::DestinationGuard {
                world_id: place.world_id.clone(),
                world_revision: 1,
                place_id: other.id.clone(),
                place_revision: 1,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(
        roster(other.id.clone()).await,
        json!([{"id": resident.id, "name": resident.name}])
    );
    let selected = store.player_snapshot().await.unwrap();
    let selected_resident = selected
        .catalog
        .agents
        .iter()
        .find(|agent| agent.id == resident.id)
        .unwrap();
    assert!(selected_resident.icon_data_url.as_deref() == Some(icon.as_str()));

    // A retained placement and stale present row cannot expose a retired resident.
    sqlx::query("INSERT INTO local_resident_transfers VALUES('retired-fixture','fixture',?,?,?,?,'Relocate',NULL)")
        .bind(&resident.id).bind(&place.world_id).bind(&other.id).bind(&resident.id)
        .execute(pool).await.unwrap();
    sqlx::query("INSERT INTO resident_retirements VALUES(?,'retired-fixture')")
        .bind(&resident.id)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(roster(other.id).await, json!([]));
}

async fn create_roster_world(store: &Generation2Store, original: &WorldDto) -> WorldDto {
    let world = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: "合成世界B".into(),
        revision: 0,
        ..original.clone()
    };
    store.save_world(world.clone()).await.unwrap();
    world
}

fn synthetic_roster_icon() -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut state = 1_u32;
    let pixels: Vec<u8> = (0..128 * 128 * 4)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        })
        .collect();
    let mut png_bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut png_bytes, 128, 128);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    crate::avatar::normalize(Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png_bytes)
    )))
    .unwrap()
    .unwrap()
}

#[tokio::test]
async fn observation_tree_snapshot_cost_with_image_heavy_rosters() {
    use std::time::Instant;

    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = create_roster_world(&store, catalog.world.as_ref().unwrap()).await;
    let icon = synthetic_roster_icon();
    let pool = &store.resources().pool;
    for place_index in 0..3 {
        let place = PlaceDto {
            id: Uuid::new_v4().to_string(),
            name: format!("合成の庭 {place_index}"),
            world_id: world.id.clone(),
            revision: 0,
            ..catalog.place.as_ref().unwrap().clone()
        };
        store.save_place(place.clone()).await.unwrap();
        for _ in 0..16 {
            let resident = AgentDto {
                id: Uuid::new_v4().to_string(),
                world_id: world.id.clone(),
                revision: 0,
                icon_data_url: Some(icon.clone()),
                ..catalog.agents[0].clone()
            };
            store.save_agent(resident.clone()).await.unwrap();
            sqlx::query("UPDATE resident_placements SET place_id=? WHERE agent_id=?")
                .bind(&place.id)
                .bind(&resident.id)
                .execute(pool)
                .await
                .unwrap();
        }
    }
    for present in [false, true] {
        sqlx::query("UPDATE memberships SET present=? WHERE agent_id IN (SELECT id FROM agents WHERE world_id=?)")
            .bind(present).bind(&world.id).execute(pool).await.unwrap();
        let mut elapsed = Vec::new();
        let mut bytes = 0;
        for _ in 0..10 {
            let start = Instant::now();
            let snapshot = store.player_snapshot().await.unwrap();
            let wire = serde_json::to_vec(&snapshot).unwrap();
            elapsed.push(start.elapsed());
            bytes = wire.len();
        }
        elapsed.sort_unstable();
        assert_eq!(bytes > 48 * icon.len(), present);
        eprintln!(
            "48 residents, present={present}, each icon={} bytes, snapshot={bytes} bytes, read+JSON: median={:?}, max={:?}",
            icon.len(), elapsed[elapsed.len() / 2], elapsed.last().unwrap()
        );
    }
}

#[tokio::test]
async fn create_observation_place_rejects_a_retired_world_at_its_current_revision() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(catalog::sample_draft())
        .await
        .unwrap();
    let world = store.catalog().await.unwrap().world.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .delete_world(&world.id, world.revision, || Ok(()))
        .await
        .unwrap();
    let revision = sqlx::query_scalar(
        "SELECT w.revision FROM worlds w JOIN retired_worlds r ON r.id=w.id WHERE w.id=?",
    )
    .bind(&world.id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    let place = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world.id.clone(),
        name: "追加する場".into(),
        markdown: "追加する場".into(),
        revision: 0,
    };
    assert_eq!(
        store
            .create_observation_place(&world.id, revision, place, || Ok(()))
            .await,
        Err(Error::Conflict)
    );
    assert!(store.catalog().await.unwrap().world.is_none());
}

#[tokio::test]
async fn scoped_turn_preparation_checks_both_world_and_place() {
    let (store, _signal, _clock) = crate::resource_binding::tests::assessed_fixture().await;
    let catalog = store.catalog().await.unwrap();
    let world_id = catalog.world.unwrap().id;
    let place_id = catalog.place.unwrap().id;
    for wrong in [
        ObservationScope::parse(&Uuid::new_v4().to_string(), &place_id).unwrap(),
        ObservationScope::parse(&world_id, &Uuid::new_v4().to_string()).unwrap(),
    ] {
        assert!(matches!(
            store
                .prepare_turn_for(&Uuid::new_v4().to_string(), &wrong)
                .await,
            Err(Error::GateClosed),
        ));
    }
    let expected = ObservationScope::parse(&world_id, &place_id).unwrap();
    let id = Uuid::new_v4().to_string();
    let preparation = store.prepare_turn_for(&id, &expected).await.unwrap();
    assert_eq!(preparation.scope(), &expected);
    let legacy = store.prepare_turn(&id).await.unwrap();
    assert_eq!(legacy.scope(), &expected);
    assert_eq!(
        legacy.readiness_fingerprint(),
        preparation.readiness_fingerprint()
    );

    let another = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world_id.clone(),
        name: "別の場".into(),
        markdown: "別の場".into(),
        revision: 0,
    };
    store.save_place(another.clone()).await.unwrap();
    sqlx::query("UPDATE resident_placements SET place_id=? WHERE place_id=?")
        .bind(&another.id)
        .bind(&place_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let scoped = ObservationScope::parse(&world_id, &another.id).unwrap();
    let separate = store
        .prepare_turn_for(&Uuid::new_v4().to_string(), &scoped)
        .await
        .unwrap();
    assert_eq!(separate.scope(), &scoped);
    assert_eq!(store.catalog().await.unwrap().place.unwrap().id, place_id);
    let (selected, dormant): (String, String) = {
        let pool = &store.resources().pool;
        let mut tx = pool.begin().await.unwrap();
        super::observation_coordinator::record_dormant_in(&mut tx, &scoped)
            .await
            .unwrap();
        let state = sqlx::query_as(
            "SELECT (SELECT lifecycle FROM checkpoint WHERE singleton=1),
                    (SELECT lifecycle FROM place_checkpoints WHERE place_id=?)",
        )
        .bind(&another.id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        state
    };
    assert_eq!(selected, store.lifecycle().await.unwrap());
    assert_ne!(selected, "Dormant");
    assert_eq!(dormant, "Dormant");
}

#[tokio::test]
async fn public_history_reads_the_selected_place_and_preserves_unambiguous_legacy_turns() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    for (index, (archive, text)) in [
        (
            serde_json::json!({"worldId": world.id, "placeId": place.id}),
            "この場の発話",
        ),
        (
            serde_json::json!({"worldId": world.id}),
            "旧版のこの場の発話",
        ),
        (
            serde_json::json!({"worldId": Uuid::new_v4().to_string(), "placeId": place.id}),
            "別世界",
        ),
        (
            serde_json::json!({"worldId": world.id, "placeId": Uuid::new_v4().to_string()}),
            "別の場",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let turn = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,?,'[]','spoken')")
            .bind(&turn)
            .bind(index as i64 + 1)
            .bind(archive.to_string())
            .execute(&store.resources().pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,'Place','UtterancePublished',?)")
            .bind(Uuid::new_v4().to_string())
            .bind(&turn)
            .bind(serde_json::json!({"text": text}).to_string())
            .execute(&store.resources().pool)
            .await
            .unwrap();
    }
    let timeline = store.player_snapshot().await.unwrap().timeline;
    let texts: Vec<_> = timeline.iter().map(|event| event.text.as_str()).collect();
    assert_eq!(texts, ["この場の発話", "旧版のこの場の発話"]);
}

#[tokio::test]
async fn delayed_a_result_settles_the_original_account_after_b_is_selected_in_the_fixture() {
    use crate::resource_ledger::*;
    use mederium_domain::resources::{
        usage::{NormalizedUsage, Report, ReportedUsage},
        world::{Cycle, Policy},
    };
    let (store, signal, clock) = crate::resource_binding::tests::assessed_fixture().await;
    let world_a = store.catalog().await.unwrap().world.unwrap();
    let world_b = super::world_deletion_tests::alternate_world_fixture(&store).await;
    store
        .save_place(PlaceDto {
            id: Uuid::new_v4().to_string(),
            world_id: world_b.id.clone(),
            name: "場B".into(),
            markdown: "場Bの目印".into(),
            revision: 0,
        })
        .await
        .unwrap();
    store
        .resources()
        .configure(
            &Uuid::new_v4().to_string(),
            &world_b.id,
            0,
            WorldConfiguration {
                policy: Policy::Capped {
                    capacity: 950,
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

    let turn = Uuid::new_v4().to_string();
    let prep = store.prepare_turn(&turn).await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let draft = store
        .prepare_decision_drafts(&prep, signal.permit())
        .await
        .unwrap()
        .remove(0);
    let metadata_id = Uuid::new_v4().to_string();
    let count = store
        .resources()
        .prepare_metadata_count(
            &metadata_id,
            draft.generation_id(),
            draft.payload(),
            draft.identity(),
            &clock,
            1000,
        )
        .await
        .unwrap();
    let metadata_claim = store
        .resources()
        .claim_metadata_count(&count, draft.identity(), &clock, 1000)
        .await
        .unwrap();
    store
        .resources()
        .record_metadata_headers(&metadata_claim, 200)
        .await
        .unwrap();
    let count_evidence = crate::input_token_count::parse_input_count(
        br#"{"object":"response.input_tokens","input_tokens":37}"#,
    )
    .unwrap();
    let count = store
        .resources()
        .complete_metadata_count(&metadata_claim, &count_evidence)
        .await
        .unwrap();
    let request = draft.turn_request(count).unwrap();
    let TurnStart::Active(active) = store
        .begin_turn(prep, vec![request], &clock, 1000)
        .await
        .unwrap()
    else {
        panic!("fixture should start an A turn");
    };
    let reserved = &active.requests()[0];
    store
        .resources()
        .record_send_intent(reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = store
        .resources()
        .claim_dispatch(reserved, draft.identity(), &clock, 1000)
        .await
        .unwrap();
    let before_a = store
        .resources()
        .world(&world_a.id)
        .await
        .unwrap()
        .unwrap()
        .consumed;
    let before_b = store
        .resources()
        .world(&world_b.id)
        .await
        .unwrap()
        .unwrap()
        .consumed;

    // Reproduce the stopped boundary, while the already dispatched A result is delayed.
    let mut selection = store.resources().pool.begin().await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(&mut *selection)
        .await
        .unwrap();
    sqlx::query("PRAGMA ignore_check_constraints=ON")
        .execute(&mut *selection)
        .await
        .unwrap();
    for (world, marker) in [(&world_a.id, 3), (&world_b.id, 1), (&world_a.id, 2)] {
        sqlx::query("UPDATE worlds SET singleton=? WHERE id=?")
            .bind(marker)
            .bind(world)
            .execute(&mut *selection)
            .await
            .unwrap();
    }
    sqlx::query("PRAGMA ignore_check_constraints=OFF")
        .execute(&mut *selection)
        .await
        .unwrap();
    selection.commit().await.unwrap();
    assert!(draft.validate_dispatch_source(&store).await.is_err());
    store.resources().record_headers(&claim, 200).await.unwrap();
    let usage = NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(37), Some(3), None, None, Some(40)).unwrap()),
        None,
        None,
    )
    .unwrap();
    store
        .resources()
        .record_outcome(
            &claim,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result: ResultFact::Valid,
                usage: ResourceUsage::Normalized(usage),
            },
        )
        .await
        .unwrap();
    store
        .resources()
        .settle_world(draft.generation_id())
        .await
        .unwrap();
    store
        .resources()
        .settle_world(draft.generation_id())
        .await
        .unwrap();
    store
        .resources()
        .settle_energy(draft.generation_id())
        .await
        .unwrap();
    let owner: String = sqlx::query_scalar("SELECT world_id FROM resource_executions WHERE id=?")
        .bind(draft.generation_id())
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(owner, world_a.id);
    assert_eq!(
        store
            .resources()
            .world(&world_a.id)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        before_a + 40
    );
    assert_eq!(
        store
            .resources()
            .world(&world_b.id)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        before_b
    );
    let snapshot = store.player_snapshot().await.unwrap();
    assert_eq!(snapshot.catalog.world.unwrap().id, world_b.id);
    assert!(snapshot.timeline.is_empty());
}

#[tokio::test]
async fn catalog_keeps_two_worlds_and_two_places_without_changing_the_selected_scene() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let initial = store.catalog().await.unwrap();
    let world_a = initial.world.unwrap();
    let place_a = initial.place.unwrap();
    let world_b = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: "別の世界".into(),
        markdown: "別の世界の定義".into(),
        revision: 0,
        interval_seconds: world_a.interval_seconds,
    };
    store.save_world(world_b.clone()).await.unwrap();
    let place_b = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world_b.id.clone(),
        name: "別世界の居間".into(),
        markdown: "別世界の場の定義".into(),
        revision: 0,
    };
    let place_a2 = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world_a.id.clone(),
        name: "庭".into(),
        markdown: "元の世界の第二の場".into(),
        revision: 0,
    };
    store.save_place(place_b.clone()).await.unwrap();
    store.save_place(place_a2.clone()).await.unwrap();
    let selected = store.catalog().await.unwrap();
    assert_eq!(selected.world.unwrap().id, world_a.id);
    assert_eq!(selected.place.unwrap().id, place_a.id);
    let live: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let places: i64 = sqlx::query_scalar("SELECT count(*) FROM places")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!((live, places), (2, 3));
}

#[tokio::test]
async fn selected_snapshot_keeps_legacy_events_and_excludes_other_world_residents() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let initial = store.catalog().await.unwrap();
    let world_a = initial.world.unwrap();
    let place_a = initial.place.unwrap();
    let turn = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,1,'{}','[]','spoken')")
        .bind(&turn).execute(&store.resources().pool).await.unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,'Place','UtterancePublished',json_object('text','既存の発話'))")
        .bind(Uuid::new_v4().to_string()).bind(&turn).execute(&store.resources().pool).await.unwrap();
    let world_b = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: "世界B".into(),
        ..WorldDto {
            revision: 0,
            ..world_a.clone()
        }
    };
    store.save_world(world_b.clone()).await.unwrap();
    let place_b = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world_b.id.clone(),
        name: "Bの場".into(),
        revision: 0,
        ..place_a.clone()
    };
    store.save_place(place_b).await.unwrap();
    let resident_b = AgentDto {
        id: Uuid::new_v4().to_string(),
        world_id: world_b.id,
        revision: 0,
        ..initial.agents[0].clone()
    };
    store.save_agent(resident_b.clone()).await.unwrap();
    store
        .save_place(PlaceDto {
            id: Uuid::new_v4().to_string(),
            name: "Aの第二の場".into(),
            revision: 0,
            ..place_a.clone()
        })
        .await
        .unwrap();
    let snapshot = store.player_snapshot().await.unwrap();
    assert_eq!(snapshot.catalog.place.unwrap().id, place_a.id);
    assert!(snapshot
        .catalog
        .agents
        .iter()
        .all(|agent| agent.world_id == world_a.id));
    assert!(snapshot
        .residents
        .iter()
        .all(|resident| resident.id != resident_b.id));
    assert!(snapshot
        .memberships
        .iter()
        .all(|member| member.agent_id != resident_b.id));
    assert_eq!(snapshot.timeline.len(), 1);
    assert_eq!(snapshot.timeline[0].text, "既存の発話");
}

#[tokio::test]
async fn scene_receipt_requires_the_confirmed_place_and_survives_selecting_another_place() {
    use crate::{
        resident_transfer::DestinationGuard,
        resource_driver::{ResourceControl, ResourceDriver, WorldWriteScope},
        resource_management::ResourceChange,
        runtime::{SystemClock, SystemRandom},
    };
    use std::sync::Arc;

    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let other = Uuid::new_v4().to_string();
    store
        .save_place(PlaceDto {
            id: other.clone(),
            revision: 0,
            ..place.clone()
        })
        .await
        .unwrap();
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let original = driver.operation_context();
    let scope = |context| -> WorldWriteScope {
        serde_json::from_value(serde_json::json!({
            "worldId": world.id, "operationContext": context,
        }))
        .unwrap()
    };
    let scene = |place_id: &str| ResourceChange::Scene {
        world_id: world.id.clone(),
        place_id: place_id.into(),
        text: "A lantern lit up.".into(),
    };
    driver
        .accept_change_scoped(
            "accepted-scene",
            scene(&place.id),
            0,
            0,
            Some(scope(original.clone())),
        )
        .await
        .unwrap();
    driver
        .select_observation_scope(
            &DestinationGuard {
                world_id: world.id.clone(),
                world_revision: world.revision,
                place_id: other.clone(),
                place_revision: 1,
            },
            &original,
        )
        .await
        .unwrap();
    assert_eq!(
        driver
            .accept_change_scoped("stale-epoch", scene(&other), 0, 0, Some(scope(original)))
            .await,
        Err(Error::Conflict),
    );
    assert_eq!(
        driver
            .accept_change_scoped(
                "other-place",
                scene(&place.id),
                0,
                0,
                Some(scope(driver.operation_context()))
            )
            .await,
        Err(Error::Conflict),
    );
    assert_eq!(
        driver
            .accept_change_scoped(
                "accepted-scene",
                scene(&other),
                0,
                0,
                Some(scope(driver.operation_context()))
            )
            .await,
        Err(Error::Conflict),
    );
    let ownership: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.world_id,p.place_id FROM publication_pending q JOIN publication_places p USING(sequence)
         JOIN management_receipt_scopes s ON s.command_id=q.command_id WHERE q.kind='SceneIntroduced'",
    ).fetch_all(&store.resources().pool).await.unwrap();
    assert_eq!(ownership, [(world.id.clone(), place.id)]);
    let view = store.player_snapshot().await.unwrap();
    assert_eq!(view.catalog.place.unwrap().id, other);
    assert!(view.timeline.is_empty() && view.themes.is_empty());
    driver
        .delete_world_scoped(
            &world.id,
            world.revision,
            &world.name,
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM publication_pending WHERE kind='SceneIntroduced'"
        )
        .fetch_one(&store.resources().pool)
        .await
        .unwrap(),
        0
    );
}

#[tokio::test]
async fn selecting_another_place_preserves_checkpoint_and_publications_after_restart() {
    let root = std::env::temp_dir().join(format!("mederium-observation-scope-{}", Uuid::new_v4()));
    let store = Generation2Store::open(&root).await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let initial = store.catalog().await.unwrap();
    let world_a = initial.world.unwrap();
    let place_a = initial.place.unwrap();
    let a = crate::resident_transfer::DestinationGuard {
        world_id: world_a.id.clone(),
        world_revision: world_a.revision,
        place_id: place_a.id,
        place_revision: place_a.revision,
    };
    let world_b = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: "世界B".into(),
        revision: 0,
        ..world_a
    };
    let place_b = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: world_b.id.clone(),
        name: "Bの場".into(),
        markdown: "世界Bの場の定義".into(),
        revision: 0,
    };
    store
        .create_observation_world(world_b.clone(), place_b.clone(), || Ok(()))
        .await
        .unwrap();
    let b = crate::resident_transfer::DestinationGuard {
        world_id: world_b.id,
        world_revision: 1,
        place_id: place_b.id,
        place_revision: 1,
    };
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert!(matches!(
        store.select_observation_scope(&b, || Ok(())).await,
        Err(Error::GateClosed)
    ));
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .accept_resource_change(
            &Uuid::new_v4().to_string(),
            crate::resource_management::ResourceChange::Theme {
                text: "Aだけのテーマ".into(),
            },
            0,
            0,
        )
        .await
        .unwrap();
    store
        .accept_resource_change(
            "scene-a",
            crate::resource_management::ResourceChange::Scene {
                world_id: a.world_id.clone(),
                place_id: a.place_id.clone(),
                text: "Aの灯台が点灯した。".into(),
            },
            0,
            0,
        )
        .await
        .unwrap();
    assert!(matches!(
        store.select_observation_scope(&b, || Ok(())).await,
        Err(Error::Conflict)
    ));
    store.apply_resource_management_boundary().await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert!(matches!(
        store.select_observation_scope(&b, || Ok(())).await,
        Err(Error::Conflict)
    ));
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .select_observation_scope(&b, || Ok(()))
            .await
            .unwrap()
            .unwrap()
            .lifecycle,
        "Stopped"
    );
    let b_view = store.player_snapshot().await.unwrap();
    assert_eq!(b_view.catalog.world.unwrap().id, b.world_id);
    assert!(b_view.themes.is_empty());
    assert!(b_view.catalog.agents.is_empty());
    let transitions: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT world_id,place_id,lifecycle FROM observation_lifecycle_events ORDER BY sequence",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        transitions,
        [
            (a.world_id.clone(), a.place_id.clone(), "Paused".into()),
            (a.world_id.clone(), a.place_id.clone(), "Stopped".into()),
            (a.world_id.clone(), a.place_id.clone(), "Running".into()),
            (a.world_id.clone(), a.place_id.clone(), "Stopped".into()),
        ]
    );
    let interrupted_turn = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids)
                 VALUES(?,1,json_object('worldId',?,'placeId',?),'[]')",
    )
    .bind(&interrupted_turn)
    .bind(&b.world_id)
    .bind(&b.place_id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    store.close().await;

    let reopened = Generation2Store::open(&root).await.unwrap();
    assert_eq!(
        reopened.catalog().await.unwrap().place.unwrap().id,
        b.place_id
    );
    let recovery: (String, String, String) =
        sqlx::query_as("SELECT world_id,place_id,turn_id FROM observation_recovery_events")
            .fetch_one(&reopened.resources().pool)
            .await
            .unwrap();
    assert_eq!(
        recovery,
        (b.world_id.clone(), b.place_id.clone(), interrupted_turn)
    );
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0")
        .execute(&reopened.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        reopened
            .select_observation_scope(&a, || Ok(()))
            .await
            .unwrap()
            .unwrap()
            .lifecycle,
        "Stopped"
    );
    let a_view = reopened.player_snapshot().await.unwrap();
    assert_eq!(a_view.catalog.place.unwrap().id, a.place_id);
    assert_eq!(a_view.themes[0].text, "Aだけのテーマ");
    assert_eq!(a_view.catalog.agents.len(), 3);
    assert!(a_view.timeline.is_empty());
    let pending_scenes: Vec<String> = sqlx::query_scalar(
        "SELECT text FROM selected_publication_pending WHERE kind='SceneIntroduced'",
    )
    .fetch_all(&reopened.resources().pool)
    .await
    .unwrap();
    assert_eq!(pending_scenes, ["Aの灯台が点灯した。".to_owned()]);
    reopened.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn unfinished_turns_use_their_stored_place_for_local_preparation() {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let other = PlaceDto {
        id: Uuid::new_v4().to_string(),
        name: "別の場".into(),
        revision: 0,
        ..place.clone()
    };
    store.save_place(other.clone()).await.unwrap();
    let archive_active = |place_id: String, number: i64| {
        let store = &store;
        let world_id = world.id.clone();
        async move {
            sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES(?,?,json_object('worldId',?,'placeId',?),'[]')")
                .bind(Uuid::new_v4().to_string()).bind(number).bind(world_id).bind(place_id)
                .execute(&store.resources().pool).await.unwrap();
        }
    };
    archive_active(other.id, 1).await;
    let id = Uuid::new_v4().to_string();
    let ready = store.prepare_turn(&id).await.unwrap();
    assert_eq!(ready.scope().place_id.as_str(), place.id);
    archive_active(place.id, 2).await;
    assert!(matches!(
        store.prepare_turn(&id).await,
        Err(Error::Conflict)
    ));
}

#[tokio::test]
async fn initial_and_paginated_history_use_place_order_instead_of_global_turn_numbers() {
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let first = catalog.place.unwrap();
    let other = PlaceDto {
        id: Uuid::new_v4().to_string(),
        name: "中間の場".into(),
        revision: 0,
        ..first.clone()
    };
    store.save_place(other.clone()).await.unwrap();
    for (n, p) in [(1, &first), (2, &other), (3, &first)] {
        let turn = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                     VALUES(?,?,json_object('worldId',?,'placeId',?),'[]','silent')",
        )
        .bind(&turn)
        .bind(n)
        .bind(&world.id)
        .bind(&p.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,'Place','SilenceRecorded','{}')")
            .bind(Uuid::new_v4().to_string()).bind(&turn).execute(&store.resources().pool).await.unwrap();
    }
    let events = store.player_snapshot().await.unwrap().timeline;
    assert_eq!(
        events.iter().map(|e| e.turn_number).collect::<Vec<_>>(),
        [1, 2]
    );
    let page = store
        .observation_history(&world.id, &first.id, &events[1].sequence_key)
        .await
        .unwrap();
    assert_eq!(page.events[0].turn_number, 1);
    assert_eq!(page.events.len(), 1);
    let search = store
        .search_observation_history(
            &world.id,
            &first.id,
            Some(crate::resource_player::ObservationSearchCriteria {
                keyword: Some("静か".into()),
                agent_id: None,
                first_turn: Some("2".into()),
                last_turn: Some("2".into()),
            }),
            None,
        )
        .await
        .unwrap();
    assert_eq!(search.events.len(), 1);
    assert_eq!(search.events[0].sequence_key, events[1].sequence_key);
    let other_event: i64 = sqlx::query_scalar(
        "SELECT e.sequence FROM simulation_events e
         JOIN observation_turn_origins o USING(turn_id) WHERE o.place_id=?",
    )
    .bind(&other.id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert!(matches!(
        store
            .observation_context(crate::resource_player::ObservationHistoryDestination {
                world_id: world.id.clone(),
                place_id: first.id.clone(),
                sequence_key: other_event.to_string(),
            })
            .await,
        Err(Error::Conflict)
    ));
    assert!(matches!(
        store
            .observation_history(&world.id, &other.id, &events[1].sequence_key)
            .await,
        Err(Error::Conflict)
    ));
}
