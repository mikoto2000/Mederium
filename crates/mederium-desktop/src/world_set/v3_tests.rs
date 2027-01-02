use super::{
    native::{FileError, WorldSetFiles, PREVIEW_TTL_MS},
    v3::{self, Checked, Memory, PlaceEntry, Profile, ResidentEntry, Selection, WorldEntry},
    *,
};
use crate::{
    generation2::Generation2Store,
    resident_transfer::{
        AssessmentProvenance, EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot,
        ProjectedEvent, Projection, ResidentOrigin, H1_REVISION, H1_SELECTION,
    },
    resource_driver::{ResourceControl, ResourceDriver},
};
use mederium_engine::{Clock, RandomSource};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

fn key(n: u128) -> String {
    id(n).to_string()
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000000000 + n)
}

fn profile() -> Profile {
    Profile {
        values: InitialProfile {
            stamina: Stamina::Unassessed,
            memory: MemoryCapacity::Provisional,
        },
        stamina_origin: None,
        trait_origin: None,
    }
}

fn memory(owner: u128) -> Memory {
    Memory {
        owner: key(owner),
        initial: None,
        experience: H1Snapshot {
            revision: H1_REVISION.into(),
            selection: H1_SELECTION.into(),
            canonical: String::new(),
            blocks: vec![],
            compacted_through: 0,
            high_water: 3,
            recent: vec![ExperienceTurn {
                position: 3,
                origin: ExperienceOrigin {
                    store_id: id(71),
                    world_id: id(72),
                    place_id: id(73),
                    resident_id: id(74),
                    turn_id: id(75),
                },
                events: vec![ProjectedEvent {
                    origin: EventOrigin {
                        event_id: id(76),
                        sequence: 4,
                        speaker: None,
                    },
                    visibility: Projection::SelfOnly,
                    text: format!("PRIVATE-{owner}"),
                }],
            }],
        },
    }
}

fn fixture() -> v3::Package {
    v3::Package {
        id: key(1),
        worlds: [2, 3]
            .into_iter()
            .map(|n| {
                (
                    WorldEntry {
                        key: key(n),
                        name: "同名の世界".into(),
                        interval_seconds: 30,
                    },
                    format!("WORLD-{n}"),
                )
            })
            .collect(),
        places: [(4, 2), (5, 3), (6, 3)]
            .into_iter()
            .map(|(n, world)| {
                (
                    PlaceEntry {
                        key: key(n),
                        name: "同名の場".into(),
                        world: key(world),
                    },
                    format!("PLACE-{n}"),
                )
            })
            .collect(),
        residents: [7, 8]
            .into_iter()
            .map(|n| {
                (
                    ResidentEntry {
                        key: key(n),
                        name: "同名の住人".into(),
                        has_icon: false,
                        has_memory: true,
                        profile: profile(),
                    },
                    ResidentBody {
                        soul: format!("SOUL-{n}"),
                        icon: None,
                    },
                    Some(memory(n)),
                )
            })
            .collect(),
    }
}

fn selection(definitions: &[u128], memory: &[u128]) -> Selection {
    Selection {
        definitions: definitions.iter().copied().map(key).collect(),
        memory: memory.iter().copied().map(key).collect(),
    }
}

fn checked(package: &v3::Package) -> Checked {
    v3::decode(&v3::encode(package).unwrap()).unwrap()
}

