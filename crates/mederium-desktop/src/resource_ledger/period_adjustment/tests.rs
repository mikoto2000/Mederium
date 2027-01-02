use super::*;
use serde_json::json;

const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";
const PERIOD: &str = "33333333-3333-4333-8333-333333333333";
const FIRST: &str = "55555555-5555-4555-8555-555555555555";
const SECOND: &str = "66666666-6666-4666-8666-666666666666";
const THIRD: &str = "77777777-7777-4777-8777-777777777777";

struct FixedClock;
impl mederium_engine::Clock for FixedClock {
    fn monotonic_millis(&self) -> u64 {
        0
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(100)
    }
}

fn scope(account: Account) -> Scope {
    Scope {
        world_id: WORLD.into(),
        account,
        period_id: PERIOD.into(),
    }
}

async fn seed(ledger: &ResourceLedger) {
    let mut tx = ledger.pool.begin().await.unwrap();
    for world in [WORLD, OTHER] {
        sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,1,?,json_object('name','同名の世界'))")
            .bind(world).bind((world == WORLD).then_some(1_i64)).execute(&mut *tx).await.unwrap();
    }
    sqlx::query("INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,current_period,alert_enabled,alert_threshold) VALUES(?,1,'Capped',1000,'Manual','UTC',?,0,20)")
        .bind(WORLD).bind(PERIOD).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,0,'Manual','UTC',1000,0,0,1)")
        .bind(PERIOD).bind(WORLD).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO companion_periods(id,world_id,capacity,consumed,held,starts_ms,closed) VALUES(?,?,80,0,0,0,0)")
        .bind(PERIOD).bind(WORLD).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
}

