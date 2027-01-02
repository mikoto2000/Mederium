use super::*;
use crate::{generation2::Generation2Store, resource_driver::ResourceDriver};

fn assert_retired_history_command(command: &str, rejected: serde_json::Value) {
    let old_permission = format!("allow-{}", command.replace('_', "-"));
    // Tauri can still describe an ungranted permission left in generated build files.
    assert!(
        rejected == serde_json::json!(format!("{command} not allowed. Command not found"))
            || rejected == serde_json::json!(format!("Command {command} not found"))
            || rejected == serde_json::json!(
                format!("{command} not allowed. Permissions associated with this command: {old_permission}")
            ),
        "retired history command {command}: {rejected}"
    );
}
fn retired_history_requests(
    world_id: &serde_json::Value,
    place_id: &serde_json::Value,
    sequence_key: &serde_json::Value,
) -> [(&'static str, serde_json::Value); 5] {
    [
        (
            "search_observation_history",
            serde_json::json!({
                "worldId": world_id, "placeId": place_id,
                "criteria": {"keyword": "窓辺"}, "beforeSequence": sequence_key
            }),
        ),
        (
            "observation_context",
            serde_json::json!({
                "worldId": world_id, "placeId": place_id,
                "sequenceKey": sequence_key
            }),
        ),
        (
            "observation_bookmarks",
            serde_json::json!({"worldId":world_id,"placeId":place_id,"beforeSequence":null}),
        ),
        (
            "observation_turn_records",
            serde_json::json!({"worldId":world_id,"placeId":place_id,"turnNumber":1}),
        ),
        (
            "set_observation_bookmark",
            serde_json::json!({"worldId":world_id,"placeId":place_id,"sequenceKey":sequence_key,"saved":true}),
        ),
    ]
}

#[test]
fn actual_registry_uses_resource_context_and_closes_retired_and_remote_commands() {
    use crate::catalog::{ConnectionDto, ProfileDto};

    let profile_id = uuid::Uuid::new_v4().to_string();
    let driver = tauri::async_runtime::block_on(async {
        let store = Generation2Store::memory().await.unwrap();
        let connection_id = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(ConnectionDto {
                id: connection_id.clone(),
                name: "Synthetic connection".into(),
                url: "https://fixture.invalid/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .save_profile(ProfileDto {
                id: profile_id.clone(),
                connection_id,
                model_id: "synthetic-default".into(),
                context_limit: 4096,
                max_output: 512,
                count_towards_world_budget: true,
                verification: "Manual".into(),
                source: "Synthetic fixture".into(),
                confirmed_at: String::new(),
                revision: 0,
            })
            .await
            .unwrap();
        ResourceDriver::new(Arc::new(store), SystemClock::default(), SystemRandom)
            .await
            .unwrap()
    });
    let builder = with_commands(tauri::test::mock_builder()).manage(ApplicationService {
        driver: driver.clone(),
        world_sets: world_set_files::WorldSets::new(driver.clone()),
        native_inference_ready: true,
        resident_files_enabled: true,
        resident_import_previews: Default::default(),
        credential_storage_ready: true,
        browser_storage_disabled: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        #[cfg(not(feature = "diagnostic-dev"))]
        observation_open: Default::default(),
    });
    #[cfg(all(windows, not(feature = "diagnostic-dev")))]
    let tray_root = tempfile::tempdir().unwrap();
    #[cfg(all(windows, not(feature = "diagnostic-dev")))]
    let builder = {
        use super::tray_confirmation::{stash, ConfirmationPreference, Decision};
        let preference = ConfirmationPreference::load(tray_root.path());
        stash(&preference, || Decision::StashAndSuppress, || true).unwrap();
        builder.manage(Arc::new(tray::TraySession::new(tray_root.path())))
    };
    let app = builder.build(tauri::generate_context!()).unwrap();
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
    assert_eq!(
        value["settings"]["defaultResidentModelProfileId"],
        serde_json::Value::Null
    );
    assert_eq!(value["settings"]["defaultResidentModelRevision"], 0);
    let default_model_args = serde_json::json!({
        "profileId": profile_id,
        "revision": 0,
        "operationContext": value["operationContext"],
    });
    assert!(invoke(
        "save_default_resident_model",
        default_model_args.clone(),
        "https://remote.invalid",
    )
    .is_err());
    invoke(
        "save_default_resident_model",
        default_model_args.clone(),
        local,
    )
    .unwrap();
    assert_eq!(
        invoke("save_default_resident_model", default_model_args, local).unwrap_err(),
        serde_json::json!("Conflict")
    );
    assert_eq!(value["accountingExecutions"], serde_json::json!([]));
    assert!(value.get("budgets").is_none());
    assert!(value.get("moneyPolicy").is_none());
    assert_eq!(value["worldSetAvailable"], true);
    #[cfg(feature = "diagnostic-dev")]
    {
        assert!(value.get("trayConfirmationSuppressed").is_none());
        assert!(invoke("restore_tray_confirmation", serde_json::json!({}), local).is_err());
    }
    #[cfg(all(windows, not(feature = "diagnostic-dev")))]
    {
        let before_window_switch = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(before_window_switch["observationWindowMode"], "Normal");
        for invalid in [
            serde_json::json!({"mode":"Large"}),
            serde_json::json!({"mode":"Compact","width":420}),
        ] {
            assert_eq!(
                invoke("set_observation_window_mode", invalid, local).unwrap_err(),
                serde_json::json!("InvalidInput")
            );
        }
        assert!(invoke(
            "set_observation_window_mode",
            serde_json::json!({"mode":"Compact"}),
            "https://remote.invalid"
        )
        .is_err());
        invoke(
            "set_observation_window_mode",
            serde_json::json!({"mode":"Normal"}),
            local,
        )
        .unwrap();
        assert_eq!(
            invoke("snapshot", serde_json::json!({}), local)
                .unwrap()
                .deserialize::<serde_json::Value>()
                .unwrap(),
            before_window_switch
        );
        assert_eq!(before_window_switch["trayConfirmationSuppressed"], true);
        assert!(invoke(
            "restore_tray_confirmation",
            serde_json::json!({}),
            "https://remote.invalid"
        )
        .is_err());
        assert!(tray_confirmation::ConfirmationPreference::load(tray_root.path()).suppressed());
        invoke("restore_tray_confirmation", serde_json::json!({}), local).unwrap();
        let mut expected = before_window_switch;
        expected["trayConfirmationSuppressed"] = serde_json::json!(false);
        assert_eq!(
            invoke("snapshot", serde_json::json!({}), local)
                .unwrap()
                .deserialize::<serde_json::Value>()
                .unwrap(),
            expected
        );
        assert!(!tray_confirmation::ConfirmationPreference::load(tray_root.path()).suppressed());
    }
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
    let old_clear = serde_json::json!({"profileId": null, "revision": 1, "operationContext": old});
    assert_eq!(
        invoke("save_default_resident_model", old_clear, local).unwrap_err(),
        serde_json::json!("GateClosed")
    );
    let stopped = invoke("snapshot", serde_json::json!({}), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(
        stopped["settings"]["defaultResidentModelProfileId"],
        profile_id.as_str()
    );
    assert_eq!(stopped["settings"]["defaultResidentModelRevision"], 1);
    #[cfg(not(feature = "diagnostic-dev"))]
    {
        assert_eq!(stopped["lifecycle"], "Stopped");
        let sample = |sample_id| {
            serde_json::json!({
                "operationContext": stopped["operationContext"], "sampleId": sample_id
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
        assert_eq!(preview["version"], 3);
        assert_eq!(preview["items"][0]["name"], "雨窓の休憩室");
        assert_eq!(preview["items"][1]["parent"], preview["items"][0]["key"]);
        assert_eq!(preview["items"][3]["name"], "スズ");
        let selection = serde_json::json!({
            "definitions": [preview["items"][3]["key"]], "memory": []
        });
        assert!(invoke(
            "accept_world_set",
            serde_json::json!({"previewId": preview["id"]}),
            local
        )
        .is_err());
        let reviewed = invoke(
            "review_world_set_import",
            serde_json::json!({
                "previewId": preview["id"], "selection": selection, "additionalCopy": false
            }),
            local,
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
        assert_eq!(reviewed["items"].as_array().unwrap().len(), 1);
        let accepted = invoke(
            "accept_world_set",
            serde_json::json!({"previewId": reviewed["id"]}),
            local,
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
        assert_eq!(accepted["items"][0]["kind"], "resident");
        assert_eq!(accepted["items"][0]["name"], "スズ");
        invoke(
            "cancel_world_set_preview",
            serde_json::json!({"previewId": preview["id"]}),
            local,
        )
        .unwrap();
    }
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
    for command in [
        "local_evaluation_status",
        "start_local_evaluation",
        "stop_local_evaluation",
        "preview_selected_evaluation",
        "start_selected_evaluation",
        "selected_evaluation_status",
        "stop_selected_evaluation",
        "preview_comparison_evaluation",
        "import_comparison_evaluation_plan",
        "recheck_comparison_evaluation_plan",
        "start_comparison_evaluation",
        "comparison_evaluation_status",
        "stop_comparison_evaluation",
        "evaluation_history",
        "preview_evaluation_resume",
        "confirm_evaluation_resume",
    ] {
        let rejected = invoke(command, serde_json::json!({}), local).unwrap_err();
        assert!(
            rejected == serde_json::json!(format!("{command} not allowed. Command not found"))
                || rejected == serde_json::json!(format!("Command {command} not found")),
            "removed evaluation command {command}: {rejected}"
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
    #[cfg(not(feature = "diagnostic-dev"))]
    {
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
    }
    #[cfg(feature = "diagnostic-dev")]
    assert!(invoke(
        "cancel_world_set_preview",
        serde_json::json!({"previewId":"11111111-1111-4111-8111-111111111111"}),
        local
    )
    .is_err());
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
    for (command, body) in retired_history_requests(
        &history["worldId"],
        &history["placeId"],
        &history["beforeSequence"],
    ) {
        for origin in [local, "https://remote.invalid"] {
            assert_retired_history_command(
                command,
                invoke(command, body.clone(), origin).unwrap_err(),
            );
        }
    }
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
    let filter = serde_json::json!({
        "worldId":"11111111-1111-4111-8111-111111111111",
        "fromMs":"0","toMs":"2000","connectionId":null,"modelId":null,"kind":null
    });
    let history_query = serde_json::json!({"filter":filter, "after":null});
    let other = tauri::WebviewWindowBuilder::new(&app, "usage-denied", Default::default())
        .build()
        .unwrap();
    for (cmd, body) in [
        ("query_usage_history", history_query.clone()),
        ("export_usage_history", filter),
    ] {
        assert_eq!(
            invoke(cmd, body.clone(), local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
        assert!(invoke(cmd, body.clone(), "https://remote.invalid").is_err());
        let denied = tauri::test::get_ipc_response(
            &other,
            tauri::webview::InvokeRequest {
                cmd: cmd.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: local.parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(body.clone()),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
        .unwrap_err();
        assert!(denied.as_str().unwrap().contains("not allowed"));
        let mut injected = body;
        injected["path"] = serde_json::json!("C:/PRIVATE_FIXTURE.csv");
        assert_eq!(
            invoke(cmd, injected, local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
    }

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
    let search_id = "11111111-1111-4111-8111-111111111122";
    let cancel = serde_json::json!({"cancelSearchId":search_id});
    assert!(invoke(
        "query_usage_history",
        cancel.clone(),
        "https://remote.invalid"
    )
    .is_err());
    assert_eq!(
        invoke("query_usage_history", cancel, local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap(),
        serde_json::Value::Null,
    );
    let mut abandoned = history_query.clone();
    abandoned["searchId"] = serde_json::json!(search_id);
    assert_eq!(
        invoke("query_usage_history", abandoned, local).unwrap_err(),
        "GateClosed"
    );
    let recorded = invoke("query_usage_history", history_query, local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(recorded["rowCount"], "0");
    assert_eq!(recorded["companionAvailable"], true);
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
    let adjustment_scope = serde_json::json!({
        "worldId": configured.world_id, "periodId": configured.period_id, "account": "World"
    });
    let account_query = serde_json::json!({"worldId": configured.world_id, "account": "World"});
    let detail_query = serde_json::json!({"scope": adjustment_scope, "page": 0});
    let draft = serde_json::json!({"scope": adjustment_scope, "change": {
        "kind": "Set", "delta": "15", "coverageConfirmed": false, "reason": "合成"
    }});
    let preview = invoke("preview_period_adjustment", draft.clone(), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(preview["status"], "NeedsReview");
    assert_eq!(preview["after"], "0");
    let confirm = serde_json::json!({
        "operationId": "88888888-8888-4888-8888-888888888889",
        "confirmation": preview["confirmation"], "draft": draft
    });
    let usage_review = serde_json::json!({"worldId": configured.world_id, "page": 0});
    for (command, input) in [
        ("adjustment_periods", &account_query),
        ("adjustment_detail", &detail_query),
        ("preview_period_adjustment", &draft),
        ("confirm_period_adjustment", &confirm),
        ("export_period_adjustments", &adjustment_scope),
        ("query_usage_review", &usage_review),
    ] {
        assert!(invoke(command, input.clone(), "https://remote.invalid").is_err());
        let mut forged = input.clone();
        forged["path"] = serde_json::json!("synthetic.csv");
        assert_eq!(
            invoke(command, forged, local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
    }
    let usage_page = serde_json::json!({
        "action": "usagePage", "worldId": configured.world_id, "periodId": null, "beforeId": null
    });
    assert!(invoke(
        "observation_companion",
        usage_page.clone(),
        "https://remote.invalid"
    )
    .is_err());
    let initial_page = invoke("observation_companion", usage_page.clone(), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(
        initial_page,
        serde_json::json!({"rows": [], "nextBeforeId": null})
    );
    let mut invalid_page = usage_page.clone();
    invalid_page["periodId"] = serde_json::json!(configured.period_id);
    assert_eq!(
        invoke("observation_companion", invalid_page, local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    let mut forged_page = usage_page;
    forged_page["limit"] = serde_json::json!(1_000_000);
    assert_eq!(
        invoke("observation_companion", forged_page, local).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    let periods = invoke("adjustment_periods", account_query, local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(periods["periods"][0]["id"], configured.period_id);
    let saved = invoke("confirm_period_adjustment", confirm.clone(), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    let repeated = invoke("confirm_period_adjustment", confirm, local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(saved, repeated);
    let detail = invoke("adjustment_detail", detail_query, local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert!(detail["remaining"].is_null());
    assert_eq!(detail["status"], "NeedsReview");
    assert_eq!(detail["history"].as_array().unwrap().len(), 1);
    let empty_details = invoke("query_usage_review", usage_review, local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(empty_details["executions"], serde_json::json!([]));
    for command in ["query_usage", "export_usage"] {
        assert!(invoke(command, query.clone(), "https://remote.invalid").is_err());
        let mut injected = query.clone();
        injected["path"] = serde_json::json!("C:/PRIVATE_FIXTURE.csv");
        assert_eq!(
            invoke(command, injected, local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
    }
    #[cfg(feature = "diagnostic-dev")]
    for command in ["preview_resident_file", "export_resident_file"] {
        let error = invoke(command, serde_json::json!({}), local).unwrap_err();
        assert!(
            error
                .as_str()
                .is_some_and(|value| value.starts_with(&format!("{command} not allowed."))),
            "{command}: {error}"
        );
    }
    #[cfg(not(feature = "diagnostic-dev"))]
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

    const SCENE_SEQUENCE: i64 = 9_007_199_254_740_993;
    let (history_world, history_place) = tauri::async_runtime::block_on(async {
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
             VALUES(?,?,?,'Place','SceneIntroduced',json_object('text',?,'private','INTERNAL_FIXTURE_MARKER'))",
        )
        .bind(SCENE_SEQUENCE).bind("ipc-history-scene").bind(&turn)
        .bind("窓辺%_の霧").execute(pool).await.unwrap();
        (world, place)
    });
    let found = invoke(
        "observation_history",
        serde_json::json!({
            "worldId": history_world, "placeId": history_place,
            "beforeSequence": (SCENE_SEQUENCE + 1).to_string()
        }),
        local,
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    let scene = &found["events"][0];
    assert_eq!(found["events"].as_array().unwrap().len(), 1);
    assert_eq!(scene["sequenceKey"], SCENE_SEQUENCE.to_string());
    assert_eq!(scene["kind"], "SceneIntroduced");
    assert_eq!(scene["text"], "窓辺%_の霧");
    assert!(scene["speaker"].is_null());
    assert!(!found.to_string().contains("INTERNAL_FIXTURE_MARKER"));
    let source = serde_json::json!({
        "action":"source",
        "target":{"worldId":history_world,"placeId":history_place},
        "source":{"worldId":history_world,"placeId":history_place,"position":1,"eventId":"ipc-history-scene"}
    });
    let context = invoke("observation_companion", source.clone(), local)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(context["event"]["text"], scene["text"]);
    assert!(context["event"]["speaker"].is_null());
    assert!(invoke("observation_companion", source, "https://remote.invalid").is_err());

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
    // Issue #340: budget threshold alerts are retired; the snapshot carries none.
    tauri::async_runtime::block_on(async {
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
    });
    let notified = invoke(
        "snapshot",
        tauri::ipc::InvokeBody::Json(serde_json::json!({})),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    assert!(notified["settings"]["budgetAlerts"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!notified.to_string().contains("IPC-only synthetic mist"));
    let value = notified;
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
    let detail = invoke(
        "garden_detail",
        tauri::ipc::InvokeBody::Json(serde_json::json!({
            "target":{"worldId":first_world["id"]}
        })),
    )
    .unwrap()
    .deserialize::<serde_json::Value>()
    .unwrap();
    let deletion = |name: serde_json::Value, context: serde_json::Value| {
        let mut guard = detail["deletion"].clone();
        guard["world"]["name"] = name;
        invoke(
            "delete_garden_target",
            tauri::ipc::InvokeBody::Json(serde_json::json!({
                "target":guard, "operationContext":context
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
    let new_place_id = uuid::Uuid::new_v4();
    let add_place = serde_json::json!({
        "worldId":world_id,
        "worldRevision":1,
        "place":{"id":new_place_id,"worldId":world_id,"name":"もう一つの場","markdown":"場の定義","revision":0},
        "operationContext":context
    });
    assert!(call(&other, "create_observation_place", add_place.clone()).is_err());
    assert_eq!(
        call(
            &main,
            "apply_change",
            serde_json::json!({
                "commandId":"wrong-world-place",
                "value":{"kind":"Place","value":add_place["place"]},
                "expectedAccepted":0,"expectedApplied":0,
                "worldScope":{"worldId":world_a["id"],"operationContext":context}
            }),
        )
        .unwrap_err(),
        serde_json::json!("Conflict")
    );
    for (field, value, error) in [
        ("worldRevision", serde_json::json!(2), "Conflict"),
        ("worldId", world_a["id"].clone(), "InvalidInput"),
        (
            "operationContext",
            serde_json::json!({"sessionId":context["sessionId"],"epoch":u64::MAX.to_string()}),
            "GateClosed",
        ),
    ] {
        let mut rejected = add_place.clone();
        rejected[field] = value;
        assert_eq!(
            call(&main, "create_observation_place", rejected).unwrap_err(),
            serde_json::json!(error)
        );
    }
    let mut update = add_place.clone();
    update["place"]["id"] = serde_json::json!(place_id);
    update["place"]["revision"] = serde_json::json!(1);
    assert_eq!(
        call(&main, "create_observation_place", update).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    for (lifecycle, intent) in [("Running", false), ("Paused", true)] {
        tauri::async_runtime::block_on(async {
            sqlx::query("UPDATE checkpoint SET lifecycle=?,run_intent=?")
                .bind(lifecycle)
                .bind(intent)
                .execute(&driver.store().resources().pool)
                .await
                .unwrap();
        });
        assert_eq!(
            call(&main, "create_observation_place", add_place.clone()).unwrap_err(),
            serde_json::json!("Conflict")
        );
    }
    tauri::async_runtime::block_on(async {
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&driver.store().resources().pool)
            .await
            .unwrap();
    });
    call(&main, "create_observation_place", add_place.clone()).unwrap();
    assert_eq!(
        call(&main, "create_observation_place", add_place).unwrap_err(),
        serde_json::json!("Conflict")
    );
    let after_add = call(&main, "snapshot", serde_json::json!({}))
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(after_add["catalog"]["world"], *world_a);
    assert_eq!(after_add["catalog"]["place"], *place_a);
    let target = serde_json::json!({"worldId":world_id,"placeId":new_place_id});
    let read = serde_json::json!({"target":target});
    assert!(call(&other, "garden_detail", read.clone()).is_err());
    let detail = call(&main, "garden_detail", read.clone())
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(detail["world"]["id"], serde_json::json!(world_id));
    assert_eq!(detail["place"]["id"], serde_json::json!(new_place_id));
    assert_eq!(
        detail["versions"],
        serde_json::json!({"acceptedRevision":1,"appliedRevision":1})
    );
    assert_eq!(detail["placeCount"], 2);
    assert_eq!(detail["residents"], serde_json::json!([]));
    let edit = serde_json::json!({
        "commandId":"garden-ipc-edit","target":target,"versions":detail["versions"],
        "edit":{"kind":"Place","name":"編集した場","markdown":"更新した定義"},
        "operationContext":context
    });
    assert!(call(&other, "edit_garden_definition", edit.clone()).is_err());
    let mut invalid_edit = edit.clone();
    invalid_edit["edit"]["worldId"] = world_a["id"].clone();
    assert_eq!(
        call(&main, "edit_garden_definition", invalid_edit).unwrap_err(),
        serde_json::json!("InvalidInput")
    );
    call(&main, "edit_garden_definition", edit).unwrap();
    let detail = call(&main, "garden_detail", read)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(detail["place"]["name"], "編集した場");
    assert_eq!(detail["place"]["revision"], 2);
    let vigor = serde_json::json!({
        "commandId":uuid::Uuid::new_v4(),"worldId":world_id,"revision":0,
        "value":"Lively","operationContext":context
    });
    assert!(call(&other, "save_garden_vigor", vigor.clone()).is_err());
    let receipt = call(&main, "save_garden_vigor", vigor)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(receipt["worldId"], serde_json::json!(world_id));
    assert_eq!(receipt["value"], "Lively");
    let correction = serde_json::json!({
        "worldId":world_id,"versions":{"acceptedRevision":1,"appliedRevision":1},
        "markdown":"誤字を直した定義","operationContext":context
    });
    assert!(call(&other, "correct_garden_world", correction.clone()).is_err());
    assert_eq!(
        call(&main, "correct_garden_world", correction.clone()).unwrap_err(),
        serde_json::json!("GateClosed")
    );
    let destination_world = after_add["observationWorlds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|world| world["id"] == serde_json::json!(world_id))
        .unwrap();
    assert_eq!(
        destination_world["selectedPlaceId"],
        serde_json::json!(place_id)
    );
    let places = destination_world["places"].as_array().unwrap();
    assert_eq!(places.len(), 2);
    assert!(places
        .iter()
        .any(|place| place["id"] == serde_json::json!(new_place_id)));
    tauri::async_runtime::block_on(async {
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
            .execute(&driver.store().resources().pool)
            .await
            .unwrap();
    });
    call(&main, "correct_garden_world", correction).unwrap();
    let destination = serde_json::json!({"worldId":world_id,"worldRevision":2,"placeId":place_id,"placeRevision":1});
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

    tauri::async_runtime::block_on(async {
        let pool = &driver.store().resources().pool;
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
             VALUES('ipc-scene-turn',1,json_object('worldId',?,'placeId',?),'[]','silent')",
        )
        .bind(world_id.to_string())
        .bind(place_id.to_string())
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
             VALUES(9007199254740993,'ipc-scene','ipc-scene-turn','Place','SceneIntroduced',
                    json_object('text','窓辺に霧が立つ。','private','INTERNAL_FIXTURE_MARKER'))",
        )
        .execute(pool)
        .await
        .unwrap();
    });
    for (command, body) in retired_history_requests(
        &serde_json::json!(world_id),
        &serde_json::json!(place_id),
        &serde_json::json!("9007199254740993"),
    ) {
        for window in [&main, &other] {
            assert_retired_history_command(
                command,
                call(window, command, body.clone()).unwrap_err(),
            );
        }
    }
    let history = serde_json::json!({
        "worldId":world_id, "placeId":place_id, "beforeSequence":"9007199254740994"
    });
    assert!(call(&other, "observation_history", history.clone()).is_err());
    let page = call(&main, "observation_history", history)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(page["events"][0]["text"], "窓辺に霧が立つ。");
    assert_eq!(page["events"][0]["sequenceKey"], "9007199254740993");
    assert!(!page.to_string().contains("INTERNAL_FIXTURE_MARKER"));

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

    call(
        &main,
        "simulation_control",
        serde_json::json!({"action":"Stop"}),
    )
    .unwrap();
    let read = serde_json::json!({"target":{"worldId":world_id,"placeId":new_place_id}});
    let detail = call(&main, "garden_detail", read.clone())
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    let remove = serde_json::json!({
        "target":detail["deletion"],"operationContext":driver.operation_context()
    });
    assert!(call(&other, "delete_garden_target", remove.clone()).is_err());
    let mut wrong_parent = remove.clone();
    wrong_parent["target"]["world"]["id"] = world_a["id"].clone();
    assert_eq!(
        call(&main, "delete_garden_target", wrong_parent).unwrap_err(),
        serde_json::json!("Conflict")
    );
    call(&main, "delete_garden_target", remove.clone()).unwrap();
    assert_eq!(
        call(&main, "delete_garden_target", remove).unwrap_err(),
        serde_json::json!("GateClosed")
    );
    assert!(call(&main, "garden_detail", read)
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap()
        .is_null());
    let after = call(&main, "snapshot", serde_json::json!({}))
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
    assert_eq!(after["catalog"]["place"]["id"], serde_json::json!(place_id));
}
