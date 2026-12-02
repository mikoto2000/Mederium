use super::*;
use crate::generation2::Generation2Store;
use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};

async fn observed(product: &Generation2Store, result: ResultFact) -> ResourceDispatchClaim {
    let pending =
        crate::test_support::pending_probe(product, &uuid::Uuid::new_v4().to_string()).await;
    let claim = pending.claim(product).await;
    product
        .resources()
        .record_headers(&claim, 200)
        .await
        .unwrap();
    product
        .resources()
        .record_outcome(
            &claim,
            NativeOutcome {
                communication: CommunicationFact::Response,
                result,
                usage: ResourceUsage::Normalized(
                    NormalizedUsage::resolve(
                        Report::Valid(
                            ReportedUsage::new(Some(5), Some(2), None, None, Some(7)).unwrap(),
                        ),
                        None,
                        None,
                    )
                    .unwrap(),
                ),
            },
        )
        .await
        .unwrap();
    claim
}

#[tokio::test]
async fn fixed_categories_survive_reopen_and_cannot_rewrite_usage_or_prior_classification() {
    let directory =
        std::env::temp_dir().join(format!("mederium-g2-failure-{}", uuid::Uuid::new_v4()));
    let product = Generation2Store::open(&directory).await.unwrap();
    let cases = [
        (ResultFailure::PurposeContract, "PurposeContract"),
        (ResultFailure::Missing, "Missing"),
        (ResultFailure::CredentialEcho, "CredentialEcho"),
        (ResultFailure::HttpStatus, "HttpStatus"),
        (ResultFailure::Malformed, "Malformed"),
        (ResultFailure::Truncated, "Truncated"),
        (ResultFailure::ToolRequested, "ToolRequested"),
        (ResultFailure::Refused, "Refused"),
        (ResultFailure::Empty, "Empty"),
        (ResultFailure::Unsupported, "Unsupported"),
    ];
    let mut executions = Vec::new();
    for (failure, expected) in cases {
        let claim = observed(&product, ResultFact::Invalid).await;
        let ledger = product.resources();
        ledger.record_result_failure(&claim, failure).await.unwrap();
        ledger.record_result_failure(&claim, failure).await.unwrap();
        let different = if failure == ResultFailure::Empty {
            ResultFailure::Missing
        } else {
            ResultFailure::Empty
        };
        assert_eq!(
            ledger.record_result_failure(&claim, different).await,
            Err(Error::Conflict)
        );
        let original = ledger.usage_history(claim.execution_id()).await.unwrap();
        assert_eq!((original.len(), original[0].total), (1, Some(7)));
        executions.push((claim.execution_id().to_string(), expected));
    }
    product.close().await;
    let reopened = Generation2Store::open(&directory).await.unwrap();
    for (id, expected) in executions {
        let stored: String =
            sqlx::query_scalar("SELECT failure FROM resource_result_failures WHERE execution_id=?")
                .bind(&id)
                .fetch_one(&reopened.resources().pool)
                .await
                .unwrap();
        assert_eq!(stored, expected);
        assert_eq!(
            reopened.resources().usage_history(&id).await.unwrap()[0].total,
            Some(7)
        );
        assert!(sqlx::query(
            "UPDATE resource_result_failures SET failure='Empty' WHERE execution_id=?"
        )
        .bind(&id)
        .execute(&reopened.resources().pool)
        .await
        .is_err());
        assert!(
            sqlx::query("DELETE FROM resource_result_failures WHERE execution_id=?")
                .bind(&id)
                .execute(&reopened.resources().pool)
                .await
                .is_err()
        );
    }
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM pragma_table_info('resource_result_failures') ORDER BY cid",
    )
    .fetch_all(&reopened.resources().pool)
    .await
    .unwrap();
    assert_eq!(columns, ["execution_id", "failure"]);
    reopened.close().await;
    for name in ["mederium.db", "mederium.lock"] {
        std::fs::remove_file(directory.join("generation-2").join(name)).unwrap();
    }
    std::fs::remove_dir(directory.join("generation-2")).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[tokio::test]
async fn failed_classification_preserves_known_usage_and_does_not_prevent_account_settlement() {
    let product = Generation2Store::memory().await.unwrap();
    let claim = observed(&product, ResultFact::Invalid).await;
    let ledger = product.resources();
    sqlx::raw_sql("CREATE TRIGGER fail_diagnostic BEFORE INSERT ON resource_result_failures BEGIN SELECT RAISE(ABORT,'injected'); END;")
        .execute(&ledger.pool).await.unwrap();
    assert_eq!(
        ledger
            .record_result_failure(&claim, ResultFailure::Truncated)
            .await,
        Err(Error::Storage)
    );
    assert_eq!(
        ledger.usage_history(claim.execution_id()).await.unwrap()[0].total,
        Some(7)
    );
    let settlement = ledger
        .settle_token_probe(claim.execution_id())
        .await
        .unwrap();
    assert_eq!(
        (settlement.target, settlement.delta, settlement.released),
        (7, 7, 53)
    );
    sqlx::raw_sql("DROP TRIGGER fail_diagnostic")
        .execute(&ledger.pool)
        .await
        .unwrap();
    ledger
        .record_result_failure(&claim, ResultFailure::Truncated)
        .await
        .unwrap();
    assert_eq!(
        ledger
            .settle_token_probe(claim.execution_id())
            .await
            .unwrap(),
        settlement
    );
    let hold: (i64, i64) =
        sqlx::query_as("SELECT accounted,held FROM resource_probe_holds WHERE execution_id=?")
            .bind(claim.execution_id())
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(hold, (7, 0));
    let versions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resource_account_versions WHERE execution_id=?")
            .bind(claim.execution_id())
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(versions, 1);
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(claims, 1);
    product.close().await;
}

#[tokio::test]
async fn valid_results_and_foreign_claims_cannot_receive_a_failure_label() {
    let product = Generation2Store::memory().await.unwrap();
    let foreign = Generation2Store::memory().await.unwrap();
    let claim = observed(&product, ResultFact::Valid).await;
    assert_eq!(
        product
            .resources()
            .record_result_failure(&claim, ResultFailure::Empty)
            .await,
        Err(Error::GateClosed)
    );
    assert_eq!(
        foreign
            .resources()
            .record_result_failure(&claim, ResultFailure::Empty)
            .await,
        Err(Error::GateClosed)
    );
    assert!(
        sqlx::query("INSERT INTO resource_result_failures VALUES(?,'Empty')")
            .bind(claim.execution_id())
            .execute(&product.resources().pool)
            .await
            .is_err()
    );
    product.close().await;
    foreign.close().await;
}
