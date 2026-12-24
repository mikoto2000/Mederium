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
        "turns":turns, "sendIntents":intents, "claims":claims, "consumed":consumed, "held":held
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
        "evaluate" => evaluate(&fixture),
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
            let pool = &store.resources().pool;
            sqlx::query("UPDATE checkpoint SET lifecycle=?,run_intent=?,opened_once=0")
                .bind(saved)
                .bind(intent)
                .execute(pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO simulation_turns VALUES ('finished',1,'{}','[]','silent',NULL)",
            )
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
                sqlx::query("INSERT INTO simulation_turns VALUES ('open',2,'{}','[]',NULL,NULL)")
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
fn evaluate(fixture: &StartupFixture) -> Value {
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
    let world = catalog.world.unwrap().id;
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
#[test]
fn startup_lifecycle_explicit_memory_assessment_sends_only_once() {
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };
    let fixture = StartupFixture(Uuid::new_v4());
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    let server = block_on(async {
        tokio::spawn(async move {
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
            assert_eq!(
                request["messages"][0]["content"],
                crate::memory_trait_contract::SYSTEM
            );
            let soul = request["messages"][1]["content"].as_str().unwrap();
            assert!(soul.contains("own SOUL"));
            assert!(!soul.contains("WORLD must not enter stamina"));

            let traits = json!({
                "shortTermMemory":{"level":4,"basis":"supported"},
                "longTermMemory":{"level":2,"basis":"supported"}
            })
            .to_string();
            let response = json!({
                "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":traits}}],
                "usage":{"prompt_tokens":9,"completion_tokens":2,"total_tokens":11}
            })
            .to_string();
            socket.write_all(format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                response.len(),
            ).as_bytes()).await.unwrap();
            listener
        })
    });

    let assessed = fixture.probe("evaluate", Some(&address.to_string()));
    let listener = block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), server)
            .await
            .unwrap()
    })
    .unwrap();
    assert_eq!(assessed["lifecycle"], "Stopped");
    assert_eq!(assessed["memoryState"], "Assessed");
    assert_eq!(assessed["memoryTraits"]["shortLevel"], 4);
    assert_eq!(assessed["memoryTraits"]["longLevel"], 2);
    assert_eq!(assessed["memoryTraits"]["shortCapacity"], 14_000);
    assert_eq!(assessed["memoryTraits"]["longCapacity"], 5_000);
    assert_eq!(assessed["turns"], 0);
    assert_eq!(assessed["sendIntents"], 1);
    assert_eq!(assessed["claims"], 1);
    assert_eq!(assessed["consumed"], 11);
    assert_eq!(assessed["held"], 0);
    assert_eq!(fixture.probe("snapshot", None), assessed);
    block_on(async {
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(150), listener.accept())
                .await
                .is_err()
        );
    });
    println!("Loopback HTTP before explicit evaluation=0, evaluation=1, additional HTTP after Stop/reopen=0");
}
