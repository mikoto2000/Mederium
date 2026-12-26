use super::*;
use crate::catalog::{PlaceDto, WorldDto};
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
    assert!(duplicate.is_err(), "same package id must stay a single first acceptance");

    let update = sqlx::query(
        "UPDATE observation_backup_receipts SET fingerprint=? WHERE operation_id=?",
    )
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
    record_receipt(&store, &operation.to_string(), &manifest, &world_id, &place_id).await;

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
