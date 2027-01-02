use super::{
    legacy_native::{FileError, WorldSetFiles, PREVIEW_TTL_MS},
    tests::{fixture, fixture_id},
    *,
};
use crate::{
    catalog::{PlaceDto, WorldDto},
    generation2::{world_set_storage::Scope, Generation2Store},
    resident_portability::{self, Definition, DefinitionOrigin},
    resident_transfer::DestinationGuard,
    resource_driver::ResourceDriver,
};
use mederium_engine::{Clock, RandomSource};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

#[derive(Clone, Default)]
struct FakeClock(Arc<AtomicU64>);

impl Clock for FakeClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1 + i64::try_from(self.monotonic_millis() / 1_000).unwrap())
    }
}

struct NoDraw;

impl RandomSource for NoDraw {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("a stopped world must never draw for inference")
    }
}

type Driver = ResourceDriver<FakeClock, NoDraw>;

async fn driver(store: Arc<Generation2Store>, clock: FakeClock) -> Arc<Driver> {
    ResourceDriver::new(store, clock, NoDraw).await.unwrap()
}

fn destination(scope: &Scope) -> DestinationGuard {
    DestinationGuard {
        world_id: scope.world_id.clone(),
        world_revision: scope.world_revision,
        place_id: scope.place_id.clone(),
        place_revision: scope.place_revision,
    }
}

async fn existing_world(store: &Generation2Store, id: u128) -> Scope {
    let world_id = fixture_id(id).to_string();
    let place_id = fixture_id(id + 1).to_string();
    store
        .create_observation_world(
            WorldDto {
                id: world_id.clone(),
                name: "既存の合成世界".into(),
                markdown: format!("existing-world-{id}"),
                interval_seconds: 5,
                revision: 0,
            },
            PlaceDto {
                id: place_id.clone(),
                world_id: world_id.clone(),
                name: "既存の場".into(),
                markdown: format!("existing-place-{id}"),
                revision: 0,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    Scope {
        world_id,
        world_revision: 1,
        place_id,
        place_revision: 1,
    }
}

async fn existing_state(store: &Generation2Store, a: &Scope, b: &Scope) -> String {
    sqlx::query_scalar(
        "SELECT json_object(
            'worlds',(SELECT json_group_array(json_array(id,revision,data))
                      FROM (SELECT * FROM worlds WHERE id IN (?1,?2) ORDER BY id)),
            'places',(SELECT json_group_array(json_array(id,revision,data))
                      FROM (SELECT * FROM places WHERE world_id IN (?1,?2) ORDER BY id)),
            'agents',(SELECT json_group_array(json_array(id,revision,data,model_profile_id))
                      FROM (SELECT * FROM agents WHERE world_id IN (?1,?2) ORDER BY id)),
            'placements',(SELECT json_group_array(json_array(p.agent_id,p.place_id))
                          FROM (SELECT * FROM resident_placements ORDER BY agent_id) p
                          JOIN agents a ON a.id=p.agent_id WHERE a.world_id IN (?1,?2)),
            'memberships',(SELECT json_group_array(json_array(m.agent_id,m.present,m.revision))
                           FROM (SELECT * FROM memberships ORDER BY agent_id) m
                           JOIN agents a ON a.id=m.agent_id WHERE a.world_id IN (?1,?2)),
            'selected',(SELECT json_group_array(json_array(world_id,place_id))
                         FROM (SELECT * FROM world_selected_places WHERE world_id IN (?1,?2) ORDER BY world_id)),
            'current',(SELECT id FROM worlds WHERE singleton=1),
            'checkpoint',(SELECT json_array(lifecycle,run_intent,opened_once) FROM checkpoint WHERE singleton=1),
            'settings',(SELECT json_group_array(json_array(world_id,mode,capacity,revision,current_period))
                        FROM (SELECT * FROM world_token_settings WHERE world_id IN (?1,?2) ORDER BY world_id)),
            'periods',(SELECT json_group_array(json_array(id,world_id,consumed,held,revision))
                       FROM (SELECT * FROM world_token_periods WHERE world_id IN (?1,?2) ORDER BY id)),
            'accounts',(SELECT count(*) FROM resource_account_versions),
            'sends',(SELECT count(*) FROM resource_dispatch_claims))"
    ).bind(&a.world_id).bind(&b.world_id).fetch_one(&store.resources().pool).await.unwrap()
}

async fn count_receipts(store: &Generation2Store) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM world_set_receipts")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap()
}

fn select(
    path: &Path,
) -> impl std::future::Future<Output = Result<Option<std::path::PathBuf>, Error>> {
    std::future::ready(Ok(Some(path.to_path_buf())))
}

fn budget() -> crate::resource_player::PlayerWorldConfiguration {
    crate::resource_player::PlayerWorldConfiguration {
        mode: "Capped".into(),
        limit: Some("40000".into()),
        cycle: "Manual".into(),
        timezone: "UTC".into(),
        alert_enabled: false,
        alert_threshold: 80,
    }
}

#[tokio::test]
async fn bundled_samples_use_the_stopped_definition_import_and_keep_the_current_world() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let native_driver = driver(store.clone(), FakeClock::default()).await;
    let native = WorldSetFiles::new(native_driver.clone());
    let context = || native_driver.operation_context();
    assert!(matches!(
        native.preview_sample(None, context(), "../WORLD.txt").await,
        Err(FileError::Domain(Error::InvalidInput))
    ));

    let rain = native
        .preview_sample(None, context(), "rain-window")
        .await
        .unwrap();
    let rain_operation = rain.id;
    assert_eq!(count_receipts(&store).await, 0);
    let rain = native.accept(rain.id, false, None).await.unwrap();
    assert!(store.catalog().await.unwrap().world.is_none());
    let scope = Scope {
        world_id: rain.world_id.clone(),
        world_revision: 1,
        place_id: rain.place_id.clone(),
        place_revision: 1,
    };
    native_driver
        .select_observation_scope(&destination(&scope), &context())
        .await
        .unwrap();
    let before = existing_state(&store, &scope, &scope).await;

    let cancelled = native
        .preview_sample(Some(scope.clone()), context(), "lantern-slope")
        .await
        .unwrap();
    native.cancel(cancelled.id).await;
    assert!(matches!(
        native.accept(cancelled.id, false, None).await,
        Err(FileError::Expired)
    ));
    let lantern = native
        .preview_sample(Some(scope.clone()), context(), "lantern-slope")
        .await
        .unwrap();
    let added = native.accept(lantern.id, false, None).await.unwrap();
    assert_ne!(added.world_id, rain.world_id);
    assert_eq!(native.accept(lantern.id, false, None).await.unwrap(), added);

    let repeat = native
        .preview_sample(Some(scope.clone()), context(), "rain-window")
        .await
        .unwrap();
    let dto = serde_json::to_value(&repeat).unwrap();
    assert_eq!(dto["existing"]["worldId"], rain.world_id);
    assert_eq!(dto["sameName"], true);
    assert!(matches!(
        native.accept(repeat.id, false, None).await,
        Err(FileError::Domain(Error::Conflict))
    ));
    let repeat = native
        .preview_sample(Some(scope.clone()), context(), "rain-window")
        .await
        .unwrap();
    let copy = native
        .accept(repeat.id, true, Some("雨の日の別室"))
        .await
        .unwrap();
    assert_ne!(copy.world_id, rain.world_id);
    assert_eq!(count_receipts(&store).await, 3);
    assert_eq!(before, existing_state(&store, &scope, &scope).await);

    let wire = Arc::new(CountedWire::default());
    stopped_tick(&native_driver, &wire).await;
    drop(native);
    drop(native_driver);
    drop(store);

    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let pool = &store.resources().pool;
    for (receipt, first, second) in [
        (
            &rain,
            ("窓辺の談話室", ["スズ", "ナギ"]),
            ("共同台所", "ツムギ"),
        ),
        (
            &added,
            ("灯籠小屋", ["コハク", "アリ"]),
            ("霧の石段", "トワ"),
        ),
        (
            &copy,
            ("窓辺の談話室", ["スズ", "ナギ"]),
            ("共同台所", "ツムギ"),
        ),
    ] {
        let placements: Vec<(String, String, bool)> = sqlx::query_as(
            "SELECT p.data->>'name',a.data->>'name',p.id=s.place_id
             FROM agents a JOIN resident_placements r ON r.agent_id=a.id
             JOIN places p ON p.id=r.place_id AND p.world_id=a.world_id
             JOIN world_selected_places s ON s.world_id=p.world_id
             WHERE a.world_id=?",
        )
        .bind(&receipt.world_id)
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(placements.len(), 3);
        for (place, resident, initial) in [
            (first.0, first.1[0], true),
            (first.0, first.1[1], true),
            (second.0, second.1, false),
        ] {
            assert!(placements.contains(&(place.into(), resident.into(), initial)));
        }
    }
    let budget_count: i64 = sqlx::query_scalar("SELECT count(*) FROM world_token_settings")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(budget_count, 0);
    assert_empty_destination(&store).await;
    let reopened_driver = driver(store.clone(), FakeClock::default()).await;
    stopped_tick(&reopened_driver, &wire).await;

    let native = WorldSetFiles::new(reopened_driver.clone());
    // Each file service keeps a single preview. Exercise the two stale paths independently.
    let exporter = WorldSetFiles::new(reopened_driver.clone());
    let context = || reopened_driver.operation_context();
    let recorded = directory
        .path()
        .join("before-delete.mederium-world-set.zip");
    let export = exporter
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    exporter
        .export(export.id, vec![], select(&recorded))
        .await
        .unwrap();
    let original_file = std::fs::read(&recorded).unwrap();
    let export = exporter
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    let import = native
        .preview_sample(Some(scope), context(), "lantern-slope")
        .await
        .unwrap();
    let target = crate::generation2::garden_management::GardenTarget {
        world_id: rain.world_id.clone(),
        place_id: None,
    };
    let detail = store.garden_detail(&target).await.unwrap().unwrap();
    reopened_driver
        .delete_garden_target(&detail.deletion, &context())
        .await
        .unwrap();
    assert!(matches!(
        native.accept(import.id, true, Some("新規の合成世界")).await,
        Err(FileError::Domain(Error::GateClosed))
    ));
    let late = directory.path().join("stale.mederium-world-set.zip");
    assert!(matches!(
        exporter.export(export.id, vec![], select(&late)).await,
        Err(FileError::Domain(Error::GateClosed))
    ));
    assert!(!late.exists());
    assert_eq!(std::fs::read(recorded).unwrap(), original_file);
    let replay = native.accept(rain_operation, false, None).await.unwrap();
    assert!(replay.deleted);
    assert_eq!(replay.world_id, rain.world_id);
    assert_eq!(count_receipts(&store).await, 3);
}

