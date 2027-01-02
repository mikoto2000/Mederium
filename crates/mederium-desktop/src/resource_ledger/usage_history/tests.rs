use super::*;
use crate::{generation2::Generation2Store, resource_player::PlayerUsageEvidence};
use mederium_domain::budget::ClockReading;
use serde_json::{json, Value};

const A: &str = "11111111-1111-4111-8111-111111111111";
const B: &str = "11111111-1111-4111-8111-111111111112";
const PLACE_A: &str = "22222222-2222-4222-8222-222222222221";
const PLACE_B: &str = "22222222-2222-4222-8222-222222222222";
const CONNECTION: &str = "33333333-3333-4333-8333-333333333333";
const OTHER_CONNECTION: &str = "33333333-3333-4333-8333-333333333334";
const PROFILE: &str = "44444444-4444-4444-8444-444444444444";

fn query(world: &str, kind: Option<UsageKind>) -> UsageHistoryQuery {
    UsageHistoryQuery {
        filter: UsageHistoryFilter {
            world_id: Some(world.into()),
            kind,
            from_ms: "1000".into(),
            to_ms: "2000".into(),
            connection_id: None,
            model_id: None,
        },
        after: None,
        search_id: None,
    }
}

async fn fixture() -> Generation2Store {
    seed_fixture(Generation2Store::memory().await.unwrap()).await
}

