use mederium_desktop::{money_policy::MoneyPolicyChoice, storage::SqliteStore};
use mederium_domain::Error;
#[tokio::test]
async fn fresh_setup_is_not_uncapped_consent_and_repeated_choice_is_idempotent() {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let world = store.catalog().await.unwrap().world.unwrap().id;
    assert_eq!(
        store.money_policy(&world).await.unwrap().mode,
        "Unconfigured"
    );
    let choice = MoneyPolicyChoice {
        world_id: world.clone(),
        profile_id: None,
        mode: "Uncapped".into(),
        revision: 0,
        confirmed: false,
        profile_revision: None,
        connection_revision: None,
        contract_revision: None,
    };
    assert_eq!(
        store
            .save_money_policy("00000000-0000-4000-8000-000000000010", &choice, 0)
            .await,
        Err(Error::InvalidInput)
    );
    let mut choice = choice;
    choice.confirmed = true;
    store
        .save_money_policy("00000000-0000-4000-8000-000000000010", &choice, 0)
        .await
        .unwrap();
    store
        .save_money_policy("00000000-0000-4000-8000-000000000010", &choice, 0)
        .await
        .unwrap();
    assert_eq!(store.money_policy(&world).await.unwrap().revision, 1);
    assert_eq!(store.money_policy(&world).await.unwrap().mode, "Uncapped");
}
