//! Exercise registered product IPC on isolated databases across process exits.
use super::*;
use serde_json::{json, Value};
use std::{path::PathBuf, process::Command};
use tauri::{async_runtime::block_on, test::MockRuntime};
use uuid::Uuid;

const FIXTURE_ID: &str = "MEDERIUM_TEST_212_FIXTURE_ID";
const ACTION: &str = "MEDERIUM_TEST_212_ACTION";
const REPORT: &str = "Startup IPC evidence: ";
const LOOPBACK: &str = "MEDERIUM_TEST_212_LOOPBACK";

struct StartupFixture(Uuid);

impl StartupFixture {
    fn directory(&self) -> PathBuf {
        std::env::temp_dir().join(format!("md-startup-test-{}", self.0))
    }

    fn open(&self) -> Generation2Store {
        block_on(Generation2Store::open(&self.directory())).unwrap()
    }

    fn probe(&self, action: &str, loopback: Option<&str>) -> Value {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                &format!(
                    "{}::startup_probe_worker",
                    module_path!().split_once("::").unwrap().1
                ),
                "--nocapture",
            ])
            .env(FIXTURE_ID, self.0.to_string())
            .env(ACTION, action);
        if let Some(address) = loopback {
            command.env(LOOPBACK, address);
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let evidence = stdout
            .lines()
            .find_map(|line| line.strip_prefix(REPORT))
            .unwrap_or_else(|| panic!("missing worker evidence:\n{stdout}"));
        println!("{action} {evidence}");
        serde_json::from_str(evidence).unwrap()
    }
}

impl Drop for StartupFixture {
    fn drop(&mut self) {
        if self.directory().exists() {
            let _ = std::fs::remove_dir_all(self.directory());
        }
    }
}

fn start(
    store: Generation2Store,
    enable_inference: bool,
) -> (
    Arc<NativeDriver>,
    tauri::App<MockRuntime>,
    tauri::WebviewWindow<MockRuntime>,
) {
    let driver = block_on(ResourceDriver::with_stop_notifications(
        Arc::new(store),
        SystemClock::default(),
        SystemRandom,
        Some(Box::new(|_| panic!("unexpected startup notification"))),
    ))
    .unwrap();
    let app = with_commands(tauri::test::mock_builder())
        .manage(ApplicationService {
            driver: driver.clone(),
            world_sets: crate::world_set::native::WorldSetFiles::new(driver.clone()),
            observation_backups: crate::observation_backup::native::ObservationBackupFiles::new(
                driver.clone(),
            ),
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            native_inference_ready: enable_inference,
            credential_storage_ready: enable_inference,
            browser_storage_disabled: Arc::new(AtomicBool::new(enable_inference)),
            #[cfg(not(feature = "diagnostic-dev"))]
            observation_open: Default::default(),
        })
        .build(tauri::generate_context!())
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    (driver, app, window)
}

fn invoke(
    window: &tauri::WebviewWindow<MockRuntime>,
    command: &str,
    args: Value,
) -> Result<Value, Value> {
    tauri::test::get_ipc_response(
        window,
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
    .map(|body| body.deserialize().unwrap())
}

async fn saved_counts(driver: &NativeDriver) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM simulation_turns),
                (SELECT count(*) FROM resource_send_intents),
                (SELECT count(*) FROM resource_dispatch_claims)",
    )
    .fetch_one(&driver.store().resources().pool)
    .await
    .unwrap()
}

