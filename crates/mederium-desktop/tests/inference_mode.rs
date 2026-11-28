use mederium_desktop::{inference_mode::InferenceMode, storage::SqliteStore};
use mederium_domain::{turn::Lifecycle, Error};

#[tokio::test]
async fn explicit_mode_is_persistent_revisioned_and_never_starts_execution() {
    let store = SqliteStore::memory().await.unwrap();
    let initial = store.inference_mode().await.unwrap();
    assert_eq!(initial.mode, InferenceMode::Mock);
    assert_eq!(initial.revision, 0);
    store
        .set_inference_mode("mode-native", 0, InferenceMode::Native)
        .await
        .unwrap();
    assert_eq!(
        store.inference_mode().await.unwrap().mode,
        InferenceMode::Native
    );
    assert_eq!(store.lifecycle().await.unwrap(), ("Stopped".into(), false));
    store
        .set_inference_mode("mode-native", 0, InferenceMode::Native)
        .await
        .unwrap();
    assert_eq!(store.inference_mode().await.unwrap().revision, 1);
    assert_eq!(
        store
            .set_inference_mode("stale", 0, InferenceMode::Mock)
            .await,
        Err(Error::Conflict)
    );
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    assert_eq!(
        store
            .set_inference_mode("running", 1, InferenceMode::Mock)
            .await,
        Err(Error::Conflict)
    );
    store
        .save_lifecycle(Lifecycle::Paused, false)
        .await
        .unwrap();
    store
        .set_inference_mode("mode-mock", 1, InferenceMode::Mock)
        .await
        .unwrap();
    // Replaying an old receipt must not restore the old selection.
    store
        .set_inference_mode("mode-native", 0, InferenceMode::Native)
        .await
        .unwrap();
    assert_eq!(
        store.inference_mode().await.unwrap().mode,
        InferenceMode::Mock
    );
    assert_eq!(
        store
            .set_inference_mode("mode-native", 1, InferenceMode::Mock)
            .await,
        Err(Error::Conflict)
    );
}
