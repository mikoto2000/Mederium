use super::*;

const WORLD: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";
const PERIOD: &str = "33333333-3333-4333-8333-333333333333";
const PREVIOUS: &str = "44444444-4444-4444-8444-444444444444";
const OTHER_PERIOD: &str = "55555555-5555-4555-8555-555555555555";
const NOW: i64 = 366 * 86_400_000;

struct FixedClock(i64);
impl mederium_engine::Clock for FixedClock {
    fn monotonic_millis(&self) -> u64 {
        0
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(self.0 / 1000)
    }
}

async fn seed_worlds(ledger: &ResourceLedger) {
    let mut tx = ledger.pool.begin().await.unwrap();
    for (world, period, selected) in [(WORLD, PERIOD, Some(1)), (OTHER, OTHER_PERIOD, None)] {
        sqlx::query("INSERT INTO worlds (id,revision,singleton,data) VALUES (?,1,?,json_object('id',?,'revision',1,'name','synthetic'))")
            .bind(world).bind(selected).bind(world).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,current_period,alert_enabled,alert_threshold) VALUES (?,1,'Uncapped',NULL,'Manual','UTC',?,0,20)")
            .bind(world).bind(period).execute(&mut *tx).await.unwrap();
    }
    for (world, period, start) in [
        (WORLD, PERIOD, 1000),
        (WORLD, PREVIOUS, 0),
        (OTHER, OTHER_PERIOD, 0),
    ] {
        sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,cycle,timezone,consumed,held,revision) VALUES (?,?,?,'Manual','UTC',0,0,1)")
            .bind(period).bind(world).bind(start).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
}

async fn seed_executions(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    period: &str,
    prefix: &str,
    count: i64,
) {
    sqlx::query(
        "WITH RECURSIVE rows(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM rows WHERE n<?)
         INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms)
         SELECT ?||printf('%08d',n),'fixture',?,?,'World','Decision',1,'{}',n FROM rows",
    ).bind(count).bind(prefix).bind(world).bind(period)
        .execute(&mut **tx).await.unwrap();
}