fn snapshot_report(driver: &NativeDriver, window: &tauri::WebviewWindow<MockRuntime>) -> Value {
    let snapshot = invoke(window, "snapshot", json!({})).unwrap();
    assert_eq!(snapshot["runIntent"], false);
    assert_eq!(snapshot["busy"], false);
    assert!(snapshot["turnTiming"].is_null());
    let (turns, intents, claims) = block_on(saved_counts(driver));
    let outcomes: Vec<(String, String, Option<String>)> = block_on(
        sqlx::query_as(
            "SELECT id,outcome,json_extract(terminal_result,'$.reason')
                       FROM simulation_turns ORDER BY number",
        )
        .fetch_all(&driver.store().resources().pool),
    )
    .unwrap();
    let attempts: Vec<(String, String)> = block_on(
        sqlx::query_as("SELECT id,purpose FROM resource_executions ORDER BY rowid")
            .fetch_all(&driver.store().resources().pool),
    )
    .unwrap();
    let assessments: Vec<Value> = snapshot["residents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|resident| {
            json!([
                resident["id"],
                resident["assessmentState"],
                resident["memoryAssessmentState"],
                resident["memoryAssessmentExecutionId"],
                resident["memoryTraits"]
            ])
        })
        .collect();
    let world_id = snapshot["catalog"]["world"]["id"].as_str();
    let (consumed, held) = world_id
        .and_then(|id| block_on(driver.store().resources().world(id)).unwrap())
        .map(|balance| (balance.consumed, balance.held))
        .unwrap_or((0, 0));
    json!({
        "lifecycle":snapshot["lifecycle"], "runIntent":snapshot["runIntent"],
        "worldId":world_id, "timeline":snapshot["timeline"], "outcomes":outcomes,
        "memoryTraits":snapshot["residents"][0]["memoryTraits"],
        "memoryState":snapshot["residents"][0]["memoryAssessmentState"],
        "executionId":snapshot["residents"][0]["memoryAssessmentExecutionId"],
        "turns":turns, "sendIntents":intents, "claims":claims, "consumed":consumed, "held":held,
        "attempts":attempts, "assessments":assessments
    })
}

fn stop(driver: &NativeDriver, window: &tauri::WebviewWindow<MockRuntime>) {
    invoke(window, "simulation_control", json!({"action":"Stop"})).unwrap();
    assert_eq!(block_on(driver.store().lifecycle()).unwrap(), "Stopped");
}

// MockRuntime retains managed window state. Process exit releases the actual
// OS lock and creates a new production store and driver for the next snapshot.
#[test]
fn startup_probe_worker() {
    let Some(id) = std::env::var_os(FIXTURE_ID) else {
        return;
    };
    let fixture = StartupFixture(Uuid::parse_str(id.to_str().unwrap()).unwrap());
    let action = std::env::var(ACTION).unwrap();
    let report = match action.as_str() {
        #[cfg(not(feature = "experiment-dev"))]
        action if action == "evaluate" || action.starts_with("register-") => {
            evaluate(&fixture, action)
        }
        "snapshot" | "stop" => {
            let (driver, _app, window) = start(fixture.open(), true);
            let report = snapshot_report(&driver, &window);
            if action == "stop" {
                stop(&driver, &window);
            }
            block_on(driver.store().resources().close());
            report
        }
        _ => panic!("unexpected startup probe action"),
    };
    println!("{REPORT}{report}");
    // The parent owns deletion. This process owns only application teardown.
    std::mem::forget(fixture);
}

#[test]
fn startup_lifecycle_first_snapshot_is_stopped_on_fresh_and_clean_reopen() {
    let fixture = StartupFixture(Uuid::new_v4());
    let fresh = fixture.probe("stop", None);
    let reopened = fixture.probe("snapshot", None);
    assert_eq!(fresh["lifecycle"], "Stopped");
    assert_eq!(reopened["lifecycle"], "Stopped");
    assert_eq!(fresh, reopened);
    assert_eq!(
        (
            fresh["turns"].as_i64(),
            fresh["sendIntents"].as_i64(),
            fresh["claims"].as_i64()
        ),
        (Some(0), Some(0), Some(0))
    );
}

