use super::*;
use crate::resource_player::PlayerWorldConfiguration;
struct Ready;
impl ResourceCycleBackend for Ready {
    async fn execute(
        &self,
        _: &mut ResourceClockSession,
        _: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        _: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        assert!(admission.is_current() && flight.is_current());
        Ok(ResourceTurnOutcome::Completed {
            receipt: crate::generation2::TurnReceipt {
                turn_id: "conditional-controller".into(),
                number: 1,
                outcome: "silent".into(),
            },
            failure: None,
        })
    }
}
#[tokio::test]
async fn product_budget_edit_preserves_only_existing_dormant_intent_and_never_reopens_paused_intent(
) {
    let driver = fixture().await;
    let network = Arc::new(PermitSignal::new());
    network.activate();
    driver.start_fixture(network.permit()).await.unwrap();
    driver
        .tick(&Immediate {
            calls: AtomicU64::new(0),
            dormant: true,
        })
        .await
        .unwrap();
    assert_eq!(driver.status().await.lifecycle, "Dormant");
    assert!(driver.status().await.run_intent);
    let world = driver.store.catalog().await.unwrap().world.unwrap();
    let balance = driver
        .store
        .resources()
        .world(&world.id)
        .await
        .unwrap()
        .unwrap();
    driver
        .configure_world(
            &uuid::Uuid::new_v4().to_string(),
            &world.id,
            balance.revision,
            PlayerWorldConfiguration {
                mode: "Capped".into(),
                limit: Some("10000".into()),
                cycle: "Manual".into(),
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
        )
        .await
        .unwrap();
    assert!(driver.status().await.run_intent);
    assert!(driver.admission.permit().is_current());
    assert!(driver.tick(&Ready).await.unwrap().is_some());
    driver.control(ResourceControl::Pause, true).await.unwrap();
    let balance = driver
        .store
        .resources()
        .world(&world.id)
        .await
        .unwrap()
        .unwrap();
    driver
        .configure_world(
            &uuid::Uuid::new_v4().to_string(),
            &world.id,
            balance.revision,
            PlayerWorldConfiguration {
                mode: "Capped".into(),
                limit: Some("20000".into()),
                cycle: "Manual".into(),
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
        )
        .await
        .unwrap();
    assert!(!driver.status().await.run_intent);
    assert!(!driver.admission.permit().is_current());
    assert!(driver.tick(&Ready).await.unwrap().is_none());
}
#[tokio::test]
async fn dormant_does_not_poll_paid_work_but_reconsiders_after_a_changed_native_scene() {
    let driver = fixture().await;
    let network = Arc::new(PermitSignal::new());
    network.activate();
    driver.start_fixture(network.permit()).await.unwrap();
    let backend = Immediate {
        calls: AtomicU64::new(0),
        dormant: true,
    };
    driver.tick(&backend).await.unwrap();
    assert!(driver.tick(&backend).await.unwrap().is_none());
    assert_eq!(backend.calls.load(Ordering::Acquire), 1);
    let mut place = driver.store.catalog().await.unwrap().place.unwrap();
    place.markdown = "short".into();
    driver.store.save_place(place).await.unwrap();
    assert!(
        driver.tick(&Ready).await.unwrap().is_some(),
        "changed native input can lower its minimum R without a budget revision"
    );
    assert!(driver.status().await.run_intent);
}

#[tokio::test]
async fn manual_period_renewal_is_one_explicit_native_action_and_keeps_all_old_unknown_holds() {
    let (store, old, _, _) = crate::resource_stamina_retry::tests::failed_fixture().await;
    let store = Arc::new(store);
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let world = store.catalog().await.unwrap().world.unwrap();
    let before = store.resources().world(&world.id).await.unwrap().unwrap();
    assert_eq!(before.held, 549);
    driver.time.0.store(1000, Ordering::Release);
    let command = uuid::Uuid::new_v4().to_string();
    let receipt = driver
        .renew_world_period(&command, &world.id, before.revision)
        .await
        .unwrap();
    assert_eq!(receipt.previous_period_id, before.period_id);
    assert_ne!(receipt.period_id, before.period_id);
    assert_eq!(
        driver
            .renew_world_period(&command, &world.id, before.revision)
            .await
            .unwrap(),
        receipt
    );
    let old_hold: i64 = sqlx::query_scalar("SELECT held FROM world_token_periods WHERE id=?")
        .bind(&before.period_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(old_hold, 549);
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert_eq!(
        crate::resource_ledger::ResourceLedger::normal_commit_guard_in(&mut tx, &world.id)
            .await
            .err(),
        Some(Error::AccountingReviewRequired)
    );
    tx.commit().await.unwrap();
    assert!(store
        .resources()
        .usage_history(old.generation_id())
        .await
        .unwrap()[0]
        .total
        .is_none());
    assert!(!driver.status().await.run_intent);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_period_closures")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}