async fn seed_history(ledger: &ResourceLedger, count: i64, days: i64) {
    let mut tx = ledger.pool.begin().await.unwrap();
    seed_executions(&mut tx, WORLD, PERIOD, "used-", count).await;
    seed_executions(&mut tx, WORLD, PREVIOUS, "other-period-", 120).await;
    seed_executions(&mut tx, OTHER, OTHER_PERIOD, "other-world-", 120).await;

    // Seed the relevant evidence tables at realistic cardinality. Evidence
    // payloads are intentionally simple and do not contribute to the chart.
    sqlx::raw_sql(
        "INSERT INTO resource_send_intents SELECT id,created_ms FROM resource_executions;
         INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) SELECT execution_id,recorded_ms FROM resource_send_intents;
         INSERT INTO resource_communication_facts SELECT execution_id,'Response' FROM resource_dispatch_claims;
         INSERT INTO resource_required_accounts SELECT id,'World' FROM resource_executions;"
    ).execute(&mut *tx).await.unwrap();
    let big = 9_007_199_254_740_994_i64;
    sqlx::query(
        "INSERT INTO resource_usage_facts
        SELECT id,'Known',CASE WHEN period_id=? AND created_ms=? THEN ? ELSE 1 END,'{}'
        FROM resource_executions",
    )
    .bind(PERIOD)
    .bind(count - 1)
    .bind(big)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::raw_sql("INSERT INTO resource_account_receipts SELECT execution_id,'World',total,total,0,0 FROM resource_usage_facts")
        .execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO resource_world_settlement_times
         SELECT e.period_id,e.created_ms+1,e.id,1,
            CASE WHEN e.period_id=? THEN 1000+(e.created_ms*?*86400/?)*1000 ELSE e.created_ms*1000 END,
            r.delta
         FROM resource_executions e JOIN resource_account_receipts r ON r.execution_id=e.id AND r.account='World'")
        .bind(PERIOD).bind(days).bind(count).execute(&mut *tx).await.unwrap();
    let corrected = format!("used-{:08}", count - 1);
    sqlx::query("INSERT INTO resource_usage_reviews VALUES ('review',?,'session',0,1,1,?,'{}','ProviderStatement')")
        .bind(&corrected).bind(big - 2).execute(&mut *tx).await.unwrap();
    sqlx::raw_sql("INSERT INTO resource_commands VALUES ('correct','ApproveUsage','{}','{}')")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_revisions VALUES (?,2,?,'{}','review','correct')")
        .bind(&corrected)
        .bind(big - 2)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_account_adjustments VALUES (?,'World',2,?,-2,0,0)")
        .bind(&corrected)
        .bind(big - 2)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_world_settlement_times VALUES (?,?,?,2,?,-2)")
        .bind(PERIOD)
        .bind(count + 2)
        .bind(&corrected)
        .bind(days * 86_400_000 + 2000)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE world_token_periods SET revision=?,consumed=? WHERE id=?")
        .bind(count + 2)
        .bind(count - 3 + big)
        .bind(PERIOD)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn indexed_window_aggregation_ignores_other_periods_and_preserves_extrema() {
    let ledger = ResourceLedger::memory()
        .await
        .unwrap()
        .with_settlement_clock(FixedClock(NOW));
    seed_worlds(&ledger).await;
    seed_history(&ledger, 600, 180).await;
    let chart = ledger.world_usage_chart(WORLD, PERIOD).await.unwrap();
    assert!(!chart.pending);
    let series = chart.series.unwrap();
    assert!(series.interval_ms.is_some());
    assert!(series.points.len() <= 482);
    let expected = 598_i64 + 9_007_199_254_740_994 - 1;
    let peak = (expected + 2).to_string();
    assert!(series.points.iter().any(|point| point.consumed == peak));
    assert_eq!(series.points.first().unwrap().consumed, "0");
    assert_eq!(series.points.last().unwrap().consumed, expected.to_string());
    assert_eq!(chart.consumed, expected.to_string());
    assert!(ledger.world_usage_chart(OTHER, OTHER_PERIOD).await.is_err());
    assert!(ledger.world_usage_chart(WORLD, PREVIOUS).await.is_err());
    let mut tx = ledger.pool.begin().await.unwrap();
    sqlx::query("UPDATE worlds SET singleton=NULL WHERE id=?")
        .bind(WORLD)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE worlds SET singleton=1 WHERE id=?")
        .bind(OTHER)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE world_token_periods SET consumed=120,revision=121 WHERE id=?")
        .bind(OTHER_PERIOD)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(ledger.world_usage_chart(WORLD, PERIOD).await.is_err());
    let selected = ledger.world_usage_chart(OTHER, OTHER_PERIOD).await.unwrap();
    assert_eq!(
        selected.series.unwrap().points.last().unwrap().consumed,
        "120"
    );

    let plan = // Only the product's static SQL is prefixed; identifiers remain bound.
    sqlx::query(sqlx::AssertSqlSafe(format!("EXPLAIN QUERY PLAN {SETTLEMENT_BATCH}")))
        .bind(PERIOD)
        .bind(1)
        .bind(BATCH_SIZE)
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
    let details: Vec<&str> = plan
        .iter()
        .map(|row| row.get::<&str, _>("detail"))
        .collect();
    assert!(
        details
            .iter()
            .any(|detail| detail.contains("USING PRIMARY KEY (period_id=? AND period_revision>?)")),
        "{details:?}"
    );
    assert!(
        !details.iter().any(|detail| detail.contains("TEMP B-TREE")),
        "{details:?}"
    );
    let plan = sqlx::query(sqlx::AssertSqlSafe(format!(
        "EXPLAIN QUERY PLAN {WORLD_USAGE_PENDING}"
    )))
    .bind(WORLD)
    .bind(PERIOD)
    .fetch_all(&ledger.pool)
    .await
    .unwrap();
    let details: Vec<&str> = plan
        .iter()
        .map(|row| row.get::<&str, _>("detail"))
        .collect();
    assert!(
        details.iter().any(|detail| detail
            .contains("resource_executions_world_period (world_id=? AND period_id=?)")),
        "{details:?}"
    );
}

#[tokio::test]
async fn abnormal_chart_history_fails_without_losing_the_confirmed_total() {
    for (first, second, consumed) in [
        (None, Some(3000), 20),
        (Some(3000), Some(2000), 20),
        (Some(2000), Some(NOW + 1000), 20),
        (Some(2000), Some(3000), 21),
    ] {
        let ledger = ResourceLedger::memory()
            .await
            .unwrap()
            .with_settlement_clock(FixedClock(NOW));
        seed_worlds(&ledger).await;
        let mut tx = ledger.pool.begin().await.unwrap();
        seed_executions(&mut tx, WORLD, PERIOD, "x-", 2).await;
        for (revision, at) in [(2, first), (3, second)] {
            sqlx::query("INSERT INTO resource_world_settlement_times SELECT ?,?,id,1,?,10 FROM resource_executions WHERE created_ms=?")
                .bind(PERIOD).bind(revision).bind(at).bind(revision - 1)
                .execute(&mut *tx).await.unwrap();
        }
        sqlx::query("UPDATE world_token_periods SET consumed=?,revision=3 WHERE id=?")
            .bind(consumed)
            .bind(PERIOD)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let chart = ledger.world_usage_chart(WORLD, PERIOD).await.unwrap();
        assert_eq!(chart.consumed, consumed.to_string());
        assert!(chart.series.is_none(), "{first:?}/{second:?}/{consumed}");
    }
}

