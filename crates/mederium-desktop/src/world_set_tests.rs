use super::*;
use mederium_domain::Error;

#[test]
fn v1_round_trip_preserves_local_references_and_rejects_an_unknown_place() {
    let mut package = fixture();
    let encoded = encode(&package).unwrap();
    assert_eq!(decode(&encoded).unwrap().package, package);
    package.metadata.residents[0].place_key = "00000000-0000-4000-8000-000000000099".into();
    assert_eq!(encode(&package).unwrap_err(), Error::InvalidInput);
}

fn fixture() -> Package {
    let place = "00000000-0000-4000-8000-000000000002".to_string();
    Package {
        id: "00000000-0000-4000-8000-000000000001".into(),
        metadata: Metadata {
            name: "合成世界".into(),
            interval_seconds: 30,
            initial_place_key: place.clone(),
            places: vec![Place {
                place_key: place.clone(),
                name: "広場".into(),
            }],
            residents: vec![Resident {
                resident_key: "00000000-0000-4000-8000-000000000003".into(),
                name: "合成住人".into(),
                place_key: place,
                has_icon: false,
                initial_profile: InitialProfile {
                    stamina: Stamina::Unassessed,
                    memory: MemoryCapacity::Provisional,
                },
            }],
        },
        world: "合成 WORLD".into(),
        places: vec!["合成 PLACE".into()],
        residents: vec![ResidentBody {
            soul: "合成 SOUL".into(),
            icon: None,
        }],
    }
}

#[tokio::test]
async fn world_acceptance_commits_once_without_selecting_or_creating_runtime_state() {
    use crate::generation2::{world_set_storage::Acceptance, Generation2Store};
    let store = Generation2Store::memory().await.unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let mut package = fixture();
    let resident = &mut package.metadata.residents[0];
    resident.initial_profile.stamina = Stamina::Assessed {
        level: 3,
        capacity: "100000".into(),
        evaluation_version: crate::stamina_contract::VERSION.into(),
        policy_version: 1,
        soul_sha256: sha256(package.residents[0].soul.as_bytes()),
    };
    let package = decode(&encode(&package).unwrap()).unwrap();
    let operation = Uuid::from_u128(9);
    let mut rejected_ids = || fixture_id(200);
    assert!(store
        .accept_world_set(
            &package,
            Acceptance {
                operation,
                scope: None,
                additional_copy: false,
                name: None
            },
            &mut rejected_ids,
            || Ok(())
        )
        .await
        .is_err());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    let mut sequence = 100_u128;
    let mut new_id = || {
        sequence += 1;
        fixture_id(sequence)
    };
    let first = store
        .accept_world_set(
            &package,
            Acceptance {
                operation,
                scope: None,
                additional_copy: false,
                name: None,
            },
            &mut new_id,
            || Ok(()),
        )
        .await
        .unwrap();
    let replay = store
        .accept_world_set(
            &package,
            Acceptance {
                operation,
                scope: None,
                additional_copy: false,
                name: None,
            },
            &mut new_id,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(first, replay);
    assert_ne!(first.world_id, package.package.id);
    for query in [
        "SELECT count(*) FROM simulation_turns",
        "SELECT count(*) FROM agent_experiences",
        "SELECT count(*) FROM memory_heads",
        "SELECT count(*) FROM resource_executions",
    ] {
        let count: i64 = sqlx::query_scalar(query)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(count, 0, "{query}");
    }
    let status: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT e.raw,e.held,m.present,w.singleton IS NOT NULL
         FROM resident_energy e JOIN memberships m ON m.agent_id=e.agent_id
         JOIN agents a ON a.id=e.agent_id JOIN worlds w ON w.id=a.world_id",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(status, (100000, 0, 0, 0));
}

fn fixture_id(number: u128) -> Uuid {
    Uuid::from_u128((0x4000_u128 << 64) | (0x8000_u128 << 48) | number)
}

fn icon() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 128, 128);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&vec![23; 128 * 128 * 3])
            .unwrap();
    }
    bytes
}

