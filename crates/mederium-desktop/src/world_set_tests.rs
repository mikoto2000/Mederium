use super::*;
use mederium_domain::Error;

#[test]
fn world_set_v3_identifies_v1_and_v2_as_unsupported() {
    let package = fixture();
    let old = encode(&package).unwrap();
    assert_eq!(format_hint(&old), Some("UnsupportedWorldSet"));
    let old = initial_memory_archive::encode(
        &package,
        &BTreeMap::from([(
            package.metadata.residents[0].resident_key.clone(),
            "合成".into(),
        )]),
    )
    .unwrap();
    assert_eq!(format_hint(&old), Some("UnsupportedWorldSet"));
}

#[test]
fn initial_memory_archive_keeps_the_exact_body_with_the_selected_resident() {
    use super::initial_memory_archive::{decode as decode_initial, encode as encode_initial};

    let mut package = fixture();
    let selected = package.metadata.residents[0].resident_key.clone();
    let definitions_only = fixture_id(45).to_string();
    package.metadata.residents.push(Resident {
        resident_key: definitions_only.clone(),
        name: package.metadata.residents[0].name.clone(),
        place_key: package.metadata.initial_place_key.clone(),
        has_icon: false,
        initial_profile: InitialProfile {
            stamina: Stamina::Unassessed,
            memory: MemoryCapacity::Provisional,
        },
    });
    package.residents.push(ResidentBody {
        soul: "合成 SOUL 2".into(),
        icon: None,
    });
    let memory = BTreeMap::from([(selected.clone(), "[E001] 合成の記憶\r\n📖\r\n".to_owned())]);
    let bytes = encode_initial(&package, &memory).unwrap();
    let decoded = decode_initial(&bytes).unwrap();
    assert_eq!(decoded.package(), &package);
    assert_eq!(decoded.body(&selected), Some(memory[&selected].as_str()));
    assert_eq!(decoded.body(&definitions_only), None);
    assert!(bytes
        .windows(memory[&selected].len())
        .any(|bytes| bytes == memory[&selected].as_bytes()));

    let definitions = encode(&package).unwrap();
    assert_ne!(
        decoded.fingerprint(),
        decode(&definitions).unwrap().fingerprint
    );
    assert!(decode_initial(&definitions).is_err());
    assert!(decode(&bytes).is_err());
    assert!(read_header(&bytes).unwrap().is_initial_memory());
    assert_eq!(decode(&definitions).unwrap().package, package);
}

#[test]
fn initial_memory_archive_checks_the_destination_capacity_and_requires_a_selected_resident() {
    use super::initial_memory_archive::{decode as decode_initial, encode as encode_initial};

    let mut package = fixture();
    let resident = &package.metadata.residents[0];
    let key = resident.resident_key.clone();
    let memory = |body| BTreeMap::from([(key.clone(), body)]);
    let at_provisional_limit = memory("界".repeat(8_000));
    let bytes = encode_initial(&package, &at_provisional_limit).unwrap();
    assert_eq!(
        decode_initial(&bytes).unwrap().body(&key),
        Some(at_provisional_limit[&key].as_str())
    );
    assert!(matches!(
        encode_initial(&package, &memory("界".repeat(8_001))),
        Err(Error::MemoryCapacityExceeded)
    ));
    assert!(encode_initial(&package, &memory(" \r\n".into())).is_err());
    assert!(encode_initial(&package, &BTreeMap::new()).is_err());
    assert!(encode_initial(
        &package,
        &BTreeMap::from([(fixture_id(99).to_string(), "合成の記憶".to_owned())])
    )
    .is_err());

    package.metadata.residents[0].initial_profile.memory = MemoryCapacity::Assessed {
        short: TraitAxis {
            level: 1,
            basis: Basis::Supported,
            capacity: "8000".into(),
        },
        long: TraitAxis {
            level: 1,
            basis: Basis::Supported,
            capacity: "4000".into(),
        },
        evaluation_version: memory_trait_contract::VERSION.into(),
        table_version: MEMORY_CAPACITY_TABLE_VERSION.into(),
        soul_sha256: sha256(package.residents[0].soul.as_bytes()),
    };
    assert!(encode_initial(&package, &memory("x".repeat(16_000))).is_ok());
    assert!(matches!(
        encode_initial(&package, &memory("x".repeat(16_001))),
        Err(Error::MemoryCapacityExceeded)
    ));
}

#[test]
fn v1_round_trip_preserves_local_references_and_rejects_an_unknown_place() {
    let mut package = fixture();
    let encoded = encode(&package).unwrap();
    assert_eq!(decode(&encoded).unwrap().package, package);
    package.metadata.residents[0].place_key = "00000000-0000-4000-8000-000000000099".into();
    assert_eq!(encode(&package).unwrap_err(), Error::InvalidInput);
}

pub(super) fn fixture() -> Package {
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

pub(super) fn fixture_id(number: u128) -> Uuid {
    Uuid::from_u128((0x4000_u128 << 64) | (0x8000_u128 << 48) | number)
}

pub(super) fn icon() -> Vec<u8> {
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

    let original = read_zip(&encoded, &DEFINITIONS).unwrap();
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
        let checked = write_zip(
            &BTreeMap::from_iter(
                original
                    .clone()
                    .into_iter()
                    .chain([(MANIFEST.into(), replacement.into_bytes())]),
            ),
            &DEFINITIONS,
        )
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
    assert!(decode(&write_zip(&undeclared, &DEFINITIONS).unwrap()).is_err());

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
pub(super) mod interruption {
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

    pub(in crate::world_set) fn reach_stop(root: &Path) {
        std::fs::write(root.join("ready"), b"ready").unwrap();
        thread::park_timeout(Duration::from_secs(30));
        panic!("the parent must stop only the isolated child");
    }

    pub(in crate::world_set) fn parameters() -> (std::path::PathBuf, String) {
        (
            std::path::PathBuf::from(std::env::var_os(ROOT).unwrap()),
            std::env::var(PHASE).unwrap(),
        )
    }

    pub(in crate::world_set) fn stop_child(directory: &Path, phase: &str, test_name: &str) {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", test_name])
            .env(ROOT, directory)
            .env(PHASE, phase)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(12);
        let marker = directory.join("ready");
        while !marker.is_file() && Instant::now() < deadline && child.try_wait().unwrap().is_none()
        {
            thread::sleep(Duration::from_millis(10));
        }
        let stopped = child.kill();
        let exit = child.wait().unwrap();
        assert!(
            marker.is_file() && stopped.is_ok() && !exit.success(),
            "{phase}"
        );
    }

    #[tokio::test]
    #[ignore = "isolated child invoked by the world-set interruption test"]
    async fn interrupted_world_set_child() {
        let (directory, phase) = parameters();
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
            stop_child(
                directory.path(),
                phase,
                "world_set::tests::interruption::interrupted_world_set_child",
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
