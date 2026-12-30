use super::*;

const PACKAGE: &str = "a99010b0-e257-4f40-a34c-6adeefd15764";

fn definition() -> Definition {
    Definition {
        name: "ミモザ".into(),
        soul: "庭で過ごす。\r\n星も好き。\r\n".into(),
        icon_png: None,
    }
}

#[test]
fn definition_roundtrip_preserves_unicode_and_crlf() {
    let expected = definition();
    let bytes = encode_definition(PACKAGE, &expected, &origin()).unwrap();
    let package = decode_definition(&bytes).unwrap();
    assert_eq!(package.id(), PACKAGE);
    assert_eq!(package.origin(), &origin());
    assert_eq!(package.definition(), &expected);
    assert_eq!(package.manifest_digest().len(), 64);
}

#[test]
fn definition_rejects_corruption_truncation_and_trailing_bytes() {
    let bytes = encode_definition(PACKAGE, &definition(), &origin()).unwrap();
    let mut corrupted = bytes.to_vec();
    let position = corrupted
        .windows("庭で過ごす".len())
        .position(|part| part == "庭で過ごす".as_bytes())
        .unwrap();
    corrupted[position] ^= 1;
    let mut appended = bytes.to_vec();
    appended.extend_from_slice(b"unexpected trailer");
    for malformed in [&corrupted[..], &bytes[..bytes.len() - 1], &appended[..]] {
        assert!(decode_definition(malformed).is_err());
    }
}

#[test]
fn selected_file_is_written_once_without_replacing_an_existing_file() {
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("resident.mederium-resident.zip");
    let bytes = encode_definition(PACKAGE, &definition(), &origin()).unwrap();
    assert!(!files::publish(None, &bytes).unwrap());
    assert!(files::publish(Some(&target), &bytes).unwrap());
    assert!(files::publish(Some(&target), b"second version").is_err());
    assert_eq!(&std::fs::read(&target).unwrap()[..], &bytes[..]);
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[test]
fn stale_staging_residue_is_removed_without_touching_fresh_or_published_files() {
    let dir = tempfile::tempdir().unwrap();
    let stale = dir.path().join(".mederium-resident-stale.tmp");
    let fresh = dir.path().join(".mederium-resident-fresh.tmp");
    let published = dir.path().join("saved.mederium-resident.zip");
    for path in [&stale, &fresh, &published] {
        std::fs::write(path, b"plain text").unwrap();
    }
    std::fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(
            std::time::SystemTime::now()
                - std::time::Duration::from_secs(files::STALE_STAGING_SECS + 60),
        )
        .unwrap();
    files::cleanup_stale_staging(dir.path(), std::time::SystemTime::now());
    assert!(!stale.exists());
    assert!(fresh.exists());
    assert!(published.exists());
}

fn zip_with_header(version: u32, scope: &str, format: &str) -> Vec<u8> {
    use std::io::{Cursor, Write};
    let manifest = serde_json::to_vec(&serde_json::json!({
        "format": format, "formatVersion": version, "scope": scope, "packageId": PACKAGE
    }))
    .unwrap();
    let mut bytes = Vec::new();
    let mut writer = zip::ZipWriter::new(Cursor::new(&mut bytes));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let files: [(&str, &[u8]); 2] = [("manifest.json", &manifest), ("SOUL.txt", b"text")];
    for (path, data) in files {
        writer.start_file(path, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
    bytes
}

#[test]
fn definition_scope_keeps_format_version_1_and_memory_scope_uses_version_2() {
    use crate::resident_transfer::{H1Snapshot, H1_REVISION, H1_SELECTION};
    use std::io::Read;
    let definition_zip = encode_definition(PACKAGE, &definition(), &origin()).unwrap();
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(definition_zip.as_slice())).unwrap();
    let mut manifest = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest)
        .unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(manifest["format"], "mederium-resident");
    assert_eq!(manifest["formatVersion"], 1);
    assert_eq!(manifest["scope"], "definition");
    match decode_resident_file(&definition_zip).unwrap() {
        ResidentFile::Definition(package) => {
            assert_eq!(package.id(), PACKAGE);
            assert_eq!(package.definition(), &definition());
        }
        _ => panic!("definition zip must decode as the definition scope"),
    }

    let source = Source {
        source_store_id: SOURCE_STORE.into(),
        source_world_id: PACKAGE.into(),
        source_place_id: ACCEPTED.into(),
        source_resident_id: ACCEPTED.into(),
        source_snapshot_revision: "state-stamp".into(),
        snapshot_version: 1,
    };
    let soul = definition().soul;
    let assessment = assessment_fixture(&soul, 0);
    let traits = traits::encode_traits(&assessment, &soul).unwrap();
    let empty_h1 = H1Snapshot {
        revision: H1_REVISION.into(),
        selection: H1_SELECTION.into(),
        compacted_through: 0,
        high_water: 0,
        blocks: Vec::new(),
        recent: Vec::new(),
        canonical: String::new(),
    };
    let entries = MemoryEntries::from_h1(traits, &empty_h1, assessment.long_capacity).unwrap();
    let memory_zip = archive::encode_memory_zip(PACKAGE, &definition(), &source, &entries).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(memory_zip.as_slice())).unwrap();
    let mut manifest = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest)
        .unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(manifest["format"], "mederium-resident");
    assert_eq!(manifest["formatVersion"], 2);
    assert_eq!(manifest["scope"], "memory");
    match decode_resident_file(&memory_zip).unwrap() {
        ResidentFile::Remembered(file) => {
            assert_eq!(file.package.package_id.to_string(), PACKAGE);
            assert_eq!(file.source.source_resident_id, ACCEPTED);
        }
        _ => panic!("memory zip must decode as the remembered scope"),
    }
}

