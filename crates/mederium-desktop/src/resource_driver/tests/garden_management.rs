use super::*;
use crate::{
    catalog::PlaceDto,
    generation2::garden_management::{GardenEdit, GardenTarget, GardenVersions},
    resource_management::ResourceChange,
};
use uuid::Uuid;

type Driver = ResourceDriver<Time, Random>;

async fn garden_fixture() -> (Arc<Driver>, GardenTarget, GardenTarget, ObservationScope) {
    let driver = fixture().await;
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let catalog = driver.store.catalog().await.unwrap();
    let mut world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let scope = ObservationScope::parse(&world.id, &place.id).unwrap();
    let other_place = PlaceDto {
        id: Uuid::new_v4().to_string(),
        revision: 0,
        ..place
    };
    driver.store.save_place(other_place.clone()).await.unwrap();
    world.id = Uuid::new_v4().to_string();
    world.revision = 0;
    driver.store.save_world(world.clone()).await.unwrap();
    (
        driver,
        GardenTarget {
            world_id: world.id,
            place_id: None,
        },
        GardenTarget {
            world_id: other_place.world_id,
            place_id: Some(other_place.id),
        },
        scope,
    )
}

fn world_edit(name: &str) -> GardenEdit {
    GardenEdit::World {
        name: name.into(),
        interval_seconds: 77,
    }
}

fn place_edit() -> GardenEdit {
    GardenEdit::Place {
        name: "別の場".into(),
        markdown: "新しいPLACE".into(),
    }
}

async fn observation_facts(driver: &Driver) -> String {
    sqlx::query_scalar(
        "SELECT json_array(
           (SELECT json_array(lifecycle,run_intent) FROM checkpoint WHERE singleton=1),
           (SELECT json_array(world_id,id) FROM selected_observation_place),
           (SELECT json_group_array(json_array(id,world_id,period_id,reservation_total)) FROM resource_executions),
           (SELECT json_group_array(json_array(id,world_id,consumed,held)) FROM world_token_periods),
           (SELECT json_group_array(json_array(e.world_id,u.execution_id,u.revision,u.status,u.total))
            FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id),
           (SELECT json_group_array(json_array(execution_id,account,usage_revision,target,delta,released))
            FROM resource_account_versions),
           (SELECT json_group_array(execution_id) FROM resource_dispatch_claims),
           (SELECT json_group_array(json_array(id,turn_id,visibility,kind)) FROM simulation_events)
         )",
    ).fetch_one(&driver.store.resources().pool).await.unwrap()
}

#[tokio::test]
async fn garden_management_idle_save_only_applies_its_target_and_keeps_the_review() {
    let (driver, world, place, scope) = garden_fixture().await;
    let before = observation_facts(&driver).await;
    let context = driver.operation_context();
    let initial = driver.store.garden_detail(&world).await.unwrap().unwrap();
    assert_eq!(initial.place_count, 0);
    let original_markdown = initial.world.markdown;
    let versions = initial.versions;
    driver.state.lock().await.route_review = Some(("fixture-review".into(), 7));
    driver
        .store
        .accept_resource_change(
            "unrelated-theme",
            ResourceChange::Theme {
                text: "別の保留操作".into(),
            },
            0,
            0,
        )
        .await
        .unwrap();

    driver
        .edit_garden_definition(
            "change-b",
            &world,
            versions,
            world_edit("管理対象B"),
            &context,
        )
        .await
        .unwrap();
    driver
        .edit_garden_definition(
            "change-b",
            &world,
            versions,
            world_edit("管理対象B"),
            &context,
        )
        .await
        .unwrap();
    assert_eq!(
        driver
            .edit_garden_definition(
                "change-b",
                &world,
                versions,
                world_edit("異なる内容"),
                &context
            )
            .await,
        Err(Error::Conflict),
    );
    assert_eq!(
        driver
            .edit_garden_definition("stale-b", &world, versions, world_edit("古い版"), &context)
            .await,
        Err(Error::Conflict),
    );
    let wrong_parent = GardenTarget {
        world_id: world.world_id.clone(),
        place_id: place.place_id.clone(),
    };
    assert!(driver
        .store
        .garden_detail(&wrong_parent)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        driver
            .edit_garden_definition(
                "wrong-parent",
                &wrong_parent,
                versions,
                place_edit(),
                &context
            )
            .await,
        Err(Error::Conflict),
    );
    let place_versions = driver
        .store
        .garden_detail(&place)
        .await
        .unwrap()
        .unwrap()
        .versions;
    driver
        .edit_garden_definition("change-a2", &place, place_versions, place_edit(), &context)
        .await
        .unwrap();
    let vigor_cmd = Uuid::new_v4().to_string();
    let vigor = driver
        .configure_world_vigor_target(&vigor_cmd, &world.world_id, 0, "Lively", Some(&context))
        .await
        .unwrap();
    assert_eq!(vigor.world_id, world.world_id);
    assert_eq!(vigor.revision, 1);
    assert_eq!(
        driver
            .configure_world_vigor_target(&vigor_cmd, &world.world_id, 0, "Lively", Some(&context))
            .await
            .unwrap(),
        vigor,
    );
    assert_eq!(
        driver
            .store
            .resources()
            .world_vigor(scope.world_id.as_str())
            .await
            .unwrap(),
        mederium_domain::resources::recovery::Vigor::Moderate
    );
    let updated = driver.store.garden_detail(&world).await.unwrap().unwrap();
    assert_eq!(updated.world.name, "管理対象B");
    assert_eq!(updated.world.markdown, original_markdown);
    assert_eq!(updated.world.interval_seconds, 77);
    assert_eq!(updated.versions.applied_revision, 2);
    let unrelated: String =
        sqlx::query_scalar("SELECT status FROM pending_commands WHERE id='unrelated-theme'")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
    assert_eq!(unrelated, "Accepted");
    assert!(driver.operation_context() == context);
    let state = driver.state.lock().await;
    assert_eq!(state.observation_scope.as_ref(), Some(&scope));
    assert_eq!(state.route_review, Some(("fixture-review".into(), 7)));
    drop(state);
    assert_eq!(observation_facts(&driver).await, before);

    driver
        .correct_garden_world(&world.world_id, updated.versions, "訂正した定義", &context)
        .await
        .unwrap();
    assert_eq!(
        driver
            .store
            .garden_detail(&world)
            .await
            .unwrap()
            .unwrap()
            .world
            .markdown,
        "訂正した定義"
    );

    let observed_target = GardenTarget {
        world_id: scope.world_id.as_str().into(),
        place_id: None,
    };
    let versions = driver
        .store
        .garden_detail(&observed_target)
        .await
        .unwrap()
        .unwrap()
        .versions;
    driver
        .edit_garden_definition(
            "selected-name",
            &observed_target,
            versions,
            world_edit("観察中の世界"),
            &context,
        )
        .await
        .unwrap();
    assert_eq!(
        driver.store.catalog().await.unwrap().world.unwrap().name,
        "観察中の世界"
    );
}

