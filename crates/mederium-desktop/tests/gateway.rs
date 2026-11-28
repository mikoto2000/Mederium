use mederium_desktop::storage::SqliteStore;
use mederium_domain::Error;
use mederium_engine::gateway::*;

#[tokio::test]
async fn fake_gateway_reserves_before_inference_and_never_retries() {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("count", 10).await.unwrap();
    let mut fake = FakeLlm::default();
    fake.script.push_back(Ok(Response {
        text: "こんにちは".into(),
        account_targets: vec![("count".into(), 1)],
    }));
    let request = Request {
        execution_id: "e".into(),
        purpose: Purpose::Utterance,
        input: "本人の文脈".into(),
        max_output: 100,
    };
    let amounts = vec![("count".into(), 1)];
    assert_eq!(
        execute(&s, &mut fake, &request, &amounts)
            .await
            .unwrap()
            .text,
        "こんにちは"
    );
    assert_eq!(fake.requests.len(), 1);
    assert_eq!(s.balance("count").await.unwrap(), (10, 1, 0));
    assert_eq!(
        execute(&s, &mut fake, &request, &amounts).await,
        Err(Error::Conflict)
    );
    assert_eq!(fake.requests.len(), 1);
}

#[tokio::test]
async fn reservation_and_guard_failures_cannot_invoke_the_adapter() {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("count", 0).await.unwrap();
    let mut fake = FakeLlm::default();
    let request = Request {
        execution_id: "e".into(),
        purpose: Purpose::ConnectionTest,
        input: "dummy".into(),
        max_output: 10,
    };
    assert_eq!(
        execute(&s, &mut fake, &request, &[("count".into(), 1)]).await,
        Err(Error::BudgetInsufficient)
    );
    s.set_guard("app", true).await.unwrap();
    assert_eq!(
        execute(&s, &mut fake, &request, &[("count".into(), 0)]).await,
        Err(Error::AccountingReviewRequired)
    );
    assert!(fake.requests.is_empty());
}