#[test]
fn legacy_and_unsupported_files_are_rejected_without_being_changed() {
    let legacy = b"age-encryption.org/v1\n-> scrypt synthetic-salt 18\nsynthetic-body".to_vec();
    let original = legacy.clone();
    assert!(is_legacy_protected_resident_file(&legacy));
    assert!(matches!(
        decode_resident_file(&legacy),
        Err(RejectedResidentFile::Unsupported)
    ));
    assert_eq!(legacy, original);

    for (version, scope, format) in [
        (1, "memory", "mederium-resident"),
        (3, "memory", "mederium-resident"),
        (2, "definition", "mederium-resident"),
        (1, "world", "mederium-resident"),
    ] {
        let bytes = zip_with_header(version, scope, format);
        let clone = bytes.clone();
        assert!(matches!(
            decode_resident_file(&bytes),
            Err(RejectedResidentFile::Unsupported)
        ));
        assert_eq!(bytes, clone);
    }
    let other = zip_with_header(1, "definition", "mederium-world");
    assert!(matches!(
        decode_resident_file(&other),
        Err(RejectedResidentFile::Invalid)
    ));
    assert!(matches!(
        decode_resident_file(b"not a resident file"),
        Err(RejectedResidentFile::Invalid)
    ));
}

const SOURCE_STORE: &str = "11111111-1111-4111-8111-111111111111";
const ACCEPTED: &str = "33333333-3333-4333-8333-333333333333";

#[test]
fn native_preview_is_single_use_expiring_and_cancelable() {
    use std::time::{Duration, Instant};
    let mut preview = preview::PreviewSlot::default();
    let start = Instant::now();
    let expiry = start + Duration::from_secs(60);
    preview
        .replace(PACKAGE.into(), expiry, ("digest", "destination guard"))
        .unwrap();
    assert!(preview.take(ACCEPTED, start).is_err());
    assert_eq!(
        preview.take(PACKAGE, start).unwrap(),
        ("digest", "destination guard")
    );
    assert!(preview.take(PACKAGE, start).is_err());
    preview
        .replace(PACKAGE.into(), expiry, ("first", "destination guard"))
        .unwrap();
    preview
        .replace(ACCEPTED.into(), expiry, ("second", "destination guard"))
        .unwrap();
    preview.cancel(PACKAGE);
    assert!(preview.take(ACCEPTED, expiry).is_err());
    preview
        .replace(PACKAGE.into(), expiry, ("third", "destination guard"))
        .unwrap();
    preview.cancel(PACKAGE);
    assert!(preview.take(PACKAGE, start).is_err());
}

fn origin() -> DefinitionOrigin {
    DefinitionOrigin {
        source_store_id: SOURCE_STORE.into(),
        source_world_id: PACKAGE.into(),
        source_place_id: None,
        source_resident_id: ACCEPTED.into(),
    }
}