#[test]
fn bundled_sample_definitions_match_the_catalog_order_and_have_no_evaluations_or_icons() {
    for sample_id in ["rain-window", "lantern-slope"] {
        let package = samples::package(sample_id).unwrap().package;
        let metadata = &package.metadata;
        assert_eq!(metadata.places.len(), 2);
        assert_eq!(metadata.residents.len(), 3);
        assert_eq!(metadata.initial_place_key, metadata.places[0].place_key);
        for (place, body) in metadata.places.iter().zip(&package.places) {
            assert!(body.starts_with(&place.name));
        }
        for (resident, body) in metadata.residents.iter().zip(&package.residents) {
            assert!(body.soul.starts_with(&resident.name));
            assert!(body.icon.is_none());
            assert!(!resident.has_icon);
            assert_eq!(resident.initial_profile.stamina, Stamina::Unassessed);
            assert_eq!(resident.initial_profile.memory, MemoryCapacity::Provisional);
        }
    }
}

#[tokio::test]
async fn native_preview_guards_expiry_scope_replacement_and_response_loss() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let a = existing_world(&store, 500).await;
    let mut existing = fixture();
    existing.id = fixture_id(504).to_string();
    let existing = decode(&encode(&existing).unwrap()).unwrap();
    let existing_receipt = store
        .accept_world_set(
            &existing,
            crate::generation2::world_set_storage::Acceptance {
                operation: fixture_id(505),
                scope: Some(&a),
                additional_copy: false,
                name: None,
            },
            Uuid::new_v4,
            || Ok(()),
        )
        .await
        .unwrap();
    let b = Scope {
        world_id: existing_receipt.world_id,
        world_revision: 1,
        place_id: existing_receipt.place_id,
        place_revision: 1,
    };
    let clock = FakeClock::default();
    let native_driver = driver(store.clone(), clock.clone()).await;
    native_driver
        .configure_world(&fixture_id(507).to_string(), &a.world_id, 0, budget())
        .await
        .unwrap();
    let native = WorldSetFiles::new(native_driver.clone());
    let path = directory.path().join("selected.mederium-world-set.zip");
    let protected = directory.path().join("original.mederium-world-set.zip");
    let bytes = encode(&fixture()).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    std::fs::write(&protected, &bytes).unwrap();
    sqlx::query("UPDATE world_token_periods SET consumed=41,revision=revision+1 WHERE world_id=?")
        .bind(&a.world_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let before = existing_state(&store, &a, &b).await;

    let expired = native
        .preview_import(
            Some(a.clone()),
            native_driver.operation_context(),
            select(&path),
        )
        .await
        .unwrap()
        .unwrap();
    clock.0.store(PREVIEW_TTL_MS, Ordering::Relaxed);
    assert!(matches!(
        native.accept(expired.id, false, None).await,
        Err(FileError::Expired)
    ));
    assert_eq!(before, existing_state(&store, &a, &b).await);
    assert_eq!(count_receipts(&store).await, 1);

    let cancelled = native
        .preview_import(
            Some(a.clone()),
            native_driver.operation_context(),
            select(&path),
        )
        .await
        .unwrap()
        .unwrap();
    native.cancel(cancelled.id).await;
    assert!(matches!(
        native.accept(cancelled.id, false, None).await,
        Err(FileError::Expired)
    ));
    assert_eq!(before, existing_state(&store, &a, &b).await);

    let stale = native
        .preview_import(
            Some(a.clone()),
            native_driver.operation_context(),
            select(&path),
        )
        .await
        .unwrap()
        .unwrap();
    native_driver
        .select_observation_scope(&destination(&b), &native_driver.operation_context())
        .await
        .unwrap();
    let after_selection = existing_state(&store, &a, &b).await;
    assert_ne!(before, after_selection);
    assert!(matches!(
        native.accept(stale.id, false, None).await,
        Err(FileError::Domain(Error::GateClosed))
    ));
    assert_eq!(after_selection, existing_state(&store, &a, &b).await);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);

    let preview = native
        .preview_export(b.clone(), native_driver.operation_context())
        .await
        .unwrap();
    let missing_output = directory.path().join("must-not-publish.zip");
    assert!(matches!(
        native
            .export(preview.id, vec![], async {
                native_driver
                    .select_observation_scope(&destination(&a), &native_driver.operation_context())
                    .await?;
                Ok(Some(missing_output.clone()))
            })
            .await,
        Err(FileError::Domain(Error::GateClosed))
    ));
    assert!(!missing_output.exists());
    assert_eq!(before, existing_state(&store, &a, &b).await);

    let resident_path = directory.path().join("resident.mederium-resident.zip");
    let resident = resident_portability::encode_definition(
        &fixture_id(509).to_string(),
        &Definition {
            name: "合成の住人定義".into(),
            soul: "合成".into(),
            icon_png: None,
        },
        &DefinitionOrigin {
            source_store_id: fixture_id(510).to_string(),
            source_world_id: a.world_id.clone(),
            source_place_id: Some(a.place_id.clone()),
            source_resident_id: fixture_id(511).to_string(),
        },
    )
    .unwrap();
    std::fs::write(&resident_path, &*resident).unwrap();
    assert!(matches!(
        native
            .preview_import(
                Some(a.clone()),
                native_driver.operation_context(),
                select(&resident_path)
            )
            .await,
        Err(FileError::Format("WorldSetResidentFile"))
    ));
    assert_eq!(count_receipts(&store).await, 1);

    let verified = native
        .preview_import(
            Some(a.clone()),
            native_driver.operation_context(),
            select(&path),
        )
        .await
        .unwrap()
        .unwrap();
    let mut replacement = fixture();
    replacement.metadata.name = "差し替えた未確認の世界".into();
    let replacement = encode(&replacement).unwrap();
    std::fs::write(&path, &replacement).unwrap();
    assert!(native.accept(verified.id, false, None).await.is_ok());
    let committed = store
        .world_set_operation_receipt(verified.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(committed.world_name.as_deref(), Some("合成世界"));
    assert_eq!(before, existing_state(&store, &a, &b).await);
    assert_eq!(count_receipts(&store).await, 2);
    assert_eq!(std::fs::read(&protected).unwrap(), bytes);
    assert_eq!(std::fs::read(&path).unwrap(), replacement);
    assert_eq!(std::fs::read(&resident_path).unwrap(), *resident);
    drop(native);
    drop(native_driver);
    drop(store);

    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let native_driver = driver(store.clone(), clock).await;
    let native = WorldSetFiles::new(native_driver.clone());
    let replay = native.accept(verified.id, false, None).await.unwrap();
    assert_eq!(replay, committed);
    assert_eq!(count_receipts(&store).await, 2);
    assert_eq!(before, existing_state(&store, &a, &b).await);
    assert_eq!(std::fs::read(&protected).unwrap(), bytes);
}