#[test]
fn v1_rejects_damage_unknown_metadata_and_size_limits() {
    let mut package = fixture();
    let encoded = encode(&package).unwrap();
    let mut damaged = encoded.clone();
    let data = damaged
        .windows(package.world.len())
        .position(|part| part == package.world.as_bytes())
        .unwrap();
    damaged[data] ^= 1;
    assert!(decode(&damaged).is_err());
    assert!(decode(&encoded[..encoded.len() - 1]).is_err());
    let mut prefixed = vec![0];
    prefixed.extend_from_slice(&encoded);
    assert!(decode(&prefixed).is_err());

    let original = read_zip(&encoded).unwrap();
    let manifest = std::str::from_utf8(&original[MANIFEST]).unwrap();
    for replacement in [
        manifest.replace("\"formatVersion\":1", "\"formatVersion\":2"),
        manifest.replace(
            "\"formatVersion\":1",
            "\"formatVersion\":1,\"formatVersion\":1",
        ),
        manifest.replace("\"recordCount\":null", "\"recordCount\":0"),
        manifest.replace(",\"recordCount\":null", ""),
        manifest.replace(FORMAT, "mederium-resident"),
        manifest.replace(SCOPE, "backup"),
        manifest.replace("\"sha256\":", "\"unknown\":"),
    ] {
        assert_ne!(replacement, manifest);
        let checked = write_zip(&BTreeMap::from_iter(
            original
                .clone()
                .into_iter()
                .chain([(MANIFEST.into(), replacement.into_bytes())]),
        ))
        .unwrap();
        assert!(decode(&checked).is_err());
    }
    let mut undeclared = original;
    undeclared.insert(
        format!(
            "residents/{}/icon.png",
            package.metadata.residents[0].resident_key
        ),
        icon(),
    );
    assert!(decode(&write_zip(&undeclared).unwrap()).is_err());

    package.world = "x".repeat(BODY_LIMIT);
    assert!(decode(&encode(&package).unwrap()).is_ok());
    package.world.push('x');
    assert!(encode(&package).is_err());

    package.world = "合成".into();
    package.metadata.places.push(Place {
        place_key: package.metadata.initial_place_key.clone(),
        name: "重複".into(),
    });
    package.places.push(String::new());
    assert!(encode(&package).is_err());
}

#[test]
fn v1_refuses_stale_profiles_and_alternate_capacity_spellings() {
    let mut package = fixture();
    let soul = &package.residents[0].soul;
    package.metadata.residents[0].initial_profile.memory = MemoryCapacity::Assessed {
        short: TraitAxis {
            level: 4,
            basis: Basis::Supported,
            capacity: "14000".into(),
        },
        long: TraitAxis {
            level: 3,
            basis: Basis::Indeterminate,
            capacity: "6000".into(),
        },
        evaluation_version: memory_trait_contract::VERSION.into(),
        table_version: MEMORY_CAPACITY_TABLE_VERSION.into(),
        soul_sha256: sha256(soul.as_bytes()),
    };
    assert!(encode(&package).is_ok());
    package.residents[0].soul.push('!');
    assert!(encode(&package).is_err());
    package.residents[0].soul.pop();
    if let MemoryCapacity::Assessed { short, .. } =
        &mut package.metadata.residents[0].initial_profile.memory
    {
        short.capacity.insert(0, '0');
    }
    assert!(encode(&package).is_err());
}