#[tokio::test]
async fn definition_file_connects_to_shared_acceptance_without_network_or_new_id_on_replay() {
    use crate::{
        catalog::sample_draft,
        generation2::Generation2Store,
        resident_transfer::{DestinationGuard, PackageCopy},
        resource_driver::{ResourceControl, ResourceDriver},
        runtime::{SystemClock, SystemRandom},
    };
    use std::sync::Arc;
    use uuid::Uuid;

    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let target = store.catalog().await.unwrap();
    let world = target.world.unwrap();
    let place = target.place.unwrap();
    let destination = DestinationGuard {
        world_id: world.id,
        world_revision: world.revision,
        place_id: place.id,
        place_revision: place.revision,
    };
    let context = driver.operation_context();
    let bytes = encode_definition(PACKAGE, &definition(), &origin()).unwrap();
    let package = decode_definition(&bytes).unwrap().into_shared().unwrap();
    assert_eq!(package.origin.store_id.to_string(), SOURCE_STORE);
    assert!(store
        .known_definition_file(&package)
        .await
        .unwrap()
        .is_none());
    let operation = Uuid::new_v4();
    let receipt = driver
        .accept_definition_package(
            operation,
            &package,
            &destination,
            PackageCopy::Existing,
            &context,
        )
        .await
        .unwrap();
    let known = store
        .known_definition_file(&package)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(known, receipt);
    assert_eq!(
        store.known_file_operation(operation, false).await.unwrap(),
        Some(known)
    );
    assert_eq!(
        store.known_file_operation(operation, true).await,
        Err(mederium_domain::Error::Conflict)
    );
    let repeated = driver
        .accept_definition_package(
            Uuid::new_v4(),
            &package,
            &destination,
            PackageCopy::Existing,
            &context,
        )
        .await
        .unwrap();
    assert_eq!(repeated, receipt);
    let saved = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|agent| agent.id == receipt.resident_id)
        .unwrap();
    assert_eq!(saved.markdown, definition().soul);
    assert_eq!(saved.world_id, destination.world_id);
    assert_ne!(saved.id, ACCEPTED);
    assert!(saved.model_profile_id.is_none());
    assert_eq!(
        store
            .resources()
            .resource_resident(&saved.id)
            .await
            .unwrap()
            .unwrap()
            .state,
        crate::resource_ledger::ResidentAssessmentState::Pending,
    );
    assert!(!driver.status().await.run_intent);
}

#[test]
fn wire_h1_roundtrips_canonical_bytes_and_keeps_historical_provenance() {
    use crate::resident_transfer::{
        EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot, ProjectedEvent, Projection,
        RetainedBlock, H1_REVISION, H1_SELECTION,
    };
    use mederium_domain::memory::MemoryUnits;
    use sha2::{Digest, Sha256};
    use uuid::Uuid;

    let historical_store = Uuid::parse_str(SOURCE_STORE).unwrap();
    let original = || ExperienceOrigin {
        store_id: historical_store,
        world_id: Uuid::new_v4(),
        place_id: Uuid::new_v4(),
        resident_id: Uuid::new_v4(),
        turn_id: Uuid::new_v4(),
    };
    let origin = original();
    let event = EventOrigin {
        event_id: Uuid::new_v4(),
        sequence: 1,
        speaker: Some("旧い場の相手".into()),
    };
    let body = "長期に残した記憶";
    let prefix = "[E999] ";
    let canonical = format!("{prefix}{body}");
    let snapshot = H1Snapshot {
        revision: H1_REVISION.into(),
        selection: H1_SELECTION.into(),
        compacted_through: 999,
        high_water: 1001,
        blocks: vec![RetainedBlock {
            position: 999,
            id: "E999".into(),
            byte_range: prefix.len()..canonical.len(),
            checksum: Sha256::digest(body.as_bytes()).into(),
            origin,
            events: vec![event],
        }],
        recent: vec![
            ExperienceTurn {
                position: 1000,
                origin: original(),
                events: vec![],
            },
            ExperienceTurn {
                position: 1001,
                origin: original(),
                events: vec![ProjectedEvent {
                    origin: EventOrigin {
                        event_id: Uuid::new_v4(),
                        sequence: 3,
                        speaker: None,
                    },
                    visibility: Projection::SelfOnly,
                    text: "短い行動理由".into(),
                }],
            },
        ],
        canonical,
    };
    let capacity = MemoryUnits::new(2000);
    let mut entries = MemoryEntries::from_h1(b"{}".to_vec().into(), &snapshot, capacity).unwrap();
    let restored = entries.decode_h1(capacity).unwrap();
    assert_eq!(restored.canonical.as_bytes(), snapshot.canonical.as_bytes());
    assert_eq!(restored.blocks[0].origin.store_id, historical_store);
    assert_eq!(restored.blocks[0].byte_range, snapshot.blocks[0].byte_range);
    assert_eq!(
        restored.blocks[0].events[0].speaker.as_deref(),
        Some("旧い場の相手")
    );
    assert_eq!(restored.compacted_through, 999);
    assert_eq!(restored.high_water, 1001);
    assert!(restored.recent[0].events.is_empty());
    assert!(matches!(
        restored.recent[1].events[0].visibility,
        Projection::SelfOnly
    ));
    assert_eq!(restored.recent[1].events[0].text, "短い行動理由");
    assert!(entries.decode_h1(MemoryUnits::new(1)).is_err());
    let old_index = std::str::from_utf8(&entries.index).unwrap();
    entries.index = old_index
        .replace("\"1001\"", "\"01001\"")
        .into_bytes()
        .into();
    assert!(entries.decode_h1(capacity).is_err());
}

