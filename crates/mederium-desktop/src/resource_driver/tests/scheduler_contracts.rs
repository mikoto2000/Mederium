use super::*;
use std::sync::atomic::AtomicUsize;
struct CountingClock(Arc<AtomicUsize>);
impl Clock for CountingClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.fetch_add(1, Ordering::AcqRel);
        0
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1)
    }
}
struct DormantBackend {
    calls: AtomicUsize,
    entered: tokio::sync::Notify,
}
impl ResourceCycleBackend for DormantBackend {
    async fn execute(
        &self,
        _: &mut ResourceClockSession,
        _: &mut (dyn RandomSource + Send),
        _: SignalPermit,
        _: ResourceFlight,
        _: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        self.calls.fetch_add(1, Ordering::AcqRel);
        self.entered.notify_one();
        Ok(ResourceTurnOutcome::Dormant)
    }
}
#[tokio::test]
async fn background_wakes_for_start_and_changed_management_without_dormant_polling() {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let reads = Arc::new(AtomicUsize::new(0));
    let driver = ResourceDriver::new(Arc::new(store), CountingClock(reads.clone()), Random)
        .await
        .unwrap();
    let backend = Arc::new(DormantBackend {
        calls: AtomicUsize::new(0),
        entered: tokio::sync::Notify::new(),
    });
    let task = {
        let driver = driver.clone();
        let backend = backend.clone();
        tokio::spawn(async move {
            driver.run_background_using(backend.as_ref(), || true).await;
        })
    };
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while reads.load(Ordering::Acquire) == 0 {
            tokio::task::yield_now().await;
        }
        driver.wait_idle().await;
    })
    .await
    .unwrap();
    assert_eq!(backend.calls.load(Ordering::Acquire), 0);
    let signal = Arc::new(PermitSignal::new());
    signal.activate();
    driver.start_fixture(signal.permit()).await.unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        backend.entered.notified(),
    )
    .await
    .unwrap();
    driver.wait_idle().await;
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    assert_eq!(backend.calls.load(Ordering::Acquire), 1);
    assert!(
        reads.load(Ordering::Acquire) <= 10,
        "idle loop must wait for its heartbeat"
    );
    let mut place = driver.store.catalog().await.unwrap().place.unwrap();
    place.markdown.push_str(" changed");
    driver
        .accept_change(
            &uuid::Uuid::new_v4().to_string(),
            crate::resource_management::ResourceChange::Place(place),
            1,
            1,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        backend.entered.notified(),
    )
    .await
    .unwrap();
    driver.wait_idle().await;
    assert_eq!(backend.calls.load(Ordering::Acquire), 2);
    assert!(driver.request_shutdown());
    assert!(!driver.request_shutdown());
    tokio::time::timeout(std::time::Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert!(!driver.status().await.run_intent);
    let store = driver.store.clone();
    drop(driver);
    drop(backend);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn shutdown_waits_for_the_original_flight_to_finish() {
    let driver = fixture().await;
    let signal = Arc::new(PermitSignal::new());
    signal.activate();
    driver.start_fixture(signal.permit()).await.unwrap();
    let backend = Arc::new(Blocking {
        entered: Notify::new(),
        release: Notify::new(),
        pause_is_graceful: false,
    });
    let tick = {
        let driver = driver.clone();
        let backend = backend.clone();
        tokio::spawn(async move { driver.tick(backend.as_ref()).await })
    };
    backend.entered.notified().await;
    let idle = {
        let driver = driver.clone();
        tokio::spawn(async move { driver.wait_idle().await })
    };
    driver.request_shutdown();
    tokio::task::yield_now().await;
    assert!(!idle.is_finished());
    backend.release.notify_one();
    tokio::time::timeout(std::time::Duration::from_secs(2), tick)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), idle)
        .await
        .unwrap()
        .unwrap();
    assert!(!driver.status().await.run_intent);
    let store = driver.store.clone();
    drop(driver);
    drop(backend);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn background_gate_loss_removes_intent_and_regaining_it_cannot_restart() {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let reads = Arc::new(AtomicUsize::new(0));
    let driver = ResourceDriver::new(Arc::new(store), CountingClock(reads.clone()), Random)
        .await
        .unwrap();
    let signal = Arc::new(PermitSignal::new());
    signal.activate();
    driver.start_fixture(signal.permit()).await.unwrap();
    let gate = Arc::new(AtomicBool::new(false));
    let backend = Arc::new(DormantBackend {
        calls: AtomicUsize::new(0),
        entered: tokio::sync::Notify::new(),
    });
    let task = {
        let driver = driver.clone();
        let backend = backend.clone();
        let gate = gate.clone();
        tokio::spawn(async move {
            driver
                .run_background_using(backend.as_ref(), || gate.load(Ordering::Acquire))
                .await;
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    assert!(!driver.status().await.run_intent);
    assert_eq!(backend.calls.load(Ordering::Acquire), 0);
    assert!(
        reads.load(Ordering::Acquire) <= 10,
        "closed owner gate must not spin"
    );
    gate.store(true, Ordering::Release);
    driver.wake.notify_one();
    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    assert!(!driver.status().await.run_intent);
    assert_eq!(backend.calls.load(Ordering::Acquire), 0);
    driver.request_shutdown();
    tokio::time::timeout(std::time::Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    driver.wait_idle().await;
    let store = driver.store.clone();
    drop(driver);
    drop(backend);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn background_emits_budget_alerts_and_notification_failure_never_removes_run_intent() {
    for reject in [false, true] {
        let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
        let world = store.catalog().await.unwrap().world.unwrap().id;
        let revision = store
            .resources()
            .world(&world)
            .await
            .unwrap()
            .unwrap()
            .revision;
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world,
                revision,
                crate::resource_ledger::WorldConfiguration {
                    policy: mederium_domain::resources::world::Policy::capped(
                        1000,
                        mederium_domain::resources::world::Cycle::Manual,
                    )
                    .unwrap(),
                    cycle: mederium_domain::resources::world::Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE world_token_periods SET consumed=800 WHERE id=(SELECT current_period FROM world_token_settings WHERE world_id=?)").bind(&world).execute(&store.resources().pool).await.unwrap();
        if reject {
            sqlx::raw_sql("CREATE TRIGGER reject_alert BEFORE INSERT ON budget_alert_receipts BEGIN SELECT RAISE(ABORT,'InjectedNotificationFailure'); END;").execute(&store.resources().pool).await.unwrap();
        }
        let reads = Arc::new(AtomicUsize::new(0));
        let driver = ResourceDriver::new(Arc::new(store), CountingClock(reads.clone()), Random)
            .await
            .unwrap();
        let signal = Arc::new(PermitSignal::new());
        signal.activate();
        driver.start_fixture(signal.permit()).await.unwrap();
        let backend = Arc::new(DormantBackend {
            calls: AtomicUsize::new(0),
            entered: tokio::sync::Notify::new(),
        });
        let task = {
            let driver = driver.clone();
            let backend = backend.clone();
            tokio::spawn(async move {
                driver.run_background_using(backend.as_ref(), || true).await;
            })
        };
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            backend.entered.notified(),
        )
        .await
        .unwrap();
        driver.wait_idle().await;
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        assert!(
            driver.status().await.run_intent,
            "a notification is never a run gate"
        );
        assert!(driver.status().await.last_error.is_none());
        if reject {
            assert!(driver
                .store
                .resources()
                .budget_alerts()
                .await
                .unwrap()
                .is_empty());
            sqlx::raw_sql("DROP TRIGGER reject_alert")
                .execute(&driver.store.resources().pool)
                .await
                .unwrap();
            driver.wake.notify_one();
        }
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if driver
                    .store
                    .resources()
                    .budget_alerts()
                    .await
                    .unwrap()
                    .len()
                    == 1
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(driver.status().await.run_intent);
        assert!(
            reads.load(Ordering::Acquire) < 12,
            "notification bookkeeping never reads the domain clock"
        );
        driver.request_shutdown();
        task.await.unwrap();
        let store = driver.store.clone();
        drop(driver);
        drop(backend);
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
}