#[test]
fn same_second_deltas_are_applied_in_order_and_grouped_before_plotting() {
    let mut series = Series::new(1000, 5000);
    series.apply(1000, 1000).unwrap();
    series.apply(1000, -750).unwrap();
    let series = series.finish(250).unwrap();
    assert_eq!(series.points.len(), 3);
    assert_eq!(series.points[0].consumed, "0");
    assert_eq!(series.points[1].consumed, "250");
    assert_eq!(series.points[2].at_ms, 5000);
}

#[tokio::test]
#[ignore = "isolated long-run fixture; run alone when the machine is idle"]
async fn world_chart_long_period_measurement() {
    for (count, days) in [(100_000_i64, 180_i64), (1_000_000, 365)] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("chart-long.db");
        let ledger = ResourceLedger::open(&path)
            .await
            .unwrap()
            .with_settlement_clock(FixedClock(days * 86_400_000 + 3000));
        seed_worlds(&ledger).await;
        seed_history(&ledger, count, days).await;
        ledger.close().await;
        let ledger = ResourceLedger::open(&path)
            .await
            .unwrap()
            .with_settlement_clock(FixedClock(days * 86_400_000 + 3000));
        let mut chart_times = Vec::new();
        let runs = if count == 100_000 { 20 } else { 3 };
        for _ in 0..runs {
            let start = std::time::Instant::now();
            let chart = ledger.world_usage_chart(WORLD, PERIOD).await.unwrap();
            chart_times.push(start.elapsed());
            let points = &chart.series.as_ref().unwrap().points;
            assert!(points.len() <= 482);
            assert_eq!(
                points.last().unwrap().consumed,
                (count - 2 + 9_007_199_254_740_993).to_string()
            );
            let bytes = serde_json::to_vec(&chart).unwrap().len();
            assert!(bytes <= 128 * 1024);
        }
        eprintln!(
            "world chart {count} rows, {days} days, reopen cold ms and warm ms: {chart_times:?}"
        );
        if count == 100_000 {
            let mut baseline = Vec::new();
            let mut overlap = Vec::new();
            for i in 0..20 {
                let standalone = format!("99999999-9999-4999-8999-{:012}", i * 2);
                let concurrent = format!("99999999-9999-4999-8999-{:012}", i * 2 + 1);
                seed_pending_settlement(&ledger, &standalone).await;
                let started = std::time::Instant::now();
                assert_eq!(ledger.settle_world(&standalone).await.unwrap().delta, 1);
                baseline.push(started.elapsed());

                seed_pending_settlement(&ledger, &concurrent).await;
                let (chart, elapsed) =
                    tokio::join!(ledger.world_usage_chart(WORLD, PERIOD), async {
                        let started = std::time::Instant::now();
                        assert_eq!(ledger.settle_world(&concurrent).await.unwrap().delta, 1);
                        started.elapsed()
                    });
                overlap.push(elapsed);
                let chart = chart.unwrap();
                assert_eq!(
                    chart.series.unwrap().points.last().unwrap().consumed,
                    chart.consumed
                );
            }
            baseline.sort_unstable();
            overlap.sort_unstable();
            eprintln!(
                "world chart 100000 rows settlement p95 without/with parallel chart: {:?} / {:?}",
                baseline[18], overlap[18]
            );
        }
        ledger.close().await;
    }
}

async fn seed_pending_settlement(ledger: &ResourceLedger, id: &str) {
    let mut tx = ledger.pool.begin().await.unwrap();
    sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms) VALUES (?,'fixture',?,?,'World','Decision',1,'{}',1000)")
        .bind(id).bind(WORLD).bind(PERIOD).execute(&mut *tx).await.unwrap();
    for statement in [
        "INSERT INTO resource_send_intents(execution_id,recorded_ms) VALUES (?,1000)",
        "INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES (?,1000)",
        "INSERT INTO resource_communication_facts(execution_id,status) VALUES (?,'Response')",
        "INSERT INTO resource_usage_facts(execution_id,status,total,evidence) VALUES (?,'Known',1,'{}')",
        "INSERT INTO resource_required_accounts(execution_id,account) VALUES (?,'World')",
    ] {
        sqlx::query(statement).bind(id).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
}