#[tokio::test]
async fn garden_management_rolls_back_an_apply_failure_and_refuses_a_missing_target() {
    let (driver, world, place, _) = garden_fixture().await;
    let versions = driver
        .store
        .garden_detail(&place)
        .await
        .unwrap()
        .unwrap()
        .versions;
    let context = driver.operation_context();
    let pool = &driver.store.resources().pool;
    sqlx::query("CREATE TRIGGER reject_fixture_place BEFORE UPDATE ON places BEGIN SELECT RAISE(ABORT,'fixture'); END")
        .execute(pool).await.unwrap();
    assert_eq!(
        driver
            .edit_garden_definition("rolled-back", &place, versions, place_edit(), &context)
            .await,
        Err(Error::Storage),
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM pending_commands WHERE id='rolled-back'"
        )
        .fetch_one(pool)
        .await
        .unwrap(),
        0,
    );
    assert_eq!(
        driver
            .store
            .garden_detail(&place)
            .await
            .unwrap()
            .unwrap()
            .versions
            .applied_revision,
        versions.applied_revision
    );
    sqlx::query("DROP TRIGGER reject_fixture_place")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM places WHERE id=?")
        .bind(place.place_id.as_deref())
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        driver
            .edit_garden_definition("deleted", &place, versions, place_edit(), &context)
            .await,
        Err(Error::Conflict),
    );
    assert_eq!(
        driver
            .edit_garden_definition(
                "create-bypass",
                &world,
                GardenVersions {
                    accepted_revision: 0,
                    applied_revision: 0
                },
                world_edit("登録できない"),
                &context
            )
            .await,
        Err(Error::InvalidInput),
    );
    assert!(driver.request_shutdown());
    assert_eq!(
        driver
            .edit_garden_definition(
                "old-context",
                &world,
                versions,
                world_edit("旧世代"),
                &context
            )
            .await,
        Err(Error::GateClosed),
    );
}

struct GardenTurn {
    entered: Notify,
    finish: Notify,
    store: Arc<Generation2Store>,
}

impl ResourceCycleBackend for GardenTurn {
    async fn execute(
        &self,
        _: &mut ResourceClockSession,
        _: &mut (dyn RandomSource + Send),
        _: SignalPermit,
        _: ResourceFlight,
        _: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let pool = &self.store.resources().pool;
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids)
             SELECT 'garden-fake-turn',1,json_object('worldId',world_id,'placeId',id),'[]'
             FROM selected_observation_place",
        )
        .execute(pool)
        .await
        .unwrap();
        self.entered.notify_one();
        self.finish.notified().await;
        sqlx::query("UPDATE simulation_turns SET outcome='silent' WHERE id='garden-fake-turn'")
            .execute(pool)
            .await
            .unwrap();
        Ok(ResourceTurnOutcome::Completed {
            receipt: crate::generation2::TurnReceipt {
                turn_id: "garden-fake-turn".into(),
                number: 1,
                outcome: "silent".into(),
            },
            failure: None,
        })
    }
}