#[derive(Clone, Default)]
struct SettlementClock(Arc<AtomicU64>);

impl Clock for SettlementClock {
    fn monotonic_millis(&self) -> u64 {
        0
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(1)
    }
}

#[derive(Default)]
struct CountedWire(AtomicU64);

impl crate::transport::RawWire for CountedWire {
    fn respond(
        &self,
        _: crate::transport::ModelEndpoint,
        _: &[u8],
    ) -> Result<(u16, Vec<u8>), crate::transport::TransportFailure> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Err(crate::transport::TransportFailure::Cancelled)
    }
}

struct FakeObservation<'a> {
    store: &'a Arc<Generation2Store>,
    wire: Arc<CountedWire>,
}

impl crate::resource_driver::ResourceCycleBackend for FakeObservation<'_> {
    async fn execute(
        &self,
        clock: &mut crate::resource_ledger::ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: crate::dispatch_permit::SignalPermit,
        flight: crate::resource_driver::ResourceFlight,
        cancel: tokio::sync::watch::Receiver<bool>,
    ) -> Result<crate::resource_turn_runner::ResourceTurnOutcome, Error> {
        use crate::{
            resource_fake_wire_tests::{limits, FixedNetwork},
            resource_gateway::ResourceGateway,
            resource_turn_runner::TurnRetryPolicy,
        };
        let now = || {
            Ok(mederium_domain::budget::ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut gateway =
            ResourceGateway::new(self.store, &FixedNetwork, &FixedNetwork, &now, limits());
        gateway.test_wire = Some(self.wire.clone());
        Box::pin(crate::resource_driver::run_cycle_with_gateway(
            self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
            TurnRetryPolicy::Observation,
        ))
        .await
    }
}

async fn stopped_tick(driver: &Driver, wire: &Arc<CountedWire>) {
    let fake = FakeObservation {
        store: driver.store(),
        wire: wire.clone(),
    };
    let status = driver.status().await;
    assert_eq!(status.lifecycle, "Stopped");
    assert!(!status.run_intent);
    assert!(driver.tick(&fake).await.unwrap().is_none());
    assert_eq!(wire.0.load(Ordering::Relaxed), 0);
}

const NON_PORTABLE_MARKERS: &[&str] = &[
    "SYNTHETIC_MEMORY_ONLY",
    "SYNTHETIC_EXPERIENCE_ONLY",
    "SYNTHETIC_LEDGER_ONLY",
    "https://world-set-source.example.invalid/v1",
    "SYNTHETIC_MODEL_ONLY",
    "OTHER_WORLD",
    "SYNTHETIC_PUBLISHED_SCENE",
    "SYNTHETIC_PENDING_SCENE",
];

async fn populate_nonportable_state(store: &Generation2Store, scope: &Scope) {
    use crate::catalog::{ConnectionDto, ProfileDto};
    let connection = fixture_id(602).to_string();
    let profile = fixture_id(603).to_string();
    store
        .save_connection(ConnectionDto {
            id: connection.clone(),
            name: "合成の接続設定".into(),
            url: NON_PORTABLE_MARKERS[3].into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    store
        .save_profile(ProfileDto {
            id: profile.clone(),
            connection_id: connection,
            model_id: NON_PORTABLE_MARKERS[4].into(),
            context_limit: 4096,
            max_output: 512,
            count_towards_world_budget: true,
            verification: "Manual".into(),
            source: "synthetic".into(),
            confirmed_at: "".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let mut agent = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|value| value.markdown == "合成 SOUL 5")
        .unwrap();
    agent.model_profile_id = Some(profile);
    store.save_agent(agent.clone()).await.unwrap();

    let pool = &store.resources().pool;
    let turn = fixture_id(604).to_string();
    let event = fixture_id(605).to_string();
    let job = fixture_id(606).to_string();
    let memory_source = fixture_id(607).to_string();
    let execution = fixture_id(608).to_string();
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                 VALUES(?,1,json_object('worldId',?,'placeId',?),json_array(?),'silent')",
    )
    .bind(&turn)
    .bind(&scope.world_id)
    .bind(&scope.place_id)
    .bind(&agent.id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload)
                 VALUES(?,?,?,'Self','DecisionRecorded',json_object('marker',?))",
    )
    .bind(&event)
    .bind(&turn)
    .bind(&agent.id)
    .bind(NON_PORTABLE_MARKERS[1])
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent.id)
        .bind(&turn)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&agent.id)
        .bind(&event)
        .execute(&mut *tx)
        .await
        .unwrap();
    let scene = fixture_id(609).to_string();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
         VALUES(?,?,'Place','SceneIntroduced',json_object('text',?))",
    )
    .bind(&scene)
    .bind(&turn)
    .bind(NON_PORTABLE_MARKERS[6])
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&agent.id)
        .bind(&scene)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status)
                 VALUES(?,?,0,1,1,'{}','fixture','Committed')")
        .bind(&job).bind(&agent.id).execute(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash)
                 VALUES(?,?,0,'PreviousSummary',0,?,?)",
    )
    .bind(&memory_source)
    .bind(&job)
    .bind(NON_PORTABLE_MARKERS[0])
    .bind(sha256(NON_PORTABLE_MARKERS[0].as_bytes()))
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO memory_heads(agent_id,revision,summary_source_id,compacted_through) VALUES(?,1,?,1)")
        .bind(&agent.id).bind(&memory_source).execute(&mut *tx).await.unwrap();

    sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,created_ms)
                 SELECT ?1,?1,world_id,current_period,'World',?2,?3,'Decision',revision,json_object('marker',?4),1000
                 FROM world_token_settings WHERE world_id=?5")
        .bind(&execution).bind(&agent.id).bind(&turn).bind(NON_PORTABLE_MARKERS[2]).bind(&scope.world_id)
        .execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,1000)")
        .bind(&execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms,world_usage_before,world_cap_before) VALUES(?,1000,0,40000)")
        .bind(&execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_header_facts VALUES(?,200)")
        .bind(&execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Response')")
        .bind(&execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Known',137,'{}')")
        .bind(&execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'World')")
        .bind(&execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=10 WHERE capacity=120000")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let receipt = store.resources().settle_world(&execution).await.unwrap();
    assert_eq!((receipt.target, receipt.delta), (137, 137));
    let budget = store
        .resources()
        .world(&scope.world_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((budget.consumed, budget.held), (137, 0));
    store
        .accept_resource_change(
            "pending-scene",
            crate::resource_management::ResourceChange::Scene {
                world_id: scope.world_id.clone(),
                place_id: scope.place_id.clone(),
                text: NON_PORTABLE_MARKERS[7].into(),
            },
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
}

fn fixture_definitions() -> Package {
    let mut draft = fixture();
    let second_place = fixture_id(4).to_string();
    draft.metadata.places.push(Place {
        place_key: second_place.clone(),
        name: "広場".into(),
    });
    draft.metadata.initial_place_key = second_place.clone();
    draft.places.push("第二の場所\r\n".into());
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
            icon: (index == 5).then(super::tests::icon),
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
    draft
}

#[tokio::test]
async fn native_review_shares_only_selected_current_memory_and_accepts_it_without_runtime_state() {
    use super::initial_memory_archive as archive;
    use crate::generation2::world_set_storage::ExportRoster;

    let root = tempfile::tempdir().unwrap();
    let seed_file = root.path().join("seed.zip");
    let output = root.path().join("reviewed.zip");
    let fixture = fixture_definitions();
    let text = [
        "[E001] 共有を承認した合成本文\r\n📖",
        "定義だけに選んだ住人の非公開合成本文",
        "選ばなかった住人の非公開合成本文",
    ];
    let bodies = fixture
        .metadata
        .residents
        .iter()
        .zip(text)
        .map(|(resident, body)| (resident.resident_key.clone(), body.to_owned()))
        .collect();
    std::fs::write(&seed_file, archive::encode(&fixture, &bodies).unwrap()).unwrap();
    let source = Arc::new(Generation2Store::memory().await.unwrap());
    let clock = FakeClock::default();
    let source_driver = driver(source.clone(), clock.clone()).await;
    source_driver
        .control(crate::resource_driver::ResourceControl::Stop, false)
        .await
        .unwrap();
    let source_native = WorldSetFiles::new(source_driver.clone());
    let context = || source_driver.operation_context();
    let seed_review = source_native
        .preview_import(None, context(), select(&seed_file))
        .await
        .unwrap()
        .unwrap();
    let described = serde_json::to_string(&seed_review).unwrap();
    assert!(described.contains("\"includesPrivateMemory\":true"));
    assert!(!text.iter().any(|body| described.contains(body)));
    let seed = source_native
        .accept(seed_review.id, false, None)
        .await
        .unwrap();
    let scope = Scope {
        world_id: seed.world_id,
        world_revision: 1,
        place_id: seed.place_id,
        place_revision: 1,
    };
    source_driver
        .select_observation_scope(&destination(&scope), &context())
        .await
        .unwrap();
    let mut agents = source.catalog().await.unwrap().agents;
    agents.sort_by(|a, b| a.id.cmp(&b.id));
    let choice: Vec<_> = fixture
        .residents
        .iter()
        .map(|body| {
            let index = agents
                .iter()
                .position(|agent| agent.markdown == body.soul)
                .unwrap();
            (ExportRoster::resident_key(index), &agents[index].id)
        })
        .collect();
    let definitions = vec![choice[0].0.clone(), choice[1].0.clone()];
    let memory = vec![choice[0].0.clone()];

    let roster = source_native
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    assert!(matches!(
        source_native
            .review_memory_export(roster.id, definitions.clone(), vec![choice[2].0.clone()])
            .await,
        Err(FileError::Domain(Error::InvalidInput))
    ));
    let roster = source_native
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    let review = source_native
        .review_memory_export(roster.id, definitions.clone(), memory.clone())
        .await
        .unwrap();
    let serialized = serde_json::to_string(&review).unwrap();
    assert!(serialized.contains("\"plainZip\":true"));
    assert!(serialized.contains("\"includesPrivateMemory\":true"));
    assert!(!serialized.contains("共有を承認した合成本文"));
    source_native.cancel(review.id).await;
    assert_eq!(
        source_native
            .export_reviewed_memory(review.id, select(&output))
            .await,
        Err(FileError::Expired)
    );
    assert!(!output.exists());

    let roster = source_native
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    let review = source_native
        .review_memory_export(roster.id, definitions.clone(), memory.clone())
        .await
        .unwrap();
    assert_eq!(
        source_native
            .export_reviewed_memory(review.id, async {
                source_native.cancel(review.id).await;
                Ok(Some(output.clone()))
            })
            .await,
        Err(FileError::Domain(Error::GateClosed))
    );
    assert!(!output.exists());

    let roster = source_native
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    let review = source_native
        .review_memory_export(roster.id, definitions.clone(), memory.clone())
        .await
        .unwrap();
    assert_eq!(
        source_native
            .export_reviewed_memory(review.id, async {
                sqlx::query(
                    "INSERT INTO memory_heads(agent_id,revision,compacted_through) VALUES(?,1,0)
                         ON CONFLICT(agent_id) DO UPDATE SET revision=revision+1",
                )
                .bind(choice[0].1)
                .execute(&source.resources().pool)
                .await
                .unwrap();
                Ok(Some(output.clone()))
            })
            .await,
        Err(FileError::Domain(Error::Conflict))
    );
    assert!(!output.exists());
    let roster = source_native
        .preview_export(scope.clone(), context())
        .await
        .unwrap();
    let review = source_native
        .review_memory_export(roster.id, definitions, memory)
        .await
        .unwrap();
    assert!(source_native
        .export_reviewed_memory(review.id, select(&output))
        .await
        .unwrap());
    let bytes = std::fs::read(&output).unwrap();
    let shared = archive::decode(&bytes).unwrap();
    assert_eq!(shared.package().world, fixture.world);
    let mut places = fixture.places.clone();
    places.sort();
    let mut shared_places = shared.package().places.clone();
    shared_places.sort();
    assert_eq!(shared_places, places);
    assert_eq!(shared.package().residents.len(), 2);
    assert_eq!(shared.body(&choice[0].0), Some(text[0]));
    assert_eq!(shared.body(&choice[1].0), None);
    assert_eq!(shared.body(&choice[2].0), None);
    for marker in [
        text[1],
        text[2],
        fixture.residents[2].soul.as_str(),
        choice[2].0.as_str(),
    ] {
        assert!(!bytes
            .windows(marker.len())
            .any(|part| part == marker.as_bytes()));
    }

    let target = Arc::new(Generation2Store::memory().await.unwrap());
    let previous = existing_world(&target, 8800).await;
    let target_driver = driver(target.clone(), clock.clone()).await;
    target_driver
        .control(crate::resource_driver::ResourceControl::Stop, false)
        .await
        .unwrap();
    target_driver
        .select_observation_scope(&destination(&previous), &target_driver.operation_context())
        .await
        .unwrap();
    let prior = existing_state(&target, &previous, &previous).await;
    let target_native = WorldSetFiles::new(target_driver.clone());
    let context = || target_driver.operation_context();
    let expired = target_native
        .preview_import(Some(previous.clone()), context(), select(&output))
        .await
        .unwrap()
        .unwrap();
    clock.0.store(PREVIEW_TTL_MS, Ordering::Relaxed);
    assert_eq!(
        target_native.accept(expired.id, false, None).await,
        Err(FileError::Expired)
    );
    assert_eq!(count_receipts(&target).await, 0);
    let review = target_native
        .preview_import(Some(previous.clone()), context(), select(&output))
        .await
        .unwrap()
        .unwrap();
    assert!(!serde_json::to_string(&review)
        .unwrap()
        .contains("共有を承認した合成本文"));
    let new_world = target_native.accept(review.id, false, None).await.unwrap();
    assert_eq!(
        target_native.accept(review.id, false, None).await.unwrap(),
        new_world
    );
    assert_ne!(new_world.world_id, previous.world_id);
    assert_eq!(existing_state(&target, &previous, &previous).await, prior);
    let owners: Vec<(String, String, Option<String>, bool)> = sqlx::query_as(
        "SELECT a.id,a.data->>'markdown',a.model_profile_id,m.present
         FROM agents a JOIN memberships m ON m.agent_id=a.id WHERE a.world_id=? ORDER BY a.id",
    )
    .bind(&new_world.world_id)
    .fetch_all(&target.resources().pool)
    .await
    .unwrap();
    assert_eq!(owners.len(), 2);
    for (id, soul, model, present) in owners {
        assert!(model.is_none() && !present);
        let received = target
            .read_initial_world_memory(&new_world.world_id, &id)
            .await
            .unwrap();
        if soul == fixture.residents[0].soul {
            assert_eq!(received.unwrap().body().as_bytes(), text[0].as_bytes());
        } else {
            assert_eq!(soul, fixture.residents[1].soul);
            assert!(received.is_none());
        }
    }
    assert_empty_destination(&target).await;
}

// Fixtures have distinct bodies while their names can repeat. Use body identity
// to compare every placement and field independently of randomized local IDs.
fn definitions_by_body(package: &Package) -> serde_json::Value {
    use serde_json::json;
    let meta = &package.metadata;
    let places: BTreeMap<_, _> = meta
        .places
        .iter()
        .zip(&package.places)
        .map(|(place, body)| (place.place_key.as_str(), body.as_str()))
        .collect();
    let place_definitions: BTreeMap<_, _> = meta
        .places
        .iter()
        .zip(&package.places)
        .map(|(place, body)| (body, &place.name))
        .collect();
    let resident_definitions: BTreeMap<_, _> = meta
        .residents
        .iter()
        .zip(&package.residents)
        .map(|(resident, body)| {
            (
                &body.soul,
                json!({
                    "name": resident.name,
                    "place": places[resident.place_key.as_str()],
                    "icon": body.icon.as_deref().map(sha256),
                    "initialProfile": resident.initial_profile
                }),
            )
        })
        .collect();
    json!({
        "name": meta.name, "world": package.world, "interval": meta.interval_seconds,
        "initialPlace": places[meta.initial_place_key.as_str()],
        "places": place_definitions, "residents": resident_definitions,
    })
}

async fn world_ids(store: &Generation2Store, world: &str) -> std::collections::BTreeSet<String> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM worlds WHERE id=?1 UNION ALL SELECT id FROM places WHERE world_id=?1
         UNION ALL SELECT id FROM agents WHERE world_id=?1",
    )
    .bind(world)
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(ids.len(), 6);
    ids.into_iter().collect()
}

async fn seed_package(
    store: &Generation2Store,
    package: &CheckedPackage,
    operation: u128,
) -> Scope {
    let mut next = operation + 10;
    let accepted = store
        .accept_world_set(
            package,
            crate::generation2::world_set_storage::Acceptance {
                operation: fixture_id(operation),
                scope: None,
                additional_copy: false,
                name: None,
            },
            || {
                next += 1;
                fixture_id(next)
            },
            || Ok(()),
        )
        .await
        .unwrap();
    Scope {
        world_id: accepted.world_id,
        world_revision: 1,
        place_id: accepted.place_id,
        place_revision: 1,
    }
}

async fn populate_nonportable_companion(driver: &Driver, store: &Generation2Store, scope: &Scope) {
    let mut profile = store.companion_profile().await.unwrap();
    profile.name = "synthetic-companion-profile".into();
    store.save_companion_profile(profile).await.unwrap();
    let period = driver
        .set_companion_period(&scope.world_id, None, 8000)
        .await
        .unwrap();
    let pool = &store.resources().pool;
    for (mode, number) in [("Chat", 795), ("Diary", 796)] {
        let id = fixture_id(number).to_string();
        let receipt = serde_json::json!({
            "operationId":id,"target":{"worldId":scope.world_id,"placeId":scope.place_id},
            "speaker":"synthetic-companion-profile","savedMs":1000,"question":null,
            "claims":[{"kind":"Inferred","text":"synthetic-companion-diary","sources":[]}],
            "coverage":[],"missingTurns":0,"remainingTurns":0,"version":1
        });
        let saved = sqlx::query(
            "INSERT INTO companion_history(operation_id,world_id,place_id,mode,receipt) VALUES(?,?,?,?,?)",
        )
        .bind(id).bind(&scope.world_id).bind(&scope.place_id).bind(mode).bind(receipt.to_string())
        .execute(pool).await.unwrap();
        if mode == "Diary" {
            let memo = serde_json::json!([{
                "kind":"Inferred","text":"synthetic-companion-memo","sources":[]
            }])
            .to_string();
            sqlx::query("INSERT INTO companion_memos VALUES(?,?,?)")
                .bind(saved.last_insert_rowid())
                .bind(&memo)
                .bind(memo.len() as i64)
                .execute(pool)
                .await
                .unwrap();
        }
    }
    sqlx::query(
        "INSERT INTO companion_executions(id,world_id,place_id,period_id,purpose,connection_id,
            connection_name,profile_id,model,contract_revision,upper,used_ms,coverage)
         VALUES(?,?,?,?,'Chat',?,'synthetic connection',?,'synthetic-companion-approved',1,4096,1000,'[]')",
    )
    .bind(fixture_id(797).to_string()).bind(&scope.world_id).bind(&scope.place_id)
    .bind(&period.period_id).bind(fixture_id(602).to_string()).bind(fixture_id(603).to_string())
    .execute(pool).await.unwrap();
    sqlx::query("UPDATE companion_periods SET held=4096 WHERE id=?")
        .bind(period.period_id)
        .execute(pool)
        .await
        .unwrap();
}

async fn assert_empty_destination(store: &Generation2Store) {
    let pool = &store.resources().pool;
    let facts: String = sqlx::query_scalar(
        "SELECT json_array(
           (SELECT count(*) FROM resource_executions), (SELECT count(*) FROM resource_dispatch_claims),
           (SELECT count(*) FROM resource_account_versions), (SELECT count(*) FROM resource_world_settlement_times),
           (SELECT count(*) FROM simulation_turns), (SELECT count(*) FROM simulation_events),
           (SELECT count(*) FROM experienced_turns), (SELECT count(*) FROM agent_experiences),
           (SELECT count(*) FROM memory_heads), (SELECT count(*) FROM memory_sources),
           (SELECT count(*) FROM connections), (SELECT count(*) FROM model_profiles),
           (SELECT count(*) FROM agents WHERE model_profile_id IS NOT NULL),
           (SELECT count(*) FROM memberships WHERE present<>0),
           (SELECT count(*) FROM companion_periods), (SELECT count(*) FROM companion_executions),
           (SELECT count(*) FROM companion_history), (SELECT count(*) FROM companion_memos),
           (SELECT count(*) FROM companion_reviewed), (SELECT count(*) FROM companion_cancelled),
           (SELECT count(*) FROM companion_stale_contracts), (SELECT count(*) FROM publication_pending),
           (SELECT count(*) FROM observation_bookmarks))")
        .fetch_one(pool).await.unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<i64>>(&facts).unwrap(),
        vec![0; 23]
    );
    assert_eq!(store.companion_profile().await.unwrap().name, "監視文鳥");
}

#[cfg(windows)]
#[tokio::test]
async fn registered_portrait_survives_both_definition_zip_round_trips() {
    use crate::{
        catalog::AgentDto, resident_transfer::PackageCopy, resource_driver::RegistrationRequest,
    };
    use base64::{engine::general_purpose::STANDARD, Engine};

    let source = Arc::new(Generation2Store::memory().await.unwrap());
    let scope = existing_world(&source, 1600).await;
    let source_driver = driver(source.clone(), FakeClock::default()).await;
    let target = Arc::new(Generation2Store::memory().await.unwrap());
    let target_scope = existing_world(&target, 1602).await;
    let target_driver = driver(target.clone(), FakeClock::default()).await;
    for (driver, scope) in [(&source_driver, &scope), (&target_driver, &target_scope)] {
        driver
            .control(crate::resource_driver::ResourceControl::Stop, false)
            .await
            .unwrap();
        driver
            .select_observation_scope(&destination(scope), &driver.operation_context())
            .await
            .unwrap();
    }

    let resident_id = fixture_id(1604).to_string();
    let receipt = source_driver
        .register_resident_scoped(
            RegistrationRequest {
                command_id: fixture_id(1605).to_string(),
                value: AgentDto {
                    id: resident_id.clone(),
                    world_id: scope.world_id.clone(),
                    name: "合成画像の住人".into(),
                    markdown: "画像の対応を確認する合成 SOUL".into(),
                    revision: 0,
                    model_profile_id: None,
                    icon_data_url: Some(format!(
                        "data:image/png;base64,{}",
                        STANDARD.encode(super::tests::icon())
                    )),
                },
                assess_when_ready: false,
                assess_memory_traits: false,
                confirmation: None,
                operation_context: source_driver.operation_context(),
            },
            false,
        )
        .await
        .unwrap();
    assert_eq!(receipt.agent_id, resident_id);
    source_driver
        .change_resident_membership(
            uuid::Uuid::new_v4(),
            &resident_id,
            1,
            &crate::generation2::MembershipChange::Place {
                destination: destination(&scope),
            },
            &source_driver.operation_context(),
        )
        .await
        .unwrap();
    let mut source_residents = source.catalog().await.unwrap().agents;
    assert_eq!(source_residents.len(), 1);
    let saved = source_residents.pop().unwrap();
    assert_eq!(saved.id, resident_id);

    let scratch = tempfile::tempdir().unwrap();
    let resident_zip = scratch.path().join("fixture.mederium-resident.zip");
    let definition = Definition::from_agent(&saved).unwrap();
    let origin = DefinitionOrigin {
        source_store_id: source.definition_file_store_id().await.unwrap(),
        source_world_id: scope.world_id.clone(),
        source_place_id: Some(scope.place_id.clone()),
        source_resident_id: saved.id.clone(),
    };
    let payload = resident_portability::encode_definition(
        &fixture_id(1606).to_string(),
        &definition,
        &origin,
    )
    .unwrap();
    assert!(resident_portability::files::publish(Some(&resident_zip), &payload).unwrap());
    let selected = resident_portability::files::read_selected(
        &resident_zip,
        resident_portability::files::FileKind::Definition,
    )
    .unwrap();
    let definition = resident_portability::decode_definition(&selected)
        .unwrap()
        .into_shared()
        .unwrap();
    let resident_copy = target_driver
        .accept_definition_package(
            fixture_id(1607),
            &definition,
            &destination(&target_scope),
            PackageCopy::Existing,
            &target_driver.operation_context(),
        )
        .await
        .unwrap();
    let mut residents = target.catalog().await.unwrap().agents;
    assert_eq!(residents.len(), 1);
    let resident = residents.pop().unwrap();
    assert_eq!(resident.id, resident_copy.resident_id);
    assert_ne!(resident.id, saved.id);
    assert_eq!(resident.world_id, target_scope.world_id);
    assert_eq!(resident.markdown, saved.markdown);
    assert_eq!(resident.icon_data_url, saved.icon_data_url);

    let world_zip = scratch.path().join("fixture.mederium-world-set.zip");
    let native_source = WorldSetFiles::new(source_driver.clone());
    let preview = native_source
        .preview_export(scope, source_driver.operation_context())
        .await
        .unwrap();
    assert!(native_source
        .export(preview.id, preview.selection_keys(), select(&world_zip))
        .await
        .unwrap());
    let native_target = WorldSetFiles::new(target_driver.clone());
    let preview = native_target
        .preview_import(
            Some(target_scope),
            target_driver.operation_context(),
            select(&world_zip),
        )
        .await
        .unwrap()
        .unwrap();
    let imported = native_target.accept(preview.id, false, None).await.unwrap();
    let destination_scope = Scope {
        world_id: imported.world_id,
        world_revision: 1,
        place_id: imported.place_id,
        place_revision: 1,
    };
    target_driver
        .select_observation_scope(
            &destination(&destination_scope),
            &target_driver.operation_context(),
        )
        .await
        .unwrap();
    let mut residents = target
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .filter(|agent| agent.world_id == destination_scope.world_id);
    let resident = residents.next().unwrap();
    assert!(residents.next().is_none());
    assert_ne!(resident.id, saved.id);
    assert_ne!(resident.id, resident_copy.resident_id);
    assert_eq!(resident.name, saved.name);
    assert_eq!(resident.markdown, saved.markdown);
    assert_eq!(resident.icon_data_url, saved.icon_data_url);

    let png = STANDARD
        .decode(
            resident
                .icon_data_url
                .unwrap()
                .strip_prefix("data:image/png;base64,")
                .unwrap(),
        )
        .unwrap();
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (128, 128));
    assert_eq!(pixels, vec![23; 128 * 128 * 3]);
}