#[test]
fn startup_lifecycle_saved_checkpoint_remains_idle_across_reopens() {
    for (saved, intent, incomplete) in [
        ("Running", true, true),
        ("Stopping", false, true),
        ("Pausing", false, false),
        ("Paused", false, false),
        ("Dormant", true, false),
        ("Error", false, false),
        ("Stopped", false, false),
        ("Stopped", true, false),
        ("Stopped", false, true),
    ] {
        let fixture = StartupFixture(Uuid::new_v4());
        let store = fixture.open();
        block_on(async {
            let world_id = Uuid::new_v4().to_string();
            let place_id = Uuid::new_v4().to_string();
            store
                .save_world(crate::catalog::WorldDto {
                    id: world_id.clone(),
                    name: "Startup fixture world".into(),
                    markdown: "Synthetic world".into(),
                    revision: 0,
                    interval_seconds: 180,
                })
                .await
                .unwrap();
            store
                .save_place(crate::catalog::PlaceDto {
                    id: place_id.clone(),
                    world_id: world_id.clone(),
                    name: "Startup fixture place".into(),
                    markdown: "Synthetic place".into(),
                    revision: 0,
                })
                .await
                .unwrap();
            let pool = &store.resources().pool;
            sqlx::query("UPDATE checkpoint SET lifecycle=?,run_intent=?,opened_once=0")
                .bind(saved)
                .bind(intent)
                .execute(pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO simulation_turns VALUES
                 ('finished',1,json_object('worldId',?,'placeId',?),'[]','silent',NULL)",
            )
            .bind(&world_id)
            .bind(&place_id)
            .execute(pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
                         VALUES ('finished-event','finished','Place','SilenceRecorded','{}')",
            )
            .execute(pool)
            .await
            .unwrap();
            if incomplete {
                sqlx::query(
                    "INSERT INTO simulation_turns VALUES
                     ('open',2,json_object('worldId',?,'placeId',?),'[]',NULL,NULL)",
                )
                .bind(&world_id)
                .bind(&place_id)
                .execute(pool)
                .await
                .unwrap();
            }
            store.close().await;
        });
        println!("saved={saved} intent={intent} unfinished={incomplete}");
        let recovered = fixture.probe("snapshot", None);
        let expected_lifecycle = if saved == "Stopped" && !intent && !incomplete {
            "Stopped"
        } else {
            "Paused"
        };
        assert_eq!(recovered["lifecycle"], expected_lifecycle);
        assert_eq!(recovered["sendIntents"], 0);
        assert_eq!(recovered["claims"], 0);
        assert_eq!(recovered["timeline"].as_array().unwrap().len(), 1);
        let expected = if incomplete {
            json!([
                ["finished", "silent", null],
                ["open", "interrupted", "restart"]
            ])
        } else {
            json!([["finished", "silent", null]])
        };
        assert_eq!(recovered["outcomes"], expected);
        assert_eq!(fixture.probe("snapshot", None), recovered);
    }
}

#[cfg(not(feature = "experiment-dev"))]
fn evaluate(fixture: &StartupFixture, action: &str) -> Value {
    use crate::resource_ledger::WorldConfiguration;
    use mederium_domain::resources::world::{Cycle, Policy};
    use mederium_engine::Clock;
    use std::net::{Ipv4Addr, SocketAddrV4};

    let addr: SocketAddrV4 = std::env::var(LOOPBACK).unwrap().parse().unwrap();
    assert_eq!(*addr.ip(), Ipv4Addr::LOCALHOST);
    let url = format!("http://{addr}/v1");
    let (store, _) = block_on(crate::resource_binding::tests::fixture_with_url(
        fixture.open(),
        &url,
    ));
    let catalog = block_on(store.catalog()).unwrap();
    let world = catalog.world.as_ref().unwrap().id.clone();
    block_on(store.resources().configure(
        &uuid::Uuid::new_v4().to_string(),
        &world,
        0,
        WorldConfiguration {
            policy: Policy::capped(5000, Cycle::Manual).unwrap(),
            cycle: Cycle::Manual,
            timezone: "UTC".into(),
            alert_enabled: false,
            alert_threshold: 20,
        },
        SystemClock::default().accounting_utc_seconds().unwrap() * 1000,
    ))
    .unwrap();

    let (driver, _app, window) = start(store, true);
    assert_eq!(
        invoke(&window, "snapshot", json!({})).unwrap()["lifecycle"],
        "Stopped"
    );
    invoke(
        &window,
        "enable_native",
        json!({"commandId":uuid::Uuid::new_v4(),"revision":0}),
    )
    .unwrap();
    let review = invoke(
        &window,
        "review_connection_route",
        json!({
            "connectionId":catalog.connections[0].id,
            "connectionRevision":1,
            "networkInterface":null
        }),
    )
    .unwrap();
    assert_eq!(review["url"], url);
    invoke(
        &window,
        "approve_connection_route",
        json!({
            "commandId":uuid::Uuid::new_v4(), "reviewId":review["reviewId"], "consent":"BodyOnly"
        }),
    )
    .unwrap();

    let pending = invoke(&window, "snapshot", json!({})).unwrap();
    assert_eq!(pending["residents"][0]["memoryAssessmentState"], "Pending");
    assert_eq!(block_on(saved_counts(&driver)), (0, 0, 0));
    if action.starts_with("register-") {
        let result =
            register_with_evaluations(&driver, &window, &catalog, &world, &pending, action);
        block_on(driver.store().resources().close());
        return result;
    }
    let consent = &pending["residents"][0]["memoryAssessmentRevision"];
    assert!(consent.is_string());
    let evaluation = json!({
        "agentId":catalog.agents[0].id,
        "consent":{"assessmentRevision":consent,"priorUnknownExecutionId":null},
        "operationContext":pending["operationContext"]
    });

    let mut stale = evaluation.clone();
    stale["consent"]["assessmentRevision"] = json!("0".repeat(64));
    assert_eq!(
        invoke(&window, "assess_memory_traits", stale).unwrap_err(),
        "StaleBudgetSnapshot"
    );
    assert_eq!(block_on(saved_counts(&driver)), (0, 0, 0));

    invoke(&window, "assess_memory_traits", evaluation).unwrap();
    let report = snapshot_report(&driver, &window);
    assert_eq!(
        block_on(
            sqlx::query_scalar::<_, String>("SELECT purpose FROM resource_executions")
                .fetch_one(&driver.store().resources().pool)
        )
        .unwrap(),
        "MemoryTraits"
    );
    stop(&driver, &window);
    block_on(driver.store().resources().close());
    report
}

