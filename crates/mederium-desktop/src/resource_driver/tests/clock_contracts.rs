use super::*;
#[tokio::test]
async fn probe_and_stamina_retry_use_one_coherent_clock_observation_per_confirmation() {
    for retry in [false, true] {
        let (store, old, _, _) = crate::resource_stamina_retry::tests::failed_fixture().await;
        let store = Arc::new(store);
        let catalog = store.catalog().await.unwrap();
        let driver = ResourceDriver::new(store.clone(), AdvancingClock(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        if retry {
            let review = driver
                .review_stamina_retry(&catalog.agents[0].id, old.generation_id(), 1000, true)
                .await
                .unwrap();
            assert_eq!(driver.time.0.load(Ordering::Acquire), 1);
            driver
                .approve_stamina_retry(&uuid::Uuid::new_v4().to_string(), &review.review_id, true)
                .await
                .unwrap();
        } else {
            let review = driver
                .review_connection_probe(&catalog.profiles[0].id, 1000, true)
                .await
                .unwrap();
            assert_eq!(driver.time.0.load(Ordering::Acquire), 1);
            driver
                .approve_connection_probe(
                    &uuid::Uuid::new_v4().to_string(),
                    &review.budget.review_id,
                    true,
                )
                .await
                .unwrap();
        }
        assert_eq!(driver.time.0.load(Ordering::Acquire), 2);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            store
                .resources()
                .world(&catalog.world.unwrap().id)
                .await
                .unwrap()
                .unwrap()
                .held,
            549
        );
        assert!(!driver.status().await.run_intent);
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
}
