use mederium_desktop::{
    catalog::sample_draft, generation2::Generation2Store, resource_driver::ResourceDriver,
    resource_player::PlayerWorldConfiguration,
};
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use std::sync::Arc;
struct Time;
impl Clock for Time {
    fn monotonic_millis(&self) -> u64 {
        0
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1)
    }
}
struct Random;
impl RandomSource for Random {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("settings cannot draw")
    }
}
#[tokio::test]
async fn token_configuration_uses_native_clock_and_exact_strings_without_starting() {
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    let world = store.catalog().await.unwrap().world.unwrap().id;
    let driver = ResourceDriver::new(store.clone(), Time, Random)
        .await
        .unwrap();
    let input = serde_json::json!({"mode":"Capped","limit":"9007199254740993","cycle":"Manual","timezone":"UTC","alertEnabled":true,"alertThreshold":20});
    let command = uuid::Uuid::new_v4().to_string();
    let receipt = driver
        .configure_world(
            &command,
            &world,
            0,
            serde_json::from_value::<PlayerWorldConfiguration>(input.clone()).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(receipt.revision, 1);
    driver
        .configure_world(
            &command,
            &world,
            0,
            serde_json::from_value(input.clone()).unwrap(),
        )
        .await
        .unwrap();
    let balance = store.resources().world(&world).await.unwrap().unwrap();
    assert_eq!(balance.starts_ms, 1000);
    assert_eq!(
        balance.configuration.policy,
        mederium_domain::resources::world::Policy::capped(
            9007199254740993,
            mederium_domain::resources::world::Cycle::Manual
        )
        .unwrap()
    );
    let settings = serde_json::to_value(store.player_settings().await.unwrap()).unwrap();
    assert_eq!(settings["worldTokens"]["limit"], "9007199254740993");
    assert_eq!(settings["worldTokens"]["consumed"], "0");
    assert_eq!(settings["worldTokens"]["held"], "0");
    assert_eq!(settings["worldTokens"]["available"], "9007199254740993");
    assert_eq!(settings["worldTokens"]["admissionBlocked"], false);
    let mut old = input.clone();
    old["money"] = serde_json::json!("1");
    assert!(serde_json::from_value::<PlayerWorldConfiguration>(old).is_err());
    let mut number = input;
    number["limit"] = serde_json::json!(9007199254740993_u64);
    assert!(serde_json::from_value::<PlayerWorldConfiguration>(number).is_err());
    assert!(!driver.status().await.run_intent);
    assert_eq!(driver.status().await.lifecycle, "Paused");
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn native_mode_and_clock_confirmations_are_explicit_stopped_operations() {
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store.register_samples(sample_draft()).await.unwrap();
    struct ReviewTime(Arc<std::sync::atomic::AtomicI64>);
    impl Clock for ReviewTime {
        fn monotonic_millis(&self) -> u64 {
            0
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(self.0.load(std::sync::atomic::Ordering::Acquire))
        }
    }
    let seconds = Arc::new(std::sync::atomic::AtomicI64::new(1));
    let driver = ResourceDriver::new(store.clone(), ReviewTime(seconds.clone()), Random)
        .await
        .unwrap();
    let command = uuid::Uuid::new_v4().to_string();
    assert_eq!(
        driver.enable_native_mode(&command, 0, false).await,
        Err(Error::GateClosed)
    );
    assert!(!store.player_settings().await.unwrap().native_mode);
    driver.enable_native_mode(&command, 0, true).await.unwrap();
    assert!(
        driver.review_clock_confirmation().await.is_err(),
        "a healthy clock grants no confirmation"
    );
    seconds.store(121, std::sync::atomic::Ordering::Release);
    let review = driver.review_clock_confirmation().await.unwrap();
    let receipt = driver
        .approve_clock_confirmation(&uuid::Uuid::new_v4().to_string(), &review.review_id)
        .await
        .unwrap();
    assert_eq!(receipt.review_id, review.review_id);
    assert!(store.player_settings().await.unwrap().native_mode);
    assert!(!driver.status().await.run_intent);
    assert_eq!(driver.status().await.lifecycle, "Paused");
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}