async fn dispatched(ledger: &ResourceLedger, id: &str) {
    let mut tx = ledger.pool.begin().await.unwrap();
    let identity =
        json!({"connectionId":"test","connectionName":"Test","modelId":"test","modelName":"Test"});
    sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms) VALUES(?,'cohort',?,?,'World','Decision',1,?,0)")
        .bind(id).bind(WORLD).bind(PERIOD).bind(identity.to_string()).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'World')")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,0)")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,0)")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn known(ledger: &ResourceLedger, id: &str, total: i64) {
    let evidence = json!({"input":{"tokens":total,"source":"Reported"},"output":{"tokens":0,"source":"Reported"}});
    let mut tx = ledger.pool.begin().await.unwrap();
    sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Response')")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Known',?,?)")
        .bind(id)
        .bind(total)
        .bind(evidence.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn detail(ledger: &ResourceLedger, account: Account) -> Detail {
    ledger
        .adjustment_detail(&DetailQuery {
            scope: scope(account),
            page: 0,
        })
        .await
        .unwrap()
}

fn draft(delta: &str, verified: bool) -> Draft {
    Draft {
        scope: scope(Account::World),
        change: Change::Set {
            delta: delta.into(),
            coverage_confirmed: verified,
            reason: "=合成\"理由".into(),
        },
    }
}

async fn confirm_input(ledger: &ResourceLedger, draft: Draft) -> Confirmation {
    let preview = ledger.preview_adjustment(&draft).await.unwrap();
    Confirmation {
        operation_id: uuid::Uuid::new_v4().to_string(),
        confirmation: preview.confirmation,
        draft,
    }
}

#[tokio::test]
async fn signed_reference_changes_preserve_graph_csv_and_enforced_remaining() {
    let ledger = ResourceLedger::memory()
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    seed(&ledger).await;
    dispatched(&ledger, FIRST).await;
    known(&ledger, FIRST, 1_000).await;
    ledger.settle_world(FIRST).await.unwrap();
    let usage_query = usage_report::UsageQuery {
        world_id: WORLD.into(),
        from_ms: "0".into(),
        to_ms: "100001".into(),
        connection_id: None,
        model_id: None,
        page: 0,
        page_size: 10,
    };
    let csv_before = ledger.usage_csv(&usage_query).await.unwrap();
    let negatives = confirm_input(&ledger, draft("-200", true)).await;
    let saved = ledger.confirm_adjustment(&negatives).await.unwrap();
    assert_eq!(saved.reference_at_confirmation, "800");
    let value = detail(&ledger, Account::World).await;
    assert_eq!(
        (value.reference.as_str(), value.settled.as_str()),
        ("800", "1000")
    );
    assert_eq!(value.remaining, Some(Some("0".into())));
    let chart = ledger.world_usage_chart(WORLD, PERIOD).await.unwrap();
    assert_eq!(
        chart.series.unwrap().points.last().unwrap().consumed,
        "1000"
    );
    assert_eq!(ledger.usage_csv(&usage_query).await.unwrap(), csv_before);

    let positive = confirm_input(&ledger, draft("+200", true)).await;
    let next = ledger.confirm_adjustment(&positive).await.unwrap();
    assert_eq!(next.reference_at_confirmation, "1200");
    assert_eq!(next.previous_id, Some(saved.operation_id));
    assert_eq!(
        detail(&ledger, Account::World).await.remaining,
        Some(Some("0".into()))
    );
    assert_eq!(
        detail(&ledger, Account::Companion).await.status,
        Status::None
    );
    let export =
        String::from_utf8(ledger.adjustment_csv(&scope(Account::World)).await.unwrap()).unwrap();
    assert!(export.contains("\"'=合成\"\"理由\""));
    assert!(export.contains("Applied,1200"));
}

#[tokio::test]
async fn late_settlement_stays_in_original_period_and_is_not_counted_twice() {
    let ledger = ResourceLedger::memory()
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    seed(&ledger).await;
    for id in [FIRST, SECOND, THIRD] {
        dispatched(&ledger, id).await;
    }
    known(&ledger, FIRST, 900).await;
    ledger.settle_world(FIRST).await.unwrap();
    let input = confirm_input(&ledger, draft("60", true)).await;
    ledger.confirm_adjustment(&input).await.unwrap();
    assert_eq!(detail(&ledger, Account::World).await.unknown, 2);

    let mut clock = ledger.clock_session().await.unwrap();
    let fresh = ledger
        .renew_manual(
            &uuid::Uuid::new_v4().to_string(),
            WORLD,
            1,
            &mut clock,
            mederium_domain::budget::ClockReading {
                utc_ms: 90_000,
                monotonic_ms: 100,
            },
        )
        .await
        .unwrap();

    known(&ledger, SECOND, 40).await;
    assert_eq!(detail(&ledger, Account::World).await.known_unsettled, 1);
    ledger.settle_world(SECOND).await.unwrap();
    let old = detail(&ledger, Account::World).await;
    assert_eq!(
        (old.settled.as_str(), old.reference.as_str(), old.unknown),
        ("940", "960", 1)
    );
    let fresh = ledger
        .world_usage_chart(WORLD, &fresh.period_id)
        .await
        .unwrap();
    assert_eq!(fresh.consumed, "0");

    known(&ledger, THIRD, 50).await;
    ledger.settle_world(THIRD).await.unwrap();
    let resolved = detail(&ledger, Account::World).await;
    assert_eq!(
        (resolved.reference.as_str(), resolved.status),
        ("990", Status::Resolved)
    );
    assert_eq!(resolved.history[0].reference_at_confirmation, "960");
}

#[tokio::test]
async fn idempotence_conflicts_rollback_review_and_cancellation_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.sqlite3");
    let ledger = ResourceLedger::open(&path)
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    seed(&ledger).await;
    let invalid_scope = Scope {
        world_id: OTHER.into(),
        ..scope(Account::World)
    };
    assert!(matches!(
        ledger
            .adjustment_detail(&DetailQuery {
                scope: invalid_scope,
                page: 0
            })
            .await,
        Err(Error::InvalidInput)
    ));
    let input = confirm_input(&ledger, draft("7", false)).await;
    let stale = confirm_input(&ledger, draft("8", false)).await;
    let (first, second) = tokio::join!(
        ledger.confirm_adjustment(&input),
        ledger.confirm_adjustment(&input)
    );
    assert_eq!(first.unwrap().operation_id, second.unwrap().operation_id);
    assert!(matches!(
        ledger.confirm_adjustment(&stale).await,
        Err(Error::StaleBudgetSnapshot)
    ));
    let changed = Confirmation {
        draft: draft("9", false),
        ..input
    };
    assert!(matches!(
        ledger.confirm_adjustment(&changed).await,
        Err(Error::Conflict)
    ));
    let input = Confirmation {
        draft: draft("7", false),
        ..changed
    };
    assert_eq!(
        detail(&ledger, Account::World).await.status,
        Status::NeedsReview
    );

    let cancel = confirm_input(
        &ledger,
        Draft {
            scope: scope(Account::World),
            change: Change::Cancel,
        },
    )
    .await;
    sqlx::raw_sql("CREATE TRIGGER abort_adjustment AFTER INSERT ON period_usage_adjustments BEGIN SELECT RAISE(ABORT,'synthetic fault'); END;")
        .execute(&ledger.pool).await.unwrap();
    assert!(ledger.confirm_adjustment(&cancel).await.is_err());
    assert_eq!(detail(&ledger, Account::World).await.history.len(), 1);
    sqlx::raw_sql("DROP TRIGGER abort_adjustment")
        .execute(&ledger.pool)
        .await
        .unwrap();
    ledger.confirm_adjustment(&cancel).await.unwrap();
    ledger.close().await;

    let reopened = ResourceLedger::open(&path)
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    assert_eq!(
        reopened
            .confirm_adjustment(&input)
            .await
            .unwrap()
            .delta
            .as_deref(),
        Some("7")
    );
    let report = detail(&reopened, Account::World).await;
    assert_eq!(report.status, Status::Cancelled);
    assert_eq!(report.history.len(), 2);
    assert_eq!(
        report.history[0].previous_id.as_deref(),
        Some(input.operation_id.as_str())
    );
    for delta in [
        "0",
        "-0",
        "+0",
        "001",
        "1.1",
        "1e2",
        "1000000000001",
        "-9223372036854775808",
        "-1",
    ] {
        assert!(
            matches!(
                reopened.preview_adjustment(&draft(delta, true)).await,
                Err(Error::InvalidInput)
            ),
            "{delta}"
        );
    }
}