#[test]
fn traits_file_preserves_negative_energy_and_reexports_the_same_opaque_origin() {
    use crate::resident_transfer::TransferMemoryTraits;
    let soul = "本人のSOUL";
    let assessment = assessment_fixture(soul, -125);
    let id = assessment.stamina_origin.execution_id;
    let entries = MemoryEntries {
        traits: traits::encode_traits(&assessment, soul).unwrap(),
        index: Vec::new().into(),
        short: Vec::new().into(),
        h1: Vec::new().into(),
        long: None,
    };
    let json = std::str::from_utf8(&entries.traits).unwrap();
    assert!(!json.contains(&id.to_string()));
    assert!(json.contains("\"energyRaw\":\"-125\""));
    let decoded = entries.decode_traits(soul).unwrap();
    assert_eq!(decoded.raw_energy, -125);
    assert_eq!(decoded.energy_capacity, assessment.energy_capacity);
    assert!(matches!(decoded.traits, TransferMemoryTraits::Provisional));
    assert_eq!(decoded.stamina_origin.execution_id.get_version_num(), 8);
    assert_eq!(
        decoded.stamina_origin.resident.store_id.to_string(),
        SOURCE_STORE
    );
    assert_eq!(
        &*traits::encode_traits(&decoded, soul).unwrap(),
        &*entries.traits
    );
    assert!(entries.decode_traits("違うSOUL").is_err());
}

fn assessment_fixture(soul: &str, raw: i64) -> crate::resident_transfer::AssessedState {
    use crate::resident_transfer::{
        AssessedState, AssessmentProvenance, ResidentOrigin, TransferMemoryTraits,
    };
    use mederium_domain::{
        memory::{MemoryUnits, MEMORY_CAPACITY_TABLE_VERSION},
        resources::energy::StaminaLevel,
    };
    use sha2::{Digest, Sha256};
    use uuid::Uuid;
    AssessedState {
        stamina: StaminaLevel::new(3).unwrap(),
        stamina_origin: AssessmentProvenance {
            resident: ResidentOrigin {
                store_id: Uuid::parse_str(SOURCE_STORE).unwrap(),
                world_id: Uuid::new_v4(),
                place_id: Some(Uuid::new_v4()),
                resident_id: Uuid::new_v4(),
            },
            execution_id: Uuid::new_v4(),
            version: crate::stamina_contract::VERSION.into(),
            soul_sha256: Sha256::digest(soul.as_bytes()).into(),
        },
        energy_capacity: 100_000,
        raw_energy: raw,
        memory_table_version: MEMORY_CAPACITY_TABLE_VERSION.into(),
        short_capacity: MemoryUnits::new(12_000),
        long_capacity: MemoryUnits::new(6_000),
        traits: TransferMemoryTraits::Provisional,
    }
}