#[test]
fn world_set_files_keep_existing_target_and_enforce_a_finite_read() {
    use crate::resident_portability::files;
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original.zip");
    let output = dir.path().join("new.zip");
    let encoded = encode(&fixture()).unwrap();
    assert!(files::publish(Some(&original), &encoded).unwrap());
    assert!(!files::publish(None, &encoded).unwrap());
    assert_eq!(
        files::publish(Some(&original), b"second"),
        Err(Error::Conflict)
    );
    assert_eq!(
        files::publish_checked(Some(&output), &encoded, || Err(Error::GateClosed)),
        Err(Error::GateClosed)
    );
    assert!(!output.exists());
    assert_eq!(
        files::read_selected_with_limit(&original, encoded.len()).unwrap(),
        encoded
    );
    assert_eq!(
        files::read_selected_with_limit(&original, encoded.len() - 1),
        Err(Error::InvalidInput)
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    let large = dir.path().join("large.zip");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(FILE_LIMIT as u64 + 1)
        .unwrap();
    assert_eq!(
        files::read_selected_with_limit(&large, FILE_LIMIT),
        Err(Error::InvalidInput)
    );
}

#[tokio::test]
async fn two_stores_round_trip_places_residents_profiles_and_explicit_budget() {
    use crate::{
        generation2::{
            world_set_storage::{Acceptance, Scope},
            Generation2Store,
        },
        resident_transfer::DestinationGuard,
        resource_ledger::WorldConfiguration,
    };
    use mederium_domain::resources::world::{Cycle, Policy};
    let source_dir = tempfile::tempdir().unwrap();
    let destination_dir = tempfile::tempdir().unwrap();
    let source = Generation2Store::open(source_dir.path()).await.unwrap();
    let destination = Generation2Store::open(destination_dir.path())
        .await
        .unwrap();
    let mut draft = fixture();
    let second_place = fixture_id(4).to_string();
    draft.metadata.places.push(Place {
        place_key: second_place.clone(),
        name: "広場".into(),
    });
    draft.metadata.initial_place_key = second_place.clone();
    draft.places.push("第二の場所".into());
    for index in 5..7 {
        draft.metadata.residents.push(Resident {
            resident_key: fixture_id(index).to_string(),
            name: "合成住人".into(),
            place_key: second_place.clone(),
            has_icon: index == 5,
            initial_profile: InitialProfile {
                stamina: Stamina::Unassessed,
                memory: MemoryCapacity::Provisional,
            },
        });
        draft.residents.push(ResidentBody {
            soul: format!("合成 SOUL {index}"),
            icon: (index == 5).then(icon),
        });
    }
    let hash = sha256(draft.residents[0].soul.as_bytes());
    draft.metadata.residents[0].initial_profile = InitialProfile {
        stamina: Stamina::Assessed {
            level: 4,
            capacity: "120000".into(),
            evaluation_version: crate::stamina_contract::VERSION.into(),
            policy_version: 1,
            soul_sha256: hash.clone(),
        },
        memory: MemoryCapacity::Assessed {
            short: TraitAxis {
                level: 4,
                basis: Basis::Supported,
                capacity: "14000".into(),
            },
            long: TraitAxis {
                level: 3,
                basis: Basis::Indeterminate,
                capacity: "6000".into(),
            },
            evaluation_version: memory_trait_contract::VERSION.into(),
            table_version: MEMORY_CAPACITY_TABLE_VERSION.into(),
            soul_sha256: hash,
        },
    };
    let package = decode(&encode(&draft).unwrap()).unwrap();
    let mut source_seq = 1000;
    let seed = source
        .accept_world_set(
            &package,
            Acceptance {
                operation: fixture_id(100),
                scope: None,
                additional_copy: false,
                name: None,
            },
            || {
                source_seq += 1;
                fixture_id(source_seq)
            },
            || Ok(()),
        )
        .await
        .unwrap();
    let other = decode(&encode(&fixture()).unwrap()).unwrap();
    let other_world = source
        .accept_world_set(
            &other,
            Acceptance {
                operation: fixture_id(101),
                scope: None,
                additional_copy: true,
                name: None,
            },
            Uuid::new_v4,
            || Ok(()),
        )
        .await;
    // The same package ID with different content cannot turn into a new world.
    assert!(matches!(other_world, Err(Error::Conflict)));
    let mut other = fixture();
    other.id = fixture_id(102).to_string();
    other.residents[0].soul = "OTHER_WORLD".into();
    let other = decode(&encode(&other).unwrap()).unwrap();
    source
        .accept_world_set(
            &other,
            Acceptance {
                operation: fixture_id(103),
                scope: None,
                additional_copy: false,
                name: None,
            },
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let guard = DestinationGuard {
        world_id: seed.world_id.clone(),
        world_revision: 1,
        place_id: seed.place_id.clone(),
        place_revision: 1,
    };
    source
        .select_observation_scope(&guard, || Ok(()))
        .await
        .unwrap();
    let scope = Scope {
        world_id: guard.world_id.clone(),
        world_revision: 1,
        place_id: guard.place_id.clone(),
        place_revision: 1,
    };
    let source_pool = &source.resources().pool;
    sqlx::query("UPDATE resident_energy SET raw=10 WHERE capacity=120000")
        .execute(source_pool)
        .await
        .unwrap();
    let config = WorldConfiguration {
        policy: Policy::Capped {
            capacity: 40000,
            cycle: Cycle::Manual,
        },
        cycle: Cycle::Manual,
        timezone: "UTC".into(),
        alert_enabled: false,
        alert_threshold: 80,
    };
    source
        .resources()
        .configure(
            &fixture_id(105).to_string(),
            &seed.world_id,
            0,
            config.clone(),
            0,
        )
        .await
        .unwrap();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,1,json_object('worldId',?,'placeId',?),'[]','interrupted')")
        .bind(fixture_id(106).to_string()).bind(&seed.world_id).bind(&seed.place_id).execute(source_pool).await.unwrap();

    let captured = source
        .capture_world_set(&scope, fixture_id(110))
        .await
        .unwrap();
    assert_eq!(captured.revisions.len(), 6);
    let file = source_dir.path().join("roundtrip.mederium-world-set.zip");
    let bytes = encode(&captured.package).unwrap();
    crate::resident_portability::files::publish(Some(&file), &bytes).unwrap();
    let chosen =
        crate::resident_portability::files::read_selected_with_limit(&file, FILE_LIMIT).unwrap();
    let import = decode(&chosen).unwrap();
    assert_eq!(import.package.metadata.places.len(), 2);
    assert_eq!(import.package.metadata.residents.len(), 3);
    assert_eq!(
        import
            .package
            .metadata
            .residents
            .iter()
            .filter(|resident| resident.place_key == import.package.metadata.initial_place_key)
            .count(),
        2
    );
    assert!(!chosen
        .windows(b"OTHER_WORLD".len())
        .any(|window| window == b"OTHER_WORLD"));
    let (same_name, previous) = destination.preview_world_set(&import, None).await.unwrap();
    assert!(!same_name && previous.is_none());
    let operation = fixture_id(111);
    let result = destination
        .accept_world_set(
            &import,
            Acceptance {
                operation,
                scope: None,
                additional_copy: false,
                name: None,
            },
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_ne!(result.world_id, seed.world_id);
    let clean: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM world_token_settings),
                (SELECT count(*) FROM world_token_periods),
                (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM simulation_turns),
                (SELECT count(*) FROM agent_experiences),
                (SELECT count(*) FROM memory_heads)",
    )
    .fetch_one(&destination.resources().pool)
    .await
    .unwrap();
    assert_eq!(clean, (0, 0, 0, 0, 0, 0));
    drop(destination);
    let destination = Generation2Store::open(destination_dir.path())
        .await
        .unwrap();
    assert_eq!(
        destination
            .world_set_operation_receipt(operation)
            .await
            .unwrap(),
        Some(result)
    );
    let (_, existing) = destination.preview_world_set(&import, None).await.unwrap();
    let result = existing.unwrap();
    assert!(destination.catalog().await.unwrap().world.is_none());
    destination
        .select_observation_scope(
            &DestinationGuard {
                world_id: result.world_id.clone(),
                world_revision: 1,
                place_id: result.place_id.clone(),
                place_revision: 1,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    destination
        .resources()
        .configure(&fixture_id(112).to_string(), &result.world_id, 0, config, 0)
        .await
        .unwrap();
    let counters: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM agents WHERE model_profile_id IS NULL),
                (SELECT count(*) FROM memberships WHERE present<>0),
                (SELECT count(*) FROM world_token_periods),
                (SELECT count(*) FROM resource_executions),
                (SELECT raw FROM resident_energy),
                (SELECT short_capacity FROM resident_memory_traits WHERE origin='Assessed')",
    )
    .fetch_one(&destination.resources().pool)
    .await
    .unwrap();
    assert_eq!(counters, (3, 0, 1, 0, 120000, 14000));
    let accounting: (i64, i64) = sqlx::query_as("SELECT consumed,held FROM world_token_periods")
        .fetch_one(&destination.resources().pool)
        .await
        .unwrap();
    assert_eq!(accounting, (0, 0));
    // The original token is recoverable after retirement, but cannot re-create the world.
    destination
        .delete_world(&result.world_id, 1, || Ok(()))
        .await
        .unwrap();
    let prior = destination
        .world_set_operation_receipt(operation)
        .await
        .unwrap()
        .unwrap();
    assert!(prior.deleted);
    assert_eq!(prior.world_id, result.world_id);
    assert_eq!(prior.world_name, None);
}

