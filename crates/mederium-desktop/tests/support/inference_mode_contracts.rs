use crate as mederium_desktop;
use mederium_desktop::{generation2::Generation2Store, inference_mode::InferenceMode};
use mederium_domain::Error;

#[tokio::test]
async fn explicit_mode_is_persistent_revisioned_and_never_starts_execution() {
    let store = Generation2Store::memory().await.unwrap();
    let initial = store.native_catalog().inference_mode().await.unwrap();
    assert_eq!(initial.mode, InferenceMode::Disabled);
    assert_eq!(initial.revision, 0);
    store
        .native_catalog()
        .set_inference_mode("mode-native", 0, InferenceMode::Native)
        .await
        .unwrap();
    assert_eq!(
        store.native_catalog().inference_mode().await.unwrap().mode,
        InferenceMode::Native
    );
    assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    store
        .native_catalog()
        .set_inference_mode("mode-native", 0, InferenceMode::Native)
        .await
        .unwrap();
    assert_eq!(
        store
            .native_catalog()
            .inference_mode()
            .await
            .unwrap()
            .revision,
        1
    );
    assert_eq!(
        store
            .native_catalog()
            .set_inference_mode("stale", 0, InferenceMode::Disabled)
            .await,
        Err(Error::Conflict)
    );
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .native_catalog()
            .set_inference_mode("running", 1, InferenceMode::Disabled)
            .await,
        Err(Error::Conflict)
    );
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .native_catalog()
        .set_inference_mode("mode-disabled", 1, InferenceMode::Disabled)
        .await
        .unwrap();
    // Replaying an old receipt must not restore the old selection.
    store
        .native_catalog()
        .set_inference_mode("mode-native", 0, InferenceMode::Native)
        .await
        .unwrap();
    assert_eq!(
        store.native_catalog().inference_mode().await.unwrap().mode,
        InferenceMode::Disabled
    );
    assert_eq!(
        store
            .native_catalog()
            .set_inference_mode("mode-native", 1, InferenceMode::Disabled)
            .await,
        Err(Error::Conflict)
    );
}
