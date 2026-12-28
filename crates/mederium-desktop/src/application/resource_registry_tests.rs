use super::*;
use crate::{generation2::Generation2Store, resource_driver::ResourceDriver};
#[cfg(not(feature = "diagnostic-dev"))]
#[test]
fn local_evaluation_ipc_is_explicit_and_available_without_an_observation_store() {
    let scratch =
        std::env::temp_dir().join(format!("mederium-evaluation-ipc-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&scratch).unwrap();
    let root = scratch.join("local-evaluation");
    let sentinel = scratch.join("synthetic-observation-data");
    std::fs::write(&sentinel, b"unchanged synthetic observation").unwrap();
    {
        let app = with_commands(tauri::test::mock_builder())
            .manage(Some(LocalEvaluation::in_product_data(&scratch)))
            .build(tauri::generate_context!())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let other = tauri::WebviewWindowBuilder::new(&app, "other", Default::default())
            .build()
            .unwrap();
        let local = "http://tauri.localhost";
        let invoke = |window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
                      command: &str,
                      args,
                      origin: &str| {
            tauri::test::get_ipc_response(
                window,
                tauri::webview::InvokeRequest {
                    cmd: command.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: origin.parse().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(args),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
            )
        };
        let empty = serde_json::json!({});
        let status: serde_json::Value =
            invoke(&window, "local_evaluation_status", empty.clone(), local)
                .unwrap()
                .deserialize()
                .unwrap();
        assert!(status["run"].is_null());
        assert_eq!(status["storageRoot"], root.to_string_lossy().as_ref());
        assert_eq!(status["cost"], 0);
        assert!(status["destination"].is_null());
        assert!(invoke(&other, "start_local_evaluation", empty.clone(), local).is_err());
        assert!(invoke(
            &window,
            "start_local_evaluation",
            empty.clone(),
            "https://remote.invalid"
        )
        .is_err());
        for args in [
            serde_json::json!({"path": "C:/outside"}),
            serde_json::json!({"model": "other"}),
            serde_json::json!({"endpoint": "https://invalid.example"}),
            serde_json::json!({"turns": 4}),
        ] {
            assert_eq!(
                invoke(&window, "start_local_evaluation", args, local).unwrap_err(),
                serde_json::json!("InvalidInput")
            );
        }
        assert!(!root.exists());
        let started: serde_json::Value =
            invoke(&window, "start_local_evaluation", empty.clone(), local)
                .unwrap()
                .deserialize()
                .unwrap();
        assert_eq!(started["run"]["state"], "running");
        let _ = invoke(&window, "stop_local_evaluation", empty.clone(), local).unwrap();
        let mut saved = None;
        for _ in 0..150 {
            let status: serde_json::Value =
                invoke(&window, "local_evaluation_status", empty.clone(), local)
                    .unwrap()
                    .deserialize()
                    .unwrap();
            if let Some(path) = status["run"]["resultPath"].as_str() {
                saved = Some(path.to_owned());
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let path = saved.expect("the fixed evaluation saves an independently readable outcome");
        assert!(std::path::Path::new(&path).starts_with(&root));
        let result: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(result["trialId"], started["run"]["trialId"]);
        assert_eq!(
            std::fs::read(&sentinel).unwrap(),
            b"unchanged synthetic observation"
        );
        assert!(matches!(
            result["completion"]["state"].as_str(),
            Some("stopped" | "completed")
        ));
    }
    std::fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn actual_registry_uses_resource_context_and_closes_retired_and_remote_commands() {
    let driver = tauri::async_runtime::block_on(async {
        ResourceDriver::new(
            Arc::new(Generation2Store::memory().await.unwrap()),
            SystemClock::default(),
            SystemRandom,
        )
        .await
        .unwrap()
    });
    let app = with_commands(tauri::test::mock_builder())
        .manage(ApplicationService {
            driver: driver.clone(),
            world_sets: world_set_files::WorldSets::new(driver.clone()),
            native_inference_ready: true,
            resident_files_enabled: true,
            resident_import_previews: Default::default(),
            credential_storage_ready: true,
            browser_storage_disabled: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            #[cfg(not(feature = "diagnostic-dev"))]
            observation_open: Default::default(),
        })
        .build(tauri::generate_context!())
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let invoke = |command: &str, value: serde_json::Value, origin: &str| {
        tauri::test::get_ipc_response(
            &window,
            tauri::webview::InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: origin.parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(value),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
    };
    let local = "http://tauri.localhost";
    let value = invoke("snapshot", serde_json::json!({}), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(value["residentFileSupport"], "memory");
    assert!(value["operationContext"]["sessionId"].is_string());
    assert_eq!(value["operationContext"]["epoch"], "0");
    assert!(value["settings"]["worldTokens"].is_null());
    assert_eq!(value["accountingExecutions"], serde_json::json!([]));
    assert!(value.get("budgets").is_none());
    assert!(value.get("moneyPolicy").is_none());
    assert_eq!(value["worldSetAvailable"], true);
    let old = value["operationContext"].clone();
    invoke(
        "simulation_control",
        serde_json::json!({"action":"Stop"}),
        local,
    )
    .unwrap();
    let rejected = invoke(
        "simulation_control",
        serde_json::json!({"action":"Start","operationContext":old}),
        local,
    )
    .unwrap_err();
    assert_eq!(rejected, serde_json::json!("GateClosed"));
    let stopped = invoke("snapshot", serde_json::json!({}), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(stopped["lifecycle"], "Stopped");
    let sample = |sample_id| {
        serde_json::json!({
            "scope": null, "operationContext": stopped["operationContext"], "sampleId": sample_id
        })
    };
    assert_eq!(
        invoke("preview_world_set_import", sample("../WORLD.txt"), local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    let preview = invoke("preview_world_set_import", sample("rain-window"), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(preview["name"], "雨窓の休憩室");
    assert_eq!(preview["places"][0]["initial"], true);
    assert_eq!(preview["places"][0]["residents"][0]["name"], "スズ");
    invoke(
        "cancel_world_set_preview",
        serde_json::json!({"previewId": preview["id"]}),
        local,
    )
    .unwrap();
    let mut malformed = old.clone();
    malformed["epoch"] = serde_json::json!("00");
    assert_eq!(
        invoke(
            "simulation_control",
            serde_json::json!({"action":"Start","operationContext":malformed}),
            local
        )
        .unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    for command in [
        "review_overrun",
        "approve_overrun",
        "save_money_policy",
        "save_global_budget",
        "save_activity_budget",
        "grant_activity_budget",
        "save_connection_test_budget",
        "set_inference_mode",
        "grant_mock",
        "dev_memory_agents",
        "get_credential",
        "save_resident_acceptance",
        "confirm_resident_retirement",
    ] {
        assert!(
            invoke(command, serde_json::json!({}), local).is_err(),
            "retired/foreign command {command} escaped"
        );
    }
    assert!(invoke("snapshot", serde_json::json!({}), "https://remote.invalid").is_err());
    let companion = serde_json::json!({"action":"profile"});
    let profile = invoke("observation_companion", companion.clone(), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(profile["name"], "監視文鳥");
    assert!(invoke("observation_companion", companion, "https://remote.invalid").is_err());
    let world_set = serde_json::json!({"previewId":"11111111-1111-4111-8111-111111111111"});
    assert!(invoke("cancel_world_set_preview", world_set.clone(), local).is_ok());
    assert!(invoke(
        "cancel_world_set_preview",
        world_set.clone(),
        "https://remote.invalid"
    )
    .is_err());
    let mut with_path = world_set;
    with_path["path"] = serde_json::json!("C:/synthetic/outside");
    assert_eq!(
        invoke("cancel_world_set_preview", with_path, local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    for input in [
        serde_json::json!({"action":"tree","sql":"SELECT * FROM agent_experiences"}),
        serde_json::json!({"action":"approve","reviewId":"11111111-1111-4111-8111-111111111111","connectionId":"forged"}),
    ] {
        assert_eq!(
            invoke("observation_companion", input, local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
    }
    assert_eq!(
        invoke("observation_companion", serde_json::json!({"action":"approve","reviewId":"11111111-1111-4111-8111-111111111111"}), local).unwrap_err(),
        serde_json::json!("GateClosed")
    );
    let history = serde_json::json!({
        "worldId": "11111111-1111-4111-8111-111111111111",
        "placeId": "22222222-2222-4222-8222-222222222222",
        "beforeSequence": "9007199254740993"
    });
    let context_after_stop = driver.operation_context();
    assert_eq!(
        invoke("observation_history", history.clone(), local).unwrap_err(),
        serde_json::json!("Conflict"),
        "the local command reaches the store and rejects an absent world"
    );
    assert!(invoke(
        "observation_history",
        history.clone(),
        "https://remote.invalid"
    )
    .is_err());
    for (command, input) in [
        (
            "search_observation_history",
            serde_json::json!({
                "worldId": history["worldId"], "placeId": history["placeId"],
                "criteria": {"keyword": "お茶%_"}, "beforeSequence": history["beforeSequence"]
            }),
        ),
        (
            "observation_context",
            serde_json::json!({
                "worldId": history["worldId"], "placeId": history["placeId"],
                "sequenceKey": history["beforeSequence"]
            }),
        ),
    ] {
        assert_eq!(
            invoke(command, input.clone(), local).unwrap_err(),
            serde_json::json!("Conflict"),
        );
        assert!(invoke(command, input.clone(), "https://remote.invalid").is_err());
        let mut extra = input;
        extra["limit"] = serde_json::json!(1000);
        assert_eq!(
            invoke(command, extra, local).unwrap_err(),
            serde_json::json!("InvalidInput"),
        );
    }
    for (command, input) in [
        (
            "search_observation_history",
            serde_json::json!({
                "worldId": history["worldId"], "placeId": history["placeId"],
                "criteria": {"firstTurn": 9007199254740993_u64}
            }),
        ),
        (
            "observation_context",
            serde_json::json!({
                "worldId": history["worldId"], "placeId": history["placeId"],
                "sequenceKey": 9007199254740993_u64
            }),
        ),
    ] {
        assert_eq!(
            invoke(command, input, local).unwrap_err(),
            serde_json::json!("InvalidInput"),
        );
    }
    let mut unexpected = history.clone();
    unexpected["limit"] = serde_json::json!(10_000);
    assert_eq!(
        invoke("observation_history", unexpected, local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    let mut numeric = history;
    numeric["beforeSequence"] = serde_json::json!(9007199254740993_u64);
    assert_eq!(
        invoke("observation_history", numeric, local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    assert_eq!(
        serde_json::to_value(driver.operation_context()).unwrap(),
        serde_json::to_value(context_after_stop).unwrap()
    );
    let query = serde_json::json!({"worldId":"11111111-1111-4111-8111-111111111111","fromMs":"0","toMs":"2000","connectionId":null,"modelId":null,"page":0,"pageSize":50});
    let usage = invoke("query_usage", query.clone(), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(usage["rowCount"], "0");
    assert_eq!(usage["groups"], serde_json::json!([]));
    assert_eq!(invoke("repair_known_usage",serde_json::json!({"executionId":"77777777-7777-4777-8777-777777777777","usageRevision":1,"input":"0","output":"0"}),local).unwrap_err(),serde_json::json!("InvalidInput"));
    assert_eq!(invoke("repair_known_usage",serde_json::json!({"executionId":"77777777-7777-4777-8777-777777777777","usageRevision":1}),local).unwrap_err(),serde_json::json!("InvalidInput"));
    let chart_query = serde_json::json!({
        "worldId":"11111111-1111-4111-8111-111111111111",
        "periodId":"22222222-2222-4222-8222-222222222222"
    });
    assert_eq!(
        invoke("world_usage_chart", chart_query.clone(), local).unwrap_err(),
        serde_json::json!("StaleBudgetSnapshot")
    );
    assert!(invoke(
        "world_usage_chart",
        chart_query.clone(),
        "https://remote.invalid"
    )
    .is_err());
    let mut injected_chart = chart_query.clone();
    injected_chart["page"] = serde_json::json!(0);
    assert_eq!(
        invoke("world_usage_chart", injected_chart, local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    let configured = tauri::async_runtime::block_on(async {
        let world_id = chart_query["worldId"].as_str().unwrap();
        driver
            .store()
            .save_world(crate::catalog::WorldDto {
                id: world_id.into(),
                name: "利用量の合成世界".into(),
                markdown: "外部送信を行わない合成世界".into(),
                revision: 0,
                interval_seconds: 60,
            })
            .await
            .unwrap();
        use mederium_domain::resources::world::{Cycle, Policy};
        driver
            .store()
            .resources()
            .configure(
                "88888888-8888-4888-8888-888888888888",
                world_id,
                0,
                crate::resource_ledger::WorldConfiguration {
                    policy: Policy::Uncapped,
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 0,
                },
                1000,
            )
            .await
            .unwrap()
    });
    let chart = invoke(
        "world_usage_chart",
        serde_json::json!({
            "worldId": configured.world_id, "periodId": configured.period_id
        }),
        local,
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    let keys: std::collections::BTreeSet<_> = chart
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        ["worldId", "periodId", "revision", "limit", "consumed", "pending", "series"]
            .into_iter()
            .collect()
    );
    assert_eq!(chart["consumed"], "0");
    assert_eq!(
        chart["series"]["points"][0],
        serde_json::json!({"atMs": 1000, "consumed": "0"})
    );
    for command in ["query_usage", "export_usage"] {
        assert!(invoke(command, query.clone(), "https://remote.invalid").is_err());
        let mut injected = query.clone();
        injected["path"] = serde_json::json!("C:/PRIVATE_FIXTURE.csv");
        assert_eq!(
            invoke(command, injected, local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
    }
    for command in ["preview_resident_file", "export_resident_file"] {
        let mut request = serde_json::json!({
            "target": {
                "worldId": "11111111-1111-4111-8111-111111111111",
                "worldRevision": 1,
                "placeId": "22222222-2222-4222-8222-222222222222",
                "placeRevision": 1,
                "operationContext": { "sessionId": "session", "epoch": "0" }
            }
        });
        if command == "export_resident_file" {
            request["residentId"] = serde_json::json!("33333333-3333-4333-8333-333333333333");
            request["residentRevision"] = serde_json::json!(1);
            request["kind"] = serde_json::json!("definition");
        }
        assert!(invoke(command, request.clone(), "https://remote.invalid").is_err());
        if command == "export_resident_file" {
            let mut retired_intent = request.clone();
            retired_intent["kind"] = serde_json::json!("relocation");
            assert_eq!(
                invoke(command, retired_intent, local).unwrap_err(),
                serde_json::json!("InvalidInput")
            );
        }
        for unexpected in ["path", "passphrase", "memory"] {
            let mut injected = request.clone();
            injected[unexpected] = serde_json::json!("private sentinel");
            assert_eq!(
                invoke(command, injected, local).unwrap_err(),
                serde_json::json!("InvalidInput")
            );
        }
    }
    let claims = tauri::async_runtime::block_on(async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&driver.store().resources().pool)
            .await
            .unwrap()
    });
    assert_eq!(claims, 0);

    const SEARCH_SEQUENCE: i64 = 9_007_199_254_740_993;
    let (search_world, search_place) = tauri::async_runtime::block_on(async {
        let store = driver.store();
        let world = store.catalog().await.unwrap().world.unwrap().id;
        let place = uuid::Uuid::new_v4().to_string();
        store
            .save_place(catalog::PlaceDto {
                id: place.clone(),
                world_id: world.clone(),
                name: "合成の庭".into(),
                markdown: "公開履歴の合成場所".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let turn = uuid::Uuid::new_v4().to_string();
        let pool = &store.resources().pool;
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
             VALUES(?,1,json_object('worldId',?,'placeId',?),'[]','silent')",
        )
        .bind(&turn)
        .bind(&world)
        .bind(&place)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
             VALUES(?,?,?,'Place','SceneIntroduced',json_object('text',?,'speaker','PRIVATE_SPEAKER'))",
        )
        .bind(SEARCH_SEQUENCE).bind(uuid::Uuid::new_v4().to_string()).bind(&turn)
        .bind("窓辺%_の霧").execute(pool).await.unwrap();
        (world, place)
    });
    let found = invoke(
        "search_observation_history",
        serde_json::json!({
            "worldId": search_world, "placeId": search_place, "criteria": {"keyword":"窓辺%_"}
        }),
        local,
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    let scene = &found["events"][0];
    assert_eq!(found["events"].as_array().unwrap().len(), 1);
    assert_eq!(scene["sequenceKey"], SEARCH_SEQUENCE.to_string());
    assert_eq!(scene["kind"], "SceneIntroduced");
    assert_eq!(scene["text"], "窓辺%_の霧");
    assert!(scene["speaker"].is_null());
    let context = invoke(
        "observation_context",
        serde_json::json!({
            "worldId": search_world, "placeId": search_place, "sequenceKey": scene["sequenceKey"]
        }),
        local,
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert_eq!(context["events"], found["events"]);

    const KNOWN: i64 = 9_007_199_254_740_993;
    let store = driver.store();
    let (world, original, current, operation) = tauri::async_runtime::block_on(async {
        let world = store.catalog().await.unwrap().world.unwrap().id;
        let connection = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(catalog::ConnectionDto {
                id: connection.clone(),
                name: "Synthetic usage".into(),
                url: "http://127.0.0.1:1/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let old = store
            .new_companion_period(&world, None, 10_000, uuid::Uuid::new_v4(), 1000)
            .await
            .unwrap()
            .period_id;
        let current = store
            .new_companion_period(&world, Some(&old), 10_000, uuid::Uuid::new_v4(), 2000)
            .await
            .unwrap()
            .period_id;
        let operation = uuid::Uuid::new_v4().to_string();
        let pool = &store.resources().pool;
        sqlx::query("UPDATE companion_periods SET consumed=7,held=4096 WHERE id=?")
            .bind(&old)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO companion_executions(id,world_id,period_id,purpose,connection_id,
             connection_name,profile_id,model,contract_revision,upper,used_ms,coverage,http_status,
             communication,result,reported,known,usage_revision)
             VALUES(?,?,?,'Chat',?,'Synthetic usage',?,'fixture',1,4096,1000,'[]',200,'Response','Valid',?,?,1)",
        )
        .bind(&operation).bind(&world).bind(&old).bind(&connection).bind(uuid::Uuid::new_v4().to_string())
        .bind(KNOWN).bind(KNOWN).execute(pool).await.unwrap();
        (world, old, current, operation)
    });
    let call = |request| invoke("observation_companion", request, local);
    let usage = || {
        call(serde_json::json!({"action":"usage","worldId":world}))
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap()
    };
    let budget = || {
        call(serde_json::json!({"action":"budget","worldId":world}))
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap()
    };

    let before = usage();
    assert_eq!(before[0]["known"], KNOWN.to_string());
    assert_eq!(before[0]["settlement"], "Held");
    assert_eq!(before[0]["periodId"], original);
    assert_eq!(budget()["guarded"], true);
    let correction = serde_json::json!({
        "action":"correctUsage",
        "review":{
            "worldId":world,"operationId":operation,"approvalId":uuid::Uuid::new_v4().to_string(),
            "previouslyKnown":before[0]["known"],"previousRevision":before[0]["usageRevision"],
            "confirmedTotal":6,"providerEnded":true
        }
    });
    let mut rounded = correction.clone();
    rounded["review"]["previouslyKnown"] = serde_json::json!("9007199254740992");
    assert_eq!(
        call(rounded).unwrap_err(),
        serde_json::json!("StaleBudgetSnapshot")
    );
    let mut stale = correction.clone();
    stale["review"]["previousRevision"] = serde_json::json!(0);
    assert_eq!(
        call(stale).unwrap_err(),
        serde_json::json!("StaleBudgetSnapshot")
    );
    call(correction.clone()).unwrap();
    call(correction).unwrap();

    let corrected = usage();
    assert_eq!(corrected[0]["known"], "6");
    assert_eq!(corrected[0]["accounted"], 6);
    assert_eq!(corrected[0]["usageRevision"], 2);
    assert_eq!(corrected[0]["settlement"], "Settled");
    assert_eq!(corrected[0]["periodId"], original);
    let active = budget();
    assert_eq!(active["periodId"], current);
    assert_eq!(active["consumed"], 0);
    assert_eq!(active["guarded"], false);
    tauri::async_runtime::block_on(async {
        let pool = &store.resources().pool;
        let original_balance: (i64, i64) =
            sqlx::query_as("SELECT consumed,held FROM companion_periods WHERE id=?")
                .bind(&original)
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(original_balance, (13, 0));
        let corrections: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT previous_total,total FROM companion_usage_corrections WHERE execution_id=?",
        )
        .bind(&operation)
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(corrections, [(KNOWN, 6)]);
    });
}

#[test]
fn actual_registry_keeps_browser_gate_and_sanitizes_json_and_binary_input_errors() {
    let driver = tauri::async_runtime::block_on(async {
        ResourceDriver::new(
            Arc::new(Generation2Store::memory().await.unwrap()),
            SystemClock::default(),
            SystemRandom,
        )
        .await
        .unwrap()
    });
    let browser = Arc::new(AtomicBool::new(false));
    let app = with_commands(tauri::test::mock_builder())
        .manage(ApplicationService {
            driver: driver.clone(),
            world_sets: world_set_files::WorldSets::new(driver.clone()),
            native_inference_ready: true,
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            credential_storage_ready: true,
            browser_storage_disabled: browser.clone(),
            #[cfg(not(feature = "diagnostic-dev"))]
            observation_open: Default::default(),
        })
        .build(tauri::generate_context!())
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let invoke = |command: &str, body: tauri::ipc::InvokeBody| {
        tauri::test::get_ipc_response(
            &window,
            tauri::webview::InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body,
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
    };
    let value = invoke(
        "snapshot",
        tauri::ipc::InvokeBody::Json(serde_json::json!({})),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert_eq!(value["credentialStorageEnabled"], false);
    assert_eq!(value["realInferenceEnabled"], false);
    let secret = "DUMMY-PRIVATE-INPUT-NOT-A-KEY";
    let input = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"connectionId":uuid::Uuid::new_v4().to_string(),"connectionRevision":1,"credentialRevision":0,"secret":secret});
    assert_eq!(
        invoke(
            "set_credential",
            tauri::ipc::InvokeBody::Json(input.clone())
        )
        .unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    for field in [
        "commandId",
        "connectionId",
        "connectionRevision",
        "credentialRevision",
    ] {
        let mut invalid = input.clone();
        invalid[field] = serde_json::json!(secret);
        let error = invoke(
            "set_credential",
            tauri::ipc::InvokeBody::Raw(serde_json::to_vec(&invalid).unwrap()),
        )
        .unwrap_err();
        assert_eq!(error, serde_json::json!("InvalidInput"));
        assert!(!error.to_string().contains(secret));
    }
    assert_eq!(
        invoke(
            "set_credential",
            tauri::ipc::InvokeBody::Raw(serde_json::to_vec(&input).unwrap())
        )
        .unwrap_err(),
        serde_json::json!("GateClosed")
    );
    let invalid = serde_json::json!({"commandId":secret,"value":{"kind":"Profile","value":{"maxOutput":secret}},"expectedAccepted":0,"expectedApplied":0});
    let error = invoke("apply_change", tauri::ipc::InvokeBody::Json(invalid)).unwrap_err();
    assert_eq!(error, serde_json::json!("InvalidInput"));
    assert!(!error.to_string().contains(secret));
    browser.store(true, Ordering::Release);
    let value = invoke(
        "snapshot",
        tauri::ipc::InvokeBody::Json(serde_json::json!({})),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert_eq!(value["credentialStorageEnabled"], true);
    assert!(!value.to_string().contains(secret));
    let rows = tauri::async_runtime::block_on(async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM credential_operations")
            .fetch_one(&driver.store().resources().pool)
            .await
            .unwrap()
    });
    assert_eq!(
        rows, 0,
        "malformed or gated mutations never reach OS storage"
    );
    invoke(
        "load_samples",
        tauri::ipc::InvokeBody::Json(serde_json::json!({"value":catalog::sample_draft(), "operationContext":driver.operation_context()})),
    )
    .unwrap();
    let scene = serde_json::json!({
        "commandId": "synthetic-scene-ipc",
        "expectedAccepted": 0,
        "expectedApplied": 0,
        "value": {"kind":"Scene","value":{
            "worldId":"11111111-1111-4111-8111-111111111111",
            "placeId":"22222222-2222-4222-8222-222222222222",
            "text":"IPC-only synthetic mist",
        }},
        "worldScope":{"worldId":"11111111-1111-4111-8111-111111111111",
                      "operationContext":driver.operation_context()},
    });
    for _ in 0..2 {
        invoke("apply_change", tauri::ipc::InvokeBody::Json(scene.clone())).unwrap();
    }
    let mut changed = scene;
    changed["value"]["value"]["text"] = serde_json::json!("Changed text");
    assert_eq!(
        invoke("apply_change", tauri::ipc::InvokeBody::Json(changed)).unwrap_err(),
        serde_json::json!("Conflict"),
    );
    invoke("save_world_vigor", tauri::ipc::InvokeBody::Json(serde_json::json!({
        "commandId":uuid::Uuid::new_v4().to_string(), "worldId":"11111111-1111-4111-8111-111111111111", "revision":0, "value":"Lively"
    }))).unwrap();
    invoke("save_world_tokens",tauri::ipc::InvokeBody::Json(serde_json::json!({
        "commandId":uuid::Uuid::new_v4().to_string(),"worldId":"11111111-1111-4111-8111-111111111111","revision":0,
        "value":{"mode":"Capped","limit":"1000","cycle":"Manual","timezone":"UTC","alertEnabled":true,"alertThreshold":20}
    }))).unwrap();
    let alert = tauri::async_runtime::block_on(async {
        sqlx::query("UPDATE world_token_periods SET consumed=800")
            .execute(&driver.store().resources().pool)
            .await
            .unwrap();
        driver
            .store()
            .resources()
            .refresh_budget_alerts()
            .await
            .unwrap();
        driver
            .store()
            .resources()
            .budget_alerts()
            .await
            .unwrap()
            .remove(0)
    });
    let notified = invoke(
        "snapshot",
        tauri::ipc::InvokeBody::Json(serde_json::json!({})),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert_eq!(notified["settings"]["budgetAlerts"][0]["available"], "200");
    assert!(!notified.to_string().contains("IPC-only synthetic mist"));
    invoke("dismiss_budget_alert",tauri::ipc::InvokeBody::Json(serde_json::json!({"worldId":alert.world_id,"periodId":alert.period_id,"alertRevision":alert.alert_revision}))).unwrap();
    let value = invoke(
        "snapshot",
        tauri::ipc::InvokeBody::Json(serde_json::json!({})),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert_eq!(
        value["settings"]["worldVigor"],
        serde_json::json!({"worldId":"11111111-1111-4111-8111-111111111111","value":"Lively","revision":1})
    );
    assert!(value["settings"]["budgetAlerts"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(value["residents"].as_array().unwrap().len(), 3);
    assert!(value["residents"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["assessmentState"] == "Pending"));
    assert!(value["memberships"]
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["present"] == false));
    for forbidden in [
        "billingClass",
        "moneyPolicy",
        "staminaLevel",
        "activityKind",
        "memorySummary",
    ] {
        assert!(
            !value.to_string().contains(forbidden),
            "normal DTO leaked {forbidden}"
        );
    }
    let claims = tauri::async_runtime::block_on(async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&driver.store().resources().pool)
            .await
            .unwrap()
    });
    assert_eq!(
        claims, 0,
        "offline sample confirmation cannot evaluate or infer"
    );
    let first_world = &value["catalog"]["world"];
    let deletion = |name: serde_json::Value, context: serde_json::Value| {
        invoke(
            "delete_world",
            tauri::ipc::InvokeBody::Json(serde_json::json!({
                "id":first_world["id"], "revision":first_world["revision"],
                "name":name, "operationContext":context
            })),
        )
    };
    assert!(deletion(
        first_world["name"].clone(),
        value["operationContext"].clone()
    )
    .is_err());
    invoke(
        "simulation_control",
        tauri::ipc::InvokeBody::Json(serde_json::json!({"action":"Stop"})),
    )
    .unwrap();
    let stopped_context = serde_json::to_value(driver.operation_context()).unwrap();
    assert!(deletion(serde_json::json!("別世界"), stopped_context.clone()).is_err());
    deletion(first_world["name"].clone(), stopped_context).unwrap();
    let empty = invoke(
        "snapshot",
        tauri::ipc::InvokeBody::Json(serde_json::json!({})),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert!(empty["catalog"]["world"].is_null());
    assert!(empty["catalog"]["agents"].as_array().unwrap().is_empty());
    assert_eq!(empty["runIntent"], false);
}

#[test]
#[cfg(debug_assertions)]
fn development_context_isolates_db_lock_webview_cache_and_logs_before_setup() {
    let app = tauri::test::mock_builder()
        .build(application_context(tauri::generate_context!()).unwrap())
        .unwrap();
    let root = app.path().app_data_dir().unwrap();
    let (identifier, development_root) = if cfg!(feature = "diagnostic-dev") {
        ("dev.mederium.simulation", "dev.mederium.simulation")
    } else {
        ("dev.mederium.desktop", "dev.mederium.development")
    };
    assert_eq!(app.config().identifier, identifier);
    assert_ne!(root, app.path().data_dir().unwrap().join(identifier));
    assert_eq!(app.path().app_config_dir().unwrap(), root);
    assert_eq!(app.path().app_local_data_dir().unwrap(), root);
    assert_eq!(app.path().app_cache_dir().unwrap(), root.join("caches"));
    assert_eq!(app.path().app_log_dir().unwrap(), root.join("logs"));
    assert!(root.to_string_lossy().contains(development_root));
}

#[cfg(feature = "diagnostic-dev")]
#[test]
fn diagnostic_context_uses_the_current_app_with_a_fixed_separate_storage_root() {
    use tauri::Manager;
    let context: tauri::Context<tauri::test::MockRuntime> = tauri::generate_context!();
    assert_eq!(context.config().identifier, "dev.mederium.simulation");
    assert!(context.config().app.windows[0].title.contains("DEV"));
    let app = with_commands(tauri::test::mock_builder())
        .build(application_context(context).unwrap())
        .unwrap();
    for path in [
        app.path().app_data_dir(),
        app.path().app_local_data_dir(),
        app.path().app_config_dir(),
        app.path().app_cache_dir(),
        app.path().app_log_dir(),
    ] {
        let path = path.unwrap();
        let path = path.to_string_lossy();
        assert!(path.contains("dev.mederium.simulation"));
        assert!(!path.contains("dev.mederium.desktop"));
        assert!(!path.contains("dev.mederium.memory-inspector"));
        assert!(!path.contains("dev.mederium.development"));
        if cfg!(debug_assertions) {
            assert!(path.contains(env!("MEDERIUM_WORKTREE_ID")));
        } else {
            assert!(!path.contains("worktrees"));
        }
    }
}

#[test]
fn memory_recovery_reports_blocked_outcomes_as_errors_to_the_dialog() {
    use crate::memory::{MemoryFailure, MemoryRunOutcome};

    assert_eq!(
        super::memory_recovery_completion(MemoryRunOutcome::Committed),
        Ok(())
    );
    assert_eq!(
        super::memory_recovery_completion(MemoryRunOutcome::Blocked(MemoryFailure::ProviderFailed)),
        Err("MemoryProviderFailed".into())
    );
    assert_eq!(
        super::memory_recovery_completion(MemoryRunOutcome::Blocked(MemoryFailure::LimitReached)),
        Err("MemoryLimitReached".into())
    );
}

#[cfg(not(feature = "diagnostic-dev"))]
#[test]
fn selected_evaluation_ipc_requires_confirmation_and_runs_only_the_mock() {
    use crate::credential_commands::CredentialBackend;
    use crate::local_evaluation::selected::{
        multi::import::tests::{fixture, save, SECRET},
        tests::{long_fixture, long_soul, Wire},
    };
    use serde_json::{json, Value};
    use std::path::PathBuf;
    use std::sync::{atomic::AtomicUsize, Mutex};
    use zeroize::Zeroizing;

    #[derive(Default)]
    struct SyntheticKeyStore(AtomicUsize);
    impl CredentialBackend for SyntheticKeyStore {
        fn read(&self, _: &str, _: i64) -> Result<Zeroizing<String>, Error> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(Zeroizing::new(SECRET.into()))
        }
        fn store(&self, _: &str, _: i64, _: &str) -> Result<(), Error> {
            panic!("comparison plan must never write the key store");
        }
        fn delete(&self, _: &str, _: i64) -> Result<(), Error> {
            panic!("comparison plan must never delete a key");
        }
    }

    let evidence = std::env::var_os("MEDERIUM_ISSUE_269_SYNTHETIC_EVIDENCE").map(PathBuf::from);
    let scratch = evidence
        .clone()
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("sel-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&scratch).unwrap();
    let (mut source, selection) = tauri::async_runtime::block_on(long_fixture());
    let credentials = Arc::new(SyntheticKeyStore::default());
    Arc::get_mut(&mut source).unwrap().test_credential_backend = Some(credentials.clone());
    let soul = long_soul();
    let driver = tauri::async_runtime::block_on(ResourceDriver::new(
        source.clone(),
        SystemClock::default(),
        SystemRandom,
    ))
    .unwrap();
    let verify_db = |path: &std::path::Path, name: &str| {
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(path.join("generation-2/mederium.db"))
            .read_only(true);
        let saved: String = tauri::async_runtime::block_on(async {
            let pool = sqlx::sqlite::SqlitePoolOptions::new()
                .connect_with(options)
                .await
                .unwrap();
            let saved = sqlx::query_scalar(
                "SELECT json_extract(data,'$.markdown') FROM agents WHERE json_extract(data,'$.name')=?"
            ).bind(name).fetch_one(&pool).await.unwrap();
            pool.close().await;
            saved
        });
        assert_eq!(saved.as_bytes(), soul.as_bytes());
    };
    let wire = Arc::new(Wire::default());
    let picked = Arc::new(Mutex::new(None::<PathBuf>));
    {
        let mut evaluation = LocalEvaluation::with_selected_fixture(&scratch, wire.clone());
        let dialog = picked.clone();
        evaluation.comparison_plan_picker = Some(Arc::new(move || dialog.lock().unwrap().take()));
        let app = with_commands(tauri::test::mock_builder())
            .manage(Some(evaluation))
            .manage(ApplicationService {
                driver: driver.clone(),
                world_sets: world_set_files::WorldSets::new(driver.clone()),
                native_inference_ready: true,
                resident_files_enabled: false,
                resident_import_previews: Default::default(),
                credential_storage_ready: true,
                browser_storage_disabled: Arc::new(AtomicBool::new(true)),
                #[cfg(not(feature = "diagnostic-dev"))]
                observation_open: Default::default(),
            })
            .build(tauri::generate_context!())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |command: &str, args: Value, origin: &str| {
            tauri::test::get_ipc_response(
                &window,
                tauri::webview::InvokeRequest {
                    cmd: command.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: origin.parse().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(args),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
            )
        };
        let local = "http://tauri.localhost";
        assert_eq!(
            invoke(
                "import_comparison_evaluation_plan",
                json!({"path": "refuse"}),
                local
            )
            .unwrap_err(),
            json!("InvalidInput")
        );
        let selection = json!({"worldId": selection.world_id, "placeId": selection.place_id,
            "residentId": selection.resident_id, "profileId": selection.profile_id, "maxTurns": 1});
        let request = |confirmation: &str, approved: bool| {
            json!({
                "selection": selection, "confirmation": confirmation, "confirmedUnmetered": approved,
            })
        };
        let mut extra = selection.clone();
        extra["endpoint"] = json!("unexpected");
        assert_eq!(
            invoke("preview_selected_evaluation", extra, local).unwrap_err(),
            json!("InvalidInput")
        );
        let change_soul = |body: &str| {
            tauri::async_runtime::block_on(async {
                let id = selection["residentId"].as_str().unwrap();
                let current = source
                    .catalog()
                    .await
                    .unwrap()
                    .agents
                    .into_iter()
                    .find(|agent| agent.id == id)
                    .unwrap();
                source
                    .correct_definition(
                        crate::generation2::DefinitionTarget::Soul,
                        id,
                        current.revision,
                        body,
                    )
                    .await
                    .unwrap();
                let registered = source
                    .catalog()
                    .await
                    .unwrap()
                    .agents
                    .into_iter()
                    .find(|agent| agent.id == id)
                    .unwrap();
                assert_eq!(registered.markdown.as_bytes(), body.as_bytes());
            });
        };
        let over = "x".repeat(1_048_577);
        change_soul(&over);
        for (command, args) in [
            ("preview_selected_evaluation", selection.clone()),
            ("start_selected_evaluation", request("unapproved", true)),
        ] {
            assert_eq!(
                invoke(command, args, local).unwrap_err(),
                json!("EvaluationDefinitionTooLarge:1048577:1048576")
            );
        }
        assert!(!scratch.join("local-evaluation").exists());
        assert!(wire.seen.lock().unwrap().is_empty());
        change_soul(&soul);

        let preview: Value = invoke("preview_selected_evaluation", selection.clone(), local)
            .unwrap()
            .deserialize()
            .unwrap();
        assert!(preview["problem"].is_null(), "{preview}");
        assert_eq!(preview["plan"]["definitions"]["resident"]["markdown"], soul);
        let token = preview["confirmation"].as_str().unwrap();
        assert_eq!(
            invoke("start_selected_evaluation", request(token, false), local).unwrap_err(),
            json!("EvaluationCostConfirmationRequired")
        );
        assert!(invoke(
            "start_selected_evaluation",
            request(token, true),
            "https://remote.invalid"
        )
        .is_err());
        assert!(!scratch.join("local-evaluation").exists());
        assert!(wire.seen.lock().unwrap().is_empty());
        let started: Value = invoke("start_selected_evaluation", request(token, true), local)
            .unwrap()
            .deserialize()
            .unwrap();
        assert_eq!(started["state"], "running");
        let done = (0..800)
            .find_map(|_| {
                let status: Value = invoke("selected_evaluation_status", json!({}), local)
                    .unwrap()
                    .deserialize()
                    .unwrap();
                if let Some(path) = status["resultPath"].as_str() {
                    Some((status["state"].clone(), path.to_string()))
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    None
                }
            })
            .expect("selected trial did not publish a result");
        assert_eq!(done.0, "completed");
        let result: Value = serde_json::from_slice(&std::fs::read(done.1).unwrap()).unwrap();
        assert_eq!(result["trialId"], started["trialId"]);
        assert_eq!(result["kind"], "selectedFreshEvaluation");
        assert_eq!(result["plan"]["definitions"]["resident"]["markdown"], soul);
        let directory = std::path::Path::new(started["directory"].as_str().unwrap());
        assert!(
            directory
                .join("selected-started.json")
                .metadata()
                .unwrap()
                .len()
                > 128 * 1024
        );
        verify_db(directory, "resident");
        assert_eq!(wire.seen.lock().unwrap().len(), 4);

        let profile = selection["profileId"].as_str().unwrap();
        let mut comparison = serde_json::to_value(
            crate::local_evaluation::selected::multi::tests::selection(profile),
        )
        .unwrap();
        comparison["repetitions"] = json!(1);
        comparison["maxTurns"] = json!(1);
        comparison["residents"][0]["soul"]["markdown"] = json!(soul);
        for condition in comparison["conditions"].as_array_mut().unwrap() {
            condition["world"]["markdown"] = json!("w".repeat(49_000));
        }
        let mut extra = comparison.clone();
        extra["storagePath"] = json!("refuse");
        assert_eq!(
            invoke("preview_comparison_evaluation", extra, local).unwrap_err(),
            json!("InvalidInput")
        );
        let mut largest = comparison.clone();
        largest["repetitions"] = json!(2);
        for condition in largest["conditions"].as_array_mut().unwrap() {
            condition["world"]["markdown"] = json!("w".repeat(1024 * 1024));
            condition["place"]["markdown"] = json!("p".repeat(1024 * 1024));
        }
        for resident in largest["residents"].as_array_mut().unwrap() {
            resident["soul"]["markdown"] = json!("s".repeat(1024 * 1024));
        }
        let preview_large = |definition| -> Value {
            invoke("preview_comparison_evaluation", definition, local)
                .unwrap()
                .deserialize()
                .unwrap()
        };
        let plain = preview_large(largest.clone());
        let extra = 8 * 1024 * 1024 - serde_json::to_vec(&plain["plan"]).unwrap().len();
        largest["residents"][0]["soul"]["markdown"] = json!(format!(
            "{}{}",
            "\"".repeat(extra),
            "s".repeat(1024 * 1024 - extra)
        ));
        let full = preview_large(largest.clone());
        assert_eq!(
            serde_json::to_vec(&full["plan"]).unwrap().len(),
            8 * 1024 * 1024
        );
        assert_eq!(
            invoke("start_comparison_evaluation", json!({
                "selection": largest, "confirmation": full["confirmation"], "confirmedUnmetered": false,
            }), local).unwrap_err(),
            json!("EvaluationCostConfirmationRequired")
        );
        assert_eq!(wire.seen.lock().unwrap().len(), 4);

        let preview: Value = invoke("preview_comparison_evaluation", comparison.clone(), local)
            .unwrap()
            .deserialize()
            .unwrap();
        assert!(preview["problem"].is_null(), "{preview}");
        assert_eq!(
            preview["plan"]["definition"]["residents"][0]["soul"]["markdown"],
            soul
        );
        let read_ipc = |command, args| -> Value {
            invoke(command, args, local).unwrap().deserialize().unwrap()
        };
        let import = |path: &std::path::Path| {
            *picked.lock().unwrap() = Some(path.to_owned());
            invoke("import_comparison_evaluation_plan", json!({}), local)
        };
        let catalog_before = read_ipc("snapshot", json!({}));
        let result_entries = || {
            std::fs::read_dir(scratch.join("local-evaluation"))
                .unwrap()
                .count()
        };
        let entries_before = result_entries();
        assert!(read_ipc("import_comparison_evaluation_plan", json!({})).is_null());
        assert!(invoke(
            "import_comparison_evaluation_plan",
            json!({}),
            "https://remote.invalid"
        )
        .is_err());

        let large_root = scratch.join("maximum-input");
        let large_path = large_root.join("plan.json");
        let mut large_file = fixture(&large_root, &full["plan"]);
        save(&large_path, &large_file);
        let imported_large: Value = import(&large_path).unwrap().deserialize().unwrap();
        assert_eq!(imported_large["mismatches"], json!([]));
        assert_eq!(imported_large["preview"], full);
        assert_eq!(
            imported_large["preview"]["plan"]["order"],
            json!([
                {"condition":"A","repetition":1},{"condition":"B","repetition":1},
                {"condition":"A","repetition":2},{"condition":"B","repetition":2}
            ])
        );
        use sha2::{Digest, Sha256};
        let long_path = large_root.join("定義/soul-0.md");
        let mut raw = std::fs::read(&long_path).unwrap();
        let last = raw.last_mut().unwrap();
        assert_eq!(*last, b's');
        *last = b'"';
        std::fs::write(&long_path, &raw).unwrap();
        large_file["residents"][0]["soul"]["sha256"] = json!(format!("{:x}", Sha256::digest(&raw)));
        save(&large_path, &large_file);
        assert_eq!(
            import(&large_path).unwrap_err(),
            json!("EvaluationPlanTooLarge:8388609:8388608")
        );

        let input_root = scratch.join("plan-input");
        let path = input_root.join("plan.json");
        let plan_file = fixture(&input_root, &preview["plan"]);
        let mut wrong = plan_file.clone();
        wrong["model"]["profileId"] = json!(uuid::Uuid::new_v4());
        save(&path, &wrong);
        assert_eq!(
            import(&path).unwrap_err(),
            json!("ComparisonImport:model:ModelUnavailable")
        );
        wrong = plan_file.clone();
        wrong["model"]["connectionId"] = json!(uuid::Uuid::new_v4());
        wrong["model"]["modelId"] = json!(SECRET);
        wrong["model"]["maxOutput"] = json!(1);
        wrong["expectedLimits"]["totalRequests"] = json!(1);
        wrong["expectedLimits"]["totalTokens"] = json!(1);
        wrong["expectedLimits"]["deadlineSeconds"] = json!(1);
        save(&path, &wrong);
        let mismatched: Value = import(&path).unwrap().deserialize().unwrap();
        let mismatches = mismatched["mismatches"].as_array().unwrap();
        assert_eq!(
            mismatches
                .iter()
                .map(|item| item["field"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "model.connectionId",
                "model.modelId",
                "model.maxOutput",
                "expectedLimits.totalRequests",
                "expectedLimits.totalTokens",
                "expectedLimits.deadlineSeconds"
            ]
        );
        assert_eq!(mismatches[2]["expected"], "1");
        assert_eq!(
            mismatches[2]["actual"],
            preview["plan"]["model"]["maxOutput"].to_string()
        );
        assert!(mismatches[1]["expected"].is_null());
        assert_eq!(mismatched["preview"]["confirmation"], "");
        assert!(!mismatched.to_string().contains(SECRET));
        assert!(!mismatched.to_string().contains("plan-input"));

        save(&path, &plan_file);
        let imported: Value = import(&path).unwrap().deserialize().unwrap();
        assert_eq!(imported["mismatches"], json!([]));
        assert_eq!(imported["plannedEndAt"], "2026-12-28T21:34:56+09:00");
        assert_eq!(imported["preview"], preview);
        assert!(!std::fs::read_to_string(&path).unwrap().contains(SECRET));
        let body = std::fs::read(input_root.join("定義/soul-0.md")).unwrap();
        assert_eq!(body.len(), 37_142);
        assert_eq!(body, soul.as_bytes());
        std::fs::rename(&input_root, scratch.join("moved-input")).unwrap();

        let recheck = |draft| json!({"importId": imported["importId"], "selection": draft});
        let mut modified = comparison.clone();
        modified["maxTurns"] = json!(2);
        assert_eq!(
            invoke(
                "recheck_comparison_evaluation_plan",
                recheck(modified),
                local
            )
            .unwrap_err(),
            json!("ComparisonImport:plan:DraftChanged")
        );
        let reviewed = read_ipc(
            "recheck_comparison_evaluation_plan",
            recheck(comparison.clone()),
        );
        assert_eq!(reviewed, imported);
        assert_eq!(read_ipc("snapshot", json!({})), catalog_before);
        assert_eq!(result_entries(), entries_before);
        assert_eq!(wire.seen.lock().unwrap().len(), 4);
        assert_eq!(credentials.0.load(Ordering::Relaxed), 0);

        let request = |approved| {
            json!({
                "selection": reviewed["preview"]["plan"]["definition"],
                "confirmation": reviewed["preview"]["confirmation"],
                "confirmedUnmetered": approved,
            })
        };
        assert_eq!(
            invoke("start_comparison_evaluation", request(false), local).unwrap_err(),
            json!("EvaluationCostConfirmationRequired")
        );
        assert!(invoke(
            "start_comparison_evaluation",
            request(true),
            "https://remote.invalid"
        )
        .is_err());
        assert_eq!(wire.seen.lock().unwrap().len(), 4);
        let start: Value = invoke("start_comparison_evaluation", request(true), local)
            .unwrap()
            .deserialize()
            .unwrap();
        assert_eq!(start["state"], "running");
        let settled = (0..800)
            .find_map(|_| {
                let status: Value = invoke("comparison_evaluation_status", json!({}), local)
                    .unwrap()
                    .deserialize()
                    .unwrap();
                if matches!(status["state"].as_str(), Some("running" | "stopping")) {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    None
                } else {
                    Some(status)
                }
            })
            .expect("comparison did not stop");
        assert_eq!(settled["state"], "completed", "{settled}");
        assert_eq!(settled["trials"][0]["normalTurns"], 1);
        assert_eq!(settled["trials"][1]["normalTurns"], 1);
        let seen = wire.seen.lock().unwrap();
        assert_eq!(seen.len(), 24);
        assert!(seen[..4].iter().all(|call| call["soul"] == soul));
        for (index, condition) in ["ONLY-PLACE-A", "ONLY-PLACE-B"].iter().enumerate() {
            let segment = &seen[4 + index * 10..14 + index * 10];
            assert_eq!(
                segment[..6]
                    .iter()
                    .filter(|call| call["soul"] == soul)
                    .count(),
                2
            );
            assert!(segment[6..]
                .iter()
                .any(|call| call["soul"] == soul && call.to_string().contains(condition)));
            let trial = settled["trials"][index]["trialId"].as_str().unwrap();
            verify_db(&scratch.join("local-evaluation").join(trial), "Resident 1");
        }
        let directory = std::path::Path::new(start["directory"].as_str().unwrap());
        let published = std::fs::read(directory.join("comparison-result.json")).unwrap();
        assert!(published.len() > 128 * 1024);
        let report: Value = serde_json::from_slice(&published).unwrap();
        assert_eq!(
            report["plan"]["definition"]["residents"][0]["soul"]["markdown"],
            soul
        );
        assert_eq!(report["plan"], reviewed["preview"]["plan"]);
        assert!(!report.to_string().contains(SECRET));
        assert_eq!(credentials.0.load(Ordering::Relaxed), 0);
    }
    if evidence.is_some() {
        println!("Issue 269 synthetic evidence: {}", scratch.display());
    } else {
        std::fs::remove_dir_all(scratch).unwrap();
    }
}

#[cfg(not(feature = "diagnostic-dev"))]
#[test]
#[ignore = "requires an interactive Windows desktop with WebView2"]
fn comparison_import_maximum_round_trip_over_webview2() {
    use crate::local_evaluation::{
        definition_limits::{DEFINITION_LIMIT, PLAN_LIMIT},
        selected::{
            multi::{
                import::tests::{fixture, save},
                tests::selection,
            },
            tests::{long_fixture, Wire},
        },
    };
    use serde_json::{json, Value};
    use std::sync::Mutex;

    let scratch = tempfile::tempdir().unwrap();
    let (source, selected) = tauri::async_runtime::block_on(long_fixture());
    let wire = Arc::new(Wire::default());
    let mut evaluation = LocalEvaluation::with_selected_fixture(scratch.path(), wire.clone());
    let mut draft = serde_json::to_value(selection(&selected.profile_id)).unwrap();
    draft["repetitions"] = json!(2);
    for entry in draft["conditions"].as_array_mut().unwrap() {
        entry["world"]["markdown"] = json!("w".repeat(DEFINITION_LIMIT));
        entry["place"]["markdown"] = json!("p".repeat(DEFINITION_LIMIT));
    }
    for entry in draft["residents"].as_array_mut().unwrap() {
        entry["soul"]["markdown"] = json!("s".repeat(DEFINITION_LIMIT));
    }
    let native_preview = |draft: Value| {
        serde_json::to_value(
            tauri::async_runtime::block_on(
                evaluation.preview_comparison(&source, serde_json::from_value(draft).unwrap()),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let plain = native_preview(draft.clone());
    let extra = PLAN_LIMIT - serde_json::to_vec(&plain["plan"]).unwrap().len();
    draft["residents"][0]["soul"]["markdown"] = json!(format!(
        "{}{}",
        "\"".repeat(extra),
        "s".repeat(DEFINITION_LIMIT - extra)
    ));
    let full = native_preview(draft);
    let root = scratch.path().join("plan-input");
    let path = root.join("plan.json");
    save(&path, &fixture(&root, &full["plan"]));
    let picked = Mutex::new(Some(path));
    evaluation.comparison_plan_picker = Some(Arc::new(move || picked.lock().unwrap().take()));
    let driver = tauri::async_runtime::block_on(ResourceDriver::new(
        source,
        SystemClock::default(),
        SystemRandom,
    ))
    .unwrap();
    let completed = Arc::new(AtomicBool::new(false));
    let reported = completed.clone();
    let browser_data = scratch.path().join("browser");
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    let app = with_commands(tauri::Builder::default().any_thread())
        .manage(Some(evaluation))
        .manage(ApplicationService {
            driver: driver.clone(),
            world_sets: world_set_files::WorldSets::new(driver),
            native_inference_ready: false,
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            credential_storage_ready: false,
            browser_storage_disabled: Arc::new(AtomicBool::new(false)),
            observation_open: Default::default(),
        })
        .setup(move |app| {
            let reported = reported.clone();
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
                .data_directory(browser_data)
                .devtools(false)
                .visible(false)
                .initialization_script(r#"
                            window.addEventListener("DOMContentLoaded", async () => {
                              try {
                                const invoke = window.__TAURI_INTERNALS__.invoke;
                                const imported = await invoke("import_comparison_evaluation_plan");
                                const { plan, confirmation } = imported.preview;
                                const bytes = new TextEncoder().encode(JSON.stringify(plan)).byteLength;
                                const reviewed = await invoke("recheck_comparison_evaluation_plan", {
                                  importId: imported.importId, selection: plan.definition,
                                });
                                const cancelled = await invoke("import_comparison_evaluation_plan");
                                const state = await invoke("comparison_evaluation_status");
                                if (bytes !== 8388608 || !confirmation || imported.mismatches.length ||
                                    reviewed.preview.confirmation !== confirmation || cancelled !== null || state !== null) {
                                  throw 0;
                                }
                                document.title = "COMPARISON_IMPORT_PASS";
                              } catch {
                                document.title = "COMPARISON_IMPORT_FAIL";
                              }
                            }, { once: true });
                        "#)
                .on_document_title_changed(move |window, title| {
                    if title == "COMPARISON_IMPORT_PASS" {
                        reported.store(true, Ordering::Release);
                        window.app_handle().exit(0);
                    } else if title == "COMPARISON_IMPORT_FAIL" {
                        window.app_handle().exit(1);
                    }
                })
                .build()?;
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(45)).await;
                handle.exit(2);
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    assert_eq!(app.run_return(|_, _| {}), 0);
    assert!(completed.load(Ordering::Acquire));
    assert!(wire.seen.lock().unwrap().is_empty());
    assert!(!scratch.path().join("local-evaluation").exists());
}

#[cfg(not(feature = "diagnostic-dev"))]
#[test]
#[ignore = "interactive WebView2 fixture with an isolated synthetic data directory"]
fn comparison_webview_fixture() {
    use crate::local_evaluation::selected::tests::{fixture_on_disk, Wire};

    let root =
        std::path::PathBuf::from(std::env::var_os("MEDERIUM_COMPARISON_WEBVIEW_FIXTURE").unwrap());
    assert!(root.is_absolute() && root.join("synthetic-fixture").is_file());
    let has_store = root.join("generation-2/mederium.db").is_file();
    let driver = tauri::async_runtime::block_on(async {
        let store = Generation2Store::open(&root).await.unwrap();
        let source = if has_store {
            Arc::new(store)
        } else {
            fixture_on_disk(store, 131_072).await.0
        };
        ResourceDriver::new(source, SystemClock::default(), SystemRandom)
            .await
            .unwrap()
    });
    let evaluation = LocalEvaluation::with_selected_fixture(&root, Arc::new(Wire::default()));
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows[0].data_directory = Some(root.join("webview"));
    with_commands(tauri::Builder::<tauri::Wry>::default().any_thread())
        .plugin(navigation_guard())
        .manage(Some(evaluation))
        .setup(move |app| {
            let browser = Arc::new(AtomicBool::new(false));
            crate::webview_security::install(
                &app.get_webview_window("main").unwrap(),
                browser.clone(),
            )
            .map_err(|_| std::io::Error::other("BrowserStorageGateClosed"))?;
            app.manage(ApplicationService {
                driver: driver.clone(),
                world_sets: world_set_files::WorldSets::new(driver.clone()),
                native_inference_ready: true,
                resident_files_enabled: false,
                resident_import_previews: Default::default(),
                credential_storage_ready: true,
                browser_storage_disabled: browser,
                observation_open: Default::default(),
            });
            Ok(())
        })
        .run(context)
        .unwrap();
}

#[cfg(not(feature = "diagnostic-dev"))]
#[test]
fn comparison_ipc_rejects_stale_contract_and_route_and_stops_at_handoff() {
    use crate::local_evaluation::selected::{
        multi::tests::{selection, ComparisonProbe, HandoffPhase},
        tests::{fixture, Wire},
    };
    use serde_json::{json, Value};
    for scenario in ["model", "route", "stop"] {
        let scratch = std::env::temp_dir().join(format!("sel-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&scratch).unwrap();
        let (source, selected) = tauri::async_runtime::block_on(fixture());
        let driver = tauri::async_runtime::block_on(ResourceDriver::new(
            source.clone(),
            SystemClock::default(),
            SystemRandom,
        ))
        .unwrap();
        let wire = Arc::new(Wire::default());
        let mut evaluation = LocalEvaluation::with_selected_fixture(&scratch, wire.clone());
        let probe = Arc::new(ComparisonProbe::at(HandoffPhase::Verified));
        evaluation.observe_comparison(probe.clone());
        {
            let app = with_commands(tauri::test::mock_builder())
                .manage(Some(evaluation))
                .manage(ApplicationService {
                    driver: driver.clone(),
                    world_sets: world_set_files::WorldSets::new(driver.clone()),
                    native_inference_ready: true,
                    resident_files_enabled: false,
                    resident_import_previews: Default::default(),
                    credential_storage_ready: true,
                    browser_storage_disabled: Arc::new(AtomicBool::new(true)),
                    #[cfg(not(feature = "diagnostic-dev"))]
                    observation_open: Default::default(),
                })
                .build(tauri::generate_context!())
                .unwrap();
            let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
                .build()
                .unwrap();
            let invoke = |command: &str, args: Value| {
                tauri::test::get_ipc_response(
                    &window,
                    tauri::webview::InvokeRequest {
                        cmd: command.into(),
                        callback: tauri::ipc::CallbackFn(0),
                        error: tauri::ipc::CallbackFn(1),
                        url: "http://tauri.localhost".parse().unwrap(),
                        body: tauri::ipc::InvokeBody::Json(args),
                        headers: Default::default(),
                        invoke_key: tauri::test::INVOKE_KEY.into(),
                    },
                )
            };
            let mut draft = serde_json::to_value(selection(&selected.profile_id)).unwrap();
            draft["maxTurns"] = json!(1);
            let preview: Value = invoke("preview_comparison_evaluation", draft.clone())
                .unwrap()
                .deserialize()
                .unwrap();
            assert!(preview["problem"].is_null(), "{preview}");
            let model = &preview["plan"]["model"];
            assert_eq!(
                &preview["plan"]["definition"]["differences"],
                &json!(["place"])
            );
            assert_eq!(
                &preview["plan"]["reasoning"],
                &json!({"decision":"default","utterance":"default","summary":"default"})
            );
            assert_eq!(
                &preview["plan"]["measurementMethod"],
                &json!("LocalApproximation")
            );
            assert_eq!(
                (
                    &model["contextLimit"],
                    &model["maxOutput"],
                    &model["generationTimeoutSeconds"]
                ),
                (&json!(4096), &json!(512), &json!(500))
            );
            let request = json!({"selection":draft,"confirmation":preview["confirmation"],"confirmedUnmetered":true});
            let source_count = || {
                tauri::async_runtime::block_on(async {
                    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                        .fetch_one(&source.resources().pool)
                        .await
                        .unwrap()
                })
            };
            let original_reservations = source_count();
            match scenario {
                "model" => tauri::async_runtime::block_on(async {
                    let raw: String = sqlx::query_scalar(
                        "SELECT data FROM resource_token_model_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1")
                        .bind(&selected.profile_id).fetch_one(&source.resources().pool).await.unwrap();
                    let mut setting: crate::resource_model::TokenModelSetting =
                        serde_json::from_str(&raw).unwrap();
                    setting.model_name.push_str(" revision");
                    source
                        .save_token_model(&uuid::Uuid::new_v4().to_string(), setting)
                        .await
                        .unwrap();
                }),
                "route" => tauri::async_runtime::block_on(async {
                    let mut tx = source.resources().pool.begin().await.unwrap();
                    for statement in [
                        "DELETE FROM route_approval_receipts WHERE connection_id=?",
                        "DELETE FROM connection_route_approvals WHERE connection_id=?",
                    ] {
                        sqlx::query(statement)
                            .bind(model["connectionId"].as_str().unwrap())
                            .execute(&mut *tx)
                            .await
                            .unwrap();
                    }
                    tx.commit().await.unwrap();
                }),
                _ => (),
            }
            if scenario != "stop" {
                let refreshed: Value = invoke("preview_comparison_evaluation", draft)
                    .unwrap()
                    .deserialize()
                    .unwrap();
                assert_ne!(refreshed["confirmation"], preview["confirmation"]);
                if scenario == "route" {
                    assert_eq!(refreshed["problem"], "ApproveRoute");
                }
                assert_eq!(
                    invoke("start_comparison_evaluation", request).unwrap_err(),
                    json!("EvaluationConfirmationChanged")
                );
                assert_eq!(wire.seen.lock().unwrap().len(), 0);
                assert_eq!(source_count(), original_reservations);
                assert!(!scratch.join("local-evaluation").exists());
            } else {
                let started: Value = invoke("start_comparison_evaluation", request)
                    .unwrap()
                    .deserialize()
                    .unwrap();
                tauri::async_runtime::block_on(async {
                    tokio::time::timeout(
                        std::time::Duration::from_secs(12),
                        probe.arrived.notified(),
                    )
                    .await
                    .unwrap();
                });
                let stopping: Value = invoke("stop_comparison_evaluation", json!({}))
                    .unwrap()
                    .deserialize()
                    .unwrap();
                assert_eq!(stopping["state"], "stopping");
                probe.resume.notify_one();
                let done: Value = (0..500)
                    .find_map(|_| {
                        let state: Value = invoke("comparison_evaluation_status", json!({}))
                            .unwrap()
                            .deserialize()
                            .unwrap();
                        if state["state"] == "stopped" {
                            Some(state)
                        } else {
                            std::thread::sleep(std::time::Duration::from_millis(20));
                            None
                        }
                    })
                    .expect("Stop did not persist a terminal state");
                assert_eq!(done["trials"][0]["normalTurns"], 1);
                assert_eq!(wire.seen.lock().unwrap().len(), 10);
                assert!(
                    !std::path::Path::new(started["directory"].as_str().unwrap())
                        .join("trial-2-intent.json")
                        .exists()
                );
                for later in done["trials"].as_array().unwrap().iter().skip(1) {
                    assert_eq!(later["state"], "unstarted");
                    assert!(!scratch
                        .join("local-evaluation")
                        .join(later["trialId"].as_str().unwrap())
                        .exists());
                }
            }
        }
        std::fs::remove_dir_all(&scratch).unwrap();
    }
}

#[test]
fn world_place_and_local_transfer_commands_use_the_main_window_and_current_native_context() {
    let driver = tauri::async_runtime::block_on(async {
        let store = Generation2Store::memory().await.unwrap();
        store
            .register_samples(catalog::sample_draft())
            .await
            .unwrap();
        ResourceDriver::new(Arc::new(store), SystemClock::default(), SystemRandom)
            .await
            .unwrap()
    });
    let app = with_commands(tauri::test::mock_builder())
        .manage(ApplicationService {
            driver: driver.clone(),
            world_sets: world_set_files::WorldSets::new(driver.clone()),
            native_inference_ready: false,
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            credential_storage_ready: false,
            browser_storage_disabled: Arc::new(AtomicBool::new(true)),
            #[cfg(not(feature = "diagnostic-dev"))]
            observation_open: Default::default(),
        })
        .build(tauri::generate_context!())
        .unwrap();
    let main = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let other = tauri::WebviewWindowBuilder::new(&app, "other", Default::default())
        .build()
        .unwrap();
    let call = |window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
                command: &str,
                body: serde_json::Value| {
        tauri::test::get_ipc_response(
            window,
            tauri::webview::InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
    };
    call(
        &main,
        "simulation_control",
        serde_json::json!({"action":"Stop"}),
    )
    .unwrap();
    let initial = call(&main, "snapshot", serde_json::json!({}))
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    let context = &initial["operationContext"];
    let world_a = &initial["catalog"]["world"];
    let place_a = &initial["catalog"]["place"];
    let agent = &initial["catalog"]["agents"][0];
    let world_id = uuid::Uuid::new_v4();
    let place_id = uuid::Uuid::new_v4();
    let create = serde_json::json!({
        "world":{"id":world_id,"name":"世界B","markdown":"世界の定義","revision":0,"intervalSeconds":180},
        "place":{"id":place_id,"worldId":world_id,"name":"Bの場","markdown":"場の定義","revision":0},
        "operationContext":context
    });
    assert!(call(&other, "create_observation_world", create.clone()).is_err());
    call(&main, "create_observation_world", create).unwrap();
    let destination = serde_json::json!({"worldId":world_id,"worldRevision":1,"placeId":place_id,"placeRevision":1});
    let select = serde_json::json!({"destination":destination,"operationContext":context});
    assert!(call(&other, "select_observation_scope", select.clone()).is_err());
    call(&main, "select_observation_scope", select.clone()).unwrap();
    assert_eq!(
        call(&main, "select_observation_scope", select).unwrap_err(),
        serde_json::json!("GateClosed")
    );
    let selected = call(&main, "snapshot", serde_json::json!({}))
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(
        selected["catalog"]["world"]["id"],
        serde_json::json!(world_id)
    );
    assert!(selected["catalog"]["agents"].as_array().unwrap().is_empty());
    assert_eq!(selected["observationWorlds"].as_array().unwrap().len(), 2);

    let transfer = serde_json::json!({
        "operationId":uuid::Uuid::new_v4(),
        "source":{"scope":{"worldId":world_a["id"],"worldRevision":world_a["revision"],"placeId":place_a["id"],"placeRevision":place_a["revision"]},
            "residentId":agent["id"],"residentRevision":agent["revision"]},
        "destination":destination,"kind":"Move","operationContext":context
    });
    assert!(call(&other, "transfer_local_resident", transfer.clone()).is_err());
    assert_eq!(
        call(&main, "transfer_local_resident", transfer).unwrap_err(),
        serde_json::json!("GateClosed")
    );
}