#[tokio::test]
async fn world_acceptance_rechecks_cancellation_and_serializes_confirmations() {
    use crate::generation2::{world_set_storage::Acceptance, Generation2Store};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(dir.path()).await.unwrap();
    let package = decode(&encode(&fixture()).unwrap()).unwrap();
    let operation = fixture_id(200);
    let acceptance = |operation| Acceptance {
        operation,
        scope: None,
        additional_copy: false,
        name: None,
    };
    let calls = AtomicUsize::new(0);
    assert_eq!(
        store
            .accept_world_set(&package, acceptance(operation), Uuid::new_v4, || {
                if calls.fetch_add(1, Ordering::Relaxed) == 0 {
                    Ok(())
                } else {
                    Err(Error::GateClosed)
                }
            })
            .await
            .unwrap_err(),
        Error::GateClosed,
    );
    assert!(store
        .world_set_operation_receipt(operation)
        .await
        .unwrap()
        .is_none());
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM worlds),(SELECT count(*) FROM places),(SELECT count(*) FROM agents)"
    ).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(counts, (0, 0, 0));
    let (first, second) = tokio::join!(
        store.accept_world_set(&package, acceptance(operation), Uuid::new_v4, || Ok(())),
        store.accept_world_set(&package, acceptance(fixture_id(201)), Uuid::new_v4, || Ok(
            ()
        )),
    );
    let first = first.unwrap();
    assert_eq!(first, second.unwrap());
    let copied = store
        .accept_world_set(
            &package,
            Acceptance {
                operation: fixture_id(202),
                scope: None,
                additional_copy: true,
                name: Some("もう一つ"),
            },
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_ne!(first.world_id, copied.world_id);
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM worlds),(SELECT count(*) FROM places),(SELECT count(*) FROM agents)"
    ).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(counts, (2, 2, 2));
}