async fn stopped(store: &Generation2Store) {
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

#[test]
fn world_set_v3_validates_parent_keys_memory_owner_and_minimal_packages() {
    let mut package = fixture();
    let by_key = package.items();
    assert_eq!(
        selection(&[], &[]).validate(&by_key),
        Err(Error::InvalidInput)
    );
    assert_eq!(selection(&[4], &[]).validate(&by_key), Err(Error::Conflict));
    assert_eq!(
        selection(&[7], &[8]).validate(&by_key),
        Err(Error::InvalidInput)
    );
    for (keys, memory) in [
        (&[2][..], &[][..]),
        (&[2, 4][..], &[][..]),
        (&[7][..], &[7][..]),
        (&[2, 3, 5, 8][..], &[8][..]),
        (&[2, 3, 4, 5, 6, 7, 8][..], &[7, 8][..]),
    ] {
        selection(keys, memory).validate(&by_key).unwrap();
    }
    package.places[0].0.world = key(100);
    assert!(v3::encode(&package).is_err());
    package.places[0].0.world = key(2);
    package.residents[0].0.key = key(2);
    assert!(v3::encode(&package).is_err());
    package.residents[0].0.key = key(7);
    package.residents[0].2.as_mut().unwrap().owner = key(8);
    assert!(v3::encode(&package).is_err());
    package.residents.clear();
    package.places.clear();
    let world_only = checked(&package);
    assert_eq!(world_only.package.items().len(), 2);
    let mut package = fixture();
    package.worlds.clear();
    package.places.clear();
    let resident_only = checked(&package);
    assert_eq!(resident_only.package.items().len(), 2);
    assert!(resident_only.package.residents[0]
        .2
        .as_ref()
        .unwrap()
        .experience
        .canonical
        .is_empty());
}

#[tokio::test]
async fn world_set_v3_imports_two_worlds_and_selected_memory_then_reexports_unaffiliated() {
    let store = Generation2Store::memory().await.unwrap();
    stopped(&store).await;
    let source = checked(&fixture());
    let chosen = selection(&[2, 3, 4, 6, 7, 8], &[7]);
    let received = store
        .accept_world_set_v3(
            id(90),
            &source,
            chosen.clone(),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(received.items.len(), 6);
    let find = |n| received.items.iter().find(|r| r.key == key(n)).unwrap();
    assert_eq!(find(4).world_id.as_deref(), Some(find(2).id.as_str()));
    assert_eq!(find(6).world_id.as_deref(), Some(find(3).id.as_str()));
    let state: (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM agents WHERE world_id IS NULL),
                (SELECT count(*) FROM resident_placements),
                (SELECT count(*) FROM memberships WHERE present=1),
                (SELECT count(*) FROM world_selected_places),
                (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM resource_account_versions),
                (SELECT count(*) FROM resource_dispatch_claims)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(state, (2, 0, 0, 0, 0, 0, 0));
    let roster = store.world_set_sources().await.unwrap();
    let new = roster.iter().find(|s| s.item.has_memory).unwrap();
    assert_eq!(roster.iter().filter(|s| s.item.has_memory).count(), 1);
    let selected = Selection {
        definitions: [new.item.key.clone()].into(),
        memory: [new.item.key.clone()].into(),
    };
    let captured = store
        .capture_world_set_v3(id(91), &roster, &selected)
        .await
        .unwrap();
    let exported = v3::encode(&captured).unwrap();
    assert!(!exported
        .windows(b"PRIVATE-8".len())
        .any(|bytes| bytes == b"PRIVATE-8"));
    assert!(exported
        .windows(b"PRIVATE-7".len())
        .any(|bytes| bytes == b"PRIVATE-7"));
    let reimport = v3::decode(&exported).unwrap();
    let before = &source.package.residents[0].2.as_ref().unwrap().experience;
    let after = &reimport.package.residents[0].2.as_ref().unwrap().experience;
    assert_eq!(
        serde_json::to_value(after).unwrap(),
        serde_json::to_value(before).unwrap()
    );
    let cursor: i64 =
        sqlx::query_scalar("SELECT high_water FROM resident_memory_cursors WHERE agent_id=?")
            .bind(&find(7).id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(cursor, 3);
    assert_eq!(
        store.world_set_v3_operation(id(90)).await.unwrap(),
        Some(received)
    );
}

#[tokio::test]
async fn world_set_v3_static_stamina_restarts_full_and_preserves_provenance() {
    let store = Generation2Store::memory().await.unwrap();
    stopped(&store).await;
    let mut package = fixture();
    let (entry, body, _) = &mut package.residents[0];
    let origin = AssessmentProvenance {
        resident: ResidentOrigin {
            store_id: id(20),
            resident_id: id(21),
            world_id: id(22),
            place_id: None,
        },
        execution_id: id(23),
        version: crate::stamina_contract::VERSION.into(),
        soul_sha256: Sha256::digest(body.soul.as_bytes()).into(),
    };
    entry.profile.values.stamina = Stamina::Assessed {
        level: 3,
        capacity: "100000".into(),
        policy_version: 1,
        evaluation_version: origin.version.clone(),
        soul_sha256: sha256(body.soul.as_bytes()),
    };
    entry.profile.stamina_origin = Some(origin.into());
    let received = store
        .accept_world_set_v3(
            id(92),
            &checked(&package),
            selection(&[7], &[]),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let energy: (i64, i64, i64) =
        sqlx::query_as("SELECT capacity,raw,held FROM resident_energy WHERE agent_id=?")
            .bind(&received.items[0].id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(energy, (100_000, 100_000, 0));
    let roster = store.world_set_sources().await.unwrap();
    let captured = store
        .capture_world_set_v3(
            id(93),
            &roster,
            &Selection {
                definitions: [roster[0].item.key.clone()].into(),
                memory: Default::default(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&package.residents[0].0.profile).unwrap(),
        serde_json::to_value(&captured.residents[0].0.profile).unwrap(),
    );
    assert!(!captured.residents[0].0.has_memory);
}

#[tokio::test]
async fn world_set_v3_rolls_back_then_deduplicates_and_creates_explicit_copies() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let store = Generation2Store::open(root.path()).await.unwrap();
    stopped(&store).await;
    let package = checked(&fixture());
    let chosen = selection(&[2, 3, 4, 5, 7, 8], &[7]);
    let mut ids = [id(101), id(102), id(103), id(104), id(105), id(105)].into_iter();
    let failed = store
        .accept_world_set_v3(
            id(94),
            &package,
            chosen.clone(),
            (false, false),
            || ids.next().unwrap(),
            || Ok(()),
        )
        .await;
    assert!(matches!(failed, Err(Error::Conflict)));
    assert!(store.world_set_sources().await.unwrap().is_empty());
    assert!(store
        .world_set_v3_operation(id(94))
        .await
        .unwrap()
        .is_none());
    let (left, right) = tokio::join!(
        store.accept_world_set_v3(
            id(95),
            &package,
            chosen.clone(),
            (false, false),
            Uuid::new_v4,
            || Ok(())
        ),
        store.accept_world_set_v3(
            id(96),
            &package,
            chosen.clone(),
            (false, false),
            Uuid::new_v4,
            || Ok(())
        ),
    );
    let result = left.unwrap();
    assert_eq!(result, right.unwrap());
    store.close().await;
    let store = Generation2Store::open(root.path()).await.unwrap();
    assert_eq!(
        store
            .inspect_world_set_v3(&package, &chosen, false)
            .await
            .unwrap(),
        Some(result.clone())
    );
    let mut changed = fixture();
    changed.worlds[0].1.push_str(" changed");
    assert!(matches!(
        store
            .inspect_world_set_v3(&checked(&changed), &chosen, false)
            .await,
        Err(Error::Conflict)
    ));
    let other = store
        .accept_world_set_v3(
            id(97),
            &package,
            selection(&[2], &[]),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(other.items.len(), 1);
    let copy = store
        .accept_world_set_v3(
            id(98),
            &package,
            chosen,
            (false, true),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(copy
        .items
        .iter()
        .zip(&result.items)
        .all(|(a, b)| a.key == b.key && a.id != b.id));
}

#[derive(Clone, Default)]
struct FakeClock(Arc<AtomicU64>);
impl Clock for FakeClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1)
    }
}
struct NoDraw;
impl RandomSource for NoDraw {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("file I/O must not draw for inference")
    }
}
fn choose(path: PathBuf) -> impl std::future::Future<Output = Result<Option<PathBuf>, Error>> {
    std::future::ready(Ok(Some(path)))
}

#[tokio::test]
async fn world_set_v3_native_binds_selection_and_file_and_keeps_memory_out_of_ipc() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    let clock = FakeClock::default();
    let driver = ResourceDriver::new(store.clone(), clock.clone(), NoDraw)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let files = WorldSetFiles::new(driver.clone());
    let path = root.path().join("synthetic.zip");
    let package = fixture();
    std::fs::write(&path, v3::encode(&package).unwrap()).unwrap();
    let preview = files
        .preview_import(driver.operation_context(), choose(path.clone()))
        .await
        .unwrap()
        .unwrap();
    assert!(!serde_json::to_string(&preview).unwrap().contains("PRIVATE"));
    assert!(matches!(
        files.accept(preview.id).await,
        Err(FileError::Expired)
    ));
    let first = files
        .review(preview.id, selection(&[7], &[7]), false, false)
        .await
        .unwrap();
    assert!(!serde_json::to_string(&first).unwrap().contains("PRIVATE"));
    files.cancel(first.id).await;
    assert!(matches!(
        files.accept(first.id).await,
        Err(FileError::Expired)
    ));
    let review = files
        .review(preview.id, selection(&[8], &[]), false, false)
        .await
        .unwrap();
    let mut replacement = fixture();
    replacement.worlds[0].1.push('!');
    std::fs::write(&path, v3::encode(&replacement).unwrap()).unwrap();
    assert!(matches!(
        files.accept(review.id).await,
        Err(FileError::Domain(Error::Conflict))
    ));
    assert!(store.world_set_sources().await.unwrap().is_empty());
    let sample = files
        .preview_sample(driver.operation_context(), "rain-window")
        .await
        .unwrap();
    let row = serde_json::to_value(&sample).unwrap();
    assert_eq!(row["version"], json!(3));
    let pick = Selection {
        definitions: [row["items"][0]["key"].as_str().unwrap().to_owned()].into(),
        memory: Default::default(),
    };
    let review = files.review(sample.id, pick, false, false).await.unwrap();
    clock.0.store(PREVIEW_TTL_MS, Ordering::Relaxed);
    assert!(matches!(
        files.accept(review.id).await,
        Err(FileError::Expired)
    ));
    assert!(store.world_set_sources().await.unwrap().is_empty());

    for old in [
        super::encode(&super::tests::fixture()).unwrap(),
        initial_memory_archive::encode(
            &super::tests::fixture(),
            &BTreeMap::from([(key(3), "合成記憶".into())]),
        )
        .unwrap(),
    ] {
        std::fs::write(&path, old).unwrap();
        assert!(matches!(
            files
                .preview_import(driver.operation_context(), choose(path.clone()))
                .await,
            Err(FileError::Format("UnsupportedWorldSet")),
        ));
    }
}
#[tokio::test]
async fn world_set_v3_continues_legacy_initial_body_in_a_fresh_resident() {
    let original = "初期記憶の合成本文\r\n🪴";
    let (source, origin) =
        crate::generation2::world_set_storage::initial_memory_tests::store_with_initial_body(
            original,
        )
        .await;
    let source_items = source.world_set_sources().await.unwrap();
    let owner = source_items
        .iter()
        .find(|source| source.item.has_memory)
        .unwrap()
        .item
        .key
        .clone();
    let chosen = Selection {
        definitions: [owner.clone()].into(),
        memory: [owner.clone()].into(),
    };
    let archive = checked(
        &source
            .capture_world_set_v3(id(111), &source_items, &chosen)
            .await
            .unwrap(),
    );
    let saved = archive.package.residents[0].2.as_ref().unwrap();
    assert_eq!(saved.initial.as_ref().unwrap().seed.body(), original);
    assert!(saved.experience.recent.is_empty());
    let destination = Generation2Store::memory().await.unwrap();
    stopped(&destination).await;
    let accepted = destination
        .accept_world_set_v3(
            id(112),
            &archive,
            chosen,
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let mut tx = destination.resources().pool.begin().await.unwrap();
    let imported =
        crate::generation2::initial_memory_storage::owned_in(&mut tx, &accepted.items[0].id)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(origin.origin(), imported.origin());
    assert_eq!(imported.body(), original);
    let record: String = sqlx::query_scalar(
        "SELECT receipt FROM resource_commands WHERE operation='AcceptWorldSetSelection'",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(!record.contains("name"));
    assert!(!record.contains(original));
}

#[tokio::test]
async fn world_set_v3_replays_legacy_bundled_sample_without_registering_anything() {
    use crate::generation2::world_set_storage::Acceptance;
    let store = Generation2Store::memory().await.unwrap();
    stopped(&store).await;
    let old = super::samples::package("rain-window").unwrap();
    let original = store
        .accept_world_set(
            &old,
            Acceptance {
                operation: id(113),
                scope: None,
                additional_copy: false,
                name: None,
            },
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let catalog = store.world_set_sources().await.unwrap();
    let sample = super::samples::current("rain-window").unwrap();
    let all = Selection {
        definitions: sample
            .package
            .items()
            .into_iter()
            .map(|item| item.key)
            .collect(),
        memory: Default::default(),
    };
    let received = store
        .accept_world_set_v3(
            id(114),
            &sample,
            all,
            (true, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(received.items[0].id, original.world_id);
    assert_eq!(received.items[1].id, original.place_id);
    assert_eq!(store.world_set_sources().await.unwrap(), catalog);
}
#[tokio::test]
async fn world_set_v3_second_world_failure_rolls_back_without_touching_existing_data() {
    let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let original = root.path().join("selected.zip");
    let bytes = v3::encode(&fixture()).unwrap();
    std::fs::write(&original, &bytes).unwrap();

    let store = Generation2Store::open(root.path()).await.unwrap();
    stopped(&store).await;
    let mut existing = fixture();
    existing.id = key(800);
    let existing = checked(&existing);
    let existing_receipt = store
        .accept_world_set_v3(
            id(801),
            &existing,
            selection(&[2, 4, 7], &[7]),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let original_roster = store.world_set_sources().await.unwrap();
    let before = persisted_bundle(&store).await;
    let pool = &store.resources().pool;
    sqlx::raw_sql(
        "CREATE TRIGGER test_reject_second_world BEFORE INSERT ON worlds
        WHEN NEW.data->>'markdown'='WORLD-3'
        BEGIN SELECT RAISE(ABORT, 'SyntheticSecondWorldFailure'); END;",
    )
    .execute(pool)
    .await
    .unwrap();

    let package = v3::decode(&std::fs::read(&original).unwrap()).unwrap();
    let mut attempts = 0;
    let error = store
        .accept_world_set_v3(
            id(802),
            &package,
            selection(&[2, 3, 4, 5, 7], &[7]),
            (false, false),
            || {
                attempts += 1;
                id(810 + attempts)
            },
            || Ok(()),
        )
        .await
        .unwrap_err();
    assert_eq!(error, Error::Storage);
    assert_eq!(attempts, 2);
    assert_eq!(store.world_set_sources().await.unwrap(), original_roster);
    assert_eq!(persisted_bundle(&store).await, before);
    assert_eq!(
        store.world_set_v3_operation(id(801)).await.unwrap(),
        Some(existing_receipt)
    );
    assert_eq!(store.world_set_v3_operation(id(802)).await.unwrap(), None);
    assert_eq!(std::fs::read(original).unwrap(), bytes);
}

async fn persisted_bundle(store: &Generation2Store) -> String {
    sqlx::query_scalar(
        "SELECT json_object(
          'worlds',(SELECT json_group_array(json(data)) FROM (SELECT data FROM worlds ORDER BY id)),
          'places',(SELECT json_group_array(json(data)) FROM (SELECT data FROM places ORDER BY id)),
          'residents',(SELECT json_group_array(json(data)) FROM (SELECT data FROM agents ORDER BY id)),
          'memory',(SELECT json_group_array(json_array(agent_id,memory_snapshot))
                    FROM (SELECT agent_id,memory_snapshot FROM resident_remembered_transfers ORDER BY agent_id)),
          'commands',(SELECT json_group_array(json_array(id,operation,request,receipt))
                      FROM (SELECT id,operation,request,receipt FROM resource_commands ORDER BY id)))",
    ).fetch_one(&store.resources().pool).await.unwrap()
}

#[cfg(windows)]
fn interruption_selection() -> Selection {
    selection(&[2, 3, 4, 5, 7], &[7])
}

#[cfg(windows)]
#[tokio::test]
#[ignore = "isolated child invoked by the v3 interruption test"]
async fn interrupted_world_set_v3_child() {
    use super::tests::interruption::{parameters, reach_stop};
    use std::sync::atomic::AtomicUsize;

    let (directory, phase) = parameters();
    let bytes = std::fs::read(directory.join("original.zip")).unwrap();
    let checked = v3::decode(&bytes).unwrap();
    let store = Generation2Store::open(&directory.join("database"))
        .await
        .unwrap();
    let checks = AtomicUsize::new(0);
    store
        .accept_world_set_v3(
            id(820),
            &checked,
            interruption_selection(),
            (false, false),
            Uuid::new_v4,
            || {
                if checks.fetch_add(1, Ordering::Relaxed) == 1 && phase == "before-commit" {
                    reach_stop(&directory);
                }
                Ok(())
            },
        )
        .await
        .unwrap();
    assert_eq!(phase, "after-commit");
    reach_stop(&directory);
}

#[cfg(windows)]
#[tokio::test]
async fn world_set_v3_interruptions_recover_durable_results_without_recreating_them() {
    use super::tests::interruption::stop_child;

    for phase in ["before-commit", "after-commit"] {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("original.zip");
        let bytes = v3::encode(&fixture()).unwrap();
        std::fs::write(&original, &bytes).unwrap();
        let db = directory.path().join("database");
        let store = Generation2Store::open(&db).await.unwrap();
        stopped(&store).await;
        let before = persisted_bundle(&store).await;
        store.close().await;
        stop_child(
            directory.path(),
            phase,
            "world_set::v3_tests::interrupted_world_set_v3_child",
        );

        let store = Arc::new(Generation2Store::open(&db).await.unwrap());
        let driver = ResourceDriver::new(store.clone(), FakeClock::default(), NoDraw)
            .await
            .unwrap();
        let files = WorldSetFiles::new(driver.clone());
        let recovered = files.accept(id(820)).await;
        match phase {
            "before-commit" => {
                assert!(matches!(recovered, Err(FileError::Expired)));
                assert_eq!(persisted_bundle(&store).await, before);
            }
            "after-commit" => {
                assert_eq!(recovered.as_ref().unwrap().items.len(), 5);
                assert_eq!(store.world_set_sources().await.unwrap().len(), 5);
            }
            _ => unreachable!(),
        }
        let preview = files
            .preview_import(driver.operation_context(), choose(original.clone()))
            .await
            .unwrap()
            .unwrap();
        let review = files
            .review(preview.id, interruption_selection(), false, false)
            .await
            .unwrap();
        let received = files.accept(review.id).await.unwrap();
        if let Ok(recovered) = recovered {
            assert_eq!(received, recovered);
        }
        assert_eq!(store.world_set_sources().await.unwrap().len(), 5);

        let preview = files
            .preview_import(driver.operation_context(), choose(original.clone()))
            .await
            .unwrap()
            .unwrap();
        let review = files
            .review(preview.id, interruption_selection(), true, false)
            .await
            .unwrap();
        let copy = files.accept(review.id).await.unwrap();
        assert_eq!(copy.items.len(), received.items.len());
        assert!(copy
            .items
            .iter()
            .zip(&received.items)
            .all(|(a, b)| a.key == b.key && a.id != b.id));
        assert_eq!(store.world_set_sources().await.unwrap().len(), 10);
        assert_eq!(std::fs::read(original).unwrap(), bytes);
    }
}

#[tokio::test]
async fn world_set_v3_joint_place_world_and_resident_deletions_keep_receipts_and_memory_boundaries()
{
    use crate::{
        generation2::{MembershipChange, ResidentDeletionTarget},
        resident_transfer::DestinationGuard,
    };
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    let driver = ResourceDriver::new(store.clone(), FakeClock::default(), NoDraw)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let archive = checked(&fixture());
    let chosen = selection(&[2, 3, 4, 5, 6, 7, 8], &[7]);
    let received = store
        .accept_world_set_v3(
            id(130),
            &archive,
            chosen.clone(),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let get = |n| {
        received
            .items
            .iter()
            .find(|item| item.key == key(n))
            .unwrap()
            .id
            .clone()
    };
    let guard = |world, place| DestinationGuard {
        world_id: get(world),
        world_revision: 1,
        place_id: get(place),
        place_revision: 1,
    };
    driver
        .select_observation_scope(&guard(2, 4), &driver.operation_context())
        .await
        .unwrap();
    driver
        .change_resident_membership(
            id(131),
            &get(7),
            1,
            &MembershipChange::World {
                world_id: get(3),
                world_revision: 1,
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    driver
        .change_resident_membership(
            id(132),
            &get(7),
            2,
            &MembershipChange::Place {
                destination: guard(3, 5),
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    store.delete_place(&guard(3, 5), || Ok(())).await.unwrap();
    let before = store
        .world_set_v3_operation(id(130))
        .await
        .unwrap()
        .unwrap();
    assert!(
        before
            .items
            .iter()
            .find(|item| item.key == key(5))
            .unwrap()
            .deleted
    );
    store.delete_world(&get(3), 1, || Ok(())).await.unwrap();
    assert_eq!(store.catalog().await.unwrap().world.unwrap().id, get(2));
    let owner: (Option<String>, bool, i64, i64) = sqlx::query_as(
        "SELECT a.world_id, EXISTS(SELECT 1 FROM resident_placements p WHERE p.agent_id=a.id),
                c.high_water, m.revision FROM agents a JOIN resident_memory_cursors c ON c.agent_id=a.id
         JOIN memberships m ON m.agent_id=a.id WHERE a.id=?",
    ).bind(get(7)).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!((owner.0, owner.1, owner.2), (None, false, 3));
    let current_revision: i64 = sqlx::query_scalar("SELECT revision FROM agents WHERE id=?")
        .bind(get(7))
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let target: ResidentDeletionTarget = serde_json::from_value(json!({
        "id": get(7), "revision": current_revision, "worldId": null, "placeId": null,
        "present": false, "membershipRevision": owner.3
    }))
    .unwrap();
    driver
        .delete_resident_scoped(id(133), &target, &driver.operation_context())
        .await
        .unwrap();
    let replay = store
        .accept_world_set_v3(
            id(134),
            &archive,
            chosen.clone(),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let deleted: Vec<_> = replay
        .items
        .iter()
        .filter(|i| i.deleted)
        .map(|i| (i.key.clone(), i.name.clone()))
        .collect();
    assert_eq!(
        deleted,
        vec![
            (key(3), None),
            (key(5), None),
            (key(6), None),
            (key(7), None)
        ]
    );
    let roster = store.world_set_sources().await.unwrap();
    assert_eq!(
        roster
            .iter()
            .filter(|source| source.item.kind == v3::Kind::Resident)
            .count(),
        1
    );
    assert!(!roster.iter().any(|source| source.item.has_memory));
    let copy = store
        .accept_world_set_v3(
            id(135),
            &archive,
            chosen,
            (false, true),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(copy
        .items
        .iter()
        .zip(&received.items)
        .all(|(copy, old)| !copy.deleted && old.id != copy.id));
    let balance_changes: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_account_versions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(balance_changes, 0);
}

#[tokio::test]
async fn world_set_v3_legacy_resident_zip_rejects_without_acceptance() {
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    let driver = ResourceDriver::new(store.clone(), FakeClock::default(), NoDraw)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let native = WorldSetFiles::new(driver.clone());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("renamed.mederium-world-set.zip");
    let before = persisted_bundle(&store).await;

    for (version, scope, code) in [
        (1, "definition", "LegacyResidentZip"),
        (2, "memory", "LegacyResidentZip"),
        (3, "memory-with-initial-memory", "LegacyResidentZip"),
        (3, "memory-with-world-set-assessment", "LegacyResidentZip"),
        (1, "memory", "UnsupportedResidentFile"),
        (99, "definition", "UnsupportedResidentFile"),
        (3, "unexpected", "UnsupportedResidentFile"),
    ] {
        let header = serde_json::to_vec(&json!({
            "format": "mederium-resident",
            "formatVersion": version,
            "scope": scope,
        }))
        .unwrap();
        // Only the manifest is relevant to an advisory. No payload may be accepted.
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(
            MANIFEST,
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .unwrap();
        zip.write_all(&header).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        std::fs::write(&path, &bytes).unwrap();
        assert!(
            matches!(
                native
                    .preview_import(driver.operation_context(), choose(path.clone()))
                    .await,
                Err(FileError::Format(actual)) if actual == code
            ),
            "version {version}, scope {scope}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    std::fs::write(&path, b"corrupted ZIP").unwrap();
    assert!(matches!(
        native
            .preview_import(driver.operation_context(), choose(path.clone()))
            .await,
        Err(FileError::Domain(Error::InvalidInput))
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"corrupted ZIP");
    std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(FILE_LIMIT as u64 + 1)
        .unwrap();
    assert!(matches!(
        native
            .preview_import(driver.operation_context(), choose(path.clone()))
            .await,
        Err(FileError::TooLarge)
    ));
    assert_eq!(
        std::fs::metadata(&path).unwrap().len(),
        FILE_LIMIT as u64 + 1
    );
    assert!(native
        .preview_import(driver.operation_context(), async { Ok(None) })
        .await
        .unwrap()
        .is_none());
    assert_eq!(persisted_bundle(&store).await, before);
}

#[tokio::test]
async fn world_set_v3_resident_only_definition_round_trip() {
    world_set_v3_resident_only_round_trip(false).await;
}

#[tokio::test]
async fn world_set_v3_resident_only_selected_memory_round_trip() {
    world_set_v3_resident_only_round_trip(true).await;
}

async fn world_set_v3_resident_only_round_trip(include_memory: bool) {
    let mut seeded = fixture();
    seeded.residents[0].0.name = "合成の移送対象".into();
    seeded.residents[1].0.name = "合成の対象外".into();
    let original_memory =
        serde_json::to_value(&seeded.residents[0].2.as_ref().unwrap().experience).unwrap();

    let source = Arc::new(Generation2Store::memory().await.unwrap());
    stopped(&source).await;
    let seeded_receipt = source
        .accept_world_set_v3(
            id(973),
            &checked(&seeded),
            selection(&[2, 3, 4, 5, 6, 7, 8], &[7, 8]),
            (false, false),
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let source_resident = seeded_receipt
        .items
        .iter()
        .find(|item| item.key == key(7))
        .unwrap();
    let source_driver = ResourceDriver::new(source.clone(), FakeClock::default(), NoDraw)
        .await
        .unwrap();
    source_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let source_files = WorldSetFiles::new(source_driver.clone());
    let roster = source_files
        .preview_export(source_driver.operation_context())
        .await
        .unwrap();
    let public_roster = serde_json::to_value(&roster).unwrap();
    let entries = public_roster["items"].as_array().unwrap();
    assert_eq!(entries.len(), 7);
    assert_eq!(
        entries
            .iter()
            .filter(|entry| entry["hasMemory"] == true)
            .count(),
        2
    );
    let selected = entries
        .iter()
        .find(|entry| entry["name"] == "合成の移送対象")
        .unwrap()["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let change = |key: String| Selection {
        definitions: [key.clone()].into(),
        memory: if include_memory {
            [key].into()
        } else {
            Default::default()
        },
    };
    let review = source_files
        .review(roster.id, change(selected), false, true)
        .await
        .unwrap();
    assert!(!serde_json::to_string(&review).unwrap().contains("PRIVATE-"));
    let file = if include_memory {
        "selected-memory.zip"
    } else {
        "definition-only.zip"
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(file);
    assert!(!path.exists());
    assert!(source_files
        .export(review.id, choose(path.clone()))
        .await
        .unwrap());

    let bytes = std::fs::read(&path).unwrap();
    let archive = v3::decode(&bytes).unwrap();
    assert!(archive.package.worlds.is_empty() && archive.package.places.is_empty());
    assert_eq!(archive.package.residents.len(), 1);
    let (entry, body, carried) = &archive.package.residents[0];
    assert_eq!(entry.name, "合成の移送対象");
    assert_eq!(body.soul, "SOUL-7");
    assert_eq!(
        carried
            .as_ref()
            .map(|memory| serde_json::to_value(&memory.experience).unwrap()),
        include_memory.then_some(original_memory),
    );
    assert!(!bytes.windows(b"SOUL-8".len()).any(|part| part == b"SOUL-8"));
    assert!(!bytes
        .windows(b"PRIVATE-8".len())
        .any(|part| part == b"PRIVATE-8"));

    let destination = Arc::new(Generation2Store::memory().await.unwrap());
    let dest_driver = ResourceDriver::new(destination.clone(), FakeClock::default(), NoDraw)
        .await
        .unwrap();
    dest_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let dest_files = WorldSetFiles::new(dest_driver.clone());
    let preview = dest_files
        .preview_import(dest_driver.operation_context(), choose(path.clone()))
        .await
        .unwrap()
        .unwrap();
    let public_preview = serde_json::to_value(&preview).unwrap();
    assert_eq!(public_preview["version"], 3);
    assert_eq!(public_preview["items"].as_array().unwrap().len(), 1);
    assert_eq!(public_preview["items"][0]["hasMemory"], include_memory);
    assert!(!public_preview.to_string().contains("PRIVATE-"));
    assert!(!public_preview.to_string().contains(file));
    assert!(destination.world_set_sources().await.unwrap().is_empty());
    let review = dest_files
        .review(preview.id, change(entry.key.clone()), false, false)
        .await
        .unwrap();
    assert!(!serde_json::to_string(&review).unwrap().contains("PRIVATE-"));
    let received = dest_files.accept(review.id).await.unwrap();
    assert_eq!(received.items.len(), 1);
    let resident = &received.items[0];
    assert_ne!(resident.id, source_resident.id);
    assert_eq!(resident.kind, v3::Kind::Resident);
    assert!(resident.world_id.is_none());
    let state: (i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM worlds),
                (SELECT count(*) FROM places),
                (SELECT count(*) FROM agents WHERE world_id IS NULL),
                (SELECT count(*) FROM resident_placements),
                (SELECT count(*) FROM memberships WHERE present=1),
                (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM resource_account_versions),
                (SELECT count(*) FROM resource_dispatch_claims)",
    )
    .fetch_one(&destination.resources().pool)
    .await
    .unwrap();
    assert_eq!(state, (0, 0, 1, 0, 0, 0, 0, 0));
    let roster = destination.world_set_sources().await.unwrap();
    assert_eq!(roster.len(), 1);
    assert_eq!(roster[0].item.has_memory, include_memory);
    let recaptured = destination
        .capture_world_set_v3(id(974), &roster, &change(roster[0].item.key.clone()))
        .await
        .unwrap();
    let reexported = checked(&recaptured);
    assert!(reexported.package.worlds.is_empty() && reexported.package.places.is_empty());
    assert_eq!(reexported.package.residents.len(), 1);
    let (imported_entry, imported_body, imported_memory) = &reexported.package.residents[0];
    assert_eq!(imported_entry.name, entry.name);
    assert_eq!(imported_body.soul, body.soul);
    assert_eq!(
        imported_memory
            .as_ref()
            .map(|memory| serde_json::to_value(&memory.experience).unwrap()),
        carried
            .as_ref()
            .map(|memory| serde_json::to_value(&memory.experience).unwrap()),
    );
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}
