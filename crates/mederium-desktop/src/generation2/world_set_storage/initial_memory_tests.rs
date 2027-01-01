use super::*;
use crate::world_set::{initial_memory_archive, Metadata, Place, Resident};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicUsize, Ordering},
};

const BODY: &str = "[E001] 合成の本文\r\n📖\r\n";

#[tokio::test]
async fn world_set_memory_tables_are_managed_by_the_store_schema() {
    let store = Generation2Store::memory().await.unwrap();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema WHERE type='table'
         AND name IN ('world_set_initial_memory','resident_transfer_initial_memory') ORDER BY name",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        tables,
        [
            "resident_transfer_initial_memory",
            "world_set_initial_memory"
        ]
    );
}

#[tokio::test]
async fn world_set_upgrade_from_schema_73_preserves_legacy_credentials_and_memory_transfer() {
    check_world_set_upgrade(73).await;
}

#[tokio::test]
async fn world_set_upgrade_from_schema_74_preserves_store_binding_and_memory_transfer() {
    check_world_set_upgrade(74).await;
}

async fn check_world_set_upgrade(previous: i64) {
    use crate::resource_ledger::SCHEMAS;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    let directory = tempfile::tempdir().unwrap();
    let store = Generation2Store::memory().await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    stopped(&store).await;
    let connection = id(31).to_string();
    let command = id(32).to_string();
    store
        .save_connection(crate::catalog::ConnectionDto {
            id: connection.clone(),
            name: "移行検証用の合成接続".into(),
            url: "https://fixture.invalid/v1".into(),
            auth_mode: "bearer".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO credential_states VALUES(?,1,1,1,'Stored')")
        .bind(&connection)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO credential_operations VALUES(?,?,1,0,1,'Set',1,'Applied')")
        .bind(&command)
        .bind(&connection)
        .execute(pool)
        .await
        .unwrap();
    let catalog = store.catalog().await.unwrap();
    let legacy_catalog = serde_json::to_value(&catalog).unwrap();
    let world = catalog.world.as_ref().unwrap();
    let place = catalog.place.as_ref().unwrap();
    let legacy_scope = Scope {
        world_id: world.id.clone(),
        world_revision: world.revision,
        place_id: place.id.clone(),
        place_revision: place.revision,
    };
    let legacy_state =
        serde_json::to_value(store.credential_state(&connection).await.unwrap()).unwrap();

    // Build the actual old schema and seed only synthetic catalog and credential metadata.
    let data = directory.path().join("generation-2");
    std::fs::create_dir(&data).unwrap();
    let previous_pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(data.join("mederium.db"))
                .create_if_missing(true)
                .foreign_keys(false),
        )
        .await
        .unwrap();
    let mut old = previous_pool.begin().await.unwrap();
    sqlx::query(
        "CREATE TABLE resource_schema(generation INTEGER NOT NULL CHECK(generation=2),
        version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT",
    )
    .execute(&mut *old)
    .await
    .unwrap();
    for (index, &source) in SCHEMAS[..previous as usize].iter().enumerate() {
        sqlx::raw_sql(source).execute(&mut *old).await.unwrap();
        sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
            .bind(index as i64 + 1)
            .bind(source)
            .execute(&mut *old)
            .await
            .unwrap();
    }
    let identity: String = sqlx::query_scalar("SELECT id FROM resource_store_identity")
        .fetch_one(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_store_identity VALUES(1,?)")
        .bind(identity)
        .execute(&mut *old)
        .await
        .unwrap();
    catalog::write_record(
        &mut old,
        Table::World,
        &WorldDto {
            revision: 0,
            ..world.clone()
        },
    )
    .await
    .unwrap();
    catalog::write_record(
        &mut old,
        Table::Place,
        &PlaceDto {
            revision: 0,
            ..place.clone()
        },
    )
    .await
    .unwrap();
    for agent in &catalog.agents {
        catalog::write_record(
            &mut old,
            Table::Agent,
            &AgentDto {
                revision: 0,
                ..agent.clone()
            },
        )
        .await
        .unwrap();
        crate::generation2::management::register_agent(&mut old, agent)
            .await
            .unwrap();
    }
    catalog::write_record(
        &mut old,
        Table::Connection,
        &crate::catalog::ConnectionDto {
            revision: 0,
            ..catalog.connections[0].clone()
        },
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO credential_states VALUES(?,1,1,1,'Stored')")
        .bind(&connection)
        .execute(&mut *old)
        .await
        .unwrap();
    sqlx::query("INSERT INTO credential_operations VALUES(?,?,1,0,1,'Set',1,'Applied')")
        .bind(&command)
        .bind(&connection)
        .execute(&mut *old)
        .await
        .unwrap();
    let mut expected_bindings = Vec::new();
    if previous == 74 {
        let fingerprint = vec![74_u8; 32];
        sqlx::query("INSERT INTO credential_store_bindings VALUES(?,?,0)")
            .bind(&command)
            .bind(&fingerprint)
            .execute(&mut *old)
            .await
            .unwrap();
        expected_bindings.push((command.clone(), fingerprint, 0_i64));
    }
    old.commit().await.unwrap();
    previous_pool.close().await;
    store.close().await;

    let upgraded = Generation2Store::open(directory.path()).await.unwrap();
    let pool = &upgraded.resources().pool;
    let migrations: Vec<(i64, String)> = sqlx::query_as(
        "SELECT version,source FROM resource_schema WHERE version >= 74 ORDER BY version",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let expected_migrations: Vec<_> = SCHEMAS
        .iter()
        .enumerate()
        .skip(73)
        .map(|(index, source)| (index as i64 + 1, (*source).to_owned()))
        .collect();
    assert_eq!(migrations, expected_migrations);
    assert_eq!(
        serde_json::to_value(upgraded.catalog().await.unwrap()).unwrap(),
        legacy_catalog
    );

    stopped(&upgraded).await;
    let archive = checked(BODY);
    assert_eq!(
        upgraded
            .accept_initial_world_set(&archive, selection(20), fresh_ids(100), || Ok(()))
            .await,
        Err(Error::Conflict)
    );
    let acceptance = || Acceptance {
        scope: Some(&legacy_scope),
        ..selection(20)
    };
    let receipt = upgraded
        .accept_initial_world_set(&archive, acceptance(), fresh_ids(100), || Ok(()))
        .await
        .unwrap();
    let mut catalog_with_import = upgraded.catalog().await.unwrap();
    let all_residents = catalog_with_import.agents.len();
    catalog_with_import
        .agents
        .retain(|resident| resident.world_id != receipt.world_id);
    assert_eq!(all_residents - catalog_with_import.agents.len(), 2);
    assert_eq!(
        serde_json::to_value(catalog_with_import).unwrap(),
        legacy_catalog
    );
    assert_eq!(
        upgraded
            .accept_initial_world_set(&archive, acceptance(), fresh_ids(200), || Ok(()))
            .await
            .unwrap(),
        receipt
    );
    let owner = id(102).to_string();
    let seed = upgraded
        .read_initial_world_memory(&receipt.world_id, &owner)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(seed.body(), BODY);
    assert_eq!(seed.origin().operation_id(), id(20).to_string());
    assert_eq!(seed.origin().resident_id(), owner);
    assert!(upgraded
        .read_initial_world_memory(&receipt.world_id, &id(103).to_string())
        .await
        .unwrap()
        .is_none());

    let scope = Scope {
        world_id: receipt.world_id,
        world_revision: 1,
        place_id: receipt.place_id,
        place_revision: 1,
    };
    upgraded
        .select_observation_scope(
            &crate::resident_transfer::DestinationGuard {
                world_id: scope.world_id.clone(),
                world_revision: scope.world_revision,
                place_id: scope.place_id.clone(),
                place_revision: scope.place_revision,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    let roster = upgraded.preview_world_set_roster(&scope).await.unwrap();
    let keys = [ExportRoster::resident_key(0)];
    let captured = upgraded
        .capture_world_set_selection(&scope, id(21), &roster, &keys, &keys)
        .await
        .unwrap();
    let bytes = initial_memory_archive::encode(&captured.package, &captured.memory.bodies).unwrap();
    let exported = initial_memory_archive::decode(&bytes).unwrap();
    assert_eq!(exported.package().metadata.residents.len(), 1);
    assert_eq!(exported.body(&keys[0]), Some(BODY));

    assert_eq!(
        serde_json::to_value(upgraded.credential_state(&connection).await.unwrap()).unwrap(),
        legacy_state
    );
    let operation: (String, i64, i64, i64, String, Option<i64>, String) = sqlx::query_as(
        "SELECT connection_id,config_revision,expected_revision,result_revision,kind,generation,state
         FROM credential_operations WHERE command_id=?",
    )
    .bind(&command)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        operation,
        (connection, 1, 0, 1, "Set".into(), Some(1), "Applied".into())
    );
    let bindings: Vec<(String, Vec<u8>, i64)> =
        sqlx::query_as("SELECT command_id,fingerprint,removed FROM credential_store_bindings")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(bindings, expected_bindings);
    upgraded.close().await;
}

#[tokio::test]
async fn file_and_local_copy_preserve_static_assessment_and_initial_memory() {
    use crate::{
        memory_trait_contract::Basis,
        resident_portability::initial_memory as portable,
        resident_transfer::{
            AssessmentKind, AssessmentOrigin, DestinationGuard, LocalTransferKind, PackageCopy,
            SourceGuard, TransferMemoryTraits,
        },
        world_set::TraitAxis,
    };
    use mederium_domain::memory::{MemoryLevel, MEMORY_CAPACITY_TABLE_VERSION};

    let store = Generation2Store::memory().await.unwrap();
    stopped(&store).await;
    let mut source_draft = draft();
    let soul_sha256 = world_set::sha256(source_draft.residents[0].soul.as_bytes());
    let profile = &mut source_draft.metadata.residents[0].initial_profile;
    profile.stamina = Stamina::Assessed {
        level: 3,
        capacity: mederium_domain::resources::energy::StaminaLevel::new(3)
            .unwrap()
            .capacity()
            .to_string(),
        evaluation_version: crate::stamina_contract::VERSION.into(),
        policy_version: 1,
        soul_sha256: soul_sha256.clone(),
    };
    let short_level = MemoryLevel::try_from(2).unwrap();
    let long_level = MemoryLevel::try_from(4).unwrap();
    profile.memory = MemoryCapacity::Assessed {
        short: TraitAxis {
            level: short_level.get(),
            basis: Basis::Supported,
            capacity: short_level.short_capacity().get().to_string(),
        },
        long: TraitAxis {
            level: long_level.get(),
            basis: Basis::Supported,
            capacity: long_level.long_capacity().get().to_string(),
        },
        evaluation_version: crate::memory_trait_contract::VERSION.into(),
        table_version: MEMORY_CAPACITY_TABLE_VERSION.into(),
        soul_sha256,
    };
    source_draft.metadata.residents[1].initial_profile.stamina = Stamina::Assessed {
        level: 3,
        capacity: mederium_domain::resources::energy::StaminaLevel::new(3)
            .unwrap()
            .capacity()
            .to_string(),
        evaluation_version: crate::stamina_contract::VERSION.into(),
        policy_version: 1,
        soul_sha256: world_set::sha256(source_draft.residents[1].soul.as_bytes()),
    };
    let bytes = initial_memory_archive::encode(
        &source_draft,
        &BTreeMap::from([(id(3).to_string(), BODY.into())]),
    )
    .unwrap();
    let checked = initial_memory_archive::decode(&bytes).unwrap();
    let receipt = store
        .accept_initial_world_set(&checked, selection(20), fresh_ids(100), || Ok(()))
        .await
        .unwrap();
    let scope = DestinationGuard {
        world_id: receipt.world_id,
        world_revision: 1,
        place_id: receipt.place_id,
        place_revision: 1,
    };
    store
        .select_observation_scope(&scope, || Ok(()))
        .await
        .unwrap();
    let guard = SourceGuard {
        scope: scope.clone(),
        resident_id: id(102).to_string(),
        resident_revision: 1,
    };
    let effects = counts(&store).await;
    assert!(store.capture_remembered(&guard).await.is_err());
    let mut captured = store
        .capture_remembered_with_initial(&guard, || Ok(()))
        .await
        .unwrap();
    assert!(
        crate::resident_portability::encode_captured_remembered(id(22), &captured.base).is_err()
    );
    let bytes = portable::encode(id(22), &captured).unwrap();
    if let AssessmentOrigin::WorldSet(origin) =
        &mut captured.base.resident.assessment.stamina_origin
    {
        origin.kind = AssessmentKind::MemoryTraits;
    }
    assert!(portable::encode(id(22), &captured).is_err());
    let mut captured = store
        .capture_remembered_with_initial(&guard, || Ok(()))
        .await
        .unwrap();
    if let AssessmentOrigin::WorldSet(origin) =
        &mut captured.base.resident.assessment.stamina_origin
    {
        origin.receipt.acceptance_id = id(99);
    }
    assert!(portable::encode(id(22), &captured).is_err());
    let static_only = SourceGuard {
        scope: scope.clone(),
        resident_id: id(103).to_string(),
        resident_revision: 1,
    };
    let capture = store
        .capture_remembered_with_initial(&static_only, || Ok(()))
        .await
        .unwrap();
    let static_only = portable::decode(&portable::encode(id(28), &capture).unwrap()).unwrap();
    assert!(static_only.initial().is_none());
    assert!(static_only.body().unwrap().is_empty());
    assert_eq!(
        static_only
            .base()
            .resident
            .assessment
            .world_set_receipt()
            .unwrap()
            .unwrap()
            .resident_id,
        id(103)
    );
    let decoded = portable::decode(&bytes).unwrap();
    assert_eq!(decoded.body().unwrap(), BODY);
    let assessment = &decoded.base().resident.assessment;
    let proof = assessment.world_set_receipt().unwrap().unwrap();
    assert_eq!(proof.acceptance_id, id(20));
    assert_eq!(proof.package_id, id(1));
    assert_eq!(proof.world_id, id(100));
    assert_eq!(proof.resident_id, id(102));
    assert!(assessment.stamina_origin.execution().is_err());
    assert!(
        matches!(&assessment.traits, TransferMemoryTraits::Assessed { axes, origin }
        if axes.short.level == short_level && axes.long.level == long_level && origin.execution().is_err())
    );
    assert_eq!(counts(&store).await, effects);
    let profile: (String, Option<String>) = sqlx::query_as(
        "SELECT w.operation_id,r.execution_id FROM world_set_profile_origins w
         JOIN resident_assessments r ON r.agent_id=w.agent_id WHERE w.agent_id=?",
    )
    .bind(&guard.resident_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(profile, (id(20).to_string(), None));
    assert_eq!(
        store
            .read_initial_world_memory(&scope.world_id, &guard.resident_id)
            .await
            .unwrap()
            .unwrap()
            .body(),
        BODY
    );

    let mut destination_draft = draft();
    destination_draft.id = id(23).to_string();
    let destination_package =
        world_set::decode(&world_set::encode(&destination_draft).unwrap()).unwrap();
    let selected = Scope {
        world_id: scope.world_id.clone(),
        world_revision: scope.world_revision,
        place_id: scope.place_id.clone(),
        place_revision: scope.place_revision,
    };
    let destination_receipt = store
        .accept_world_set(
            &destination_package,
            Acceptance {
                scope: Some(&selected),
                ..selection(24)
            },
            fresh_ids(200),
            || Ok(()),
        )
        .await
        .unwrap();
    let destination = DestinationGuard {
        world_id: destination_receipt.world_id,
        world_revision: 1,
        place_id: destination_receipt.place_id,
        place_revision: 1,
    };
    let local_copy = store
        .transfer_local_resident(
            id(25),
            &guard,
            &destination,
            LocalTransferKind::Copy,
            || Ok(()),
        )
        .await
        .unwrap();
    let local_move = store
        .transfer_local_resident(
            id(26),
            &guard,
            &destination,
            LocalTransferKind::Move,
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(!local_move.source_retired);
    assert_eq!(local_move.resident_id, guard.resident_id);
    store
        .change_resident_membership(
            id(28),
            &local_move.resident_id,
            guard.resident_revision + 1,
            &super::super::MembershipChange::Place {
                destination: destination.clone(),
            },
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(store
        .read_initial_world_memory(&scope.world_id, &guard.resident_id)
        .await
        .unwrap()
        .is_none());
    store
        .select_observation_scope(&destination, || Ok(()))
        .await
        .unwrap();
    let accepted = store
        .accept_resident_with_initial(
            id(27),
            &decoded,
            &destination,
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
    let static_accepted = store
        .accept_resident_with_initial(
            id(29),
            &static_only,
            &destination,
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
    let static_capture = store
        .capture_remembered_with_initial(
            &SourceGuard {
                scope: destination.clone(),
                resident_id: static_accepted.resident_id,
                resident_revision: 1,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(static_capture.initial.is_none());
    assert_eq!(
        static_capture
            .base
            .resident
            .assessment
            .world_set_receipt()
            .unwrap(),
        static_only
            .base()
            .resident
            .assessment
            .world_set_receipt()
            .unwrap()
    );
    for (resident_id, revision) in [
        (local_copy.resident_id, 1),
        (local_move.resident_id, guard.resident_revision + 2),
        (accepted.resident_id, 1),
    ] {
        let recaptured = store
            .capture_remembered_with_initial(
                &SourceGuard {
                    scope: destination.clone(),
                    resident_id: resident_id.clone(),
                    resident_revision: revision,
                },
                || Ok(()),
            )
            .await
            .unwrap();
        let bytes = portable::encode(Uuid::new_v4(), &recaptured).unwrap();
        let file = portable::decode(&bytes).unwrap();
        assert_eq!(file.body().unwrap(), BODY);
        assert_eq!(
            file.base().resident.assessment.world_set_receipt().unwrap(),
            Some(proof)
        );
        assert_eq!(
            file.initial().unwrap().seed.origin(),
            decoded.initial().unwrap().seed.origin()
        );
        let executions: (Option<String>, Option<String>) = sqlx::query_as(
            "SELECT s.execution_id,t.execution_id FROM resident_assessments s
             JOIN resident_memory_traits t ON t.agent_id=s.agent_id WHERE s.agent_id=?",
        )
        .bind(resident_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!(executions, (None, None));
    }
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128((0x4000_u128 << 64) | (0x8000_u128 << 48) | number)
}

fn draft() -> Package {
    let place_key = id(2).to_string();
    Package {
        id: id(1).to_string(),
        metadata: Metadata {
            name: "合成世界".into(),
            interval_seconds: 30,
            initial_place_key: place_key.clone(),
            places: vec![Place {
                place_key: place_key.clone(),
                name: "合成の場".into(),
            }],
            residents: (3..=4)
                .map(|number| Resident {
                    resident_key: id(number).to_string(),
                    name: "同じ名前".into(),
                    place_key: place_key.clone(),
                    has_icon: false,
                    initial_profile: InitialProfile {
                        stamina: Stamina::Unassessed,
                        memory: MemoryCapacity::Provisional,
                    },
                })
                .collect(),
        },
        world: "合成 WORLD".into(),
        places: vec!["合成 PLACE".into()],
        residents: (3..=4)
            .map(|number| ResidentBody {
                soul: format!("合成 SOUL {number}"),
                icon: None,
            })
            .collect(),
    }
}

fn checked(body: &str) -> initial_memory_archive::Decoded {
    let bodies = BTreeMap::from([(id(3).to_string(), body.to_owned())]);
    checked_bodies(&bodies)
}

fn checked_bodies(bodies: &BTreeMap<String, String>) -> initial_memory_archive::Decoded {
    initial_memory_archive::decode(&initial_memory_archive::encode(&draft(), bodies).unwrap())
        .unwrap()
}

fn selection(operation: u128) -> Acceptance<'static> {
    Acceptance {
        operation: id(operation),
        scope: None,
        additional_copy: false,
        name: None,
    }
}

fn fresh_ids(first: u128) -> impl FnMut() -> Uuid {
    let mut next = first;
    move || {
        let id = id(next);
        next += 1;
        id
    }
}

async fn stopped(store: &Generation2Store) {
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

async fn counts(store: &Generation2Store) -> (i64, i64, i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM worlds), (SELECT count(*) FROM places),
        (SELECT count(*) FROM agents), (SELECT count(*) FROM world_set_receipts),
        (SELECT count(*) FROM world_set_initial_memory)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap()
}

pub(crate) async fn store_with_initial_body(
    body: &str,
) -> (
    Generation2Store,
    crate::generation2::initial_memory_storage::InitialMemory,
) {
    let store = Generation2Store::memory().await.unwrap();
    stopped(&store).await;
    let (_, memory) = accept_fixture(&store, None, body).await;
    (store, memory)
}

pub(crate) async fn accept_fixture(
    store: &Generation2Store,
    scope: Option<&Scope>,
    body: &str,
) -> (
    Receipt,
    crate::generation2::initial_memory_storage::InitialMemory,
) {
    let receipt = store
        .accept_initial_world_set(
            &checked(body),
            Acceptance {
                scope,
                ..selection(20)
            },
            fresh_ids(100),
            || Ok(()),
        )
        .await
        .unwrap();
    let memory = store
        .read_initial_world_memory(&receipt.world_id, &id(102).to_string())
        .await
        .unwrap()
        .unwrap();
    (receipt, memory)
}

#[tokio::test]
async fn initial_memory_receipt_binds_exact_bytes_to_the_new_resident_on_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(directory.path()).await.unwrap();
    stopped(&store).await;
    let archive = checked(BODY);
    let receipt = store
        .accept_initial_world_set(&archive, selection(20), fresh_ids(100), || Ok(()))
        .await
        .unwrap();
    assert_eq!(counts(&store).await, (1, 1, 2, 1, 1));
    let (owner, other) = (id(102).to_string(), id(103).to_string());
    drop(store);

    let store = Generation2Store::open(directory.path()).await.unwrap();
    stopped(&store).await;
    let seed = store
        .read_initial_world_memory(&receipt.world_id, &owner)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(seed.body(), BODY);
    assert_eq!(seed.origin().world_id(), receipt.world_id);
    assert_eq!(seed.origin().resident_id(), owner);
    assert_eq!(seed.origin().operation_id(), id(20).to_string());
    assert_eq!(seed.origin().resident_key(), id(3).to_string());
    assert_eq!(
        seed.origin().body_sha256(),
        world_set::sha256(BODY.as_bytes())
    );
    assert!(store
        .read_initial_world_memory(&receipt.world_id, &other)
        .await
        .unwrap()
        .is_none());
    assert!(store
        .read_initial_world_memory(&id(37).to_string(), &owner)
        .await
        .unwrap()
        .is_none());

    for operation in [20, 21] {
        let replay = store
            .accept_initial_world_set(&archive, selection(operation), fresh_ids(200), || Ok(()))
            .await
            .unwrap();
        assert_eq!(replay, receipt);
    }
    for operation in [20, 21] {
        assert_eq!(
            store
                .accept_initial_world_set(
                    &checked("別の合成本文"),
                    selection(operation),
                    fresh_ids(200),
                    || Ok(())
                )
                .await,
            Err(Error::Conflict)
        );
    }
    assert_eq!(counts(&store).await, (1, 1, 2, 1, 1));
    let runtime: (i64, i64, i64, i64, i64, i64) = sqlx::query_as("SELECT
        (SELECT count(*) FROM memory_heads WHERE compacted_through<>0 OR summary_source_id IS NOT NULL),
        (SELECT count(*) FROM memory_sources), (SELECT count(*) FROM resident_memory_turns),
        (SELECT count(*) FROM simulation_turns), (SELECT count(*) FROM resource_executions),
        (SELECT count(*) FROM world_token_periods)")
        .fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(runtime, (0, 0, 0, 0, 0, 0));
}

#[tokio::test]
async fn initial_memory_acceptance_rolls_back_cancellation_and_capacity_failure() {
    let store = Generation2Store::memory().await.unwrap();
    stopped(&store).await;
    let approved = AtomicUsize::new(0);
    let acceptance = store
        .accept_initial_world_set(&checked(BODY), selection(20), fresh_ids(100), || {
            if approved.fetch_add(1, Ordering::Relaxed) == 0 {
                Ok(())
            } else {
                Err(Error::GateClosed)
            }
        })
        .await;
    assert_eq!(acceptance, Err(Error::GateClosed));
    assert_eq!(approved.load(Ordering::Relaxed), 2);
    assert_eq!(counts(&store).await, (0, 0, 0, 0, 0));

    sqlx::query(
        "CREATE TRIGGER test_tighten_capacity AFTER INSERT ON resident_memory_traits
        WHEN (SELECT data->>'markdown' FROM agents WHERE id=NEW.agent_id)='合成 SOUL 4'
        BEGIN UPDATE resident_memory_traits SET long_capacity=1 WHERE agent_id=NEW.agent_id; END",
    )
    .execute(&store.resources().pool)
    .await
    .unwrap();
    let bodies = BTreeMap::from([
        (id(3).to_string(), "先に保存される合成本文".into()),
        (id(4).to_string(), "後で容量検査に失敗する合成本文".into()),
    ]);
    let acceptance = store
        .accept_initial_world_set(
            &checked_bodies(&bodies),
            selection(20),
            fresh_ids(100),
            || Ok(()),
        )
        .await;
    assert_eq!(acceptance, Err(Error::MemoryCapacityExceeded));
    assert_eq!(counts(&store).await, (0, 0, 0, 0, 0));
}

#[tokio::test]
async fn initial_memory_origins_are_distinct_between_stores_with_identical_local_ids() {
    let (_, first) = store_with_initial_body(BODY).await;
    let (_, second) = store_with_initial_body(BODY).await;
    assert_eq!(
        first.origin().operation_id(),
        second.origin().operation_id()
    );
    assert_eq!(first.origin().world_id(), second.origin().world_id());
    assert_eq!(first.origin().resident_id(), second.origin().resident_id());
    assert_eq!(first.origin().body_sha256(), second.origin().body_sha256());
    assert_ne!(first.origin(), second.origin());
}