#[test]
fn concurrent_publications_keep_exactly_one_copy_and_remove_staging_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("住人 記憶.mederium-resident.age");
    let first = b"opaque fixture A";
    let second = b"opaque fixture B";
    let gate = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        // Both writers race at publication without using the production application.
        let left = scope.spawn(|| {
            gate.wait();
            files::publish(Some(&path), first)
        });
        let right = scope.spawn(|| {
            gate.wait();
            files::publish(Some(&path), second)
        });
        let results = [left.join().unwrap(), right.join().unwrap()];
        assert_eq!(
            results
                .iter()
                .filter(|result| matches!(result, Ok(true)))
                .count(),
            1
        );
        assert_eq!(
            results
                .iter()
                .filter(|result| matches!(result, Err(mederium_domain::Error::Conflict)))
                .count(),
            1
        );
    });
    let saved = files::read_selected(&path, files::FileKind::Memory).unwrap();
    assert!(saved == first || saved == second);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
#[tokio::test]
async fn remembers_a_stopped_resident_without_changing_the_source() {
    use crate::{
        catalog::sample_draft,
        generation2::Generation2Store,
        resident_transfer::{DestinationGuard, PackageCopy, SourceGuard},
        resource_driver::{ResourceControl, ResourceDriver},
        runtime::{SystemClock, SystemRandom},
    };
    use std::sync::Arc;
    use uuid::Uuid;

    let (store, _signal, _clock) = crate::resource_binding::tests::assessed_fixture().await;
    let store = Arc::new(store);
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let resident = &catalog.agents[0];
    let guard = SourceGuard {
        scope: DestinationGuard {
            world_id: world.id.clone(),
            world_revision: world.revision,
            place_id: place.id.clone(),
            place_revision: place.revision,
        },
        resident_id: resident.id.clone(),
        resident_revision: resident.revision,
    };
    let turn = Uuid::new_v4().to_string();
    let event = Uuid::new_v4().to_string();
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,1000,?,'[]','spoken')")
        .bind(&turn).bind(serde_json::json!({"worldId":world.id,"placeId":place.id}).to_string())
        .execute(pool).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&resident.id)
        .bind(&turn)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,'Place','ThemeIntroduced',?)")
        .bind(&event).bind(&turn).bind(serde_json::json!({"text":"private memory sentinel"}).to_string())
        .execute(pool).await.unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&resident.id)
        .bind(&event)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=-42,revision=revision+1 WHERE agent_id=?")
        .bind(&resident.id)
        .execute(pool)
        .await
        .unwrap();
    let unchanged = || async {
        sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT (SELECT count(*) FROM resource_dispatch_claims),
                    (SELECT count(*) FROM resident_transfer_acceptances),
                    (SELECT count(*) FROM simulation_turns)",
        )
        .fetch_one(pool)
        .await
        .unwrap()
    };
    let before = unchanged().await;
    let context = driver.operation_context();
    let captured = driver.capture_remembered(&guard, &context).await.unwrap();
    let file = encode_captured_remembered(Uuid::new_v4(), &captured).unwrap();
    let path = tempfile::tempdir().unwrap();
    let output = path.path().join("resident.mederium-resident.zip");
    assert!(files::publish(Some(&output), &file).unwrap());
    let restored =
        decode_remembered(&files::read_selected(&output, files::FileKind::Memory).unwrap())
            .unwrap();
    assert_eq!(restored.source.source_resident_id, resident.id);
    assert_eq!(
        restored.source.source_snapshot_revision,
        format_sha256(&captured.state_stamp)
    );
    assert_eq!(restored.package.resident.definition.soul, resident.markdown);
    assert_eq!(
        restored.package.resident.assessment.raw_energy,
        captured.resident.assessment.raw_energy
    );
    assert_eq!(
        driver
            .capture_remembered(&guard, &context)
            .await
            .unwrap()
            .state_stamp,
        captured.state_stamp
    );
    assert_eq!(unchanged().await, before);
    assert_eq!(restored.package.resident.memory.recent[0].position, 1000);
    assert_eq!(
        restored.package.resident.memory.recent[0].events[0].text,
        "private memory sentinel"
    );
    assert_eq!(restored.package.resident.assessment.raw_energy, -42);
    // The copy file is a plain ZIP: the export notice is the sharing boundary,
    // and the stored entry itself contains the private text.
    assert!(file
        .windows(b"private memory sentinel".len())
        .any(|part| part == b"private memory sentinel"));
    let receiving_root = tempfile::tempdir().unwrap();
    let receiving = Arc::new(Generation2Store::open(receiving_root.path()).await.unwrap());
    receiving.register_samples(sample_draft()).await.unwrap();
    let receiving_driver =
        ResourceDriver::new(receiving.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
    receiving_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let catalog = receiving.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let target = DestinationGuard {
        world_id: world.id,
        world_revision: world.revision,
        place_id: place.id,
        place_revision: place.revision,
    };
    let operation = Uuid::new_v4();
    assert!(receiving
        .known_remembered_file(&restored.package)
        .await
        .unwrap()
        .is_none());
    let copied = receiving_driver
        .accept_remembered_package(
            operation,
            &restored.package,
            &target,
            PackageCopy::Existing,
            &receiving_driver.operation_context(),
        )
        .await
        .unwrap();
    assert_ne!(copied.resident_id, resident.id);
    assert_ne!(copied.store_id, captured.origin.store_id);
    assert_eq!(copied.place_id, target.place_id);
    assert_eq!(
        receiving
            .known_remembered_file(&restored.package)
            .await
            .unwrap()
            .unwrap(),
        copied
    );
    let local = receiving
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|agent| agent.id == copied.resident_id)
        .unwrap();
    assert!(local.model_profile_id.is_none());
    let flags: (bool, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT m.present,e.raw,e.held,
                (SELECT count(*) FROM simulation_events),
                (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM world_token_periods)
         FROM memberships m JOIN resident_energy e ON e.agent_id=m.agent_id WHERE m.agent_id=?",
    )
    .bind(&copied.resident_id)
    .fetch_one(&receiving.resources().pool)
    .await
    .unwrap();
    assert_eq!(flags, (false, -42, 0, 0, 0, 0));
    let memory = receiving
        .native_catalog()
        .active_memory(&copied.resident_id)
        .await
        .unwrap();
    assert_eq!(memory.experience_turn_ends, [(1000, 1)]);
    let duplicate = receiving_driver
        .accept_remembered_package(
            Uuid::new_v4(),
            &restored.package,
            &target,
            PackageCopy::Existing,
            &receiving_driver.operation_context(),
        )
        .await
        .unwrap();
    assert_eq!(duplicate, copied);
    let second_copy = receiving_driver
        .accept_remembered_package(
            Uuid::new_v4(),
            &restored.package,
            &target,
            PackageCopy::Additional(copied.acceptance_id),
            &receiving_driver.operation_context(),
        )
        .await
        .unwrap();
    assert_ne!(second_copy.resident_id, copied.resident_id);

    drop(receiving_driver);
    Arc::try_unwrap(receiving).ok().unwrap().close().await;
    let reopened = Arc::new(Generation2Store::open(receiving_root.path()).await.unwrap());
    assert_eq!(reopened.catalog().await.unwrap().agents.len(), 5);
    assert_eq!(
        reopened
            .known_file_operation(operation, false)
            .await
            .unwrap()
            .unwrap(),
        copied
    );
    for copy in [&copied, &second_copy] {
        assert_eq!(
            reopened
                .native_catalog()
                .active_memory(&copy.resident_id)
                .await
                .unwrap()
                .experience_turn_ends,
            [(1000, 1)]
        );
    }
    let reopened_driver =
        ResourceDriver::new(reopened.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
    reopened_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let copy = reopened
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|agent| agent.id == copied.resident_id)
        .unwrap();
    let second_package_id = Uuid::new_v4();
    let recaptured = reopened_driver
        .capture_remembered(
            &SourceGuard {
                scope: target,
                resident_id: copy.id,
                resident_revision: copy.revision,
            },
            &reopened_driver.operation_context(),
        )
        .await
        .unwrap();
    let second_file = encode_captured_remembered(second_package_id, &recaptured).unwrap();
    let reexported = decode_remembered(&second_file).unwrap();
    assert_eq!(reexported.package.package_id, second_package_id);
    assert_eq!(reexported.package.origin.store_id, copied.store_id);
    assert_eq!(
        reexported
            .package
            .resident
            .assessment
            .stamina_origin
            .resident
            .store_id,
        captured.origin.store_id
    );
    assert_eq!(
        reexported
            .package
            .resident
            .assessment
            .stamina_origin
            .execution_id,
        restored
            .package
            .resident
            .assessment
            .stamina_origin
            .execution_id
    );
    assert_eq!(
        reexported.package.resident.memory.recent[0]
            .origin
            .turn_id
            .to_string(),
        turn
    );
    assert_eq!(
        reexported.package.resident.memory.recent[0].origin.store_id,
        captured.origin.store_id
    );
    drop(reopened_driver);
    Arc::try_unwrap(reopened).ok().unwrap().close().await;
    assert_eq!(unchanged().await, before);
    assert_eq!(
        driver
            .capture_remembered(&guard, &context)
            .await
            .unwrap()
            .state_stamp,
        captured.state_stamp
    );
    let mut damaged = file;
    *damaged.last_mut().unwrap() ^= 1;
    assert!(decode_remembered(&damaged).is_err());
}