#[tokio::test]
async fn companion_reference_preserves_held_reservations_and_account_guard() {
    use crate::observation_companion::account;
    let ledger = ResourceLedger::memory()
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    seed(&ledger).await;
    sqlx::raw_sql(
        "INSERT INTO connections VALUES('local-fixture',1,'{\"id\":\"local-fixture\",\"revision\":1}');
         UPDATE companion_periods SET consumed=30,held=50;
         INSERT INTO companion_executions(
            id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,
            upper,used_ms,communication,result,reported,known,accounted,settlement,coverage
         )
         SELECT 'settled',world_id,id,'Chat','local-fixture','fixture','profile','model',1,35,1,
                'Response','Valid',30,30,30,'Settled','[]' FROM companion_periods
         UNION ALL
         SELECT 'late',world_id,id,'Diary','local-fixture','fixture','profile','model',1,50,2,
                'Claimed','Unavailable',NULL,NULL,0,'Held','[]' FROM companion_periods;",
    ).execute(&ledger.pool).await.unwrap();
    let mut draft = draft("-10", true);
    draft.scope.account = Account::Companion;
    let input = confirm_input(&ledger, draft).await;
    ledger.confirm_adjustment(&input).await.unwrap();
    let reference = detail(&ledger, Account::Companion).await;
    assert_eq!(reference.reference, "20");
    assert_eq!(reference.unknown, 1);
    assert_eq!(reference.remaining, Some(Some("0".into())));
    let held: i64 = sqlx::query_scalar("SELECT held FROM companion_periods WHERE id=?")
        .bind(PERIOD)
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(held, 50);
    assert_eq!(detail(&ledger, Account::World).await.settled, "0");

    account::record(&ledger, "late", "Response", "Valid", Some(40), None)
        .await
        .unwrap();
    assert_eq!(detail(&ledger, Account::Companion).await.known_unsettled, 1);
    assert!(!account::settle(&ledger, "late").await.unwrap());
    let resolved = detail(&ledger, Account::Companion).await;
    assert_eq!(
        (resolved.status, resolved.reference, resolved.remaining),
        (Status::Resolved, "70".into(), Some(Some("10".into())))
    );
}

#[tokio::test]
async fn current_usage_facts_survive_close_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("current-usage.sqlite3");
    let ledger = ResourceLedger::open(&path).await.unwrap();
    seed(&ledger).await;
    // Seed historical rows directly. No execution or settlement is started.
    dispatched(&ledger, FIRST).await;
    known(&ledger, FIRST, 13).await;
    dispatched(&ledger, SECOND).await;
    sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Interrupted')")
        .bind(SECOND)
        .execute(&ledger.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Unknown',NULL,'{}')")
        .bind(SECOND)
        .execute(&ledger.pool)
        .await
        .unwrap();

    let schema_query = "SELECT version FROM resource_schema ORDER BY version";
    let versions: Vec<i64> = sqlx::query_scalar(schema_query)
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(versions, (1..=SCHEMAS.len() as i64).collect::<Vec<_>>());
    let usage_query = "SELECT execution_id,status,total,evidence
                       FROM resource_usage_facts ORDER BY execution_id";
    let before: Vec<(String, String, Option<i64>, String)> = sqlx::query_as(usage_query)
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
    let reported = json!({
        "input": {"tokens": 13, "source": "Reported"},
        "output": {"tokens": 0, "source": "Reported"},
    });
    assert_eq!(
        before,
        vec![
            (FIRST.into(), "Known".into(), Some(13), reported.to_string()),
            (SECOND.into(), "Unknown".into(), None, "{}".into()),
        ]
    );
    ledger.close().await;

    let reopened = ResourceLedger::open(&path).await.unwrap();
    let reopened_versions: Vec<i64> = sqlx::query_scalar(schema_query)
        .fetch_all(&reopened.pool)
        .await
        .unwrap();
    assert_eq!(reopened_versions, versions);
    let after: Vec<(String, String, Option<i64>, String)> = sqlx::query_as(usage_query)
        .fetch_all(&reopened.pool)
        .await
        .unwrap();
    assert_eq!(after, before);
    reopened.close().await;
}