#[cfg(not(feature = "experiment-dev"))]
fn register_with_evaluations(
    driver: &NativeDriver,
    window: &tauri::WebviewWindow<MockRuntime>,
    catalog: &crate::catalog::Catalog,
    world: &str,
    pending: &Value,
    action: &str,
) -> Value {
    let select_stamina = !matches!(
        action,
        "register-none" | "register-memory" | "register-paused"
    );
    let select_memory = !matches!(action, "register-none" | "register-stamina");
    if action == "register-paused" {
        invoke(window, "simulation_control", json!({"action":"Pause"})).unwrap();
    }
    let agent = json!({
        "id": Uuid::new_v4(), "worldId": world, "name": "new resident",
        "markdown": "own SOUL", "revision": 0,
        "modelProfileId": (action != "register-no-model").then_some(&catalog.profiles[0].id),
        "iconDataUrl": null
    });
    let mut args = json!({
        "commandId": Uuid::new_v4(), "value": agent,
        "assessWhenReady": select_stamina, "assessMemoryTraits": select_memory,
        "operationContext": pending["operationContext"]
    });
    let review = invoke(window, "review_resident_registration", args.clone()).unwrap();
    assert_eq!(block_on(saved_counts(driver)), (0, 0, 0));
    assert_eq!(
        review["confirmation"].is_string(),
        !matches!(action, "register-none" | "register-no-model")
    );
    args["confirmation"] = review["confirmation"].clone();

    let change = match action {
        "register-budget-changed" => Some(
            "CREATE TRIGGER fixture_change_budget AFTER INSERT ON resource_account_receipts
             WHEN NEW.account='World' BEGIN
             UPDATE world_token_settings SET revision=revision+1; END",
        ),
        "register-unsettled" => Some(
            "CREATE TRIGGER fixture_settlement_failure BEFORE INSERT ON resource_account_receipts
             WHEN NEW.account='World' BEGIN SELECT RAISE(ABORT,'fixture settlement failure'); END",
        ),
        _ => None,
    };
    if let Some(change) = change {
        block_on(sqlx::query(change).execute(&driver.store().resources().pool)).unwrap();
    }
    if action == "register-destination-changed" {
        let mut connection = catalog.connections[0].clone();
        assert_eq!(review["recipient"]["url"], connection.url);
        connection.url = "http://127.0.0.1:1/v1".into();
        block_on(driver.store().save_connection(connection)).unwrap();
    }
    if action == "register-model-changed" {
        let mut profile = catalog.profiles[0].clone();
        assert_eq!(review["recipient"]["model"], profile.model_id);
        profile.model_id = "changed-fixture-model".into();
        block_on(driver.store().save_profile(profile)).unwrap();
    }
    if action == "register-soul-changed" {
        args["value"]["markdown"] = json!("changed SOUL");
    }

    let receipt = invoke(window, "register_resident", args.clone()).unwrap();
    let (stamina, memory, assessed_stamina, assessed_memory) = match action {
        "register-none" => ("NotSelected", "NotSelected", false, false),
        "register-stamina" => ("CheckResult", "NotSelected", true, false),
        "register-memory" => ("NotSelected", "CheckResult", false, true),
        "register-both" => ("CheckResult", "CheckResult", true, true),
        "register-invalid-stamina" => ("CheckResult", "CheckResult", false, true),
        "register-invalid-memory" => ("CheckResult", "CheckResult", true, false),
        "register-unknown" => ("ReviewAccounting", "NotSent", false, false),
        "register-unsettled" => ("ReviewAccounting", "NotSent", true, false),
        "register-budget-changed" => ("CheckResult", "NotSent", true, false),
        "register-paused" => ("NotSelected", "NotSent", false, false),
        "register-no-model"
        | "register-destination-changed"
        | "register-model-changed"
        | "register-soul-changed" => ("NotSent", "NotSent", false, false),
        _ => panic!("unexpected registration scenario"),
    };
    println!("{action} {receipt}");
    assert_eq!(receipt["stamina"], stamina);
    assert_eq!(receipt["memoryTraits"], memory);
    assert_eq!(receipt["replayed"], false);

    let counts = block_on(saved_counts(driver));
    assert_eq!(
        invoke(window, "register_resident", args.clone()).unwrap()["replayed"],
        true
    );
    let mut conflicting = args.clone();
    conflicting["assessMemoryTraits"] = json!(!select_memory);
    assert_eq!(
        invoke(window, "register_resident", conflicting).unwrap_err(),
        "Conflict"
    );
    args["commandId"] = json!(Uuid::new_v4());
    assert_eq!(
        invoke(window, "register_resident", args).unwrap_err(),
        "Conflict"
    );
    assert_eq!(block_on(saved_counts(driver)), counts);

    let snapshot = invoke(window, "snapshot", json!({})).unwrap();
    let resident = snapshot["residents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resident| resident["id"] == agent["id"])
        .unwrap();
    let membership = snapshot["memberships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|membership| membership["agentId"] == agent["id"])
        .unwrap();
    assert_eq!(membership["present"], false);
    assert_eq!(resident["assessmentState"] == "Assessed", assessed_stamina);
    assert_eq!(resident["gauge"]["ratio"].is_number(), assessed_stamina);
    assert_eq!(
        resident["memoryAssessmentState"] == "Assessed",
        assessed_memory
    );
    if assessed_memory {
        assert_eq!(resident["memoryTraits"]["shortCapacity"], 14_000);
        assert_eq!(resident["memoryTraits"]["longCapacity"], 5_000);
    }
    if action == "register-unsettled" {
        block_on(
            sqlx::query("DROP TRIGGER fixture_settlement_failure")
                .execute(&driver.store().resources().pool),
        )
        .unwrap();
    }
    snapshot_report(driver, window)
}

#[cfg(not(feature = "experiment-dev"))]
#[test]
fn startup_lifecycle_explicit_memory_assessment_sends_only_once() {
    assert_assessment_loopback("evaluate", &["MemoryTraits"], false, 11);
}

#[cfg(not(feature = "experiment-dev"))]
#[test]
fn startup_lifecycle_registration_memory_assessment_sends_only_once() {
    for reopen in [false, true] {
        assert_assessment_loopback("register-memory", &["MemoryTraits"], reopen, 11);
    }
}

#[cfg(not(feature = "experiment-dev"))]
#[test]
fn startup_lifecycle_registration_choices_limit_generation_and_order() {
    for (action, purposes) in [
        ("register-none", &[][..]),
        ("register-stamina", &["Stamina"][..]),
        ("register-both", &["Stamina", "MemoryTraits"][..]),
    ] {
        assert_assessment_loopback(action, purposes, false, purposes.len() as i64 * 11);
    }
}

#[cfg(not(feature = "experiment-dev"))]
#[test]
fn startup_lifecycle_registration_validates_shared_conditions_and_keeps_partial_results() {
    for (action, purposes, consumed) in [
        ("register-no-model", &[][..], 0),
        ("register-destination-changed", &[][..], 0),
        ("register-model-changed", &[][..], 0),
        ("register-soul-changed", &[][..], 0),
        ("register-paused", &[][..], 0),
        ("register-budget-changed", &["Stamina"][..], 11),
        ("register-unknown", &["Stamina"][..], 0),
        ("register-unsettled", &["Stamina"][..], 0),
        (
            "register-invalid-stamina",
            &["Stamina", "MemoryTraits"][..],
            22,
        ),
        (
            "register-invalid-memory",
            &["Stamina", "MemoryTraits"][..],
            22,
        ),
    ] {
        assert_assessment_loopback(action, purposes, false, consumed);
    }
}

#[cfg(not(feature = "experiment-dev"))]
fn assert_assessment_loopback(
    action: &str,
    purposes: &[&'static str],
    reopen: bool,
    consumed: i64,
) {
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };
    let fixture = StartupFixture(Uuid::new_v4());
    if reopen {
        assert_eq!(fixture.probe("stop", None)["lifecycle"], "Stopped");
    }
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    let expectations = purposes.to_vec();
    let fixture_action = action.to_owned();
    let server = block_on(async {
        tokio::spawn(async move {
            for purpose in expectations {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut line = String::new();
                socket.read_line(&mut line).await.unwrap();
                assert_eq!(line, "POST /v1/chat/completions HTTP/1.1\r\n");
                let mut length = None;
                loop {
                    line.clear();
                    assert_ne!(socket.read_line(&mut line).await.unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    let header = line.to_ascii_lowercase();
                    assert!(!header.starts_with("authorization:"));
                    if let Some(value) = header.strip_prefix("content-length:") {
                        length = Some(value.trim().parse::<usize>().unwrap());
                    }
                }
                let mut input = vec![0; length.unwrap()];
                socket.read_exact(&mut input).await.unwrap();
                let request: Value = serde_json::from_slice(&input).unwrap();
                let is_memory =
                    request["messages"][0]["content"] == crate::memory_trait_contract::SYSTEM;
                assert_eq!(is_memory, purpose == "MemoryTraits");
                let soul = request["messages"][1]["content"].as_str().unwrap();
                assert!(soul.contains("own SOUL"));
                assert!(!soul.contains("WORLD must not enter stamina"));
                let content = match purpose {
                    "Stamina" if fixture_action != "register-invalid-stamina" => {
                        json!({"staminaLevel":3,"reason":"fixture"})
                    }
                    "MemoryTraits" if fixture_action != "register-invalid-memory" => json!({
                        "shortTermMemory":{"level":4,"basis":"supported"},
                        "longTermMemory":{"level":2,"basis":"supported"}
                    }),
                    _ => json!({}),
                };
                let mut response = json!({
                    "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":content.to_string()}}],
                });
                if fixture_action == "register-unknown" {
                    // Complete compatible text with absent usage is estimated.
                    // A refusal without counters terminates with actual Unknown.
                    response["choices"][0]["finish_reason"] = json!("content_filter");
                } else {
                    response["usage"] =
                        json!({"prompt_tokens":9,"completion_tokens":2,"total_tokens":11});
                }
                let response = response.to_string();
                socket.write_all(format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                    response.len(),
                ).as_bytes()).await.unwrap();
            }
            listener
        })
    });

    let assessed = fixture.probe(action, Some(&address.to_string()));
    let listener = block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), server)
            .await
            .unwrap()
    })
    .unwrap();
    assert_eq!(
        assessed["lifecycle"],
        if action == "register-paused" {
            "Paused"
        } else {
            "Stopped"
        }
    );
    if action == "evaluate" {
        assert_eq!(assessed["memoryState"], "Assessed");
        assert_eq!(assessed["memoryTraits"]["shortLevel"], 4);
        assert_eq!(assessed["memoryTraits"]["longLevel"], 2);
        assert_eq!(assessed["memoryTraits"]["shortCapacity"], 14_000);
        assert_eq!(assessed["memoryTraits"]["longCapacity"], 5_000);
    }
    assert_eq!(assessed["turns"], 0);
    assert_eq!(assessed["sendIntents"], purposes.len());
    assert_eq!(assessed["claims"], purposes.len());
    assert_eq!(
        assessed["attempts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|attempt| attempt[1].as_str().unwrap())
            .collect::<Vec<_>>(),
        purposes,
    );
    assert_eq!(assessed["consumed"], consumed);
    assert_eq!(assessed["held"], 0);
    let restarted = fixture.probe("snapshot", None);
    if action == "register-unsettled" {
        let mut recovered = assessed.clone();
        recovered["consumed"] = json!(11);
        assert_eq!(restarted, recovered);
    } else {
        assert_eq!(restarted, assessed);
    }
    block_on(async {
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(150), listener.accept())
                .await
                .is_err()
        );
    });
}