#[tokio::test]
async fn reopening_the_same_file_keeps_the_first_receipt_after_a_scope_change() {
    use crate::{
        catalog::{sample_draft, PlaceDto, WorldDto},
        generation2::Generation2Store,
        resident_transfer::{DestinationGuard, PackageCopy},
        resource_driver::{ResourceControl, ResourceDriver},
        runtime::{SystemClock, SystemRandom},
    };
    use std::sync::Arc;
    use uuid::Uuid;

    let root = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    let selected = store.catalog().await.unwrap();
    let world_a = selected.world.unwrap();
    let place_a = selected.place.unwrap();
    let target_a = DestinationGuard {
        world_id: world_a.id.clone(),
        world_revision: world_a.revision,
        place_id: place_a.id.clone(),
        place_revision: place_a.revision,
    };
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let bytes = encode_definition(PACKAGE, &definition(), &origin()).unwrap();
    let decode = || decode_definition(&bytes).unwrap().into_shared().unwrap();
    let lost_reply_id = Uuid::new_v4();
    driver
        .accept_definition_package(
            lost_reply_id,
            &decode(),
            &target_a,
            PackageCopy::Existing,
            &driver.operation_context(),
        )
        .await
        .unwrap();
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;

    let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
    let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let first = store
        .known_definition_file(&decode())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(first.acceptance_id, lost_reply_id);
    assert_eq!(
        (&first.world_id, &first.place_id),
        (&target_a.world_id, &target_a.place_id)
    );
    assert_eq!(first.world_name.as_deref(), Some(world_a.name.as_str()));
    assert_eq!(first.place_name.as_deref(), Some(place_a.name.as_str()));

    let frozen_a = driver.operation_context();
    let target_a2 = DestinationGuard {
        place_id: Uuid::new_v4().to_string(),
        place_revision: 1,
        ..target_a.clone()
    };
    store
        .save_place(PlaceDto {
            id: target_a2.place_id.clone(),
            world_id: target_a2.world_id.clone(),
            name: "別の場 A2".into(),
            markdown: "場の合成定義".into(),
            revision: 0,
        })
        .await
        .unwrap();
    driver
        .select_observation_scope(&target_a2, &frozen_a)
        .await
        .unwrap();
    let add_to_a = async |context: crate::resource_driver::OperationContext| {
        driver
            .accept_definition_package(
                Uuid::new_v4(),
                &decode(),
                &target_a,
                PackageCopy::Additional(first.acceptance_id),
                &context,
            )
            .await
    };
    assert_eq!(
        add_to_a(driver.operation_context()).await,
        Err(mederium_domain::Error::Conflict)
    );
    driver
        .select_observation_scope(&target_a, &driver.operation_context())
        .await
        .unwrap();
    assert!(
        add_to_a(frozen_a).await.is_err(),
        "a round trip must invalidate the old preview"
    );

    let target_b = DestinationGuard {
        world_id: Uuid::new_v4().to_string(),
        world_revision: 1,
        place_id: Uuid::new_v4().to_string(),
        place_revision: 1,
    };
    driver
        .create_observation_world(
            WorldDto {
                id: target_b.world_id.clone(),
                name: "別の世界 B".into(),
                markdown: "世界の合成定義".into(),
                revision: 0,
                interval_seconds: world_a.interval_seconds,
            },
            PlaceDto {
                id: target_b.place_id.clone(),
                world_id: target_b.world_id.clone(),
                name: "別世界の場 B".into(),
                markdown: "場の合成定義".into(),
                revision: 0,
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    driver
        .select_observation_scope(&target_b, &driver.operation_context())
        .await
        .unwrap();
    assert_eq!(
        store.catalog().await.unwrap().world.unwrap().id,
        target_b.world_id
    );
    assert_eq!(
        store.known_definition_file(&decode()).await.unwrap(),
        Some(first)
    );
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resident_transfer_acceptances), (SELECT count(*) FROM resource_executions)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 0));
}