async fn seed_fixture(store: Generation2Store) -> Generation2Store {
    let ledger = store.resources();
    for (world, place) in [(A, PLACE_A), (B, PLACE_B)] {
        sqlx::query("INSERT INTO worlds VALUES(?1,1,NULL,json_object('id',?1,'revision',1,'name','Same world'))")
            .bind(world).execute(&ledger.pool).await.unwrap();
        sqlx::query("INSERT INTO places VALUES(?1,1,?2,json_object('id',?1,'revision',1,'worldId',?2,'name','Same place'))")
            .bind(place).bind(world).execute(&ledger.pool).await.unwrap();
        sqlx::query(
            "INSERT INTO companion_periods(id,world_id,capacity,starts_ms) VALUES(?1,?1,1000,0)",
        )
        .bind(world)
        .execute(&ledger.pool)
        .await
        .unwrap();
        ledger
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                world,
                0,
                WorldConfiguration {
                    policy: Policy::Capped {
                        capacity: 1000,
                        cycle: Cycle::Manual,
                    },
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                0,
            )
            .await
            .unwrap();
    }
    for id in [CONNECTION, OTHER_CONNECTION] {
        store
            .save_connection(crate::catalog::ConnectionDto {
                id: id.into(),
                name: "Same connection".into(),
                url: "https://fixture.invalid/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                 VALUES('place-a',1,json_object('worldId',?,'placeId',?),'[]','spoken')",
    )
    .bind(A)
    .bind(PLACE_A)
    .execute(&ledger.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                 VALUES('place-b',2,json_object('worldId',?,'placeId',?),'[]','spoken')",
    )
    .bind(B)
    .bind(PLACE_B)
    .execute(&ledger.pool)
    .await
    .unwrap();
    store
}

async fn companion(
    store: &Generation2Store,
    world: &str,
    at: i64,
    state: &str,
    total: Option<i64>,
) -> String {
    let pool = &store.resources().pool;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO companion_executions
        (id,world_id,place_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,reported,coverage)
        VALUES(?1,?2,?3,?2,'Diary',?4,'=1, original',?5,'old-model',1,100,?6,?7,?8,?8,'{}')")
        .bind(&id).bind(world).bind((world == A && at == 1001).then_some(PLACE_A))
        .bind(CONNECTION).bind(PROFILE).bind(at).bind(state).bind(total).execute(pool).await.unwrap();
    id
}

struct Generation<'a> {
    at: i64,
    purpose: &'a str,
    turn: Option<&'a str>,
    state: &'a str,
    total: Option<i64>,
    evidence: Value,
}

async fn generation(store: &Generation2Store, world: &str, value: Generation<'_>) -> String {
    let ledger = store.resources();
    let id = uuid::Uuid::new_v4().to_string();
    let period = ledger.world(world).await.unwrap().unwrap().period_id;
    let connection_test = value.purpose == "ConnectionTest";
    let identity = json!({"profileId": PROFILE, "connectionId": CONNECTION,
        "connectionName": "=1, original", "modelId": "old-model",
        "modelName": "Archived", "payloadSha256":"PRIVATE_EXECUTION_FIELD"});
    sqlx::query(
        "INSERT INTO resource_executions
        (id,cohort_id,world_id,period_id,turn_id,scope,purpose,configuration_revision,identity,
         input_upper,output_upper,reservation_total,bound_evidence,created_ms)
        VALUES(?1,?1,?2,?3,?4,?5,?6,?7,?8,300,100,400,'VerifiedEnvelope',?9)",
    )
    .bind(&id)
    .bind(world)
    .bind((!connection_test).then_some(period))
    .bind(value.turn)
    .bind(if connection_test {
        "ConnectionTest"
    } else {
        "World"
    })
    .bind(value.purpose)
    .bind((!connection_test).then_some(1_i64))
    .bind(identity.to_string())
    .bind(value.at)
    .execute(&ledger.pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,1000)")
        .bind(&id)
        .execute(&ledger.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,1000)")
        .bind(&id)
        .execute(&ledger.pool)
        .await
        .unwrap();
    if matches!(value.state, "Response" | "Interrupted") {
        sqlx::query("INSERT INTO resource_communication_facts VALUES(?,?)")
            .bind(&id)
            .bind(value.state)
            .execute(&ledger.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_usage_facts VALUES(?,?,?,?)")
            .bind(&id)
            .bind(if value.total.is_some() {
                "Known"
            } else {
                "Unknown"
            })
            .bind(value.total)
            .bind(value.evidence.to_string())
            .execute(&ledger.pool)
            .await
            .unwrap();
    }
    id
}

async fn read(store: &Generation2Store, query: &UsageHistoryQuery) -> Value {
    serde_json::to_value(store.resources().read_usage_history(query).await.unwrap()).unwrap()
}

#[tokio::test]
async fn mixed_history_separates_missing_unknown_metadata_and_legacy_adjustments() {
    let store = fixture().await;
    let pool = &store.resources().pool;
    let observed = json!({"input":{"tokens":60,"source":"Reported"},"output":{"tokens":40,"source":"Reported"},"reported":{"cachedInput":20,"reasoningOutput":10},"private":"PRIVATE_BODY"});
    for (at, purpose, turn, state, total, evidence) in [
        (
            1000,
            "Decision",
            Some("place-a"),
            "Response",
            Some(100),
            observed.clone(),
        ),
        (
            1001,
            "Utterance",
            Some("place-b"),
            "Response",
            Some(30),
            json!({"input":{"tokens":20,"source":"Tokenizer"},"output":{"tokens":10,"source":"Reported"}}),
        ),
        (
            1002,
            "Summary",
            None,
            "Response",
            None,
            json!({"input":{"tokens":20,"source":"Reported"}}),
        ),
        (1003, "Utterance", None, "Interrupted", None, json!({})),
        (
            1009,
            "Stamina",
            None,
            "Response",
            Some(0),
            json!({"input":{"tokens":0,"source":"Reported"},"output":{"tokens":0,"source":"Reported"}}),
        ),
        (
            1010,
            "ConnectionTest",
            None,
            "Response",
            Some(0),
            json!({"input":{"tokens":0,"source":"Reported"},"output":{"tokens":0,"source":"Reported"}}),
        ),
        (
            2000,
            "Decision",
            None,
            "Response",
            Some(100),
            observed.clone(),
        ),
    ] {
        generation(
            &store,
            A,
            Generation {
                at,
                purpose,
                turn,
                state,
                total,
                evidence,
            },
        )
        .await;
    }
    generation(
        &store,
        B,
        Generation {
            at: 1000,
            purpose: "Decision",
            turn: Some("place-b"),
            state: "Response",
            total: Some(100),
            evidence: observed,
        },
    )
    .await;

    companion(&store, A, 1001, "Response", Some(60)).await;
    let corrected = companion(&store, A, 1004, "Response", Some(25)).await;
    sqlx::query(
        "INSERT INTO companion_usage_corrections VALUES('statement',?,24,0,25,'ProviderStatement')",
    )
    .bind(&corrected)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE companion_executions SET usage_revision=1 WHERE id=?")
        .bind(&corrected)
        .execute(pool)
        .await
        .unwrap();
    companion(&store, A, 1005, "Response", None).await;
    companion(&store, A, 1006, "NotDispatched", Some(0)).await;
    companion(&store, B, 1001, "Response", Some(200)).await;
    sqlx::query(
        "INSERT INTO resource_model_list_claims VALUES('list',?,1,'Same connection',1007,?,NULL)",
    )
    .bind(OTHER_CONNECTION)
    .bind(A)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resource_model_list_outcomes VALUES('list','Completed',200,2048)")
        .execute(pool)
        .await
        .unwrap();
    let all = query(A, None);
    let before = read(&store, &all).await;
    assert_eq!(before["rowCount"], "11");
    assert_eq!(
        before["totals"],
        json!({
            "known":"215","reported":"100","statement":"25","estimated":"30","unrecorded":"60",
            "requests":"9","metadata":"1","missing":"1","partial":"3","unresolved":"1","transmissionUnknown":"1"
        })
    );
    let rows = before["rows"].as_array().unwrap();
    assert_eq!(rows[0]["placeId"], PLACE_A);
    assert_eq!(rows[0]["cachedInput"], "20");
    assert_eq!(
        rows.iter().find(|r| r["purpose"] == "Utterance").unwrap()["placeScope"],
        "Unknown"
    );
    assert_eq!(
        rows.iter().find(|r| r["purpose"] == "Summary").unwrap()["input"],
        "20"
    );
    assert_eq!(
        rows.iter().find(|r| r["transmission"] == "Unsent").unwrap()["total"],
        Value::Null
    );
    let measured_zero = rows.iter().find(|r| r["purpose"] == "Stamina").unwrap();
    assert_eq!(
        (
            measured_zero["total"].as_str(),
            measured_zero["totalSource"].as_str()
        ),
        (Some("0"), Some("Reported"))
    );
    assert_eq!(
        read(&store, &query(A, Some(UsageKind::Observation))).await["totals"]["known"],
        "130"
    );
    assert_eq!(
        read(&store, &query(A, Some(UsageKind::Companion))).await["totals"]["known"],
        "85"
    );
    assert_eq!(
        read(&store, &query(A, Some(UsageKind::Metadata))).await["totals"]["known"],
        Value::Null
    );
    assert_eq!(
        read(&store, &query(B, None)).await["totals"]["known"],
        "300"
    );
    let mut filtered = query(A, None);
    filtered.filter.model_id = Some("old-model".into());
    filtered.filter.connection_id = Some(OTHER_CONNECTION.into());
    assert_eq!(read(&store, &filtered).await["rowCount"], "0");
    filtered.filter.connection_id = Some(CONNECTION.into());
    assert_eq!(read(&store, &filtered).await["rowCount"], "10");

    sqlx::query("INSERT INTO period_usage_adjustments VALUES
        (1,'adjustment',?1,'Companion',?1,NULL,1200,50,'PRIVATE_ADJUSTMENT',60,110,NULL,'[]','{}'),
        (2,'cancel',?1,'Companion',?1,'adjustment',1201,NULL,'PRIVATE_CANCELLATION',60,60,NULL,'[]','{}')")
        .bind(A).execute(pool).await.unwrap();
    assert_eq!(read(&store, &all).await, before);
    let csv = String::from_utf8(
        store
            .resources()
            .usage_history_csv(&all.filter)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("\"'=1, original\""));
    assert!(!csv.contains("PRIVATE_"));
    assert!(!before.to_string().contains("PRIVATE_"));

    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE worlds SET singleton=1 WHERE id=?")
        .bind(A)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO world_purge_guard VALUES(1,?)")
        .bind(A)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE worlds SET singleton=NULL,data=json_object('id',id,'revision',revision) WHERE id=?",
    )
    .bind(A)
    .execute(pool)
    .await
    .unwrap();
    let retired = read(&store, &all).await;
    assert_eq!(retired["companionAvailable"], false);
    assert_eq!(retired["totals"]["known"], "130");
    assert!(retired["rows"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["placeId"].is_null()));
    let companion_only = query(A, Some(UsageKind::Companion));
    assert!(matches!(
        store.resources().read_usage_history(&companion_only).await,
        Err(Error::InvalidInput)
    ));
    assert!(matches!(
        store
            .resources()
            .usage_history_csv(&companion_only.filter)
            .await,
        Err(Error::InvalidInput)
    ));
    assert!(matches!(
        store.companion_usage_page(A, None, None).await,
        Err(Error::InvalidInput)
    ));
}

#[tokio::test]
async fn statement_updates_original_position_without_resolving_communication() {
    let store = fixture().await;
    let ledger = store.resources();
    let execution = generation(
        &store,
        A,
        Generation {
            at: 1200,
            purpose: "Decision",
            turn: None,
            state: "Interrupted",
            total: None,
            evidence: json!({}),
        },
    )
    .await;
    companion(&store, A, 1200, "Response", Some(215)).await;
    let query = query(A, None);
    let before = read(&store, &query).await;
    assert_eq!(before["totals"]["known"], "215");
    let session = ledger.clock_session().await.unwrap();
    for (index, (tokens, expected)) in [(40, "255"), (35, "250")].into_iter().enumerate() {
        let clock = ClockReading {
            utc_ms: 1900,
            monotonic_ms: index as u64,
        };
        let usage = PlayerUsageEvidence {
            input: tokens.to_string(),
            output: "0".into(),
        }
        .normalized()
        .unwrap();
        let review = ledger
            .prepare_usage_review(
                &execution,
                usage,
                QuantityEvidenceSource::ProviderStatement,
                &session,
                clock,
            )
            .await
            .unwrap();
        ledger
            .approve_usage_review(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                &session,
                clock,
            )
            .await
            .unwrap();
        let now = read(&store, &query).await;
        assert_eq!(now["totals"]["known"], expected);
        assert_eq!(now["rowCount"], "2");
        assert_eq!(now["totals"]["transmissionUnknown"], "1");
        assert_eq!(now["rows"][1]["acceptedMs"], "1200");
        assert_eq!(now["rows"][1]["transmission"], "Interrupted");
        assert_eq!(now["rows"][1]["totalSource"], "Statement");
        assert_eq!(
            now["points"].as_array().unwrap().last().unwrap()["known"],
            expected
        );
    }
    let old = ledger.usage_history(&execution).await.unwrap();
    assert_eq!(
        old.into_iter().map(|row| row.total).collect::<Vec<_>>(),
        vec![None, Some(40), Some(35)]
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&ledger.pool)
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn all_four_ledgers_use_the_same_half_open_interval_for_history_and_csv() {
    let store = fixture().await;
    let ledger = store.resources();
    let pool = &ledger.pool;
    let period = ledger.world(A).await.unwrap().unwrap().period_id;

    for (at, total) in [(999, 400), (1000, 10), (1999, 20), (2000, 500)] {
        generation(
            &store,
            A,
            Generation {
                at,
                purpose: "Decision",
                turn: None,
                state: "Response",
                total: Some(total),
                evidence: json!({}),
            },
        )
        .await;
        companion(&store, A, at, "Response", Some(total * 10)).await;

        // The schema allows an empty text ID, including at the first included instant.
        let count_id = if at == 1000 {
            String::new()
        } else {
            format!("count-{at}")
        };
        sqlx::query(
            "INSERT INTO resource_metadata_counts
             VALUES(?1,?2,json_object('connectionId',?3),printf('%064d',1),printf('%064d',2),
                    16,'fixture',0,?4,0,1)",
        )
        .bind(&count_id)
        .bind(format!("request-{at}"))
        .bind(CONNECTION)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO resource_metadata_context VALUES(?1,?2,?3,'World')")
            .bind(&count_id)
            .bind(A)
            .bind(&period)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_metadata_claims VALUES(?1,?2)")
            .bind(&count_id)
            .bind(at)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_metadata_completions VALUES(?1,'Complete',1)")
            .bind(&count_id)
            .execute(pool)
            .await
            .unwrap();

        let list_id = format!("list-{at}");
        sqlx::query(
            "INSERT INTO resource_model_list_claims VALUES(?1,?2,1,'Synthetic',?3,?4,NULL)",
        )
        .bind(&list_id)
        .bind(CONNECTION)
        .bind(at)
        .bind(A)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO resource_model_list_outcomes VALUES(?1,'Completed',200,2048)")
            .bind(&list_id)
            .execute(pool)
            .await
            .unwrap();
    }

    let q = query(A, None);
    let report = read(&store, &q).await;
    assert_eq!(report["rowCount"], "8");
    assert_eq!(report["totals"]["known"], "330");
    assert_eq!(report["totals"]["requests"], "4");
    assert_eq!(report["totals"]["metadata"], "4");
    let mut groups: Vec<_> = report["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            (
                group["purpose"].as_str().unwrap(),
                group["totals"]["known"].as_str(),
                group["totals"]["requests"].as_str().unwrap(),
                group["totals"]["metadata"].as_str().unwrap(),
            )
        })
        .collect();
    groups.sort_unstable();
    assert_eq!(
        groups,
        [
            ("Decision", Some("30"), "2", "0"),
            ("Diary", Some("300"), "2", "0"),
            ("InputCount", None, "0", "2"),
            ("ModelList", None, "0", "2"),
        ]
    );
    let expected_rows = [
        ("1000", "Decision"),
        ("1000", "Diary"),
        ("1000", "InputCount"),
        ("1000", "ModelList"),
        ("1999", "Decision"),
        ("1999", "Diary"),
        ("1999", "InputCount"),
        ("1999", "ModelList"),
    ];
    let mut rows: Vec<_> = report["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["acceptedMs"].as_str().unwrap(),
                row["purpose"].as_str().unwrap(),
            )
        })
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, expected_rows);
    let points: Vec<_> = report["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            (
                point["acceptedMs"].as_str().unwrap(),
                point["known"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        points,
        [
            ("1000", "0"),
            ("1000", "110"),
            ("1999", "330"),
            ("2000", "330")
        ]
    );

    let csv = String::from_utf8(ledger.usage_history_csv(&q.filter).await.unwrap()).unwrap();
    let mut exported: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|line| {
            // These columns precede the quoted connection name, which may contain a comma.
            let mut fields = line.split(',').map(|field| field.trim_matches('"'));
            (fields.next().unwrap(), fields.nth(5).unwrap())
        })
        .collect();
    exported.sort_unstable();
    assert_eq!(exported, expected_rows);
}