#[cfg(windows)]
mod interruption {
    use super::*;
    use crate::generation2::{world_set_storage::Acceptance, Generation2Store};
    use std::{
        path::Path,
        process::{Command, Stdio},
        sync::atomic::{AtomicUsize, Ordering},
        thread,
        time::{Duration, Instant},
    };

    const ROOT: &str = "MEDERIUM_TEST_WORLD_SET_INTERRUPT_ROOT";
    const PHASE: &str = "MEDERIUM_TEST_WORLD_SET_INTERRUPT_PHASE";

    fn reach_stop(root: &Path) {
        std::fs::write(root.join("ready"), b"ready").unwrap();
        thread::park_timeout(Duration::from_secs(30));
        panic!("the parent must stop only the isolated child");
    }

    #[tokio::test]
    #[ignore = "isolated child invoked by the world-set interruption test"]
    async fn interrupted_world_set_child() {
        let directory = std::path::PathBuf::from(std::env::var_os(ROOT).unwrap());
        let phase = std::env::var(PHASE).unwrap();
        let bytes = encode(&fixture()).unwrap();
        if phase == "file" {
            crate::resident_portability::files::publish_checked(
                Some(&directory.join("new.zip")),
                &bytes,
                || -> Result<(), Error> {
                    reach_stop(&directory);
                    unreachable!()
                },
            )
            .unwrap();
            return;
        }
        let package = decode(&bytes).unwrap();
        let store = Generation2Store::open(&directory.join("database"))
            .await
            .unwrap();
        let calls = AtomicUsize::new(0);
        store
            .accept_world_set(
                &package,
                Acceptance {
                    operation: fixture_id(300),
                    scope: None,
                    additional_copy: false,
                    name: None,
                },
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
    async fn forced_exit_preserves_source_and_distinguishes_uncommitted_from_committed_import() {
        for phase in ["file", "before-commit", "after-commit"] {
            let directory = tempfile::tempdir().unwrap();
            let original = directory.path().join("original.zip");
            let bytes = encode(&fixture()).unwrap();
            std::fs::write(&original, &bytes).unwrap();
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "world_set::tests::interruption::interrupted_world_set_child",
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
            assert_eq!(std::fs::read(original).unwrap(), bytes);
            assert!(!directory.path().join("new.zip").exists());
            if phase != "file" {
                let store = Generation2Store::open(&directory.path().join("database"))
                    .await
                    .unwrap();
                let receipt = store
                    .world_set_operation_receipt(fixture_id(300))
                    .await
                    .unwrap();
                let count: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
                if phase == "before-commit" {
                    assert!(receipt.is_none() && count == 0);
                } else {
                    assert!(receipt.is_some() && count == 1);
                }
            }
        }
    }
}
