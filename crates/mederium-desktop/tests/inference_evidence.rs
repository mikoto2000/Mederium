// Reuse the real five-scope fixture, including its reservation CAS checks.
include!("support/budget_plan.rs");

use mederium_desktop::response_contract::parse_chat_response;
use mederium_domain::budget::Pricing;

#[tokio::test]
async fn result_failure_categories_survive_reopen_without_private_response_data() {
    use mederium_desktop::response_contract::ResultFailure;
    let path = std::env::temp_dir().join(format!(
        "mederium-result-failure-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let s = populate(SqliteStore::open(&path).await.unwrap()).await;
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    let mut parsed = parse_chat_response(br#"{"id":"PRIVATE_PROVIDER_ID","choices":[{"index":0,"message":{"role":"assistant","content":"PRIVATE_REPLY","reasoning_content":"PRIVATE_REASONING"},"finish_reason":"length"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    assert_eq!(parsed.result, Err(ResultFailure::Truncated));
    let cases = [
        (ResultFailure::Truncated, "Truncated"),
        (ResultFailure::Empty, "Empty"),
        (ResultFailure::Malformed, "Malformed"),
        (ResultFailure::Missing, "Missing"),
        (ResultFailure::PurposeContract, "PurposeContract"),
        (ResultFailure::CredentialEcho, "CredentialEcho"),
        (ResultFailure::HttpStatus, "HttpStatus"),
        (ResultFailure::ToolRequested, "ToolRequested"),
        (ResultFailure::Refused, "Refused"),
        (ResultFailure::Unsupported, "Unsupported"),
    ];
    s.reserve_budget_plan("diagnostic-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("diagnostic-e").await.unwrap();
    for (index, (failure, expected)) in cases.into_iter().enumerate() {
        // Revisions belong to one sent execution; they never cause another send.
        // Keep every category in a separate receipt while reusing finite fixture capacity.
        let revision = index as i64 + 1;
        parsed.result = Err(failure);
        s.record_inference_evidence(
            "diagnostic-e",
            revision,
            &parsed,
            Pricing::FixedRequest(2),
            true,
        )
        .await
        .unwrap();
        let raw: String = sqlx::query_scalar("SELECT evidence_json FROM inference_evidence WHERE execution_id='diagnostic-e' AND revision=?").bind(revision).fetch_one(&pool).await.unwrap();
        let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(value["resultFailure"], expected);
        assert_eq!(
            value["result"],
            if failure == ResultFailure::Missing {
                "Missing"
            } else {
                "Invalid"
            }
        );
        assert_eq!(value["usage"], "complete");
        assert!(!raw.contains("PRIVATE_"));
        s.record_inference_evidence(
            "diagnostic-e",
            revision,
            &parsed,
            Pricing::FixedRequest(2),
            true,
        )
        .await
        .unwrap();
        parsed.result = Err(if failure == ResultFailure::Empty {
            ResultFailure::Refused
        } else {
            ResultFailure::Empty
        });
        assert_eq!(
            s.record_inference_evidence(
                "diagnostic-e",
                revision,
                &parsed,
                Pricing::FixedRequest(2),
                true
            )
            .await,
            Err(Error::Conflict)
        );
        parsed.result = Ok("PRIVATE_REPLY".into());
        assert_eq!(
            s.record_inference_evidence(
                "diagnostic-e",
                revision,
                &parsed,
                Pricing::FixedRequest(2),
                true
            )
            .await,
            Err(Error::Conflict)
        );
    }
    parsed.result = Ok("PRIVATE_REPLY".into());
    s.record_inference_evidence("diagnostic-e", 11, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    let raw: String =
        sqlx::query_scalar("SELECT evidence_json FROM inference_evidence WHERE revision=11")
            .fetch_one(&pool)
            .await
            .unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(value.get("resultFailure").is_none());
    assert!(!raw.contains("PRIVATE_"));
    assert_eq!(
        s.execution_money_total("diagnostic-e").await.unwrap(),
        Some(2)
    );
    for account in IDS {
        assert_eq!(
            s.reservation_state("diagnostic-e", account).await.unwrap(),
            "Settled"
        );
    }
    s.close().await;
    pool.close().await;
    let reopened = SqliteStore::open(&path).await.unwrap();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true),
    )
    .await
    .unwrap();
    let reason: String = sqlx::query_scalar("SELECT json_extract(evidence_json,'$.resultFailure') FROM inference_evidence WHERE revision=1").fetch_one(&pool).await.unwrap();
    assert_eq!(reason, "Truncated");
    reopened.close().await;
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn legacy_result_receipts_remain_verbatim_and_do_not_repeat_settlement() {
    let path = std::env::temp_dir().join(format!(
        "mederium-legacy-result-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let s = populate(SqliteStore::open(&path).await.unwrap()).await;
    s.reserve_budget_plan("legacy-result-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("legacy-result-e").await.unwrap();
    let parsed = parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":""},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    assert_eq!(
        parsed.result,
        Err(mederium_desktop::response_contract::ResultFailure::Empty)
    );
    s.record_inference_evidence(
        "legacy-result-e",
        1,
        &parsed,
        Pricing::FixedRequest(2),
        true,
    )
    .await
    .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::query("UPDATE inference_evidence SET evidence_json=json_remove(evidence_json,'$.resultFailure') WHERE execution_id='legacy-result-e'").execute(&pool).await.unwrap();
    let old: String = sqlx::query_scalar("SELECT evidence_json FROM inference_evidence")
        .fetch_one(&pool)
        .await
        .unwrap();
    s.record_inference_evidence(
        "legacy-result-e",
        1,
        &parsed,
        Pricing::FixedRequest(2),
        true,
    )
    .await
    .unwrap();
    let retained: String = sqlx::query_scalar("SELECT evidence_json FROM inference_evidence")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(old, retained);
    assert_eq!(
        s.execution_money_total("legacy-result-e").await.unwrap(),
        Some(2)
    );
    s.close().await;
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn failed_result_settles_known_money_once_across_four_constraints() {
    let s = fixture().await;
    let plan = freeze(&s).await;
    s.reserve_budget_plan("usage-e", &plan).await.unwrap();
    s.record_send_intent("usage-e").await.unwrap();
    let parsed =
        parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    s.record_inference_evidence("usage-e", 1, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    assert_eq!(s.execution_money_total("usage-e").await.unwrap(), Some(2));
    for account in IDS {
        assert_eq!(
            s.reservation_state("usage-e", account).await.unwrap(),
            "Settled"
        );
    }
    s.record_inference_evidence("usage-e", 1, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    assert_eq!(s.execution_money_total("usage-e").await.unwrap(), Some(2));
    assert_eq!(
        s.record_inference_evidence("usage-e", 1, &parsed, Pricing::FixedRequest(3), true)
            .await,
        Err(Error::Conflict)
    );
}

#[tokio::test]
async fn missing_usage_keeps_token_and_money_unknown_but_settles_request_count() {
    use mederium_domain::budget::{CachePricing, TokenPrices};
    let s = fixture().await;
    s.reserve_budget_plan("unknown-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("unknown-e").await.unwrap();
    let parsed = parse_chat_response(br#"{"choices":[],"usage":null}"#);
    let prices = Pricing::Tokens(
        TokenPrices::new(1_000_000, 1_000_000, CachePricing::NoDiscount, 0).unwrap(),
    );
    s.record_inference_evidence("unknown-e", 1, &parsed, prices, true)
        .await
        .unwrap();
    assert_eq!(s.execution_money_total("unknown-e").await.unwrap(), None);
    assert_eq!(
        s.reservation_state("unknown-e", IDS[0]).await.unwrap(),
        "Settled"
    );
    for account in &IDS[1..] {
        assert_eq!(
            s.reservation_state("unknown-e", account).await.unwrap(),
            "Unknown"
        );
        assert_eq!(s.balance(account).await.unwrap().2, 2);
    }
    // A later independently verified usage revision resolves the old holds.
    let known =
        parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    s.record_inference_evidence("unknown-e", 2, &known, prices, true)
        .await
        .unwrap();
    assert_eq!(s.execution_money_total("unknown-e").await.unwrap(), Some(2));
    let corrected =
        parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":0,"completion_tokens":1}}"#);
    s.record_inference_evidence("unknown-e", 3, &corrected, prices, true)
        .await
        .unwrap();
    assert_eq!(s.execution_money_total("unknown-e").await.unwrap(), Some(1));
}

#[tokio::test]
async fn evidence_cannot_charge_an_execution_that_was_never_sent() {
    let s = fixture().await;
    s.reserve_budget_plan("not-sent", &freeze(&s).await)
        .await
        .unwrap();
    let parsed = parse_chat_response(br#"{"choices":[],"usage":null}"#);
    assert_eq!(
        s.record_inference_evidence("not-sent", 1, &parsed, Pricing::FixedRequest(2), true)
            .await,
        Err(Error::Conflict)
    );
    assert_eq!(s.execution_money_total("not-sent").await.unwrap(), None);
}

#[tokio::test]
async fn last_account_failure_rolls_back_fee_evidence_and_all_settlements_then_reopens() {
    use sqlx::sqlite::SqliteConnectOptions;
    let path =
        std::env::temp_dir().join(format!("mederium-evidence-{}.sqlite", uuid::Uuid::new_v4()));
    let s = populate(SqliteStore::open(&path).await.unwrap()).await;
    s.reserve_budget_plan("atomic-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("atomic-e").await.unwrap();
    let pool = sqlx::SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER fail_last_settlement BEFORE UPDATE ON reservations WHEN NEW.account_id='00000000-0000-4000-8000-000000000005' BEGIN SELECT RAISE(ABORT,'injected'); END;")
        .execute(&pool).await.unwrap();
    let parsed =
        parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    assert_eq!(
        s.record_inference_evidence("atomic-e", 1, &parsed, Pricing::FixedRequest(2), true)
            .await,
        Err(Error::Storage)
    );
    assert_eq!(s.execution_money_total("atomic-e").await.unwrap(), None);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM inference_evidence")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    for account in IDS {
        assert_eq!(
            s.reservation_state("atomic-e", account).await.unwrap(),
            "Held"
        );
    }
    sqlx::raw_sql("DROP TRIGGER fail_last_settlement")
        .execute(&pool)
        .await
        .unwrap();
    s.record_inference_evidence("atomic-e", 1, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    let evidence: String = sqlx::query_scalar("SELECT evidence_json FROM inference_evidence")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!evidence.contains("choices"));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM execution_money_entries")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    s.close().await;
    let reopened = SqliteStore::open(&path).await.unwrap();
    reopened.recover().await.unwrap();
    assert_eq!(
        reopened.execution_money_total("atomic-e").await.unwrap(),
        Some(2)
    );
    let absent = parse_chat_response(br#"{"choices":[],"usage":null}"#);
    reopened
        .record_inference_evidence("atomic-e", 2, &absent, Pricing::FixedRequest(2), false)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>(
            "SELECT transport_status FROM executions WHERE id='atomic-e'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        "Responded"
    );
    for account in IDS {
        assert_eq!(
            reopened
                .reservation_state("atomic-e", account)
                .await
                .unwrap(),
            "Settled"
        );
    }
    reopened.close().await;
    pool.close().await;
    std::fs::remove_file(&path).unwrap();
}

#[tokio::test]
async fn unsupported_billing_preserves_known_tokens_but_not_a_guessed_fee() {
    use mederium_domain::budget::{CachePricing, TokenPrices};
    let s = fixture().await;
    s.reserve_budget_plan("unsupported-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("unsupported-e").await.unwrap();
    let parsed = parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1,"cache_write_tokens":1}}"#);
    let prices = Pricing::Tokens(
        TokenPrices::new(1_000_000, 1_000_000, CachePricing::NoDiscount, 0).unwrap(),
    );
    s.record_inference_evidence("unsupported-e", 1, &parsed, prices, true)
        .await
        .unwrap();
    assert_eq!(
        s.execution_money_total("unsupported-e").await.unwrap(),
        None
    );
    for account in &IDS[1..] {
        assert_eq!(
            s.reservation_state("unsupported-e", account).await.unwrap(),
            "Unknown"
        );
    }
}

#[tokio::test]
async fn token_activity_counts_input_and_output_once_without_cache_reasoning_double_addition() {
    let s = populate_with_activity(SqliteStore::memory().await.unwrap(), BudgetUnit::Tokens).await;
    s.reserve_budget_plan("token-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("token-e").await.unwrap();
    let parsed = parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1,"prompt_tokens_details":{"cached_tokens":1},"completion_tokens_details":{"reasoning_tokens":1}}}"#);
    s.record_inference_evidence("token-e", 1, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    assert_eq!(s.balance(IDS[0]).await.unwrap(), (10, 2, 0));
    assert_eq!(s.execution_money_total("token-e").await.unwrap(), Some(2));
}

#[tokio::test]
async fn billing_rejection_persists_only_categories_and_preserves_legacy_receipts() {
    let path = std::env::temp_dir().join(format!(
        "mederium-billing-rejection-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let s = populate(SqliteStore::open(&path).await.unwrap()).await;
    s.reserve_budget_plan("category-e", &freeze(&s).await)
        .await
        .unwrap();
    s.record_send_intent("category-e").await.unwrap();
    let parsed = parse_chat_response(br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1,"PRIVATE_PROVIDER_FIELD":"PRIVATE_PROVIDER_VALUE"}}"#);
    s.record_inference_evidence("category-e", 1, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    let evidence: String = sqlx::query_scalar(
        "SELECT evidence_json FROM inference_evidence WHERE execution_id='category-e'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&evidence).unwrap();
    assert_eq!(value["billingRejection"]["unknownUsage"], true);
    assert_eq!(value["billingRejection"]["serviceTier"], false);
    assert!(!evidence.contains("PRIVATE_PROVIDER"));
    assert!(value["money"].is_null());
    value.as_object_mut().unwrap().remove("billingRejection");
    let legacy = value.to_string();
    sqlx::query("UPDATE inference_evidence SET evidence_json=? WHERE execution_id='category-e'")
        .bind(&legacy)
        .execute(&pool)
        .await
        .unwrap();
    s.record_inference_evidence("category-e", 1, &parsed, Pricing::FixedRequest(2), true)
        .await
        .unwrap();
    let retained: String = sqlx::query_scalar(
        "SELECT evidence_json FROM inference_evidence WHERE execution_id='category-e'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(legacy, retained);
    assert_eq!(
        s.reservation_state("category-e", IDS[1]).await.unwrap(),
        "Unknown"
    );
    s.close().await;
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}