#[tokio::test]
async fn same_timestamp_pages_csv_and_chart_keep_exact_decimals_and_scope() {
    let store = fixture().await;
    let ledger = store.resources();
    let pool = &ledger.pool;
    sqlx::query("WITH RECURSIVE numbers(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM numbers WHERE n<122)
      INSERT INTO companion_executions
      (id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,reported,coverage)
      SELECT printf('id%04d',n),?1,?1,'Chat',?2,' @formula',?3,printf('model%04d',n),1,100,1000,'Response',
      CASE WHEN n=1 THEN 9007199254740993 ELSE n END,NULL,'{}' FROM numbers")
        .bind(A).bind(CONNECTION).bind(PROFILE).execute(pool).await.unwrap();
    let mut q = query(A, None);
    let mut page_models = Vec::new();
    let mut csv_sum = 0_u128;
    let mut pages = 0;
    loop {
        let report = ledger.read_usage_history(&q).await.unwrap();
        pages += 1;
        assert_eq!(report.totals.known.unwrap().0, 9_007_199_254_748_495);
        assert_eq!(
            report.points.last().unwrap().known.0,
            report.totals.known.unwrap().0
        );
        for row in report.rows {
            page_models.push(row.attribution.model_id.unwrap());
            csv_sum += row.total.unwrap().parse::<u128>().unwrap();
        }
        let Some(cursor) = report.next else { break };
        let mut wrong = query(B, None);
        wrong.after = Some(cursor.clone());
        assert!(matches!(
            ledger.read_usage_history(&wrong).await,
            Err(Error::InvalidInput)
        ));
        let mut wrong = query(A, Some(UsageKind::Companion));
        wrong.after = Some(cursor.clone());
        assert!(matches!(
            ledger.read_usage_history(&wrong).await,
            Err(Error::InvalidInput)
        ));
        let mut absent = cursor.clone();
        absent.position.id = "outside-filter".into();
        q.after = Some(absent);
        assert!(matches!(
            ledger.read_usage_history(&q).await,
            Err(Error::InvalidInput)
        ));
        q.after = Some(cursor);
    }
    assert_eq!(pages, 3);
    assert_eq!(page_models.len(), 122);
    let csv = String::from_utf8(ledger.usage_history_csv(&q.filter).await.unwrap()).unwrap();
    assert_eq!(csv.lines().count(), 123);
    let mut csv_models = Vec::new();
    let total: u128 = csv
        .lines()
        .skip(1)
        .map(|line| {
            let cells: Vec<_> = line
                .split(',')
                .map(|field| field.trim_matches('"'))
                .collect();
            assert_eq!(cells[8], "' @formula");
            csv_models.push(cells[10].to_owned());
            cells[18].parse::<u128>().unwrap()
        })
        .sum();
    assert_eq!(csv_models, page_models);
    assert_eq!(total, csv_sum);
}

#[tokio::test]
async fn export_rejects_the_capacity_limit_without_changing_usage() {
    let store = fixture().await;
    let ledger = store.resources();
    sqlx::query("WITH RECURSIVE numbers(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM numbers WHERE n<340)
        INSERT INTO companion_executions
        (id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,coverage)
        SELECT printf('large%04d',n),?1,?1,'Chat',?2,hex(zeroblob(50000)),?3,'model',1,100,1000,'Response',1,'{}' FROM numbers")
        .bind(A).bind(CONNECTION).bind(PROFILE).execute(&ledger.pool).await.unwrap();
    assert!(matches!(
        ledger.usage_history_csv(&query(A, None).filter).await,
        Err(Error::InvalidInput)
    ));
    let count = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(count, 340);
}

#[tokio::test]
#[ignore = "opt-in 100k and 1M row synthetic scan measurements"]
async fn usage_history_synthetic_scan_measurements() {
    for count in [100_000_i64, 1_000_000_i64] {
        let store = fixture().await;
        let ledger = store.resources();
        sqlx::query("WITH RECURSIVE numbers(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM numbers WHERE n<?4)
            INSERT INTO companion_executions
            (id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,coverage)
            SELECT printf('perf%07d',n),?1,?1,'Chat',?2,'Synthetic',?3,'model',1,100,1000+n%1000,'Response',1,'{}' FROM numbers")
            .bind(A).bind(CONNECTION).bind(PROFILE).bind(count).execute(&ledger.pool).await.unwrap();
        let start = std::time::Instant::now();
        let report = ledger.read_usage_history(&query(A, None)).await.unwrap();
        let elapsed = start.elapsed();
        assert_eq!(report.row_count.0, count as u128);
        assert_eq!(report.totals.known.unwrap().0, count as u128);
        assert_eq!(report.points.last().unwrap().known.0, count as u128);
        assert_eq!(report.points.len(), GRAPH_BUCKETS as usize + 2);
        assert_eq!(report.rows.len(), PAGE_SIZE);
        eprintln!(
            "{count} rows: {:.3} ms read, {} JSON bytes, {} graph points",
            elapsed.as_secs_f64() * 1000.0,
            serde_json::to_vec(&report).unwrap().len(),
            report.points.len(),
        );
    }
}

#[tokio::test]
async fn unsent_generation_and_pending_headers_have_distinct_history_and_csv_states() {
    let store = fixture().await;
    let pool = &store.resources().pool;
    let unsent = generation(
        &store,
        A,
        Generation {
            at: 1100,
            purpose: "Decision",
            turn: None,
            state: "Unknown",
            total: None,
            evidence: json!({}),
        },
    )
    .await;
    sqlx::query("INSERT INTO resource_unsent_receipts VALUES(?,400)")
        .bind(unsent)
        .execute(pool)
        .await
        .unwrap();
    let pending = generation(
        &store,
        A,
        Generation {
            at: 1101,
            purpose: "Utterance",
            turn: None,
            state: "Unknown",
            total: None,
            evidence: json!({}),
        },
    )
    .await;
    sqlx::query("INSERT INTO resource_header_facts VALUES(?,200)")
        .bind(pending)
        .execute(pool)
        .await
        .unwrap();
    let q = query(A, None);
    let report = read(&store, &q).await;
    assert_eq!(report["totals"]["requests"], "1");
    assert_eq!(report["totals"]["transmissionUnknown"], "1");
    assert_eq!(report["totals"]["unresolved"], "1");
    assert_eq!(report["rows"][0]["settlement"], "NotApplicable");
    assert_eq!(report["rows"][0]["usageState"], "NotGenerated");
    assert_eq!(report["rows"][1]["transmission"], "Headers");
    assert_eq!(report["rows"][1]["settlement"], "Unresolved");
    let csv = store
        .resources()
        .usage_history_csv(&q.filter)
        .await
        .unwrap();
    let csv = String::from_utf8(csv).unwrap();
    assert!(csv.contains("\"Unsent\",\"NotGenerated\",\"\",\"NotApplicable\""));
    assert!(csv.contains("\"Headers\",\"Unresolved\",\"\",\"Unresolved\""));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "opt-in Release file DB measurement with synthetic SQLite saves"]
async fn usage_history_file_read_and_save_measurement() {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };

    for count in [100_000_i64, 1_000_000_i64] {
        let directory = tempfile::tempdir().unwrap();
        let store =
            Arc::new(seed_fixture(Generation2Store::open(directory.path()).await.unwrap()).await);
        let ledger = store.resources();
        sqlx::query(
            "CREATE TABLE synthetic_notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL) STRICT",
        )
        .execute(&ledger.pool)
        .await
        .unwrap();
        sqlx::query("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?4)
            INSERT INTO companion_executions
            (id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,coverage)
            SELECT printf('file%07d',n),?1,?1,'Chat',?2,'Synthetic',?3,'model',1,100,1000+n%1000,'Response',1,'{}' FROM seq")
            .bind(A).bind(CONNECTION).bind(PROFILE).bind(count).execute(&ledger.pool).await.unwrap();

        let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
        let single_start = Instant::now();
        let initial = ledger.read_usage_history(&query(A, None)).await.unwrap();
        let single_elapsed = single_start.elapsed();
        assert_eq!(initial.row_count.0, count as u128);
        let payload_bytes = serde_json::to_vec(&initial).unwrap().len();

        for run in 1..=3 {
            let reader = Arc::clone(&store);
            let started = Instant::now();
            let task = tokio::spawn(async move {
                let report = reader
                    .resources()
                    .read_usage_history(&query(A, None))
                    .await
                    .unwrap();
                (
                    report.row_count.0,
                    report.totals.known.unwrap().0,
                    started.elapsed(),
                )
            });
            tokio::time::sleep(Duration::from_millis(15)).await;
            assert!(
                !task.is_finished(),
                "fixture read did not overlap the probes"
            );
            let pool = &ledger.pool;
            let (ordinary_read, ordinary_save) = tokio::join!(
                async {
                    let start = Instant::now();
                    let _: i64 = sqlx::query_scalar("SELECT count(*) FROM synthetic_notes")
                        .fetch_one(pool)
                        .await
                        .unwrap();
                    start.elapsed()
                },
                async {
                    let start = Instant::now();
                    sqlx::query(
                        "INSERT INTO synthetic_notes(body) VALUES('synthetic fixture only')",
                    )
                    .execute(pool)
                    .await
                    .unwrap();
                    start.elapsed()
                },
            );
            let (rows, tokens, elapsed) = task.await.unwrap();
            assert_eq!((rows, tokens), (count as u128, count as u128));
            eprintln!(
                "rows={count} run={run} journal={journal} single_ms={:.3} query_ms={:.3} response_bytes={payload_bytes} ordinary_read_ms={:.3} save_ms={:.3}",
                single_elapsed.as_secs_f64()*1000.0,elapsed.as_secs_f64()*1000.0,
                ordinary_read.as_secs_f64()*1000.0,ordinary_save.as_secs_f64()*1000.0,
            );
        }
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_batches_release_the_connection_and_reject_mixed_snapshots() {
    let directory = tempfile::tempdir().unwrap();
    let store = seed_fixture(Generation2Store::open(directory.path()).await.unwrap()).await;
    let ledger = store.resources();
    let pool = &ledger.pool;
    sqlx::query("WITH RECURSIVE numbers(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM numbers WHERE n<?4)
        INSERT INTO companion_executions
        (id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,coverage)
        SELECT printf('batch%04d',n),?1,?1,'Chat',?2,'Synthetic',?3,CASE WHEN n=?4 THEN 'needle' ELSE 'ordinary' END,1,100,1100,'Response',1,'{}' FROM numbers")
        .bind(A).bind(CONNECTION).bind(PROFILE).bind(SCAN_BATCH_SIZE as i64 + 1).execute(pool).await.unwrap();

    let mut seen = 0;
    let q = query(A, None);
    let interrupted = ledger.scan_usage_history(&q.filter, q.filter.validate().unwrap(), None, |_,_,_| {
        seen += 1;
        if seen == 1 {
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    tokio::time::timeout(std::time::Duration::from_secs(3),
                        sqlx::query("UPDATE companion_executions SET known=2 WHERE id='batch0001'").execute(pool))
                        .await.expect("the writer must be able to acquire the single connection between batches").unwrap();
                });
            });
        }
        Ok(())
    }).await;
    assert!(matches!(interrupted, Err(Error::Conflict)));
    assert_eq!(seen, SCAN_BATCH_SIZE);
    let report = read(&store, &q).await;
    assert_eq!(report["rowCount"], (SCAN_BATCH_SIZE + 1).to_string());
    assert_eq!(report["totals"]["known"], (SCAN_BATCH_SIZE + 2).to_string());

    let mut q = q;
    q.filter.model_id = Some("needle".into());
    let sparse = read(&store, &q).await;
    assert_eq!(sparse["rowCount"], "1");
    assert_eq!(sparse["totals"]["known"], "1");
    let csv = ledger.usage_history_csv(&q.filter).await.unwrap();
    assert_eq!(String::from_utf8(csv).unwrap().lines().count(), 2);

    let id = uuid::Uuid::new_v4();
    let search = ledger.usage_history_reads.register(id).unwrap();
    let mut delivered = 0;
    let q = query(A, None);
    let cancelled = ledger
        .scan_usage_history(
            &q.filter,
            q.filter.validate().unwrap(),
            Some(&search),
            |_, _, _| {
                delivered += 1;
                if delivered == 1 {
                    ledger
                        .cancel_usage_history(CancelUsageHistory {
                            cancel_search_id: id,
                        })
                        .unwrap();
                }
                Ok(())
            },
        )
        .await;
    assert!(matches!(cancelled, Err(Error::GateClosed)));
    assert_eq!(delivered, SCAN_BATCH_SIZE);
    assert!(ledger.usage_history_csv(&q.filter).await.is_ok());
}

async fn seed_dense_history(store: &Generation2Store, count: i64, distribution: &str) {
    let ledger = store.resources();
    let pool = &ledger.pool;
    let companion_count = if distribution == "mixed" {
        count / 4
    } else {
        count
    };
    sqlx::query("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?4)
        INSERT INTO companion_executions
        (id,world_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,known,coverage)
        SELECT printf('dense%07d',?4-n),?1,?1,'Diary',?2,'Synthetic',?3,'model',1,100,
               CASE WHEN ?5='spread' THEN 1000+n%1000 ELSE 1100 END,'Response',1,'[]' FROM seq")
        .bind(A).bind(CONNECTION).bind(PROFILE).bind(companion_count).bind(distribution).execute(pool).await.unwrap();
    if distribution == "mixed" {
        let period = ledger.world(A).await.unwrap().unwrap().period_id;
        let identity = json!({"connectionId":CONNECTION,"connectionName":"Synthetic","profileId":PROFILE,"modelId":"model","modelName":"Synthetic"});
        sqlx::query("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?4)
            INSERT INTO resource_executions
            (id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms)
            SELECT printf('gen%07d',n),printf('cohort%07d',n),?1,?2,'World',
                   CASE WHEN n%2=0 THEN 'Decision' ELSE 'Stamina' END,1,?3,1100 FROM seq")
            .bind(A).bind(&period).bind(identity.to_string()).bind(companion_count).execute(pool).await.unwrap();
        sqlx::query("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?2)
            INSERT INTO resource_metadata_counts
            SELECT printf('count%07d',n),printf('native%07d',n),?1,printf('%064d',1),printf('%064d',2),
                   16,'fixture',0,1100,0,1 FROM seq")
            .bind(identity.to_string()).bind(companion_count).execute(pool).await.unwrap();
        sqlx::query("INSERT INTO resource_metadata_context SELECT id,?1,?2,'World' FROM resource_metadata_counts")
            .bind(A).bind(&period).execute(pool).await.unwrap();
        sqlx::query(
            "WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?3)
            INSERT INTO resource_model_list_claims
            SELECT printf('list%07d',n),?1,1,'Synthetic',1100,?2,NULL FROM seq",
        )
        .bind(CONNECTION)
        .bind(A)
        .bind(companion_count)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "opt-in D4 Release measurement against synthetic SQLite file stores"]
async fn usage_history_dense_file_measurement() {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    for distribution in ["spread", "same-time", "mixed"] {
        let directory = tempfile::tempdir().unwrap();
        let store =
            Arc::new(seed_fixture(Generation2Store::open(directory.path()).await.unwrap()).await);
        let pool = &store.resources().pool;
        sqlx::query(
            "CREATE TABLE synthetic_notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL) STRICT",
        )
        .execute(pool)
        .await
        .unwrap();
        seed_dense_history(&store, 100_000, distribution).await;
        for run in 1..=3 {
            let reader = Arc::clone(&store);
            let started = Instant::now();
            let task = tokio::spawn(async move {
                let report = reader
                    .resources()
                    .read_usage_history(&query(A, None))
                    .await
                    .unwrap();
                (report, started.elapsed())
            });
            tokio::time::sleep(Duration::from_millis(15)).await;
            assert!(
                !task.is_finished(),
                "the synthetic scan should overlap the probes"
            );
            let (ordinary_read, ordinary_save) = tokio::join!(
                async {
                    let start = Instant::now();
                    let _: i64 = sqlx::query_scalar("SELECT count(*) FROM synthetic_notes")
                        .fetch_one(pool)
                        .await
                        .unwrap();
                    start.elapsed()
                },
                async {
                    let start = Instant::now();
                    sqlx::query(
                        "INSERT INTO synthetic_notes(body) VALUES('synthetic fixture only')",
                    )
                    .execute(pool)
                    .await
                    .unwrap();
                    start.elapsed()
                },
            );
            let (report, elapsed) = task.await.unwrap();
            assert_eq!(report.row_count.0, 100_000);
            let known = if distribution == "mixed" {
                25_000
            } else {
                100_000
            };
            assert_eq!(report.totals.known.unwrap().0, known);
            assert_eq!(report.points.last().unwrap().known.0, known);
            eprintln!(
                "distribution={distribution} run={run} query_ms={:.3} ordinary_read_ms={:.3} save_ms={:.3} response_bytes={}",
                elapsed.as_secs_f64()*1000.0,ordinary_read.as_secs_f64()*1000.0,
                ordinary_save.as_secs_f64()*1000.0,serde_json::to_vec(&report).unwrap().len(),
            );
        }
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
}

#[tokio::test]
async fn cancelled_display_waiter_exits_before_gate_is_released_and_csv_still_works() {
    let store = fixture().await;
    let ledger = store.resources();
    let held = ledger.usage_history_reads.scan.lock().await;
    let id = uuid::Uuid::new_v4();
    let mut q = query(A, None);
    q.search_id = Some(id);
    let (read, _) = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        tokio::join!(ledger.read_usage_history(&q), async {
            loop {
                if ledger
                    .usage_history_reads
                    .display_searches
                    .lock()
                    .unwrap()
                    .active
                    .contains_key(&id)
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
            ledger
                .cancel_usage_history(CancelUsageHistory {
                    cancel_search_id: id,
                })
                .unwrap();
        },)
    })
    .await
    .expect("a cancelled display read should leave the queue while the gate is still held");
    assert!(matches!(read, Err(Error::GateClosed)));
    drop(held);

    let early = uuid::Uuid::new_v4();
    ledger
        .cancel_usage_history(CancelUsageHistory {
            cancel_search_id: early,
        })
        .unwrap();
    q.search_id = Some(early);
    assert!(matches!(
        ledger.read_usage_history(&q).await,
        Err(Error::GateClosed)
    ));
    assert!(ledger.usage_history_csv(&q.filter).await.is_ok());
    q.search_id = Some(uuid::Uuid::new_v4());
    assert!(ledger.read_usage_history(&q).await.is_ok());
}

#[tokio::test]
async fn world_independent_connection_checks_are_referenced_separately_from_worlds() {
    let store = fixture().await;
    let ledger = store.resources();
    let id = uuid::Uuid::new_v4().to_string();
    let identity = json!({"profileId": PROFILE, "connectionId": CONNECTION,
        "connectionName": "=1, original", "modelId": "old-model", "modelName": "Archived"});
    sqlx::query(
        "INSERT INTO resource_executions
        (id,cohort_id,world_id,period_id,turn_id,scope,purpose,configuration_revision,identity,
         input_upper,output_upper,reservation_total,bound_evidence,created_ms)
        VALUES(?1,?1,NULL,NULL,NULL,'ConnectionTest','ConnectionTest',NULL,?2,300,100,400,'VerifiedEnvelope',1500)",
    )
    .bind(&id)
    .bind(identity.to_string())
    .execute(&ledger.pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,1500)")
        .bind(&id)
        .execute(&ledger.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,1500)")
        .bind(&id)
        .execute(&ledger.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Interrupted')")
        .bind(&id)
        .execute(&ledger.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Unknown',NULL,'{}')")
        .bind(&id)
        .execute(&ledger.pool)
        .await
        .unwrap();

    let report = ledger
        .read_usage_history(&UsageHistoryQuery {
            filter: UsageHistoryFilter {
                world_id: None,
                from_ms: "1000".into(),
                to_ms: "2000".into(),
                connection_id: None,
                model_id: None,
                kind: None,
            },
            after: None,
            search_id: None,
        })
        .await
        .unwrap();
    assert_eq!(report.row_count.0, 1);
    assert_eq!(report.rows[0].attribution.purpose, "ConnectionTest");
    assert_eq!(report.rows[0].usage_state, "Unresolved");
    let in_world = ledger.read_usage_history(&query(A, None)).await.unwrap();
    assert_eq!(in_world.row_count.0, 0);
    // The world-independent record is listed for recovery separately from
    // every world, and no world's page includes it.
    use crate::resource_player::administration::{usage_review_page, UsageReviewQuery};
    let worldless_review = usage_review_page(
        ledger,
        &UsageReviewQuery {
            world_id: None,
            page: 0,
        },
    )
    .await
    .unwrap();
    assert_eq!(worldless_review.executions.len(), 1);
    assert_eq!(worldless_review.executions[0].execution_id, id);
    assert_eq!(worldless_review.executions[0].world_id, None);
    assert_eq!(worldless_review.executions[0].scope, "ConnectionTest");
    let world_review = usage_review_page(
        ledger,
        &UsageReviewQuery {
            world_id: Some(A.into()),
            page: 0,
        },
    )
    .await
    .unwrap();
    assert!(world_review.executions.is_empty());
    let csv = ledger
        .usage_history_csv(&UsageHistoryFilter {
            world_id: None,
            from_ms: "1000".into(),
            to_ms: "2000".into(),
            connection_id: None,
            model_id: None,
            kind: None,
        })
        .await
        .unwrap();
    let csv = String::from_utf8(csv).unwrap();
    assert_eq!(csv.lines().count(), 2);
    assert!(csv.lines().nth(1).unwrap().contains("ConnectionTest"));
    // World-independent records remain readable even with no worlds at all.
    sqlx::query("UPDATE worlds SET singleton=NULL")
        .execute(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(
        ledger
            .read_usage_history(&UsageHistoryQuery {
                filter: UsageHistoryFilter {
                    world_id: None,
                    from_ms: "1000".into(),
                    to_ms: "2000".into(),
                    connection_id: None,
                    model_id: None,
                    kind: None,
                },
                after: None,
                search_id: None,
            })
            .await
            .unwrap()
            .row_count
            .0,
        1
    );
}

#[tokio::test]
async fn dense_mixed_sources_keep_the_report_order_and_csv_totals_across_batches() {
    let store = fixture().await;
    let count = SCAN_BATCH_SIZE as i64 * 4 + 16;
    seed_dense_history(&store, count, "mixed").await;
    let ledger = store.resources();
    let first = query(A, None);
    let report = ledger.read_usage_history(&first).await.unwrap();
    assert_eq!(report.row_count.0, count as u128);
    assert_eq!(report.totals.known.unwrap().0, count as u128 / 4);
    assert_eq!(report.points[1].accepted_ms, "1100");
    assert_eq!(report.points[1].known.0, count as u128 / 4);
    let first_cursor = report.next.unwrap();
    assert_eq!(first_cursor.position.category, "Companion");
    assert_eq!(first_cursor.position.id, "dense0000049");
    let next = ledger
        .read_usage_history(&UsageHistoryQuery {
            after: Some(first_cursor),
            ..first
        })
        .await
        .unwrap();
    assert_eq!(next.next.unwrap().position.id, "dense0000099");
    let csv = ledger
        .usage_history_csv(&query(A, None).filter)
        .await
        .unwrap();
    let csv = String::from_utf8(csv).unwrap();
    assert_eq!(csv.lines().count(), count as usize + 1);
    let csv_rows: Vec<_> = csv.lines().skip(1).collect();
    assert!(csv_rows[0].contains("\"Companion\",\"Diary\""));
    assert!(csv_rows[(count / 4) as usize].contains("\"Evaluation\",\"Stamina\""));
    assert!(csv_rows[(count / 2) as usize].contains("\"Metadata\",\"InputCount\""));
    assert!(csv_rows[(count / 4 * 3) as usize].contains("\"Metadata\",\"ModelList\""));
}
