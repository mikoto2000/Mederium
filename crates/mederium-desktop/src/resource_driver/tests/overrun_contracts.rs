use super::*;
use crate::resource_overrun_source_tests::{fixture as accounting_fixture, revise, EXECUTION};

async fn driver() -> Arc<ResourceDriver<Time, Random>> {
    let (store, _) = accounting_fixture().await;
    revise(&store, 1).await;
    ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap()
}
#[tokio::test]
async fn overrun_review_is_exclusive_power_scoped_and_receipt_replay_never_starts_work() {
    let driver = driver().await;
    assert!(matches!(
        driver.review_overrun(EXECUTION, false).await,
        Err(Error::GateClosed)
    ));
    let lease = driver.lease().unwrap();
    assert!(matches!(
        driver.review_overrun(EXECUTION, true).await,
        Err(Error::Conflict)
    ));
    drop(lease);
    let stale = driver.review_overrun(EXECUTION, true).await.unwrap();
    assert!(stale.connection_test_required);
    driver.notify_power(true);
    driver.notify_power(false);
    let command = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    assert!(driver
        .approve_overrun(command, &stale.review_id, true)
        .await
        .is_err());
    let fresh = driver.review_overrun(EXECUTION, true).await.unwrap();
    let receipt = driver
        .approve_overrun(command, &fresh.review_id, true)
        .await
        .unwrap();
    assert_eq!(
        driver
            .approve_overrun(command, &fresh.review_id, true)
            .await
            .unwrap(),
        receipt
    );
    assert!(driver.state.lock().await.overrun_review.is_none());
    let store = driver.store.clone();
    drop(driver);
    let recovered = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    assert_eq!(
        recovered
            .approve_overrun(command, &fresh.review_id, true)
            .await
            .unwrap(),
        receipt
    );
    assert!(recovered.state.lock().await.overrun_review.is_none());
    assert!(!recovered.status().await.run_intent);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn expired_closing_or_running_driver_cannot_acknowledge_the_review() {
    for failure in ["expired", "closing", "running"] {
        let driver = driver().await;
        let review = driver.review_overrun(EXECUTION, true).await.unwrap();
        match failure {
            "expired" => driver.time.0.store(300000, Ordering::Release),
            "closing" => driver.notify_close(),
            "running" => {
                driver
                    .state
                    .lock()
                    .await
                    .run
                    .start_at(0, true, false)
                    .unwrap();
            }
            _ => unreachable!(),
        }
        assert!(
            driver
                .approve_overrun(
                    "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                    &review.review_id,
                    true
                )
                .await
                .is_err(),
            "{failure}"
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
                .fetch_one(&driver.store.resources().pool)
                .await
                .unwrap(),
            0,
            "{failure}"
        );
    }
}

#[tokio::test]
async fn power_while_waiting_for_the_database_never_publishes_a_review() {
    let driver = driver().await;
    let blocker = driver
        .store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let pending = driver.review_overrun(EXECUTION, true);
    tokio::pin!(pending);
    tokio::select! {
        result = &mut pending => panic!("review escaped the database wait: {}", result.is_ok()),
        _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
    }
    driver.notify_power(true);
    driver.notify_power(false);
    assert!(driver.busy.load(Ordering::Acquire));
    blocker.rollback().await.unwrap();
    assert!(pending.await.is_err());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_reviews")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_overrun_acks")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn overrun_review_and_approval_use_one_existing_clock_observation_each() {
    let (store, _) = accounting_fixture().await;
    revise(&store, 1).await;
    let driver = ResourceDriver::new(Arc::new(store), AdvancingClock(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let review = driver.review_overrun(EXECUTION, true).await.unwrap();
    assert_eq!(driver.time.0.load(Ordering::Acquire), 1);
    driver
        .approve_overrun(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
            &review.review_id,
            true,
        )
        .await
        .unwrap();
    assert_eq!(driver.time.0.load(Ordering::Acquire), 2);
    let world = driver.store.catalog().await.unwrap().world.unwrap().id;
    let balance = driver
        .store
        .resources()
        .world(&world)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((balance.consumed, balance.held), (41, 0));
}