#[tokio::test]
async fn garden_management_live_turn_keeps_its_scope_until_the_existing_turn_boundary() {
    let (driver, world, place, scope) = garden_fixture().await;
    let signal = Arc::new(PermitSignal::new());
    signal.activate();
    driver.start_fixture(signal.permit()).await.unwrap();
    let backend = Arc::new(GardenTurn {
        entered: Notify::new(),
        finish: Notify::new(),
        store: driver.store.clone(),
    });
    let tick = tokio::spawn({
        let driver = driver.clone();
        let backend = backend.clone();
        async move { driver.tick(backend.as_ref()).await }
    });
    tokio::time::timeout(
        tokio::time::Duration::from_secs(3),
        backend.entered.notified(),
    )
    .await
    .unwrap();
    let context = driver.operation_context();
    let before = observation_facts(&driver).await;
    let generation = driver.status().await.observation_generation;
    let world_versions = driver
        .store
        .garden_detail(&world)
        .await
        .unwrap()
        .unwrap()
        .versions;
    let place_versions = driver
        .store
        .garden_detail(&place)
        .await
        .unwrap()
        .unwrap()
        .versions;
    driver
        .edit_garden_definition(
            "queue-b",
            &world,
            world_versions,
            world_edit("次の境界"),
            &context,
        )
        .await
        .unwrap();
    driver
        .edit_garden_definition("queue-a2", &place, place_versions, place_edit(), &context)
        .await
        .unwrap();
    for target in [&world, &place] {
        let detail = driver.store.garden_detail(target).await.unwrap().unwrap();
        assert!(detail.pending);
        assert_eq!(
            detail.versions.accepted_revision,
            detail.versions.applied_revision + 1
        );
    }
    assert!(driver
        .configure_world_vigor_target(
            &Uuid::new_v4().to_string(),
            &world.world_id,
            0,
            "Lively",
            Some(&context)
        )
        .await
        .is_err());
    assert!(driver
        .correct_garden_world(
            &world.world_id,
            world_versions,
            "処理中は訂正不可",
            &context
        )
        .await
        .is_err());
    assert_eq!(observation_facts(&driver).await, before);
    assert!(driver.operation_context() == context);
    assert_eq!(driver.status().await.observation_generation, generation);
    backend.finish.notify_one();
    tick.await.unwrap().unwrap();
    assert_eq!(
        driver
            .store
            .garden_detail(&world)
            .await
            .unwrap()
            .unwrap()
            .world
            .name,
        "次の境界"
    );
    assert_eq!(
        driver
            .store
            .garden_detail(&place)
            .await
            .unwrap()
            .unwrap()
            .place
            .unwrap()
            .markdown,
        "新しいPLACE"
    );
    assert_eq!(
        driver.state.lock().await.observation_scope.as_ref(),
        Some(&scope)
    );
    assert_eq!(driver.status().await.observation_generation, generation);
    assert!(driver.operation_context() == context);
}

#[tokio::test]
async fn garden_management_pending_edit_survives_restart_without_restarting_observation() {
    let directory = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(directory.path()).await.unwrap();
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let mut other_world = store.catalog().await.unwrap().world.unwrap();
    let observed = other_world.id.clone();
    other_world.id = Uuid::new_v4().to_string();
    other_world.revision = 0;
    store.save_world(other_world.clone()).await.unwrap();
    let driver = ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let target = GardenTarget {
        world_id: other_world.id,
        place_id: None,
    };
    let versions = driver
        .store
        .garden_detail(&target)
        .await
        .unwrap()
        .unwrap()
        .versions;
    let context = driver.operation_context();
    let lease = driver.lease().unwrap();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids)
         SELECT 'garden-interrupted-turn',1,json_object('worldId',world_id,'placeId',id),'[]'
         FROM selected_observation_place",
    )
    .execute(&driver.store.resources().pool)
    .await
    .unwrap();
    driver
        .edit_garden_definition(
            "reopen-b",
            &target,
            versions,
            world_edit("再起動後の設定"),
            &context,
        )
        .await
        .unwrap();
    assert!(
        driver
            .store
            .garden_detail(&target)
            .await
            .unwrap()
            .unwrap()
            .pending
    );
    drop(lease);
    let store = driver.store.clone();
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;

    let reopened = Generation2Store::open(directory.path()).await.unwrap();
    let driver = ResourceDriver::new(Arc::new(reopened), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    assert!(!driver.status().await.run_intent);
    assert!(driver.tick_native().await.unwrap().is_none());
    let detail = driver.store.garden_detail(&target).await.unwrap().unwrap();
    assert!(!detail.pending);
    assert_eq!(detail.world.name, "再起動後の設定");
    assert_eq!(
        driver.store.catalog().await.unwrap().world.unwrap().id,
        observed
    );
    assert_eq!(
        driver
            .edit_garden_definition(
                "old-context",
                &target,
                detail.versions,
                world_edit("旧セッション"),
                &context
            )
            .await,
        Err(Error::GateClosed),
    );
}