#[tokio::test]
async fn native_world_set_limits_the_chosen_package_not_the_resident_roster() {
    use crate::catalog::AgentDto;

    let root = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
    let mut package = fixture();
    let extra_place = fixture_id(52).to_string();
    package.metadata.places.push(Place {
        place_key: extra_place,
        name: "二つ目の合成場".into(),
    });
    package.places.push("二つ目の合成場の本文".into());
    let package = decode(&encode(&package).unwrap()).unwrap();
    let scope = seed_package(&store, &package, 800).await;
    let driver = driver(store.clone(), FakeClock::default()).await;
    driver
        .select_observation_scope(&destination(&scope), &driver.operation_context())
        .await
        .unwrap();
    for index in 0..RESIDENT_LIMIT {
        store
            .save_agent(AgentDto {
                id: fixture_id(10_000 + index as u128).to_string(),
                world_id: scope.world_id.clone(),
                name: format!("合成住人 {index}"),
                markdown: if index == 0 {
                    "x".repeat(BODY_LIMIT + 1)
                } else {
                    format!("合成の SOUL {index}")
                },
                revision: 0,
                icon_data_url: None,
                model_profile_id: None,
            })
            .await
            .unwrap();
    }

    let native = WorldSetFiles::new(driver.clone());
    let preview = native
        .preview_export(scope.clone(), driver.operation_context())
        .await
        .unwrap();
    let list = serde_json::to_value(&preview).unwrap();
    let keys: Vec<_> = list["places"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|place| place["residents"].as_array().unwrap())
        .map(|resident| resident["selectionKey"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(keys.len(), RESIDENT_LIMIT + 1);
    let oversized = list["places"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|place| place["residents"].as_array().unwrap())
        .find(|resident| resident["name"] == "合成住人 0")
        .unwrap()["selectionKey"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        native
            .export(preview.id, keys, async {
                panic!("the resident limit must be enforced before the save dialog")
            })
            .await,
        Err(FileError::Domain(Error::InvalidInput))
    );

    let preview = native
        .preview_export(scope.clone(), driver.operation_context())
        .await
        .unwrap();
    assert_eq!(
        native
            .export(preview.id, vec![oversized], async {
                panic!("the body limit must be enforced before the save dialog")
            })
            .await,
        Err(FileError::Domain(Error::InvalidInput))
    );

    let preview = native
        .preview_export(scope, driver.operation_context())
        .await
        .unwrap();
    let output = root.path().join("world-and-places.mederium-world-set.zip");
    assert!(native
        .export(preview.id, vec![], select(&output))
        .await
        .unwrap());
    let saved = decode(&std::fs::read(&output).unwrap()).unwrap().package;
    assert_eq!(saved.world, package.package.world);
    assert_eq!(saved.places, package.package.places);
    assert!(saved.metadata.residents.is_empty() && saved.residents.is_empty());
}

#[tokio::test]
async fn native_world_set_exports_only_selected_residents_and_every_place() {
    let source_root = tempfile::tempdir().unwrap();
    let target_root = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(source_root.path()).await.unwrap());
    let fixture = decode(&encode(&fixture_definitions()).unwrap()).unwrap();
    let scope = seed_package(&store, &fixture, 650).await;
    let source_driver = driver(store, FakeClock::default()).await;
    source_driver
        .select_observation_scope(&destination(&scope), &source_driver.operation_context())
        .await
        .unwrap();
    let native = WorldSetFiles::new(source_driver.clone());
    let output = source_root.path().join("selected.mederium-world-set.zip");
    let preview = native
        .preview_export(scope.clone(), source_driver.operation_context())
        .await
        .unwrap();
    let public_preview = serde_json::to_value(&preview).unwrap();
    let full = source_root.path().join("all.mederium-world-set.zip");
    native
        .export(preview.id, preview.selection_keys(), select(&full))
        .await
        .unwrap();
    let all = decode(&std::fs::read(&full).unwrap()).unwrap().package;
    let selected_keys: Vec<_> = public_preview["places"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|place| place["residents"].as_array().unwrap())
        .map(|resident| resident["selectionKey"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(selected_keys.len(), 3);
    let (excluded, excluded_body) = all
        .metadata
        .residents
        .iter()
        .zip(&all.residents)
        .find(|(resident, _)| resident.has_icon)
        .unwrap();
    let chosen: Vec<_> = selected_keys
        .into_iter()
        .filter(|key| *key != excluded.resident_key)
        .collect();
    assert_eq!(chosen.len(), 2);

    for invalid in [
        vec![fixture_id(69).to_string()],
        vec![chosen[0].clone(), chosen[0].clone()],
    ] {
        let preview = native
            .preview_export(scope.clone(), source_driver.operation_context())
            .await
            .unwrap();
        assert_eq!(
            native
                .export(preview.id, invalid, async {
                    panic!("invalid selection must not open the save dialog")
                })
                .await,
            Err(FileError::Domain(Error::InvalidInput))
        );
    }
    assert!(!output.exists());
    let canceled = native
        .preview_export(scope.clone(), source_driver.operation_context())
        .await
        .unwrap();
    assert!(!native
        .export(canceled.id, chosen.clone(), async { Ok(None) })
        .await
        .unwrap());
    assert_eq!(
        native
            .export(canceled.id, chosen.clone(), select(&output))
            .await,
        Err(FileError::Expired)
    );
    let preview = native
        .preview_export(scope.clone(), source_driver.operation_context())
        .await
        .unwrap();
    assert!(native
        .export(preview.id, chosen, select(&output))
        .await
        .unwrap());
    let bytes = std::fs::read(&output).unwrap();
    for marker in [
        excluded.resident_key.as_bytes(),
        excluded_body.soul.as_bytes(),
        excluded_body.icon.as_deref().unwrap(),
    ] {
        assert!(!bytes.windows(marker.len()).any(|part| part == marker));
    }
    let mut expected = definitions_by_body(&all);
    expected["residents"]
        .as_object_mut()
        .unwrap()
        .remove(&excluded_body.soul);
    assert_eq!(
        definitions_by_body(&decode(&bytes).unwrap().package),
        expected
    );

    let target = Arc::new(Generation2Store::open(target_root.path()).await.unwrap());
    let target_driver = driver(target, FakeClock::default()).await;
    let target_native = WorldSetFiles::new(target_driver.clone());
    let import = target_native
        .preview_import(None, target_driver.operation_context(), select(&output))
        .await
        .unwrap()
        .unwrap();
    let receipt = target_native.accept(import.id, false, None).await.unwrap();
    let target_scope = Scope {
        world_id: receipt.world_id,
        place_id: receipt.place_id,
        world_revision: 1,
        place_revision: 1,
    };
    target_driver
        .select_observation_scope(
            &destination(&target_scope),
            &target_driver.operation_context(),
        )
        .await
        .unwrap();
    let added = target_driver
        .store()
        .capture_world_set(&target_scope, fixture_id(680))
        .await
        .unwrap();
    assert_eq!(definitions_by_body(&added.package), expected);

    let preview = native
        .preview_export(scope, source_driver.operation_context())
        .await
        .unwrap();
    let empty = source_root
        .path()
        .join("no-residents.mederium-world-set.zip");
    native
        .export(preview.id, vec![], select(&empty))
        .await
        .unwrap();
    let empty = decode(&std::fs::read(empty).unwrap()).unwrap().package;
    expected["residents"] = serde_json::json!({});
    assert_eq!(definitions_by_body(&empty), expected);
}

#[tokio::test]
async fn native_definition_round_trip_omits_local_state_and_stays_stopped() {
    use crate::{catalog::AgentDto, resource_driver::RegistrationRequest};

    let source_root = tempfile::tempdir().unwrap();
    let target_root = tempfile::tempdir().unwrap();
    let source_settlements = SettlementClock::default();
    let target_settlements = SettlementClock::default();
    let store = Arc::new(
        Generation2Store::open(source_root.path())
            .await
            .unwrap()
            .with_test_settlement_clock(source_settlements.clone()),
    );
    let draft = decode(&encode(&fixture_definitions()).unwrap()).unwrap();
    let expected = definitions_by_body(&draft.package);
    let scope = seed_package(&store, &draft, 700).await;
    let mut other = fixture();
    other.id = fixture_id(720).to_string();
    other.residents[0].soul = NON_PORTABLE_MARKERS[5].into();
    let other = decode(&encode(&other).unwrap()).unwrap();
    seed_package(&store, &other, 730).await;

    let fake = Arc::new(CountedWire::default());
    let source_driver = driver(store.clone(), FakeClock::default()).await;
    source_driver
        .select_observation_scope(&destination(&scope), &source_driver.operation_context())
        .await
        .unwrap();
    source_driver
        .configure_world(&fixture_id(750).to_string(), &scope.world_id, 0, budget())
        .await
        .unwrap();
    populate_nonportable_state(&store, &scope).await;
    populate_nonportable_companion(&source_driver, &store, &scope).await;
    let scene_sequence: i64 = sqlx::query_scalar(
        "SELECT sequence FROM companion_public_events
         WHERE world_id=? AND place_id=? AND event_id=? AND kind='SceneIntroduced'",
    )
    .bind(&scope.world_id)
    .bind(&scope.place_id)
    .bind(fixture_id(609).to_string())
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO observation_bookmarks VALUES(?,?)")
        .bind(scene_sequence)
        .bind(&scope.place_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(source_settlements.0.load(Ordering::Relaxed), 1);
    let source_ids = world_ids(&store, &scope.world_id).await;

    let native_source = WorldSetFiles::new(source_driver.clone());
    let output = source_root.path().join("synthetic.mederium-world-set.zip");
    let preview = native_source
        .preview_export(scope.clone(), source_driver.operation_context())
        .await
        .unwrap();
    stopped_tick(&source_driver, &fake).await;
    assert!(native_source
        .export(preview.id, preview.selection_keys(), select(&output))
        .await
        .unwrap());
    stopped_tick(&source_driver, &fake).await;
    let source_bytes = std::fs::read(&output).unwrap();
    for marker in NON_PORTABLE_MARKERS {
        assert!(
            !source_bytes
                .windows(marker.len())
                .any(|slice| slice == marker.as_bytes()),
            "{marker}"
        );
    }
    let exported = decode(&source_bytes).unwrap();
    assert_eq!(definitions_by_body(&exported.package), expected);
    let saved = sqlx::query_as::<_, (i64, String)>(
        "SELECT event_sequence,place_id FROM observation_bookmarks",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(saved, [(scene_sequence, scope.place_id.clone())]);
    let mut archive = ZipArchive::new(Cursor::new(&source_bytes)).unwrap();
    for index in 0..archive.len() {
        let mut bytes = Vec::new();
        archive
            .by_index(index)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        for marker in [
            "synthetic-companion-profile",
            "synthetic-companion-diary",
            "synthetic-companion-memo",
            "synthetic-companion-approved",
        ] {
            assert!(
                !bytes
                    .windows(marker.len())
                    .any(|window| window == marker.as_bytes()),
                "{marker}"
            );
        }
    }
    assert_eq!(
        store
            .companion_budget(&scope.world_id)
            .await
            .unwrap()
            .unwrap()
            .held,
        4096
    );
    assert_eq!(
        store.companion_usage(&scope.world_id).await.unwrap().len(),
        1
    );
    assert_eq!(source_settlements.0.load(Ordering::Relaxed), 1);
    assert_eq!(
        store
            .resources()
            .world(&scope.world_id)
            .await
            .unwrap()
            .unwrap()
            .consumed,
        137
    );

    let mut alternate = store.catalog().await.unwrap().profiles.remove(0);
    let profile_id = alternate.id.clone();
    let alternate_id = fixture_id(752).to_string();
    alternate.id = alternate_id.clone();
    alternate.model_id = "synthetic-alternate-model".into();
    alternate.revision = 0;
    store.save_profile(alternate).await.unwrap();
    source_driver
        .save_default_resident_model(Some(&profile_id), 0, &source_driver.operation_context())
        .await
        .unwrap();
    let local_facts = || {
        sqlx::query_scalar::<_, String>(
            "SELECT json_object(
               'history',(SELECT json_group_array(payload)
                          FROM (SELECT payload FROM simulation_events ORDER BY id)),
               'memory',(SELECT json_group_array(text)
                         FROM (SELECT text FROM memory_sources ORDER BY id)),
               'usage',(SELECT json_group_array(json_array(execution_id,status,total,evidence))
                        FROM (SELECT execution_id,status,total,evidence
                              FROM resource_usage_facts ORDER BY execution_id)),
               'profiles',(SELECT json_group_array(data)
                           FROM (SELECT data FROM model_profiles ORDER BY id)),
               'executions',(SELECT count(*) FROM resource_executions),
               'bookmarks',(SELECT json_group_array(json_array(event_sequence,place_id))
                            FROM (SELECT event_sequence,place_id FROM observation_bookmarks ORDER BY event_sequence)),
               'default',(SELECT json_array(profile_id,revision) FROM default_resident_model WHERE singleton=1))",
        )
        .fetch_one(&store.resources().pool)
    };
    let source_before = existing_state(&store, &scope, &scope).await;
    let facts_before = local_facts().await.unwrap();
    let bundled = native_source
        .preview_sample(
            Some(scope.clone()),
            source_driver.operation_context(),
            "rain-window",
        )
        .await
        .unwrap();
    let bundled = native_source.accept(bundled.id, false, None).await.unwrap();
    stopped_tick(&source_driver, &fake).await;
    assert_eq!(source_before, existing_state(&store, &scope, &scope).await);
    assert_eq!(facts_before, local_facts().await.unwrap());
    let bundled_model_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM agents WHERE world_id=? AND model_profile_id IS NOT NULL",
    )
    .bind(&bundled.world_id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(bundled_model_count, 0);
    assert!(store
        .resources()
        .world(&bundled.world_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(source_settlements.0.load(Ordering::Relaxed), 1);

    let sample_scope = Scope {
        world_id: bundled.world_id,
        world_revision: 1,
        place_id: bundled.place_id,
        place_revision: 1,
    };
    source_driver
        .select_observation_scope(
            &destination(&sample_scope),
            &source_driver.operation_context(),
        )
        .await
        .unwrap();
    let before_registration = existing_state(&store, &scope, &scope).await;
    let selected_default = store
        .player_settings()
        .await
        .unwrap()
        .default_resident_model_profile_id;
    assert_eq!(selected_default.as_deref(), Some(profile_id.as_str()));
    for (index, profile) in [selected_default.unwrap(), alternate_id]
        .into_iter()
        .enumerate()
    {
        let id = fixture_id(760 + index as u128).to_string();
        let receipt = source_driver
            .register_resident_scoped(
                RegistrationRequest {
                    command_id: fixture_id(762 + index as u128).to_string(),
                    value: AgentDto {
                        id: id.clone(),
                        world_id: sample_scope.world_id.clone(),
                        name: format!("手動登録 {}", index + 1),
                        markdown: "合成 SOUL".into(),
                        revision: 0,
                        model_profile_id: Some(profile.clone()),
                        icon_data_url: None,
                    },
                    assess_when_ready: false,
                    assess_memory_traits: false,
                    confirmation: None,
                    operation_context: source_driver.operation_context(),
                },
                true,
            )
            .await
            .unwrap();
        let receipt = serde_json::to_value(receipt).unwrap();
        assert_eq!(receipt["stamina"], "NotSelected");
        assert_eq!(receipt["memoryTraits"], "NotSelected");
        let saved = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|agent| agent.id == id)
            .unwrap();
        assert_eq!(saved.model_profile_id.as_deref(), Some(profile.as_str()));
    }
    stopped_tick(&source_driver, &fake).await;
    assert_eq!(
        before_registration,
        existing_state(&store, &scope, &scope).await
    );
    assert_eq!(facts_before, local_facts().await.unwrap());
    assert_eq!(source_settlements.0.load(Ordering::Relaxed), 1);

    let target = Arc::new(
        Generation2Store::open(target_root.path())
            .await
            .unwrap()
            .with_test_settlement_clock(target_settlements.clone()),
    );
    let target_driver = driver(target.clone(), FakeClock::default()).await;
    let native_target = WorldSetFiles::new(target_driver.clone());
    let preview = native_target
        .preview_import(None, target_driver.operation_context(), select(&output))
        .await
        .unwrap()
        .unwrap();
    stopped_tick(&target_driver, &fake).await;
    let imported = native_target.accept(preview.id, false, None).await.unwrap();
    stopped_tick(&target_driver, &fake).await;
    assert!(target.catalog().await.unwrap().world.is_none());
    assert!(target
        .resources()
        .world(&imported.world_id)
        .await
        .unwrap()
        .is_none());
    assert_empty_destination(&target).await;
    assert!(source_ids.is_disjoint(&world_ids(&target, &imported.world_id).await));
    // Replay the v67 world-set receipt through the current migrations.
    let (companion_schema, _) = include_str!("../tests/support/rewind_world_retirement.sql")
        .split_once("-- Remove v67 world-set provenance")
        .unwrap();
    let mut v67 = target.resources().pool.begin().await.unwrap();
    sqlx::raw_sql(companion_schema)
        .execute(&mut *v67)
        .await
        .unwrap();
    sqlx::query("DELETE FROM resource_schema WHERE version>67")
        .execute(&mut *v67)
        .await
        .unwrap();
    v67.commit().await.unwrap();
    drop(native_target);
    drop(target_driver);
    drop(target);

    let target = Arc::new(
        Generation2Store::open(target_root.path())
            .await
            .unwrap()
            .with_test_settlement_clock(target_settlements.clone()),
    );
    let schema: i64 = sqlx::query_scalar("SELECT max(version) FROM resource_schema")
        .fetch_one(&target.resources().pool)
        .await
        .unwrap();
    assert_eq!(schema, crate::resource_ledger::SCHEMAS.len() as i64);
    let target_driver = driver(target.clone(), FakeClock::default()).await;
    let native_target = WorldSetFiles::new(target_driver.clone());
    stopped_tick(&target_driver, &fake).await;
    assert_eq!(
        native_target.accept(preview.id, false, None).await.unwrap(),
        imported
    );
    assert!(target.catalog().await.unwrap().world.is_none());
    assert!(target
        .resources()
        .world(&imported.world_id)
        .await
        .unwrap()
        .is_none());
    let scope = Scope {
        world_id: imported.world_id.clone(),
        world_revision: 1,
        place_id: imported.place_id.clone(),
        place_revision: 1,
    };
    target_driver
        .select_observation_scope(&destination(&scope), &target_driver.operation_context())
        .await
        .unwrap();
    stopped_tick(&target_driver, &fake).await;
    assert_empty_destination(&target).await;
    assert!(target
        .resources()
        .world(&imported.world_id)
        .await
        .unwrap()
        .is_none());

    let recaptured = native_target
        .preview_export(scope.clone(), target_driver.operation_context())
        .await
        .unwrap();
    let destination_zip = target_root.path().join("recapture.mederium-world-set.zip");
    assert!(native_target
        .export(
            recaptured.id,
            recaptured.selection_keys(),
            select(&destination_zip)
        )
        .await
        .unwrap());
    assert_eq!(
        definitions_by_body(
            &decode(&std::fs::read(destination_zip).unwrap())
                .unwrap()
                .package
        ),
        expected
    );
    let initial_energy: i64 = sqlx::query_scalar("SELECT raw FROM resident_energy")
        .fetch_one(&target.resources().pool)
        .await
        .unwrap();
    assert_eq!(initial_energy, 120000);

    target_driver
        .configure_world(&fixture_id(751).to_string(), &scope.world_id, 0, budget())
        .await
        .unwrap();
    stopped_tick(&target_driver, &fake).await;
    assert_empty_destination(&target).await;
    let new_budget = target
        .resources()
        .world(&scope.world_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((new_budget.consumed, new_budget.held), (0, 0));
    assert_eq!(target_settlements.0.load(Ordering::Relaxed), 0);
    assert_eq!(fake.0.load(Ordering::Relaxed), 0);
    assert_eq!(std::fs::read(output).unwrap(), source_bytes);

    target
        .delete_world(&scope.world_id, 1, || Ok(()))
        .await
        .unwrap();
    let prior = native_target.accept(preview.id, false, None).await.unwrap();
    assert!(prior.deleted);
    assert_eq!(prior.world_id, imported.world_id);
    assert_eq!(prior.world_name, None);
}