#[tokio::test]
async fn v75_migration_rolls_back_then_retries_without_changing_existing_facts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("migration.sqlite3");
    let ledger = ResourceLedger::open(&path)
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    seed(&ledger).await;
    dispatched(&ledger, FIRST).await;
    known(&ledger, FIRST, 13).await;
    ledger.settle_world(FIRST).await.unwrap();
    let before: String = sqlx::query_scalar(
        "SELECT json_array(execution_id,status,total,evidence) FROM resource_usage_facts",
    )
    .fetch_one(&ledger.pool)
    .await
    .unwrap();
    sqlx::raw_sql(
        "DROP TRIGGER companion_approval_revoked_after_retirement;
         DROP TABLE companion_approvals;
         DROP TRIGGER clear_companion_model_after_retirement;
         ALTER TABLE companion_profile DROP COLUMN model_profile_id;
         DROP INDEX companion_period_execution_lookup;
         DROP TABLE period_usage_adjustments;
         DELETE FROM resource_schema WHERE version IN (76,77,78);
         CREATE INDEX companion_period_execution_lookup ON companion_executions(id);",
    )
    .execute(&ledger.pool)
    .await
    .unwrap();
    ledger.close().await;
    assert!(ResourceLedger::open(&path).await.is_err());
    let raw = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let (tip, created): (i64, bool) = sqlx::query_as("SELECT max(version),EXISTS(SELECT 1 FROM sqlite_schema WHERE name='period_usage_adjustments') FROM resource_schema")
        .fetch_one(&raw).await.unwrap();
    assert_eq!((tip, created), (75, false));
    sqlx::raw_sql("DROP INDEX companion_period_execution_lookup")
        .execute(&raw)
        .await
        .unwrap();
    raw.close().await;

    let upgraded = ResourceLedger::open(&path).await.unwrap();
    let after: String = sqlx::query_scalar(
        "SELECT json_array(execution_id,status,total,evidence) FROM resource_usage_facts",
    )
    .fetch_one(&upgraded.pool)
    .await
    .unwrap();
    assert_eq!(before, after);
    let view = detail(&upgraded, Account::World).await;
    assert_eq!(
        (view.settled, view.reference, view.status),
        ("13".into(), "13".into(), Status::None)
    );
}

#[tokio::test]
async fn usage_review_pages_old_unknown_after_one_hundred_newer_entries() {
    use crate::resource_player::administration::{usage_review_page, UsageReviewQuery};
    let ledger = ResourceLedger::memory()
        .await
        .unwrap()
        .with_settlement_clock(FixedClock);
    seed(&ledger).await;
    dispatched(&ledger, FIRST).await;
    known(&ledger, FIRST, 30).await;
    dispatched(&ledger, SECOND).await;
    for index in 0..105 {
        let id = uuid::Uuid::from_u128(2000 + index).to_string();
        dispatched(&ledger, &id).await;
    }
    let older = usage_review_page(
        &ledger,
        &UsageReviewQuery {
            world_id: Some(WORLD.into()),
            page: 5,
        },
    )
    .await
    .unwrap();
    assert!(!older.has_more);
    assert_eq!(older.executions.len(), 7);
    assert_eq!(older.executions[5].execution_id, SECOND);
    assert_eq!(older.executions[5].status, "Unknown");
    assert_eq!(older.executions[6].execution_id, FIRST);
    assert_eq!(older.executions[6].status, "PendingSettlement");
    let other = usage_review_page(
        &ledger,
        &UsageReviewQuery {
            world_id: Some(OTHER.into()),
            page: 0,
        },
    )
    .await
    .unwrap();
    assert!(other.executions.is_empty());
}
