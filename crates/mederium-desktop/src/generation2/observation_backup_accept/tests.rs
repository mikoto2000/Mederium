use super::*;
use crate::catalog::{PlaceDto, WorldDto};
use crate::generation2::observation_backup_capture::{
    ActivityRecord, EnergyRecord, ExperienceEventRecord, MemoryBlockRecord,
    MemoryEventOriginRecord, MemoryOriginRecord, MemoryTraitsRecord, StaminaRecord,
};
use crate::observation_backup::{self, BackupKind};

const COMMITTED: &str = "2026-12-27T00:00:00Z";

async fn world() -> (Generation2Store, String, String) {
    let store = Generation2Store::memory().await.unwrap();
    let world_id = Uuid::new_v4().to_string();
    let place_id = Uuid::new_v4().to_string();
    store
        .create_observation_world(
            WorldDto {
                id: world_id.clone(),
                name: "合成の世界".into(),
                markdown: "WORLD-BODY".into(),
                revision: 0,
                interval_seconds: 7,
            },
            PlaceDto {
                id: place_id.clone(),
                world_id: world_id.clone(),
                name: "広場".into(),
                markdown: "PLACE-BODY".into(),
                revision: 0,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    (store, world_id, place_id)
}

fn manifest(package_id: &str, body: &[u8]) -> BackupManifest {
    observation_backup::manifest_for(
        package_id,
        "synthetic-source",
        COMMITTED,
        &[(BackupKind::Definition, "definition/world.jsonl", body)],
    )
    .unwrap()
}

async fn record_receipt(
    store: &Generation2Store,
    operation: &str,
    manifest: &BackupManifest,
    world_id: &str,
    place_id: &str,
) {
    sqlx::query(
        "INSERT INTO observation_backup_receipts(operation_id,package_id,source,fingerprint,world_id,selected_place_id) VALUES(?,?,?,?,?,?)",
    )
    .bind(operation)
    .bind(&manifest.package_id)
    .bind(&manifest.source)
    .bind(fingerprint(manifest).unwrap())
    .bind(world_id)
    .bind(place_id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn receipt_schema_accepts_one_first_acceptance_and_keeps_receipts_immutable() {
    let (store, world_id, place_id) = world().await;
    let package = Uuid::new_v4().to_string();
    let manifest = manifest(&package, b"{\"synthetic\":true}\n");
    let operation = Uuid::new_v4().to_string();
    record_receipt(&store, &operation, &manifest, &world_id, &place_id).await;

    let duplicate = sqlx::query(
        "INSERT INTO observation_backup_receipts(operation_id,package_id,source,fingerprint,world_id,selected_place_id) VALUES(?,?,?,?,?,?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&manifest.package_id)
    .bind(&manifest.source)
    .bind(fingerprint(&manifest).unwrap())
    .bind(&world_id)
    .bind(&place_id)
    .execute(&store.resources().pool)
    .await;
    assert!(
        duplicate.is_err(),
        "same package id must stay a single first acceptance"
    );

    let update =
        sqlx::query("UPDATE observation_backup_receipts SET fingerprint=? WHERE operation_id=?")
            .bind("0".repeat(64))
            .bind(&operation)
            .execute(&store.resources().pool)
            .await;
    assert!(update.is_err(), "receipt must be immutable");

    let delete = sqlx::query("DELETE FROM observation_backup_receipts WHERE operation_id=?")
        .bind(&operation)
        .execute(&store.resources().pool)
        .await;
    assert!(delete.is_err(), "receipt must be immutable");
}

#[tokio::test]
async fn prior_acceptance_replays_existing_receipt_and_rejects_changed_content() {
    let (store, world_id, place_id) = world().await;
    let package = Uuid::new_v4().to_string();
    let first = manifest(&package, b"{\"synthetic\":true}\n");
    let operation = Uuid::new_v4();

    assert_eq!(
        store
            .observation_backup_prior_acceptance(operation, &first)
            .await
            .unwrap(),
        PriorAcceptance::New
    );

    record_receipt(&store, &operation.to_string(), &first, &world_id, &place_id).await;

    let PriorAcceptance::Existing(receipt) = store
        .observation_backup_prior_acceptance(operation, &first)
        .await
        .unwrap()
    else {
        panic!("an accepted archive must return its receipt");
    };
    assert_eq!(receipt.package_id, package);
    assert_eq!(receipt.world_id, world_id);
    assert_eq!(receipt.selected_place_id, place_id);
    assert_eq!(receipt.world_name.as_deref(), Some("合成の世界"));
    assert!(!receipt.deleted);

    // 再起動後の再試行や同一ファイルの再取込も既存 receipt を返す。
    let reimport = Uuid::new_v4();
    assert_eq!(
        store
            .observation_backup_prior_acceptance(reimport, &first)
            .await
            .unwrap(),
        PriorAcceptance::Existing(receipt.clone())
    );

    // 同じ package ID で内容が違えば競合する。
    let changed = manifest(&package, b"{\"synthetic\":false}\n");
    assert!(matches!(
        store
            .observation_backup_prior_acceptance(reimport, &changed)
            .await,
        Err(Error::Conflict)
    ));

    // 同じ操作の再送で内容が違う場合も競合する。
    assert!(matches!(
        store
            .observation_backup_prior_acceptance(operation, &changed)
            .await,
        Err(Error::Conflict)
    ));

    // 同じ操作で別の package ID を送った場合も競合する。
    let other = manifest(&Uuid::new_v4().to_string(), b"{\"synthetic\":true}\n");
    assert!(matches!(
        store
            .observation_backup_prior_acceptance(operation, &other)
            .await,
        Err(Error::Conflict)
    ));
}

#[tokio::test]
async fn deleted_first_acceptance_reports_minimal_receipt_state() {
    let (store, world_id, place_id) = world().await;
    let package = Uuid::new_v4().to_string();
    let manifest = manifest(&package, b"{\"synthetic\":true}\n");
    let operation = Uuid::new_v4();
    record_receipt(
        &store,
        &operation.to_string(),
        &manifest,
        &world_id,
        &place_id,
    )
    .await;

    // 世界の削除は worlds の行を墓標化する（purge_world.sql と同じ順序）。
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO world_purge_guard(singleton,world_id) VALUES(1,?)")
        .bind(&world_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE worlds SET singleton=NULL,data=json_object('id',id,'revision',revision) WHERE id=?",
    )
    .bind(&world_id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM world_purge_guard")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    let PriorAcceptance::Existing(receipt) = store
        .observation_backup_prior_acceptance(operation, &manifest)
        .await
        .unwrap()
    else {
        panic!("a deleted world still keeps its receipt");
    };
    assert!(receipt.deleted);
    assert!(receipt.world_name.is_none());
}

async fn current_scope(
    store: &Generation2Store,
    world_id: &str,
    place_id: &str,
) -> world_set_storage::Scope {
    let world_revision: i64 = sqlx::query_scalar("SELECT revision FROM worlds WHERE id=?")
        .bind(world_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let place_revision: i64 = sqlx::query_scalar("SELECT revision FROM places WHERE id=?")
        .bind(place_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    world_set_storage::Scope {
        world_id: world_id.to_owned(),
        world_revision,
        place_id: place_id.to_owned(),
        place_revision,
    }
}

#[tokio::test]
async fn acceptance_boundary_rechecks_stopped_state_revisions_and_scope() {
    let (store, world_id, place_id) = world().await;
    let scope = current_scope(&store, &world_id, &place_id).await;

    // create_observation_world 直後の checkpoint は Paused のため、
    // 受入の明示的な停止境界（Stopped）には達しない。
    assert_eq!(
        store
            .observation_backup_acceptance_boundary(Some(&scope))
            .await,
        Err(Error::GateClosed)
    );

    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .observation_backup_acceptance_boundary(Some(&scope))
            .await,
        Ok(())
    );

    // 選択中 world があるのに確認済みスコープが無い場合は拒否する。
    assert_eq!(
        store.observation_backup_acceptance_boundary(None).await,
        Err(Error::Conflict)
    );

    // 確認済みスコープの版が現在と一致しない場合は拒否する。
    let mut stale = scope.clone();
    stale.world_revision += 1;
    assert_eq!(
        store
            .observation_backup_acceptance_boundary(Some(&stale))
            .await,
        Err(Error::Conflict)
    );

    // 実行意図が立つと停止境界から外れる。
    sqlx::query("UPDATE checkpoint SET run_intent=1 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .observation_backup_acceptance_boundary(Some(&scope))
            .await,
        Err(Error::GateClosed)
    );
    sqlx::query("UPDATE checkpoint SET run_intent=0 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    // 未確定ターンが残っている場合も拒否する。
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids) VALUES('accept-boundary-turn',1,'{}','[]')",
    )
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .observation_backup_acceptance_boundary(Some(&scope))
            .await,
        Err(Error::GateClosed)
    );
    sqlx::query("DELETE FROM simulation_turns WHERE id='accept-boundary-turn'")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    assert_eq!(
        store
            .observation_backup_acceptance_boundary(Some(&scope))
            .await,
        Ok(())
    );
}

#[tokio::test]
async fn restore_turns_keeps_order_positions_and_minimal_snapshot() {
    let (store, world_id, place_id) = world().await;
    let old_place = Uuid::new_v4().to_string();
    let old_turn_one = Uuid::new_v4().to_string();
    let old_turn_two = Uuid::new_v4().to_string();
    let old_person = Uuid::new_v4().to_string();
    let new_person = Uuid::new_v4().to_string();
    let mut places = HashMap::new();
    places.insert(old_place.clone(), place_id.clone());
    let mut people = HashMap::new();
    people.insert(old_person.clone(), new_person.clone());
    let turns = vec![
        TurnRecord {
            turn_id: old_turn_one.clone(),
            place_id: old_place.clone(),
            position: 1,
            number: 20,
            outcome: "spoken".into(),
            terminal_reason: None,
            participants: vec![old_person],
        },
        TurnRecord {
            turn_id: old_turn_two.clone(),
            place_id: old_place,
            position: 2,
            number: 21,
            outcome: "interrupted".into(),
            terminal_reason: Some("restart".into()),
            participants: Vec::new(),
        },
    ];
    let mut tx = store.resources().pool.begin().await.unwrap();
    let ids = restore_turns_in(&mut tx, &turns, &world_id, &places, &people, Uuid::new_v4)
        .await
        .unwrap();
    assert_eq!(ids.len(), 2);
    let first = ids[&old_turn_one].clone();
    let second = ids[&old_turn_two].clone();
    assert_ne!(first, old_turn_one);
    assert_ne!(second, old_turn_two);
    assert_ne!(first, second);
    tx.commit().await.unwrap();

    let rows: Vec<(String, i64, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id,number,snapshot,participant_ids,outcome,terminal_result FROM simulation_turns ORDER BY number",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, first);
    assert_eq!(rows[1].0, second);
    assert_eq!(rows[0].1, 1);
    assert_eq!(rows[1].1, 2);

    let snapshot: serde_json::Value = serde_json::from_str(&rows[0].2).unwrap();
    assert_eq!(snapshot["worldId"].as_str(), Some(world_id.as_str()));
    assert_eq!(snapshot["placeId"].as_str(), Some(place_id.as_str()));
    assert_eq!(snapshot.as_object().unwrap().len(), 2);

    let participants: Vec<String> = serde_json::from_str(&rows[0].3).unwrap();
    assert_eq!(participants, vec![new_person]);
    assert_eq!(rows[0].4, "spoken");
    assert!(rows[1].5.is_some());
    let terminal: serde_json::Value = serde_json::from_str(rows[1].5.as_deref().unwrap()).unwrap();
    assert_eq!(terminal["outcome"], "interrupted");
    assert_eq!(terminal["reason"], "restart");
    assert!(terminal.get("proposalHash").is_none());

    let positions: Vec<(String, i64)> =
        sqlx::query_as("SELECT turn_id,position FROM observation_turn_positions ORDER BY position")
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(positions, vec![(first.clone(), 1), (second, 2)]);
    let origins: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT turn_id,world_id,place_id FROM observation_turn_origins ORDER BY turn_id",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(origins.len(), 2);
    assert!(origins
        .iter()
        .all(|(_, world, place)| world == &world_id && place == &place_id));
}

#[tokio::test]
async fn restore_turns_rejects_broken_order_or_missing_references_before_writing() {
    let (store, world_id, place_id) = world().await;
    let old_place = Uuid::new_v4().to_string();
    let mut places = HashMap::new();
    places.insert(old_place.clone(), place_id);
    let people: HashMap<String, String> = HashMap::new();
    let turns = vec![
        TurnRecord {
            turn_id: "turns-late".into(),
            place_id: old_place.clone(),
            position: 2,
            number: 1,
            outcome: "silent".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
        TurnRecord {
            turn_id: "turns-early".into(),
            place_id: old_place,
            position: 1,
            number: 2,
            outcome: "silent".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
    ];
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert!(matches!(
        restore_turns_in(&mut tx, &turns, &world_id, &places, &people, Uuid::new_v4).await,
        Err(Error::Conflict)
    ));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(count, 0);
    tx.rollback().await.unwrap();

    let turns = vec![TurnRecord {
        turn_id: "turns-unknown-participant".into(),
        place_id: Uuid::new_v4().to_string(),
        position: 1,
        number: 1,
        outcome: "spoken".into(),
        terminal_reason: None,
        participants: vec!["missing".into()],
    }];
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert!(matches!(
        restore_turns_in(&mut tx, &turns, &world_id, &places, &people, Uuid::new_v4).await,
        Err(Error::Conflict)
    ));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(count, 0);
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn restore_definitions_makes_new_local_ids_without_making_retired_speakers_agents() {
    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let first_place = Uuid::new_v4().to_string();
    let selected_place = Uuid::new_v4().to_string();
    let resident = Uuid::new_v4().to_string();
    let retired = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "元の世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 11,
        revision: 3,
        selected_place_id: selected_place.clone(),
    };
    let places = vec![
        PlaceRecord {
            id: first_place.clone(),
            world_id: source_world.clone(),
            name: "控えの場".into(),
            markdown: "FIRST-BODY".into(),
            revision: 1,
        },
        PlaceRecord {
            id: selected_place.clone(),
            world_id: source_world.clone(),
            name: "選ばれた場".into(),
            markdown: "SELECTED-BODY".into(),
            revision: 2,
        },
    ];
    let residents = vec![ResidentDefinitionRecord {
        id: resident.clone(),
        world_id: source_world.clone(),
        name: "復元住人".into(),
        soul: "SOUL-BODY".into(),
        icon_png_base64: None,
        revision: 5,
    }];
    let retired_speakers = vec![RetiredSpeakerRecord {
        id: retired.clone(),
        world_id: source_world.clone(),
        name: "過去の話者".into(),
    }];

    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let restored = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &retired_speakers,
        Some("新しい世界名"),
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    assert_ne!(restored.world_id, source_world);
    assert_eq!(restored.world_name, "新しい世界名");
    assert_eq!(restored.places.len(), 2);
    assert_eq!(restored.selected_place_id, restored.places[&selected_place]);
    assert_ne!(
        restored.places[&first_place],
        restored.places[&selected_place]
    );
    let agent_id = restored.residents[&resident].clone();
    assert_ne!(agent_id, resident);
    assert_eq!(restored.retired_speakers.len(), 1);
    assert_ne!(restored.retired_speakers[&retired], retired);

    let (name, singleton, revision, markdown): (String, Option<i64>, i64, String) = sqlx::query_as(
        "SELECT data->>'name',singleton,revision,data->>'markdown' FROM worlds WHERE id=?",
    )
    .bind(&restored.world_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(name, "新しい世界名");
    assert_eq!(singleton, None);
    assert_eq!(revision, 1);
    assert_eq!(markdown, "WORLD-BODY");

    let selected: String =
        sqlx::query_scalar("SELECT place_id FROM world_selected_places WHERE world_id=?")
            .bind(&restored.world_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(selected, restored.selected_place_id);

    let place_count: i64 = sqlx::query_scalar("SELECT count(*) FROM places WHERE world_id=?")
        .bind(&restored.world_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(place_count, 2);

    let (agent_name, agent_revision): (String, i64) =
        sqlx::query_as("SELECT data->>'name',revision FROM agents WHERE id=?")
            .bind(&agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(agent_name, "復元住人");
    assert_eq!(agent_revision, 1);

    let membership: (i64, i64) =
        sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
            .bind(&agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(membership, (0, 1));

    let resource_state: String =
        sqlx::query_scalar("SELECT state FROM resource_residents WHERE agent_id=?")
            .bind(&agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(resource_state, "Pending");

    let placement: String =
        sqlx::query_scalar("SELECT place_id FROM resident_placements WHERE agent_id=?")
            .bind(&agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(placement, restored.selected_place_id);

    let retired_as_agent: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM agents WHERE id=?)")
            .bind(&restored.retired_speakers[&retired])
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert!(!retired_as_agent);

    let selected_world: String = sqlx::query_scalar("SELECT id FROM worlds WHERE singleton=1")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_ne!(selected_world, restored.world_id);

    for id in [
        &source_world,
        &first_place,
        &selected_place,
        &resident,
        &retired,
    ] {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1) OR EXISTS(SELECT 1 FROM places WHERE id=?1) OR EXISTS(SELECT 1 FROM agents WHERE id=?1)",
        )
        .bind(id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert!(!exists, "the source id must not be reused as a local id");
    }
}

#[tokio::test]
async fn restore_definitions_rejects_invalid_references_and_id_reuse_before_writing() {
    let (store, _, _) = world().await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();

    let source_world = Uuid::new_v4().to_string();
    let place_id = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "W".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 1,
        revision: 1,
        selected_place_id: Uuid::new_v4().to_string(),
    };
    let places = vec![PlaceRecord {
        id: place_id.clone(),
        world_id: source_world.clone(),
        name: "P".into(),
        markdown: "PLACE-BODY".into(),
        revision: 1,
    }];
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert!(matches!(
        restore_definitions_in(
            &mut tx,
            &world_record,
            &places,
            &[],
            &[],
            None,
            Uuid::new_v4
        )
        .await,
        Err(Error::Conflict)
    ));
    tx.rollback().await.unwrap();
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(before, after);

    let world_record = WorldRecord {
        selected_place_id: place_id,
        ..world_record
    };
    let mut tx = store.resources().pool.begin().await.unwrap();
    let source_for_id = source_world.clone();
    assert!(matches!(
        restore_definitions_in(&mut tx, &world_record, &places, &[], &[], None, move || {
            Uuid::parse_str(&source_for_id).unwrap()
        },)
        .await,
        Err(Error::Conflict)
    ));
    tx.rollback().await.unwrap();
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(before, after);
}

#[tokio::test]
async fn restore_place_states_sets_paused_or_stopped_and_preserves_generation_and_last_turn() {
    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let place_a = Uuid::new_v4().to_string();
    let place_b = Uuid::new_v4().to_string();
    let old_turn_one = Uuid::new_v4().to_string();
    let old_turn_two = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "状態の元世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 9,
        revision: 1,
        selected_place_id: place_a.clone(),
    };
    let places = vec![
        PlaceRecord {
            id: place_a.clone(),
            world_id: source_world.clone(),
            name: "進んだ場".into(),
            markdown: "A-BODY".into(),
            revision: 1,
        },
        PlaceRecord {
            id: place_b.clone(),
            world_id: source_world.clone(),
            name: "未開始の場".into(),
            markdown: "B-BODY".into(),
            revision: 1,
        },
    ];
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &[],
        &[],
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    let turns = vec![
        TurnRecord {
            turn_id: old_turn_one,
            place_id: place_a.clone(),
            position: 1,
            number: 1,
            outcome: "spoken".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
        TurnRecord {
            turn_id: old_turn_two.clone(),
            place_id: place_a.clone(),
            position: 2,
            number: 2,
            outcome: "silent".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
    ];
    let turn_ids = restore_turns_in(
        &mut tx,
        &turns,
        &definitions.world_id,
        &definitions.places,
        &HashMap::new(),
        Uuid::new_v4,
    )
    .await
    .unwrap();
    let states = vec![
        PlaceStateRecord {
            place_id: place_a.clone(),
            lifecycle: "Paused".into(),
            run_intent: false,
            opened_once: true,
            run_generation: 7,
            last_turn_position: 2,
            last_turn_id: Some(old_turn_two),
        },
        PlaceStateRecord {
            place_id: place_b.clone(),
            lifecycle: "Stopped".into(),
            run_intent: false,
            opened_once: false,
            run_generation: 0,
            last_turn_position: 0,
            last_turn_id: None,
        },
    ];
    restore_place_states_in(&mut tx, &states, &definitions.places, &turn_ids)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let new_a = &definitions.places[&place_a];
    let new_b = &definitions.places[&place_b];
    let a_checkpoint: (String, i64, i64) = sqlx::query_as(
        "SELECT lifecycle,run_intent,opened_once FROM place_checkpoints WHERE place_id=?",
    )
    .bind(new_a)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(a_checkpoint, ("Paused".into(), 0, 1));
    let b_checkpoint: (String, i64, i64) = sqlx::query_as(
        "SELECT lifecycle,run_intent,opened_once FROM place_checkpoints WHERE place_id=?",
    )
    .bind(new_b)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(b_checkpoint, ("Stopped".into(), 0, 0));

    let a_runtime: (i64, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT run_generation,stop_reason,recovery_turn_id FROM observation_runtime_details WHERE place_id=?",
    )
    .bind(new_a)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(a_runtime, (7, None, None));
    let b_runtime: (i64, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT run_generation,stop_reason,recovery_turn_id FROM observation_runtime_details WHERE place_id=?",
    )
    .bind(new_b)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(b_runtime, (0, None, None));
}

#[tokio::test]
async fn restore_place_states_rejects_wrong_last_turn_and_run_intent_before_writing() {
    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let place_a = Uuid::new_v4().to_string();
    let place_b = Uuid::new_v4().to_string();
    let old_turn = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "状態検証の世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 9,
        revision: 1,
        selected_place_id: place_a.clone(),
    };
    let places = vec![
        PlaceRecord {
            id: place_a.clone(),
            world_id: source_world.clone(),
            name: "A".into(),
            markdown: "A-BODY".into(),
            revision: 1,
        },
        PlaceRecord {
            id: place_b.clone(),
            world_id: source_world.clone(),
            name: "B".into(),
            markdown: "B-BODY".into(),
            revision: 1,
        },
    ];
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &[],
        &[],
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    let turns = vec![TurnRecord {
        turn_id: old_turn.clone(),
        place_id: place_a.clone(),
        position: 1,
        number: 1,
        outcome: "silent".into(),
        terminal_reason: None,
        participants: Vec::new(),
    }];
    let turn_ids = restore_turns_in(
        &mut tx,
        &turns,
        &definitions.world_id,
        &definitions.places,
        &HashMap::new(),
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let new_a = definitions.places[&place_a].clone();
    let bad_last = vec![
        PlaceStateRecord {
            place_id: place_a.clone(),
            lifecycle: "Paused".into(),
            run_intent: false,
            opened_once: true,
            run_generation: 1,
            last_turn_position: 99,
            last_turn_id: Some(old_turn.clone()),
        },
        PlaceStateRecord {
            place_id: place_b.clone(),
            lifecycle: "Stopped".into(),
            run_intent: false,
            opened_once: false,
            run_generation: 0,
            last_turn_position: 0,
            last_turn_id: None,
        },
    ];
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert!(matches!(
        restore_place_states_in(&mut tx, &bad_last, &definitions.places, &turn_ids).await,
        Err(Error::Conflict)
    ));
    tx.rollback().await.unwrap();

    let details: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_runtime_details WHERE place_id IN (SELECT id FROM places WHERE world_id=?)",
    )
    .bind(&definitions.world_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(details, 0);
    let checkpoint: String =
        sqlx::query_scalar("SELECT lifecycle FROM place_checkpoints WHERE place_id=?")
            .bind(&new_a)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(checkpoint, "Stopped");

    let bad_intent = vec![
        PlaceStateRecord {
            place_id: place_a.clone(),
            lifecycle: "Paused".into(),
            run_intent: true,
            opened_once: true,
            run_generation: 1,
            last_turn_position: 1,
            last_turn_id: Some(old_turn),
        },
        PlaceStateRecord {
            place_id: place_b,
            lifecycle: "Stopped".into(),
            run_intent: false,
            opened_once: false,
            run_generation: 0,
            last_turn_position: 0,
            last_turn_id: None,
        },
    ];
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert!(matches!(
        restore_place_states_in(&mut tx, &bad_intent, &definitions.places, &turn_ids).await,
        Err(Error::Conflict)
    ));
    tx.rollback().await.unwrap();
    let details: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_runtime_details WHERE place_id IN (SELECT id FROM places WHERE world_id=?)",
    )
    .bind(&definitions.world_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(details, 0);
}

#[tokio::test]
async fn restore_resident_states_restores_assessed_energy_memory_and_receipt_origin() {
    use sha2::{Digest, Sha256};

    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let source_place = Uuid::new_v4().to_string();
    let old_resident = Uuid::new_v4().to_string();
    let old_turn = Uuid::new_v4().to_string();
    let soul = "SOUL-BODY";
    let soul_hash = format!("{:x}", Sha256::digest(soul.as_bytes()));
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "状態の世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 5,
        revision: 1,
        selected_place_id: source_place.clone(),
    };
    let places = vec![PlaceRecord {
        id: source_place.clone(),
        world_id: source_world.clone(),
        name: "広場".into(),
        markdown: "PLACE-BODY".into(),
        revision: 1,
    }];
    let residents = vec![ResidentDefinitionRecord {
        id: old_resident.clone(),
        world_id: source_world.clone(),
        name: "復元住人".into(),
        soul: soul.into(),
        icon_png_base64: None,
        revision: 1,
    }];

    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &[],
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    let turns = vec![TurnRecord {
        turn_id: old_turn.clone(),
        place_id: source_place.clone(),
        position: 1,
        number: 1,
        outcome: "spoken".into(),
        terminal_reason: None,
        participants: Vec::new(),
    }];
    let turn_ids = restore_turns_in(
        &mut tx,
        &turns,
        &definitions.world_id,
        &definitions.places,
        &HashMap::new(),
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let package_id = Uuid::new_v4().to_string();
    let backup_manifest = manifest(&package_id, b"{\"synthetic\":true}\n");
    let operation = Uuid::new_v4();
    record_receipt(
        &store,
        &operation.to_string(),
        &backup_manifest,
        &definitions.world_id,
        &definitions.selected_place_id,
    )
    .await;

    let states = vec![ResidentStateRecord {
        resident_id: old_resident.clone(),
        place_id: source_place.clone(),
        membership_present: true,
        membership_revision: 4,
        activity: Some(ActivityRecord {
            text: "休憩中".into(),
            kind: "REST".into(),
            turn_id: old_turn.clone(),
        }),
        resource_state: "Assessed".into(),
        resource_revision: 3,
        stamina: Some(StaminaRecord {
            level: 2,
            capacity: 1000,
            policy_version: 1,
        }),
        energy: Some(EnergyRecord {
            capacity: 1000,
            raw: -5,
            held: 0,
            revision: 2,
        }),
        memory_traits: Some(MemoryTraitsRecord {
            revision: 2,
            origin: "Assessed".into(),
            short_capacity: 100,
            long_capacity: 200,
            short_level: Some(3),
            long_level: Some(3),
            short_basis: Some("InsufficientEvidence".into()),
            long_basis: Some("Indeterminate".into()),
            soul_hash: Some(soul_hash.clone()),
            evaluation_version: Some("eval-v1".into()),
            table_version: "table-v1".into(),
        }),
    }];
    let mut tx = store.resources().pool.begin().await.unwrap();
    restore_resident_states_in(
        &mut tx,
        &states,
        &definitions.residents,
        &definitions.places,
        &turn_ids,
        &definitions.world_id,
        operation,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let agent_id = &definitions.residents[&old_resident];
    let membership: (i64, i64) =
        sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(membership, (1, 4));

    let placement: String =
        sqlx::query_scalar("SELECT place_id FROM resident_placements WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(placement, definitions.places[&source_place]);

    let activity: (String, String) =
        sqlx::query_as("SELECT text,turn_id FROM current_activities WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(activity.0, "休憩中");
    assert_eq!(activity.1, turn_ids[&old_turn]);
    let activity_kind: (String, String) =
        sqlx::query_as("SELECT kind,turn_id FROM current_activity_kinds WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(activity_kind.0, "REST");
    assert_eq!(activity_kind.1, turn_ids[&old_turn]);

    let resource: (String, i64, Option<String>) = sqlx::query_as(
        "SELECT state,revision,active_execution FROM resource_residents WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(resource, ("Assessed".into(), 3, None));

    let assessment: (Option<String>, i64, i64, i64, Option<String>) = sqlx::query_as(
        "SELECT execution_id,stamina_level,capacity,policy_version,reason FROM resident_assessments WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(assessment, (None, 2, 1000, 1, None));

    let energy: (i64, i64, i64, i64) =
        sqlx::query_as("SELECT capacity,raw,held,revision FROM resident_energy WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(energy, (1000, -5, 0, 2));

    let traits: (
        i64,
        String,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT revision,origin,short_capacity,long_capacity,short_level,long_level,short_basis,long_basis,soul_hash,evaluation_version,table_version,execution_id FROM resident_memory_traits WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(traits.0, 2);
    assert_eq!(traits.1, "Assessed");
    assert_eq!((traits.2, traits.3), (100, 200));
    assert_eq!((traits.4, traits.5), (Some(3), Some(3)));
    assert_eq!(traits.6.as_deref(), Some("InsufficientEvidence"));
    assert_eq!(traits.7.as_deref(), Some("Indeterminate"));
    assert_eq!(traits.8.as_deref(), Some(soul_hash.as_str()));
    assert_eq!(traits.9.as_deref(), Some("eval-v1"));
    assert_eq!(traits.10, "table-v1");
    assert_eq!(traits.11, None);

    let origin: (String, String, String, i64, i64) = sqlx::query_as(
        "SELECT operation_id,world_id,soul_sha256,stamina_assessed,traits_assessed FROM observation_backup_profile_origins WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(origin.0, operation.to_string());
    assert_eq!(origin.1, definitions.world_id);
    assert_eq!(origin.2, soul_hash);
    assert_eq!((origin.3, origin.4), (1, 1));
}

#[tokio::test]
async fn restore_resident_states_accepts_pending_provisional_without_origin() {
    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let source_place = Uuid::new_v4().to_string();
    let old_resident = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "待機の世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 5,
        revision: 1,
        selected_place_id: source_place.clone(),
    };
    let places = vec![PlaceRecord {
        id: source_place.clone(),
        world_id: source_world.clone(),
        name: "広場".into(),
        markdown: "PLACE-BODY".into(),
        revision: 1,
    }];
    let residents = vec![ResidentDefinitionRecord {
        id: old_resident.clone(),
        world_id: source_world.clone(),
        name: "未評価住人".into(),
        soul: "PENDING-SOUL".into(),
        icon_png_base64: None,
        revision: 1,
    }];
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &[],
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let states = vec![ResidentStateRecord {
        resident_id: old_resident.clone(),
        place_id: source_place.clone(),
        membership_present: false,
        membership_revision: 1,
        activity: None,
        resource_state: "Pending".into(),
        resource_revision: 1,
        stamina: None,
        energy: None,
        memory_traits: Some(MemoryTraitsRecord {
            revision: 1,
            origin: "Provisional".into(),
            short_capacity: 64,
            long_capacity: 128,
            short_level: None,
            long_level: None,
            short_basis: None,
            long_basis: None,
            soul_hash: None,
            evaluation_version: None,
            table_version: "table-v1".into(),
        }),
    }];
    let mut tx = store.resources().pool.begin().await.unwrap();
    restore_resident_states_in(
        &mut tx,
        &states,
        &definitions.residents,
        &definitions.places,
        &HashMap::new(),
        &definitions.world_id,
        Uuid::new_v4(),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let agent_id = &definitions.residents[&old_resident];
    let membership: (i64, i64) =
        sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(membership, (0, 1));
    let resource: (String, i64, Option<String>) = sqlx::query_as(
        "SELECT state,revision,active_execution FROM resource_residents WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(resource, ("Pending".into(), 1, None));
    let activity_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM current_activities WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(activity_count, 0);
    let assessment_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resident_assessments WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(assessment_count, 0);
    let energy_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resident_energy WHERE agent_id=?")
            .bind(agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(energy_count, 0);
    let origin_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_backup_profile_origins WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(origin_count, 0);
    let traits: (String, Option<i64>, Option<String>, String, Option<String>) = sqlx::query_as(
        "SELECT origin,short_level,soul_hash,table_version,execution_id FROM resident_memory_traits WHERE agent_id=?",
    )
    .bind(agent_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(traits.0, "Provisional");
    assert_eq!(traits.1, None);
    assert_eq!(traits.2, None);
    assert_eq!(traits.3, "table-v1");
    assert_eq!(traits.4, None);
}

#[tokio::test]
async fn restore_public_events_maps_turns_subjects_and_preserves_place_order() {
    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let source_place = Uuid::new_v4().to_string();
    let active_resident = Uuid::new_v4().to_string();
    let retired_speaker = Uuid::new_v4().to_string();
    let old_turn_one = Uuid::new_v4().to_string();
    let old_turn_two = Uuid::new_v4().to_string();
    let old_turn_three = Uuid::new_v4().to_string();
    let old_event_one = Uuid::new_v4().to_string();
    let old_event_two = Uuid::new_v4().to_string();
    let old_event_three = Uuid::new_v4().to_string();
    let old_event_four = Uuid::new_v4().to_string();
    let old_event_five = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "イベントの世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 5,
        revision: 1,
        selected_place_id: source_place.clone(),
    };
    let places = vec![PlaceRecord {
        id: source_place.clone(),
        world_id: source_world.clone(),
        name: "広場".into(),
        markdown: "PLACE-BODY".into(),
        revision: 1,
    }];
    let residents = vec![ResidentDefinitionRecord {
        id: active_resident.clone(),
        world_id: source_world.clone(),
        name: "復元住人".into(),
        soul: "EVENT-SOUL".into(),
        icon_png_base64: None,
        revision: 1,
    }];
    let retired = vec![RetiredSpeakerRecord {
        id: retired_speaker.clone(),
        world_id: source_world.clone(),
        name: "過去の話者".into(),
    }];
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &retired,
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    let turns = vec![
        TurnRecord {
            turn_id: old_turn_one.clone(),
            place_id: source_place.clone(),
            position: 1,
            number: 1,
            outcome: "spoken".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
        TurnRecord {
            turn_id: old_turn_two.clone(),
            place_id: source_place.clone(),
            position: 2,
            number: 2,
            outcome: "spoken".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
        TurnRecord {
            turn_id: old_turn_three.clone(),
            place_id: source_place.clone(),
            position: 3,
            number: 3,
            outcome: "spoken".into(),
            terminal_reason: None,
            participants: Vec::new(),
        },
    ];
    let turn_ids = restore_turns_in(
        &mut tx,
        &turns,
        &definitions.world_id,
        &definitions.places,
        &HashMap::new(),
        Uuid::new_v4,
    )
    .await
    .unwrap();
    let events = vec![
        PublicEventRecord {
            event_id: old_event_five.clone(),
            turn_id: old_turn_three.clone(),
            place_id: source_place.clone(),
            position: 3,
            sequence: 50,
            kind: "UtterancePublished".into(),
            subject_agent_id: Some(retired_speaker.clone()),
            payload: serde_json::json!({"speaker":"過去の話者","text":"昔の言葉"}),
        },
        PublicEventRecord {
            event_id: old_event_one.clone(),
            turn_id: old_turn_one.clone(),
            place_id: source_place.clone(),
            position: 1,
            sequence: 10,
            kind: "ActivityChanged".into(),
            subject_agent_id: Some(active_resident.clone()),
            payload: serde_json::json!({"speaker":"復元住人","text":"散歩"}),
        },
        PublicEventRecord {
            event_id: old_event_three.clone(),
            turn_id: old_turn_two.clone(),
            place_id: source_place.clone(),
            position: 2,
            sequence: 30,
            kind: "UtterancePublished".into(),
            subject_agent_id: Some(active_resident.clone()),
            payload: serde_json::json!({"speaker":"復元住人","text":"今の言葉"}),
        },
        PublicEventRecord {
            event_id: old_event_two.clone(),
            turn_id: old_turn_one.clone(),
            place_id: source_place.clone(),
            position: 1,
            sequence: 20,
            kind: "ThemeIntroduced".into(),
            subject_agent_id: None,
            payload: serde_json::json!({"text":"始まり"}),
        },
        PublicEventRecord {
            event_id: old_event_four.clone(),
            turn_id: old_turn_two.clone(),
            place_id: source_place.clone(),
            position: 2,
            sequence: 35,
            kind: "AgentLeft".into(),
            subject_agent_id: Some(retired_speaker.clone()),
            payload: serde_json::json!({"speaker":"過去の話者","text":"去った"}),
        },
    ];
    let event_ids = restore_public_events_in(
        &mut tx,
        &events,
        &definitions.places,
        &turn_ids,
        &definitions.residents,
        &definitions.retired_speakers,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(event_ids.len(), 5);
    let rows: Vec<(String, String, Option<String>, String, String, String)> = sqlx::query_as(
        "SELECT id,turn_id,subject_agent_id,visibility,kind,payload FROM simulation_events WHERE turn_id IN (SELECT turn_id FROM observation_turn_origins WHERE world_id=?) ORDER BY sequence",
    )
    .bind(&definitions.world_id)
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 5);
    let kinds: Vec<&str> = rows.iter().map(|row| row.4.as_str()).collect();
    assert_eq!(
        kinds,
        vec![
            "ActivityChanged",
            "ThemeIntroduced",
            "UtterancePublished",
            "AgentLeft",
            "UtterancePublished"
        ]
    );
    let new_active = &definitions.residents[&active_resident];
    assert_eq!(rows[0].0, event_ids[&old_event_one]);
    assert_eq!(rows[1].0, event_ids[&old_event_two]);
    assert_eq!(rows[2].0, event_ids[&old_event_three]);
    assert_eq!(rows[3].0, event_ids[&old_event_four]);
    assert_eq!(rows[4].0, event_ids[&old_event_five]);
    assert_eq!(rows[0].1, turn_ids[&old_turn_one]);
    assert_eq!(rows[1].1, turn_ids[&old_turn_one]);
    assert_eq!(rows[2].1, turn_ids[&old_turn_two]);
    assert_eq!(rows[3].1, turn_ids[&old_turn_two]);
    assert_eq!(rows[4].1, turn_ids[&old_turn_three]);
    assert_eq!(rows[0].2.as_deref(), Some(new_active.as_str()));
    assert_eq!(rows[1].2, None);
    assert_eq!(rows[2].2.as_deref(), Some(new_active.as_str()));
    assert_eq!(rows[3].2, None);
    assert_eq!(rows[4].2, None);
    assert!(rows.iter().all(|row| row.3 == "Place"));
    let first_payload: serde_json::Value = serde_json::from_str(&rows[0].5).unwrap();
    assert_eq!(first_payload["text"].as_str(), Some("散歩"));
    let theme_payload: serde_json::Value = serde_json::from_str(&rows[1].5).unwrap();
    assert_eq!(theme_payload["text"].as_str(), Some("始まり"));
}

#[tokio::test]
async fn restore_pending_publications_keeps_captured_place_and_world_owned_receipts() {
    let (store, old_world, old_place) = world().await;
    let source_world = Uuid::new_v4().to_string();
    let place_a = Uuid::new_v4().to_string();
    let place_b = Uuid::new_v4().to_string();
    let resident = Uuid::new_v4().to_string();
    let retired_speaker = Uuid::new_v4().to_string();
    let world_record = WorldRecord {
        id: source_world.clone(),
        name: "公開待ちの世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 5,
        revision: 1,
        selected_place_id: place_b.clone(),
    };
    let places = vec![
        PlaceRecord {
            id: place_a.clone(),
            world_id: source_world.clone(),
            name: "Aの場".into(),
            markdown: "A-BODY".into(),
            revision: 1,
        },
        PlaceRecord {
            id: place_b.clone(),
            world_id: source_world.clone(),
            name: "Bの場".into(),
            markdown: "B-BODY".into(),
            revision: 1,
        },
    ];
    let residents = vec![ResidentDefinitionRecord {
        id: resident.clone(),
        world_id: source_world.clone(),
        name: "公開する住人".into(),
        soul: "PUBLICATION-SOUL".into(),
        icon_png_base64: None,
        revision: 1,
    }];
    let retired = vec![RetiredSpeakerRecord {
        id: retired_speaker.clone(),
        world_id: source_world.clone(),
        name: "過去の話者".into(),
    }];
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &retired,
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let operation = Uuid::new_v4();
    let publications = vec![
        PublicationRecord {
            place_id: place_a.clone(),
            sequence: 41,
            kind: "AgentJoined".into(),
            text: "仲間が加わった".into(),
            subject_agent_id: Some(resident.clone()),
        },
        PublicationRecord {
            place_id: place_a.clone(),
            sequence: 40,
            kind: "ThemeIntroduced".into(),
            text: "新しい話題".into(),
            subject_agent_id: None,
        },
        PublicationRecord {
            place_id: place_b.clone(),
            sequence: 55,
            kind: "AgentLeft".into(),
            text: "過去の話者が去った".into(),
            subject_agent_id: Some(retired_speaker.clone()),
        },
    ];
    let mut tx = store.resources().pool.begin().await.unwrap();
    let sequences = restore_publications_in(
        &mut tx,
        &publications,
        &definitions.places,
        &definitions.residents,
        &definitions.retired_speakers,
        &definitions.world_id,
        operation,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(sequences.len(), 3);
    assert!(sequences[&40] < sequences[&41]);
    let rows: Vec<(i64, String, String, String, Option<String>, String, String)> = sqlx::query_as(
        "SELECT q.sequence,q.command_id,q.kind,q.text,q.subject_agent_id,pp.place_id,s.world_id FROM publication_pending q JOIN publication_places pp ON pp.sequence=q.sequence JOIN management_receipt_scopes s ON s.command_id=q.command_id WHERE q.sequence IN (?,?,?)",
    )
    .bind(sequences[&40])
    .bind(sequences[&41])
    .bind(sequences[&55])
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 3);
    let by_sequence: HashMap<i64, _> = rows.into_iter().map(|row| (row.0, row)).collect();
    let theme = &by_sequence[&sequences[&40]];
    assert_eq!(theme.2, "ThemeIntroduced");
    assert_eq!(theme.3, "新しい話題");
    assert_eq!(theme.4, None);
    assert_eq!(theme.5, definitions.places[&place_a]);
    assert_eq!(theme.6, definitions.world_id);

    let new_resident = &definitions.residents[&resident];
    let joined = &by_sequence[&sequences[&41]];
    assert_eq!(joined.2, "AgentJoined");
    assert_eq!(joined.3, "仲間が加わった");
    assert_eq!(joined.4.as_deref(), Some(new_resident.as_str()));
    assert_eq!(joined.5, definitions.places[&place_a]);
    assert_eq!(joined.6, definitions.world_id);

    let left = &by_sequence[&sequences[&55]];
    assert_eq!(left.2, "AgentLeft");
    assert_eq!(left.3, "過去の話者が去った");
    assert_eq!(left.4, None);
    assert_eq!(left.5, definitions.places[&place_b]);
    assert_eq!(left.6, definitions.world_id);

    for row in by_sequence.values() {
        let fingerprint: String =
            sqlx::query_scalar("SELECT fingerprint FROM management_receipts WHERE id=?")
                .bind(&row.1)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        assert_eq!(fingerprint.len(), 64);
        assert!(fingerprint
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    }
    let correct_places: i64 =
        sqlx::query_scalar("SELECT count(*) FROM publication_places WHERE sequence IN (?,?,?)")
            .bind(sequences[&40])
            .bind(sequences[&41])
            .bind(sequences[&55])
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(correct_places, 3);
    let wrong_scopes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM management_receipt_scopes WHERE command_id IN (?,?,?) AND world_id<>?",
    )
    .bind(&by_sequence[&sequences[&40]].1)
    .bind(&by_sequence[&sequences[&41]].1)
    .bind(&by_sequence[&sequences[&55]].1)
    .bind(&definitions.world_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(wrong_scopes, 0);
    assert_ne!(definitions.world_id, old_world);
    assert_ne!(definitions.places[&place_a], old_place);
}

#[tokio::test]
async fn restore_resident_memory_keeps_summary_recent_experiences_and_cursor() {
    let (store, _, _) = world().await;
    let source_world = Uuid::new_v4();
    let source_place = Uuid::new_v4();
    let source_resident = Uuid::new_v4();
    let source_store = Uuid::new_v4();
    let source_turn = Uuid::new_v4();
    let source_event = Uuid::new_v4();
    let world_record = WorldRecord {
        id: source_world.to_string(),
        name: "記憶の世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 5,
        revision: 1,
        selected_place_id: source_place.to_string(),
    };
    let places = vec![PlaceRecord {
        id: source_place.to_string(),
        world_id: source_world.to_string(),
        name: "広場".into(),
        markdown: "PLACE-BODY".into(),
        revision: 1,
    }];
    let residents = vec![ResidentDefinitionRecord {
        id: source_resident.to_string(),
        world_id: source_world.to_string(),
        name: "記憶の住人".into(),
        soul: "MEMORY-SOUL".into(),
        icon_png_base64: None,
        revision: 1,
    }];
    let operation = Uuid::new_v4();
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &[],
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO observation_backup_receipts(operation_id,package_id,source,fingerprint,world_id,selected_place_id) VALUES(?,?,?,?,?,?)",
    )
    .bind(operation.to_string())
    .bind(Uuid::new_v4().to_string())
    .bind("memory-source")
    .bind("0".repeat(64))
    .bind(&definitions.world_id)
    .bind(&definitions.selected_place_id)
    .execute(&mut *tx)
    .await
    .unwrap();

    let block_text = "覚えたこと";
    let canonical = format!("[E001] {block_text}");
    let head = MemoryHeadRecord {
        resident_id: source_resident.to_string(),
        head_present: true,
        head_revision: 7,
        h1_revision: crate::memory::h1::REVISION.into(),
        h1_selection: crate::memory::h1::SELECTION.into(),
        canonical,
        compacted_through: 1,
        high_water: 2,
        blocks: vec![MemoryBlockRecord {
            position: 1,
            id: "E001".into(),
            range_start: 7,
            range_end: 7 + block_text.len(),
            checksum: format!("{:x}", Sha256::digest(block_text.as_bytes())),
            origin: MemoryOriginRecord {
                store_id: source_store,
                world_id: source_world,
                place_id: source_place,
                resident_id: source_resident,
                turn_id: Uuid::new_v4(),
            },
            events: vec![MemoryEventOriginRecord {
                event_id: source_event,
                sequence: 3,
                speaker: Some("記憶の住人".into()),
            }],
        }],
    };
    let experiences = vec![ExperienceRecord {
        resident_id: source_resident.to_string(),
        position: 2,
        origin: MemoryOriginRecord {
            store_id: source_store,
            world_id: source_world,
            place_id: source_place,
            resident_id: source_resident,
            turn_id: source_turn,
        },
        events: vec![ExperienceEventRecord {
            event_id: source_event,
            sequence: 4,
            speaker: Some("記憶の住人".into()),
            visibility: ExperienceVisibility::ExperiencedPublic,
            text: "新しい記憶".into(),
        }],
    }];
    restore_resident_memory_in(
        &mut tx,
        &[head],
        &experiences,
        &definitions.residents,
        &definitions.world_id,
        operation,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let agent = definitions.residents[&source_resident.to_string()].clone();
    let stored: String = sqlx::query_scalar(
        "SELECT memory_snapshot FROM observation_backup_remembered_memory WHERE agent_id=?",
    )
    .bind(&agent)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(
        snapshot["canonical"].as_str(),
        Some(format!("[E001] {block_text}").as_str())
    );
    assert_eq!(snapshot["recent"][0]["position"].as_i64(), Some(2));

    let high_water: i64 =
        sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
            .bind(&agent)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(high_water, 2);
    let head_row: (i64, Option<String>, i64) = sqlx::query_as(
        "SELECT revision,summary_source_id,compacted_through FROM memory_heads WHERE agent_id=?",
    )
    .bind(&agent)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(head_row, (7, None, 1));

    let memory = store.native_catalog().active_memory(&agent).await.unwrap();
    assert_eq!(memory.summary, block_text);
    assert_eq!(memory.experience_turn_ends, [(2, 1)]);
    assert_eq!(memory.retained_turns, 1);
    assert_eq!(memory.experiences.len(), 1);
    assert!(store.has_resource_memory_source(&agent).await.unwrap());
}

async fn restore_empty_memory_fixture(store: &Generation2Store) -> (String, String, String) {
    let source_world = Uuid::new_v4();
    let source_place = Uuid::new_v4();
    let source_resident = Uuid::new_v4();
    let world_record = WorldRecord {
        id: source_world.to_string(),
        name: "空の記憶の世界".into(),
        markdown: "WORLD-BODY".into(),
        interval_seconds: 5,
        revision: 1,
        selected_place_id: source_place.to_string(),
    };
    let places = vec![PlaceRecord {
        id: source_place.to_string(),
        world_id: source_world.to_string(),
        name: "広場".into(),
        markdown: "PLACE-BODY".into(),
        revision: 1,
    }];
    let residents = vec![ResidentDefinitionRecord {
        id: source_resident.to_string(),
        world_id: source_world.to_string(),
        name: "空の記憶の住人".into(),
        soul: "EMPTY-MEMORY-SOUL".into(),
        icon_png_base64: None,
        revision: 1,
    }];
    let operation = Uuid::new_v4();
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let definitions = restore_definitions_in(
        &mut tx,
        &world_record,
        &places,
        &residents,
        &[],
        None,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO observation_backup_receipts(operation_id,package_id,source,fingerprint,world_id,selected_place_id) VALUES(?,?,?,?,?,?)",
    )
    .bind(operation.to_string())
    .bind(Uuid::new_v4().to_string())
    .bind("empty-memory-source")
    .bind("0".repeat(64))
    .bind(&definitions.world_id)
    .bind(&definitions.selected_place_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    let head = MemoryHeadRecord {
        resident_id: source_resident.to_string(),
        head_present: false,
        head_revision: 0,
        h1_revision: crate::memory::h1::REVISION.into(),
        h1_selection: crate::memory::h1::SELECTION.into(),
        canonical: String::new(),
        compacted_through: 0,
        high_water: 0,
        blocks: vec![],
    };
    restore_resident_memory_in(
        &mut tx,
        &[head],
        &[],
        &definitions.residents,
        &definitions.world_id,
        operation,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let agent = definitions.residents[&source_resident.to_string()].clone();
    (agent, definitions.world_id, definitions.selected_place_id)
}

#[tokio::test]
async fn restore_resident_memory_accepts_absent_head_without_memory_head_row() {
    let (store, _, _) = world().await;
    let (agent, _, _) = restore_empty_memory_fixture(&store).await;

    let heads: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_heads WHERE agent_id=?")
        .bind(&agent)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(heads, 0);
    let cursor: i64 =
        sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
            .bind(&agent)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(cursor, 0);
    let stored: String = sqlx::query_scalar(
        "SELECT memory_snapshot FROM observation_backup_remembered_memory WHERE agent_id=?",
    )
    .bind(&agent)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(snapshot["canonical"].as_str(), Some(""));
    assert_eq!(snapshot["recent"].as_array().map(Vec::len), Some(0));

    let memory = store.native_catalog().active_memory(&agent).await.unwrap();
    assert!(memory.summary.is_empty());
    assert_eq!(memory.retained_turns, 0);
    assert!(memory.experiences.is_empty());
}

#[tokio::test]
async fn restore_resident_memory_advances_new_local_experience_after_cursor() {
    let (store, _, _) = world().await;
    let (agent, world_id, place_id) = restore_empty_memory_fixture(&store).await;

    let turn_id = Uuid::new_v4().to_string();
    let snapshot = serde_json::json!({"worldId": world_id, "placeId": place_id}).to_string();
    let pool = &store.resources().pool;
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,1,?,'[]','silent')",
    )
    .bind(&turn_id)
    .bind(&snapshot)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent)
        .bind(&turn_id)
        .execute(pool)
        .await
        .unwrap();

    let cursor: i64 =
        sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
            .bind(&agent)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(cursor, 1);
    let position: i64 = sqlx::query_scalar(
        "SELECT position FROM resident_memory_positions WHERE agent_id=? AND turn_id=?",
    )
    .bind(&agent)
    .bind(&turn_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(position, 1);
    let view_position: i64 = sqlx::query_scalar(
        "SELECT position FROM resident_memory_turns WHERE agent_id=? AND turn_id=?",
    )
    .bind(&agent)
    .bind(&turn_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(view_position, 1);
    let memory = store.native_catalog().active_memory(&agent).await.unwrap();
    assert_eq!(memory.retained_turns, 1);
}

async fn reference_receipt(store: &Generation2Store, world_id: &str, place_id: &str) -> Uuid {
    let package = Uuid::new_v4().to_string();
    let archive = manifest(&package, b"{\"synthetic\":true}\n");
    let operation = Uuid::new_v4();
    record_receipt(store, &operation.to_string(), &archive, world_id, place_id).await;
    operation
}

fn reference_fixture() -> (
    Vec<AccountingSettingsRecord>,
    Vec<AccountingPeriodRecord>,
    Vec<SettlementRecord>,
) {
    let source_world = Uuid::new_v4().to_string();
    let settings = vec![AccountingSettingsRecord {
        world_id: source_world.clone(),
        revision: 4,
        mode: "Capped".into(),
        capacity: Some(1000),
        cycle: "Manual".into(),
        timezone: "UTC".into(),
        current_period_id: "source-period-2".into(),
    }];
    let periods = vec![
        AccountingPeriodRecord {
            period_id: "source-period-1".into(),
            world_id: source_world.clone(),
            starts_ms: 1000,
            ends_ms: Some(2000),
            cycle: "Daily".into(),
            timezone: "UTC".into(),
            capacity: Some(1000),
            consumed: 950,
            revision: 3,
            series_complete: true,
        },
        AccountingPeriodRecord {
            period_id: "source-period-2".into(),
            world_id: source_world,
            starts_ms: 2000,
            ends_ms: None,
            cycle: "Manual".into(),
            timezone: "UTC".into(),
            capacity: Some(1000),
            consumed: 0,
            revision: 1,
            series_complete: true,
        },
    ];
    let settlements = vec![
        SettlementRecord {
            period_id: "source-period-1".into(),
            period_revision: 2,
            execution_id: "source-execution-1".into(),
            usage_revision: 1,
            settled_ms: Some(1500),
            delta: 1250,
        },
        SettlementRecord {
            period_id: "source-period-1".into(),
            period_revision: 3,
            execution_id: "source-execution-2".into(),
            usage_revision: 1,
            settled_ms: Some(1600),
            delta: -300,
        },
    ];
    (settings, periods, settlements)
}

#[tokio::test]
async fn restore_reference_accounting_keeps_history_owned_by_new_world() {
    let (store, world_id, place_id) = world().await;
    let operation = reference_receipt(&store, &world_id, &place_id).await;
    let (settings, periods, settlements) = reference_fixture();

    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    restore_reference_accounting_in(
        &mut tx,
        &settings,
        &periods,
        &settlements,
        &world_id,
        operation,
        Uuid::new_v4,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let pool = &store.resources().pool;
    let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT period_id,source_period_id,consumed,revision FROM observation_backup_reference_periods WHERE world_id=? ORDER BY starts_ms",
    )
    .bind(&world_id)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].1, "source-period-1");
    assert_eq!(rows[1].1, "source-period-2");
    assert_eq!(rows[0].2, 950);
    assert_eq!(rows[1].2, 0);
    assert_eq!(rows[0].3, 3);
    assert_ne!(rows[0].0, "source-period-1");
    assert_ne!(rows[1].0, "source-period-2");
    assert_ne!(rows[0].0, rows[1].0);
    let current: String = sqlx::query_scalar(
        "SELECT s.current_period_id FROM observation_backup_reference_settings s JOIN observation_backup_reference_periods p ON p.world_id=s.world_id AND p.period_id=s.current_period_id WHERE s.world_id=? AND p.source_period_id='source-period-2'",
    )
    .bind(&world_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(current, rows[1].0);
    let settings_row: (i64, String, Option<i64>, String) = sqlx::query_as(
        "SELECT revision,mode,capacity,source_world_id FROM observation_backup_reference_settings WHERE world_id=?",
    )
    .bind(&world_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(settings_row.0, 4);
    assert_eq!(settings_row.1, "Capped");
    assert_eq!(settings_row.2, Some(1000));
    assert_eq!(settings_row.3, settings[0].world_id);

    let settled: Vec<(String, i64, Option<i64>, i64)> = sqlx::query_as(
        "SELECT period_id,period_revision,settled_ms,delta FROM observation_backup_reference_settlements WHERE world_id=? ORDER BY period_revision",
    )
    .bind(&world_id)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        settled,
        vec![
            (rows[0].0.clone(), 2, Some(1500), 1250),
            (rows[0].0.clone(), 3, Some(1600), -300),
        ]
    );

    // 参考履歴は現行予算・期間の正本を増やさない。
    let current_settings: i64 =
        sqlx::query_scalar("SELECT count(*) FROM world_token_settings WHERE world_id=?")
            .bind(&world_id)
            .fetch_one(pool)
            .await
            .unwrap();
    let current_periods: i64 =
        sqlx::query_scalar("SELECT count(*) FROM world_token_periods WHERE world_id=?")
            .bind(&world_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(current_settings, 0);
    assert_eq!(current_periods, 0);

    let update =
        sqlx::query("UPDATE observation_backup_reference_periods SET consumed=1 WHERE world_id=?")
            .bind(&world_id)
            .execute(pool)
            .await;
    assert!(update.is_err(), "reference periods must be immutable");
    let delete =
        sqlx::query("DELETE FROM observation_backup_reference_settlements WHERE world_id=?")
            .bind(&world_id)
            .execute(pool)
            .await;
    assert!(delete.is_err(), "reference settlements must be immutable");
}

async fn accept_source_agent(
    store: &Generation2Store,
    world_id: &str,
    name: &str,
    soul: &str,
) -> String {
    let agent = AgentDto {
        icon_data_url: None,
        id: Uuid::new_v4().to_string(),
        world_id: world_id.to_owned(),
        name: name.to_owned(),
        markdown: soul.to_owned(),
        revision: 0,
        model_profile_id: None,
    };
    let id = agent.id.clone();
    store.save_agent(agent).await.unwrap();
    id
}

async fn accept_retire(store: &Generation2Store, world_id: &str, place_id: &str, agent: &str) {
    let transfer = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO local_resident_transfers(id,fingerprint,source_resident_id,world_id,place_id,resident_id,kind) VALUES(?,?,?,?,?,?,'Relocate')",
    )
    .bind(&transfer)
    .bind("fixture-fingerprint")
    .bind(agent)
    .bind(world_id)
    .bind(place_id)
    .bind(agent)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resident_retirements VALUES(?,?)")
        .bind(agent)
        .bind(&transfer)
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

async fn accept_provisional_traits(store: &Generation2Store, agent: &str) {
    sqlx::query(
        "INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version) VALUES(?,1,'Provisional',12000,6000,'resident-memory-capacity-v1')",
    )
    .bind(agent)
    .execute(&store.resources().pool)
    .await
    .unwrap();
}

async fn accept_turn(
    store: &Generation2Store,
    world_id: &str,
    place_id: &str,
    number: i64,
    outcome: &str,
    terminal: Option<serde_json::Value>,
    participants: &[String],
) -> String {
    let turn = Uuid::new_v4().to_string();
    let snapshot = serde_json::json!({"worldId": world_id, "placeId": place_id}).to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome,terminal_result) VALUES(?,?,?,?,?,?)",
    )
    .bind(&turn)
    .bind(number)
    .bind(snapshot)
    .bind(serde_json::to_string(participants).unwrap())
    .bind(outcome)
    .bind(terminal.map(|value| value.to_string()))
    .execute(&store.resources().pool)
    .await
    .unwrap();
    turn
}

async fn accept_event(
    store: &Generation2Store,
    turn: &str,
    subject: Option<&str>,
    kind: &str,
    payload: serde_json::Value,
) -> String {
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?, 'Place', ?,?)",
    )
    .bind(&id)
    .bind(turn)
    .bind(subject)
    .bind(kind)
    .bind(payload.to_string())
    .execute(&store.resources().pool)
    .await
    .unwrap();
    id
}

async fn accept_experience(store: &Generation2Store, agent: &str, turn: &str, event: Option<&str>) {
    sqlx::query("INSERT OR IGNORE INTO experienced_turns VALUES(?,?)")
        .bind(agent)
        .bind(turn)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    if let Some(event) = event {
        sqlx::query("INSERT OR IGNORE INTO agent_experiences VALUES(?,?)")
            .bind(agent)
            .bind(event)
            .execute(&store.resources().pool)
            .await
            .unwrap();
    }
}

async fn accept_publication(store: &Generation2Store, text: &str) {
    let command = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO management_receipts VALUES(?,?)")
        .bind(&command)
        .bind(format!("fingerprint-{command}"))
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO publication_pending(command_id,kind,text) VALUES(?,'ThemeIntroduced',?)",
    )
    .bind(&command)
    .bind(text)
    .execute(&store.resources().pool)
    .await
    .unwrap();
}

async fn accept_accounting(store: &Generation2Store, world_id: &str) -> String {
    let period = Uuid::new_v4().to_string();
    let mut tx = store.resources().pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period) VALUES(?,1,'Capped',1000,'Manual','UTC',0,50,?)",
    )
    .bind(world_id)
    .bind(&period)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,0,NULL,'Manual','UTC',1000,0,0,1)",
    )
    .bind(&period)
    .bind(world_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("UPDATE world_token_periods SET consumed=950,revision=3 WHERE id=?")
        .bind(&period)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let execution = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,?, 'World',NULL,NULL,'Summary',1,'{}',NULL,NULL,NULL,NULL,100)",
    )
    .bind(&execution)
    .bind(Uuid::new_v4().to_string())
    .bind(world_id)
    .bind(&period)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,100)")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,100)")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Response')")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_result_facts VALUES(?,'Valid')")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Known',950,'{}')")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO resource_world_settlement_times(period_id,period_revision,execution_id,usage_revision,settled_ms,delta) VALUES(?,2,?,1,1500,950)",
    )
    .bind(&period)
    .bind(&execution)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    period
}

struct AcceptFixture {
    store: Generation2Store,
    world_id: String,
    place_id: String,
    agent_id: String,
    retired_id: String,
    package: Uuid,
}

async fn accept_fixture() -> AcceptFixture {
    let (store, world_id, place_id) = world().await;
    store
        .save_place(PlaceDto {
            id: Uuid::new_v4().to_string(),
            world_id: world_id.clone(),
            name: "別の場".into(),
            markdown: "SECOND-PLACE-BODY".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let agent_id = accept_source_agent(&store, &world_id, "住人A", "SOUL-PRIVATE-MARKER").await;
    let retired_id =
        accept_source_agent(&store, &world_id, "退役した話者", "RETIRED-SOUL-MARKER").await;
    accept_retire(&store, &world_id, &place_id, &retired_id).await;
    accept_provisional_traits(&store, &agent_id).await;

    let participants = vec![agent_id.clone()];
    let spoken = accept_turn(
        &store,
        &world_id,
        &place_id,
        1,
        "spoken",
        None,
        &participants,
    )
    .await;
    let utterance = accept_event(
        &store,
        &spoken,
        Some(&agent_id),
        "UtterancePublished",
        serde_json::json!({"text":"こんにちは","speaker":"住人A"}),
    )
    .await;
    accept_experience(&store, &agent_id, &spoken, Some(&utterance)).await;
    let silent = accept_turn(
        &store,
        &world_id,
        &place_id,
        2,
        "silent",
        Some(serde_json::json!({"proposalHash":"silent","outcome":"silent"})),
        &participants,
    )
    .await;
    let quiet = accept_event(
        &store,
        &silent,
        None,
        "SilenceRecorded",
        serde_json::json!({"text":"場は静かだった。"}),
    )
    .await;
    accept_experience(&store, &agent_id, &silent, Some(&quiet)).await;
    accept_turn(
        &store,
        &world_id,
        &place_id,
        3,
        "interrupted",
        Some(serde_json::json!({"outcome":"interrupted","reason":"restart"})),
        &participants,
    )
    .await;
    let empty_turn = accept_turn(
        &store,
        &world_id,
        &place_id,
        4,
        "silent",
        None,
        &participants,
    )
    .await;
    accept_experience(&store, &agent_id, &empty_turn, None).await;
    accept_publication(&store, "テーマ: 朝").await;
    accept_accounting(&store, &world_id).await;

    AcceptFixture {
        store,
        world_id,
        place_id,
        agent_id,
        retired_id,
        package: Uuid::new_v4(),
    }
}

async fn capture_fixture(
    fix: &AcceptFixture,
    package: Uuid,
    committed_at: &str,
) -> (BackupManifest, BTreeMap<String, Vec<u8>>) {
    let scope = current_scope(&fix.store, &fix.world_id, &fix.place_id).await;
    let capture_scope = crate::generation2::observation_backup_capture::Scope {
        world_id: scope.world_id,
        world_revision: scope.world_revision,
        place_id: scope.place_id,
        place_revision: scope.place_revision,
        run_generation: 0,
    };
    let capture = fix
        .store
        .capture_observation_backup(&capture_scope, package, committed_at)
        .await
        .unwrap();
    observation_backup::read_backup(&capture.bytes).unwrap()
}

#[tokio::test]
async fn accept_observation_backup_restores_captured_world_and_replays_receipt() {
    let fix = accept_fixture().await;
    let (manifest, payloads) = capture_fixture(&fix, fix.package, COMMITTED).await;
    let scope = current_scope(&fix.store, &fix.world_id, &fix.place_id).await;

    // 受入は Stopped の全体停止境界を要求する。捕捉直後は Paused なので明示的に停止する。
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(&fix.store.resources().pool)
        .await
        .unwrap();

    let operation = Uuid::new_v4();
    let receipt = fix
        .store
        .accept_observation_backup(
            &manifest,
            &payloads,
            operation,
            Some(&scope),
            Some("復元した世界"),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();

    let pool = &fix.store.resources().pool;
    assert_eq!(receipt.package_id, manifest.package_id);
    assert_ne!(receipt.world_id, fix.world_id);
    assert_ne!(receipt.selected_place_id, fix.place_id);
    assert_eq!(receipt.world_name.as_deref(), Some("復元した世界"));
    assert!(!receipt.deleted);

    let new_world = receipt.world_id.clone();

    // 新しい世界は作られるが、勝手に選択中世界へならない。
    let singleton: Option<i64> = sqlx::query_scalar("SELECT singleton FROM worlds WHERE id=?")
        .bind(&new_world)
        .fetch_one(pool)
        .await
        .unwrap();
    assert!(singleton.is_none());
    let source_singleton: Option<i64> =
        sqlx::query_scalar("SELECT singleton FROM worlds WHERE id=?")
            .bind(&fix.world_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(source_singleton, Some(1));
    let new_name: Option<String> =
        sqlx::query_scalar("SELECT data->>'name' FROM worlds WHERE id=?")
            .bind(&new_world)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(new_name.as_deref(), Some("復元した世界"));
    let source_selection: String =
        sqlx::query_scalar("SELECT place_id FROM world_selected_places WHERE world_id=?")
            .bind(&fix.world_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(source_selection, fix.place_id);

    // 場は元の選択場へ対応し、2場とも新しいローカル ID になる。
    let restored_places: Vec<String> = sqlx::query_scalar("SELECT id FROM places WHERE world_id=?")
        .bind(&new_world)
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(restored_places.len(), 2);
    assert!(restored_places.contains(&receipt.selected_place_id));
    assert!(!restored_places.contains(&fix.place_id));

    // 退役話者は agents として復元されない。
    let restored_agents: Vec<String> = sqlx::query_scalar("SELECT id FROM agents WHERE world_id=?")
        .bind(&new_world)
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(restored_agents.len(), 1);
    let restored_agent = restored_agents[0].clone();
    assert_ne!(restored_agent, fix.agent_id);
    assert_ne!(restored_agent, fix.retired_id);
    let restored_traits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resident_memory_traits WHERE agent_id=?")
            .bind(&restored_agent)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(restored_traits, 1);

    // ターンは元の観察順序で新しい番号・場内位置を持ち、最小 snapshot と新しい参加者を持つ。
    let turns: Vec<(String, i64, i64, String, Option<String>, String)> = sqlx::query_as(
        "SELECT t.id,t.number,p.position,t.outcome,t.terminal_result,t.participant_ids
         FROM observation_turn_origins o
         JOIN simulation_turns t ON t.id=o.turn_id
         JOIN observation_turn_positions p ON p.turn_id=o.turn_id
         WHERE o.world_id=? ORDER BY p.position",
    )
    .bind(&new_world)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(turns.len(), 4);
    assert_eq!(
        turns.iter().map(|turn| turn.2).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    let numbers: Vec<i64> = turns.iter().map(|turn| turn.1).collect();
    assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(
        turns.iter().map(|turn| turn.3.as_str()).collect::<Vec<_>>(),
        vec!["spoken", "silent", "interrupted", "silent"]
    );
    assert_eq!(
        turns[2]
            .4
            .as_deref()
            .map(|terminal| terminal.contains("restart")),
        Some(true)
    );
    for turn in &turns {
        if let Some(terminal) = &turn.4 {
            assert!(!terminal.contains("proposalHash"));
        }
        let participants: Vec<String> = serde_json::from_str(&turn.5).unwrap();
        assert_eq!(participants, vec![restored_agent.clone()]);
        let snapshot: String =
            sqlx::query_scalar("SELECT snapshot FROM simulation_turns WHERE id=?")
                .bind(&turn.0)
                .fetch_one(pool)
                .await
                .unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        assert_eq!(snapshot["worldId"], serde_json::json!(new_world));
        assert_eq!(
            snapshot["placeId"],
            serde_json::json!(receipt.selected_place_id)
        );
    }

    // 公開イベントは新しいターン・住人へ対応し、場所順を保つ。
    let events: Vec<(String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT e.id,e.kind,e.subject_agent_id,e.turn_id
         FROM simulation_events e
         JOIN simulation_turns t ON t.id=e.turn_id
         JOIN observation_turn_origins o ON o.turn_id=t.id
         WHERE o.world_id=? ORDER BY e.sequence",
    )
    .bind(&new_world)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].1, "UtterancePublished");
    assert_eq!(events[0].2.as_deref(), Some(restored_agent.as_str()));
    assert_eq!(events[1].1, "SilenceRecorded");
    assert!(events[1].2.is_none());
    let restored_turn_ids: Vec<&str> = turns.iter().map(|turn| turn.0.as_str()).collect();
    assert!(events
        .iter()
        .all(|event| restored_turn_ids.contains(&event.3.as_str())));

    // 適用済み公開待ちは新しい場・世界に結び付き、subject を持たない。
    let publications: Vec<(i64, String, String, Option<String>)> = sqlx::query_as(
        "SELECT q.sequence,q.kind,q.text,q.subject_agent_id
         FROM publication_pending q
         JOIN publication_places pp ON pp.sequence=q.sequence
         JOIN places p ON p.id=pp.place_id
         WHERE p.world_id=?",
    )
    .bind(&new_world)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(publications.len(), 1);
    assert_eq!(publications[0].1, "ThemeIntroduced");
    assert_eq!(publications[0].2, "テーマ: 朝");
    assert!(publications[0].3.is_none());
    let publication_place: String = sqlx::query_scalar(
        "SELECT pp.place_id FROM publication_places pp
         JOIN publication_pending q ON q.sequence=pp.sequence
         JOIN places p ON p.id=pp.place_id
         WHERE p.world_id=? AND q.text='テーマ: 朝'",
    )
    .bind(&new_world)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(publication_place, receipt.selected_place_id);
    let scoped_receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM publication_pending q
         JOIN publication_places pp ON pp.sequence=q.sequence
         JOIN management_receipt_scopes s ON s.command_id=q.command_id
         WHERE pp.place_id=? AND s.world_id=?",
    )
    .bind(&receipt.selected_place_id)
    .bind(&new_world)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(scoped_receipts, 1);

    // 本人記憶は新しい住人へ保存され、元のカーソル高水位を保つ。
    let remembered: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_backup_remembered_memory WHERE agent_id=? AND world_id=?",
    )
    .bind(&restored_agent)
    .bind(&new_world)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(remembered, 1);
    let cursor: i64 =
        sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
            .bind(&restored_agent)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(cursor, 4);
    let heads: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_heads WHERE agent_id=?")
        .bind(&restored_agent)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(heads, 0);

    // 参考会計は新しい世界の参考履歴として保存され、現行予算の正本を増やさない。
    let reference_settings: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_backup_reference_settings WHERE world_id=?",
    )
    .bind(&new_world)
    .fetch_one(pool)
    .await
    .unwrap();
    let reference_periods: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_backup_reference_periods WHERE world_id=?",
    )
    .bind(&new_world)
    .fetch_one(pool)
    .await
    .unwrap();
    let reference_settlements: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM observation_backup_reference_settlements WHERE world_id=?",
    )
    .bind(&new_world)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        (reference_settings, reference_periods, reference_settlements),
        (1, 1, 1)
    );
    let current_settings: i64 =
        sqlx::query_scalar("SELECT count(*) FROM world_token_settings WHERE world_id=?")
            .bind(&new_world)
            .fetch_one(pool)
            .await
            .unwrap();
    let current_periods: i64 =
        sqlx::query_scalar("SELECT count(*) FROM world_token_periods WHERE world_id=?")
            .bind(&new_world)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!((current_settings, current_periods), (0, 0));

    // 再送・再起動・同一ファイルの再取込は既存 receipt を返し、世界を増やさない。
    let replay = fix
        .store
        .accept_observation_backup(
            &manifest,
            &payloads,
            operation,
            None,
            Some("別の名前"),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(replay, receipt);
    let reimport = fix
        .store
        .accept_observation_backup(
            &manifest,
            &payloads,
            Uuid::new_v4(),
            Some(&scope),
            None,
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(reimport, receipt);

    // 同じ package ID で内容が違えば競合し、receipt も世界も増やさない。
    let (changed_manifest, changed_payloads) =
        capture_fixture(&fix, fix.package, "2026-12-28T01:00:00Z").await;
    assert!(matches!(
        fix.store
            .accept_observation_backup(
                &changed_manifest,
                &changed_payloads,
                Uuid::new_v4(),
                Some(&scope),
                None,
                Uuid::new_v4,
                || Ok(()),
            )
            .await,
        Err(Error::Conflict)
    ));
    assert!(matches!(
        fix.store
            .accept_observation_backup(
                &changed_manifest,
                &changed_payloads,
                operation,
                Some(&scope),
                None,
                Uuid::new_v4,
                || Ok(()),
            )
            .await,
        Err(Error::Conflict)
    ));
    let worlds: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(worlds, 2);
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM observation_backup_receipts")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(receipts, 1);
}

#[tokio::test]
async fn accept_observation_backup_rejects_broken_archive_scope_and_boundary_without_writing() {
    let (store, world_id, place_id) = world().await;
    let agent = accept_source_agent(&store, &world_id, "住人A", "SOUL").await;
    accept_provisional_traits(&store, &agent).await;
    let package = Uuid::new_v4();
    let scope = current_scope(&store, &world_id, &place_id).await;
    let capture_scope = crate::generation2::observation_backup_capture::Scope {
        world_id: scope.world_id.clone(),
        world_revision: scope.world_revision,
        place_id: scope.place_id.clone(),
        place_revision: scope.place_revision,
        run_generation: 0,
    };
    let capture = store
        .capture_observation_backup(&capture_scope, package, COMMITTED)
        .await
        .unwrap();
    let (manifest, payloads) = observation_backup::read_backup(&capture.bytes).unwrap();
    let pool = &store.resources().pool;

    // payload の改変・欠落は書込み前に拒否する。
    let mut broken = payloads.clone();
    broken.insert("definition/world.jsonl".into(), b"{}\n".to_vec());
    assert!(matches!(
        store
            .accept_observation_backup(
                &manifest,
                &broken,
                Uuid::new_v4(),
                Some(&scope),
                None,
                Uuid::new_v4,
                || Ok(()),
            )
            .await,
        Err(Error::InvalidInput)
    ));
    let mut missing = payloads.clone();
    missing.remove("definition/world.jsonl");
    assert!(matches!(
        store
            .accept_observation_backup(
                &manifest,
                &missing,
                Uuid::new_v4(),
                Some(&scope),
                None,
                Uuid::new_v4,
                || Ok(()),
            )
            .await,
        Err(Error::InvalidInput)
    ));

    // 直後の checkpoint は Paused のため、受入は Stopped 境界を要求して拒否する。
    assert!(matches!(
        store
            .accept_observation_backup(
                &manifest,
                &payloads,
                Uuid::new_v4(),
                Some(&scope),
                None,
                Uuid::new_v4,
                || Ok(()),
            )
            .await,
        Err(Error::GateClosed)
    ));

    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(pool)
        .await
        .unwrap();

    // 確認済みスコープの版が変わっていれば競合し、何も書かない。
    let mut stale = scope.clone();
    stale.world_revision += 1;
    assert!(matches!(
        store
            .accept_observation_backup(
                &manifest,
                &payloads,
                Uuid::new_v4(),
                Some(&stale),
                None,
                Uuid::new_v4,
                || Ok(()),
            )
            .await,
        Err(Error::Conflict)
    ));

    let worlds: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(worlds, 1);
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM observation_backup_receipts")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(receipts, 0);

    // 境界とスコープが揃えば受入でき、名前指定が無ければ捕捉した世界名を使う。
    let operation = Uuid::new_v4();
    let receipt = store
        .accept_observation_backup(
            &manifest,
            &payloads,
            operation,
            Some(&scope),
            None,
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(receipt.world_name.as_deref(), Some("合成の世界"));
    assert_ne!(receipt.world_id, world_id);
    assert_ne!(receipt.selected_place_id, place_id);
    let restored_places: Vec<String> = sqlx::query_scalar("SELECT id FROM places WHERE world_id=?")
        .bind(&receipt.world_id)
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(restored_places.len(), 1);
    assert!(restored_places.contains(&receipt.selected_place_id));
    let worlds: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(worlds, 2);
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM observation_backup_receipts")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(receipts, 1);
}

#[tokio::test]
async fn accept_observation_backup_authorize_runs_before_writes_and_before_commit() {
    let (store, world_id, place_id) = world().await;
    let agent = accept_source_agent(&store, &world_id, "住人A", "SOUL").await;
    accept_provisional_traits(&store, &agent).await;
    let package = Uuid::new_v4();
    let scope = current_scope(&store, &world_id, &place_id).await;
    let capture_scope = crate::generation2::observation_backup_capture::Scope {
        world_id: scope.world_id.clone(),
        world_revision: scope.world_revision,
        place_id: scope.place_id.clone(),
        place_revision: scope.place_revision,
        run_generation: 0,
    };
    let capture = store
        .capture_observation_backup(&capture_scope, package, COMMITTED)
        .await
        .unwrap();
    let (manifest, payloads) = observation_backup::read_backup(&capture.bytes).unwrap();
    let pool = &store.resources().pool;
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(pool)
        .await
        .unwrap();

    // 1 回目（書込み前）は通し、2 回目（commit 前）で期限切れ・文脈変化を模擬すると
    // 書込みはすべて巻き戻り、世界も receipt も残らない。
    let calls = std::sync::atomic::AtomicUsize::new(0);
    let result = store
        .accept_observation_backup(
            &manifest,
            &payloads,
            Uuid::new_v4(),
            Some(&scope),
            None,
            Uuid::new_v4,
            || {
                if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                    Ok(())
                } else {
                    Err(Error::GateClosed)
                }
            },
        )
        .await;
    assert!(matches!(result, Err(Error::GateClosed)));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    let worlds: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(worlds, 1);
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM observation_backup_receipts")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(receipts, 0);

    // 既受入の再送は認可の再実行より前に既存 receipt を返す。
    let accepted = store
        .accept_observation_backup(
            &manifest,
            &payloads,
            Uuid::new_v4(),
            Some(&scope),
            None,
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_ne!(accepted.world_id, world_id);
    let replay = store
        .accept_observation_backup(
            &manifest,
            &payloads,
            Uuid::new_v4(),
            Some(&scope),
            None,
            Uuid::new_v4,
            || Err(Error::GateClosed),
        )
        .await
        .unwrap();
    assert_eq!(replay, accepted);
}

#[cfg(windows)]
mod interruption {
    use super::*;
    use crate::{
        catalog::{PlaceDto, WorldDto},
        generation2::Generation2Store,
    };
    use std::{
        path::Path,
        process::{Command, Stdio},
        sync::atomic::{AtomicUsize, Ordering},
        thread,
        time::{Duration, Instant},
    };

    const ROOT: &str = "MEDERIUM_TEST_OBSERVATION_BACKUP_INTERRUPT_ROOT";
    const PHASE: &str = "MEDERIUM_TEST_OBSERVATION_BACKUP_INTERRUPT_PHASE";

    fn reach_stop(root: &Path) {
        std::fs::write(root.join("ready"), b"ready").unwrap();
        thread::park_timeout(Duration::from_secs(30));
        panic!("the parent must stop only the isolated child");
    }

    async fn file_world(root: &Path) -> (Generation2Store, String, String) {
        let store = Generation2Store::open(root).await.unwrap();
        let world_id = Uuid::new_v4().to_string();
        let place_id = Uuid::new_v4().to_string();
        store
            .create_observation_world(
                WorldDto {
                    id: world_id.clone(),
                    name: "合成の世界".into(),
                    markdown: "WORLD-BODY".into(),
                    revision: 0,
                    interval_seconds: 5,
                },
                PlaceDto {
                    id: place_id.clone(),
                    world_id: world_id.clone(),
                    name: "広場".into(),
                    markdown: "PLACE-BODY".into(),
                    revision: 0,
                },
                || Ok(()),
            )
            .await
            .unwrap();
        (store, world_id, place_id)
    }

    #[tokio::test]
    #[ignore = "isolated child invoked by the observation-backup interruption test"]
    async fn interrupted_observation_backup_child() {
        let directory = std::path::PathBuf::from(std::env::var_os(ROOT).unwrap());
        let phase = std::env::var(PHASE).unwrap();
        let (store, world_id, place_id) = file_world(&directory.join("database")).await;
        let world_revision: i64 = sqlx::query_scalar("SELECT revision FROM worlds WHERE id=?")
            .bind(&world_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let place_revision: i64 = sqlx::query_scalar("SELECT revision FROM places WHERE id=?")
            .bind(&place_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let scope = crate::generation2::world_set_storage::Scope {
            world_id: world_id.clone(),
            world_revision,
            place_id: place_id.clone(),
            place_revision,
        };
        let capture_scope = crate::generation2::observation_backup_capture::Scope {
            world_id,
            world_revision,
            place_id,
            place_revision,
            run_generation: 0,
        };
        let capture = store
            .capture_observation_backup(&capture_scope, Uuid::new_v4(), COMMITTED)
            .await
            .unwrap();
        let (manifest, payloads) = observation_backup::read_backup(&capture.bytes).unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let calls = AtomicUsize::new(0);
        store
            .accept_observation_backup(
                &manifest,
                &payloads,
                Uuid::new_v4(),
                Some(&scope),
                None,
                Uuid::new_v4,
                || {
                    if calls.fetch_add(1, Ordering::Relaxed) == 1 && phase == "before-commit" {
                        reach_stop(&directory);
                    }
                    Ok(())
                },
            )
            .await
            .unwrap();
        reach_stop(&directory);
    }

    #[tokio::test]
    async fn forced_exit_distinguishes_uncommitted_and_committed_observation_backup_acceptance() {
        for phase in ["before-commit", "after-commit"] {
            let directory = tempfile::tempdir().unwrap();
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "generation2::observation_backup_accept::tests::interruption::interrupted_observation_backup_child",
                ])
                .env(ROOT, directory.path())
                .env(PHASE, phase)
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(12);
            let marker = directory.path().join("ready");
            while !marker.is_file()
                && Instant::now() < deadline
                && child.try_wait().unwrap().is_none()
            {
                thread::sleep(Duration::from_millis(10));
            }
            let stopped = child.kill();
            let exit = child.wait().unwrap();
            assert!(
                marker.is_file() && stopped.is_ok() && !exit.success(),
                "{phase}"
            );
            let store = Generation2Store::open(&directory.path().join("database"))
                .await
                .unwrap();
            let worlds: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
            let receipts: i64 =
                sqlx::query_scalar("SELECT count(*) FROM observation_backup_receipts")
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
            if phase == "before-commit" {
                assert!(worlds == 1 && receipts == 0, "{phase}");
            } else {
                assert!(worlds == 2 && receipts == 1, "{phase}");
            }
        }
    }
}
