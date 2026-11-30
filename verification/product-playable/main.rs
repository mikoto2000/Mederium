//! Explicit fictional campaign through the product actor. Never normal CI.
use mederium_desktop::{
    budget_management::{ActivityBudgetDto, GlobalBudgetDto},
    catalog::{ConnectionDto, ProfileDto},
    driver::{Control, Driver},
    inference_mode::InferenceMode,
    management::Change,
    model_contract::{EvidenceDto, InputEstimationDto, ModelContractDto, PricingDto},
    model_contract_storage::ModelContractSettingDto,
    process_lock::DatastoreLock,
    route_policy::PlaintextConsent,
    runtime::SystemClock,
    storage::SqliteStore,
};
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
const ENDPOINT: &str = "http://gx10-707e.local:8888/v1";
const MODEL: &str = "DeepSeek-V4.1-Flash-1017";
fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
struct FixedRandom;
struct Fixture {
    world: String,
    profile: String,
    connection: String,
    theme: bool,
}
impl RandomSource for FixedRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        Ok(u64::MAX - u64::MAX % 100)
    }
}
#[test]
fn fixed_random_supports_participation_and_every_three_resident_weight_bound() {
    assert_eq!(
        mederium_engine::random::uniform_below(&mut FixedRandom, 100),
        Ok(0)
    );
    for bound in 1..=300 {
        assert!(
            mederium_engine::random::uniform_below(&mut FixedRandom, bound)
                .is_ok_and(|v| v < bound)
        );
    }
}
#[cfg(windows)]
#[tokio::test]
#[ignore = "Explicit Windows route/notifications and localhost fictional NoCharge campaign; no real LLM"]
async fn zero_money_three_resident_campaign_finishes_two_turns_with_nine_finite_requests() {
    local_campaign_case(false).await;
}
#[cfg(windows)]
#[tokio::test]
#[ignore = "Explicit Windows/localhost theme case, two request budget; no real LLM"]
async fn theme_with_one_funded_resident_uses_only_decision_and_utterance() {
    local_campaign_case(true).await;
}
#[cfg(all(test, windows))]
async fn local_campaign_case(theme: bool) {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for index in 0..if theme { 2 } else { 9 } {
            let (mut stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut input = Vec::new();
            loop {
                let mut chunk = [0u8; 8192];
                let n = stream.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                input.extend_from_slice(&chunk[..n]);
                assert!(input.len() < 65536);
                if let Some(end) = input.windows(4).position(|v| v == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&input[..end]).to_ascii_lowercase();
                    let length: usize = headers
                        .lines()
                        .find_map(|v| v.strip_prefix("content-length:"))
                        .unwrap()
                        .trim()
                        .parse()
                        .unwrap();
                    if input.len() >= end + 4 + length {
                        let body: serde_json::Value =
                            serde_json::from_slice(&input[end + 4..end + 4 + length]).unwrap();
                        assert_eq!(body["max_tokens"], 1024);
                        break;
                    }
                }
            }
            let text = if !theme && index == 0 {
                "架空の青い鳥です。"
            } else if (theme && index == 1) || (!theme && (index == 4 || index == 8)) {
                "木陰から青い鳥が見えるね。"
            } else {
                r#"{"wantsToSpeak":true,"speakingDesire":100,"reason":"架空の庭で話したい"}"#
            };
            let body=serde_json::json!({"choices":[{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}).to_string();
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(150), listener.accept())
                .await
                .is_err()
        );
    });
    let clock = SystemClock::default();
    let now = clock.accounting_utc_seconds().unwrap() * 1000;
    let store = SqliteStore::memory().await.unwrap();
    let fixture = configure(
        &store,
        now,
        now + 30_000,
        if theme { 2 } else { 9 },
        &endpoint,
    )
    .await
    .unwrap();
    let directory = std::env::temp_dir().join(format!("mederium-playable-local-{}", id()));
    std::fs::create_dir(&directory).unwrap();
    let lock = DatastoreLock::acquire(&directory).unwrap();
    let driver = Arc::new(
        Driver::with_datastore_lock(store, Box::new(clock), Box::new(FixedRandom), lock)
            .await
            .unwrap(),
    );
    execute(
        &driver,
        &directory,
        &fixture,
        Instant::now(),
        Duration::from_secs(25),
    )
    .await
    .unwrap();
    let snapshot = driver.snapshot().await.unwrap();
    assert_eq!(snapshot.turn_number, if theme { 1 } else { 2 });
    assert_eq!(
        snapshot
            .timeline
            .iter()
            .filter(|v| v.kind == "UtterancePublished")
            .count(),
        if theme { 1 } else { 2 }
    );
    assert_eq!(
        snapshot.accounting_executions.len(),
        if theme { 2 } else { 9 }
    );
    assert!(snapshot
        .accounting_executions
        .iter()
        .all(|v| v.usage_status == "Complete" && v.result_status == "Valid"));
    assert!(!snapshot.run_intent);
    server.await.unwrap();
}
fn main() {
    if run().is_err() {
        eprintln!("Fictional product campaign failed; no raw provider error is logged.");
        std::process::exit(1);
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 2 && args[0] == "--view-only" {
        return recording_view(PathBuf::from(&args[1]));
    }
    if !(args.len() == 2 || args.len() == 3)
        || !matches!(
            args[0].as_str(),
            "--authorized-campaign" | "--prepare-only" | "--authorized-theme-case"
        )
    {
        return Err("Explicit authorization and new absolute directory required".into());
    }
    let dir = PathBuf::from(&args[1]);
    let prepare_only = args[0] == "--prepare-only";
    if args[0] == "--authorized-theme-case" && args.len() != 3 {
        return Err("Theme case requires the original absolute deadline".into());
    }
    let started = Instant::now();
    let now_ms = SystemClock::default()
        .accounting_utc_seconds()
        .map_err(|_| "Clock unavailable")?
        .checked_mul(1000)
        .ok_or("Clock overflow")?;
    let cutoff_ms = if let Some(value) = args.get(2) {
        value.parse::<i64>()?
    } else {
        now_ms.checked_add(1_800_000).ok_or("Clock overflow")?
    };
    let remaining_ms = cutoff_ms
        .checked_sub(now_ms)
        .filter(|n| *n > 0 && *n <= 1_800_000)
        .ok_or("Deadline must be within the next 30 minutes")?;
    let deadline = Duration::from_millis(u64::try_from(remaining_ms)?);
    let maximum_requests = if args[0] == "--authorized-theme-case" {
        2
    } else if args.len() == 3 {
        9
    } else {
        10
    };
    if !dir.is_absolute() || dir.exists() {
        return Err("Directory must be new and absolute".into());
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("campaign.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"prepareOnly":prepare_only,"endpoint":ENDPOINT,"model":MODEL,"authentication":"none","maximumRequests":maximum_requests,"maximumOutputTokens":1024,"deadlineUtcMs":cutoff_ms,"deadlineSeconds":deadline.as_secs(),"serial":true,"automaticRetry":false,"fictionalOnly":true,"externalPaidForwarding":false}),
        )?,
    )?;
    let (driver, fixture) = tauri::async_runtime::block_on(async {
        let lock = DatastoreLock::acquire(&dir).map_err(|_| "Datastore lock failed")?;
        let clock = SystemClock::default();
        let now = clock
            .accounting_utc_seconds()
            .map_err(|_| "Clock unavailable")?
            .checked_mul(1000)
            .ok_or("Clock overflow")?;
        let store = SqliteStore::open(&dir.join("campaign.db"))
            .await
            .map_err(|_| "Storage unavailable")?;
        let fixture = configure(&store, now, cutoff_ms, maximum_requests, ENDPOINT)
            .await
            .map_err(|_| "Fixture configuration failed")?;
        let driver = Arc::new(
            Driver::with_datastore_lock(store, Box::new(clock), Box::new(FixedRandom), lock)
                .await
                .map_err(|_| "Driver unavailable")?,
        );
        Ok::<_, Box<dyn std::error::Error>>((driver, fixture))
    })?;
    if prepare_only {
        let snapshot = tauri::async_runtime::block_on(driver.snapshot())
            .map_err(|_| "Fixture snapshot unavailable")?;
        std::fs::write(
            dir.join("prepared-snapshot.json"),
            serde_json::to_vec_pretty(&snapshot)?,
        )?;
        return Ok(());
    }
    // An owned hidden window supplies the exact production power subscription.
    // An isolated blank WebView has no application renderer, command or eval bridge.
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    let setup_dir = dir.clone();
    tauri::Builder::default()
        .setup(move |app| {
            let window = tauri::WebviewWindowBuilder::new(
                app,
                "campaign-power",
                tauri::WebviewUrl::External(url::Url::parse("about:blank")?),
            )
            .data_directory(setup_dir.join("browser"))
            .devtools(false)
            .visible(false)
            .build()?;
            let hwnd = window.hwnd()?;
            // SAFETY: setup owns this window's UI thread and message loop.
            unsafe { mederium_desktop::power::install(hwnd.0.cast(), driver.clone()) }
                .map_err(|_| "Power subscription unavailable")?;
            let handle = app.handle().clone();
            let directory = setup_dir.clone();
            tauri::async_runtime::spawn(async move {
                let result = execute(&driver, &directory, &fixture, started, deadline).await;
                handle.exit(if result.is_ok() { 0 } else { 1 });
            });
            Ok(())
        })
        .run(context)?;
    let result: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("result.json"))?)?;
    if result["completed"] != true {
        return Err("Campaign incomplete; accounting retained".into());
    }
    Ok(())
}
fn recording_view(directory: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    if !directory.is_absolute() || !directory.is_dir() {
        return Err("Recording copy directory required".into());
    }
    let marker: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("view-only.json"))?)?;
    if marker["recordingOnly"] != true {
        return Err("Recording-only marker required".into());
    }
    let lock = DatastoreLock::acquire(&directory).map_err(|_| "Recording lock unavailable")?;
    let driver = Arc::new(
        tauri::async_runtime::block_on(async {
            let store = SqliteStore::open(&directory.join("campaign.db")).await?;
            Driver::with_datastore_lock(
                store,
                Box::<SystemClock>::default(),
                Box::new(FixedRandom),
                lock,
            )
            .await
        })
        .map_err(|_| "Recording unavailable")?,
    );
    let browser = Arc::new(std::sync::atomic::AtomicBool::new(false));
    mederium_desktop::recording_verification_builder(driver.clone(), browser.clone())
        .setup(move |app| {
            let window = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("Mederium · Phase 3 記録のコピー（推論・キー保管は無効）")
            .inner_size(1180.0, 800.0)
            .data_directory(directory.join("browser"))
            .devtools(false)
            .build()?;
            let hwnd = window.hwnd()?;
            // SAFETY: the verification owns this window on its UI thread.
            unsafe { mederium_desktop::power::install(hwnd.0.cast(), driver.clone()) }
                .map_err(|_| "Power adapter unavailable")?;
            mederium_desktop::configure_recording_verification_webview(&window, browser.clone())
                .map_err(|_| "Browser settings unavailable")?;
            let closing = driver.clone();
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    closing.request_shutdown();
                    let driver = closing.clone();
                    let handle = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        driver.wait_idle().await;
                        handle.exit(0);
                    });
                }
            });
            let handle = app.handle().clone();
            // No background actor is started; the service also closes all inference
            // and credential commands, independently of the recording's budgets.
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(180)).await;
                driver.request_shutdown();
                driver.wait_idle().await;
                handle.exit(0);
            });
            Ok(())
        })
        .run(mederium_desktop::recording_verification_context())?;
    Ok(())
}
async fn execute(
    driver: &Arc<Driver>,
    dir: &std::path::Path,
    fixture: &Fixture,
    started: Instant,
    deadline: Duration,
) -> Result<(), Error> {
    let background = tauri::async_runtime::spawn(driver.clone().run_background());
    let result = tokio::time::timeout(
        deadline.saturating_sub(started.elapsed()),
        campaign(driver, dir, fixture, started, deadline),
    )
    .await;
    driver.request_shutdown();
    let _ = tokio::time::timeout(Duration::from_secs(10), driver.wait_idle()).await;
    let _ = tokio::time::timeout(Duration::from_secs(10), background).await;
    let snapshot = driver.snapshot().await.map_err(|_| Error::Storage)?;
    std::fs::write(
        dir.join("snapshot.json"),
        serde_json::to_vec_pretty(&snapshot).map_err(|_| Error::Storage)?,
    )
    .map_err(|_| Error::Storage)?;
    let completed = matches!(result, Ok(Ok(())));
    std::fs::write(
            dir.join("result.json"),
            serde_json::to_vec_pretty(
                &serde_json::json!({"completed":completed,"elapsedMillis":started.elapsed().as_millis(),"turns":snapshot.turn_number,"publishedUtterances":snapshot.timeline.iter().filter(|e|e.kind=="UtterancePublished").count(),"runIntent":snapshot.run_intent,"lifecycle":snapshot.lifecycle,"realProviderCampaign":true,"paidCalls":0}),
            ).map_err(|_|Error::Storage)?,
        ).map_err(|_|Error::Storage)?;
    if !completed {
        return Err(Error::GateClosed);
    }
    Ok(())
}
async fn configure(
    store: &SqliteStore,
    now: i64,
    cutoff_ms: i64,
    maximum_requests: u32,
    endpoint: &str,
) -> Result<Fixture, Error> {
    store.load_samples().await?;
    let catalog = store.catalog().await?;
    if catalog.agents.len() != 3 {
        return Err(Error::InvariantViolation);
    }
    let mut world = catalog.world.ok_or(Error::InvalidInput)?;
    world.name = "架空の小さな庭".into();
    world.markdown = "静かな庭に青い鳥が遊びに来る。現実の人物や時計は登場しない。".into();
    let world_id = world.id.clone();
    store.save_world_dto(world).await?;
    if let Some(mut place) = catalog.place {
        place.name = "木陰のベンチ".into();
        place.markdown = "花と木に囲まれた架空のベンチ。".into();
        store.save_place_dto(place).await?;
    }
    let connection = id();
    let profile = id();
    store
        .save_connection(ConnectionDto {
            id: connection.clone(),
            name: "明示許可された自己管理LLM".into(),
            url: endpoint.into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await?;
    store
        .save_profile(ProfileDto {
            id: profile.clone(),
            connection_id: connection.clone(),
            model_id: MODEL.into(),
            context_limit: 8192,
            max_output: 1024,
            billing_class: "VerifiedNoCharge".into(),
            verification: "Manual".into(),
            source: "Fresh authorized fictional no-charge campaign".into(),
            confirmed_at: jiff::Timestamp::from_millisecond(now)
                .map_err(|_| Error::InvalidInput)?
                .to_string(),
            revision: 0,
        })
        .await?;
    let evidence = EvidenceDto {
        source: "User-authorized self-hosted configuration without paid forwarding".into(),
        confirmed_at_ms: now,
        expires_at_ms: cutoff_ms,
    };
    store
        .save_model_contract(
            &id(),
            &ModelContractSettingDto {
                review: None,
                id: profile.clone(),
                profile_revision: 1,
                connection_revision: 1,
                revision: 0,
                spec: ModelContractDto {
                    adapter: "CompatibleChatCompletions".into(),
                    output_parameter: "max_tokens".into(),
                    capabilities: evidence.clone(),
                    estimation: InputEstimationDto {
                        policy: "UnverifiedUtf8Bytes".into(),
                        bytes_per_token: 4,
                        fixed_overhead_tokens: 128,
                        safety_margin_tokens: 128,
                        evidence: evidence.clone(),
                    },
                    pricing: PricingDto::VerifiedNoCharge { evidence },
                },
            },
            now,
        )
        .await?;
    store
        .accept_management(
            &id(),
            Change::GlobalBudget(GlobalBudgetDto {
                id: world_id.clone(),
                app_daily_id: id(),
                app_monthly_id: id(),
                world_daily_id: id(),
                world_monthly_id: id(),
                app_daily: "0".into(),
                app_monthly: "0".into(),
                world_daily: "0".into(),
                world_monthly: "0".into(),
                linked: true,
                apply_current: false,
                timezone: "UTC".into(),
                revision: 0,
            }),
            0,
            0,
        )
        .await?;
    for (n, mut agent) in catalog.agents.into_iter().enumerate() {
        agent.name = format!("庭の住人{}", n + 1);
        agent.markdown = [
            "草花を静かに観察する。短い日本語で話す。",
            "鳥と風に興味がある。相手の話を聞いて短く話す。",
            "庭で小さな発見を楽しむ。無理に話さず、短い日本語で話す。",
        ][n]
            .into();
        agent.model_profile_id = Some(profile.clone());
        if maximum_requests == 2 && n == 0 {
            agent.markdown="庭の小さな発見を、そばにいる住人へ声に出して伝えるのが好き。青い鳥の動きに興味津々。自分の言葉で短い日本語を話す。".into();
        }
        store.save_agent_dto(agent.clone()).await?;
        store
            .accept_management(
                &id(),
                Change::ActivityBudget(activity(
                    agent.id.clone(),
                    if maximum_requests == 2 {
                        if n == 0 {
                            "2"
                        } else {
                            "0"
                        }
                    } else if maximum_requests == 9 && n == 2 {
                        "2"
                    } else {
                        "3"
                    },
                )),
                0,
                0,
            )
            .await?;
        store.set_member(&id(), &agent.id, true, 0).await?;
    }
    store
        .accept_management(
            &id(),
            Change::ConnectionTestBudget(activity(
                world_id.clone(),
                if maximum_requests == 2 { "0" } else { "1" },
            )),
            0,
            0,
        )
        .await?;
    Ok(Fixture {
        world: world_id,
        profile,
        connection,
        theme: maximum_requests == 2,
    })
}
fn activity(owner: String, capacity: &str) -> ActivityBudgetDto {
    ActivityBudgetDto {
        id: owner,
        account_id: id(),
        unit: "requests".into(),
        refill: "manual".into(),
        capacity: capacity.into(),
        timezone: "UTC".into(),
        new_account: true,
        revision: 0,
    }
}
async fn campaign(
    driver: &Arc<Driver>,
    dir: &std::path::Path,
    fixture: &Fixture,
    started: Instant,
    deadline: Duration,
) -> Result<(), Error> {
    let review = driver
        .review_connection_route(&fixture.connection, 1, None)
        .await?;
    std::fs::write(
        dir.join("route-review.json"),
        serde_json::to_vec_pretty(&review).map_err(|_| Error::Storage)?,
    )
    .map_err(|_| Error::Storage)?;
    driver
        .approve_connection_route(&id(), &review.review_id, PlaintextConsent::BodyOnly)
        .await?;
    if !fixture.theme {
        let test = driver
            .review_connection_test(&fixture.world, &fixture.profile)
            .await?;
        std::fs::write(
            dir.join("connection-test-review.json"),
            serde_json::to_vec_pretty(&test).map_err(|_| Error::Storage)?,
        )
        .map_err(|_| Error::Storage)?;
        let receipt = driver
            .approve_connection_test(&id(), &test.review_id)
            .await?;
        std::fs::write(
            dir.join("connection-test-receipt.json"),
            serde_json::to_vec_pretty(&receipt).map_err(|_| Error::Storage)?,
        )
        .map_err(|_| Error::Storage)?;
        if receipt.code.is_some() {
            return Err(Error::GateClosed);
        }
    }
    if fixture.theme {
        driver
            .accept_change(
                &id(),
                Change::Theme {
                    text: "青い鳥が木陰のベンチに近づき、小さな花びらをくわえている。".into(),
                },
                0,
                0,
            )
            .await?;
    }
    driver
        .set_inference_mode(&id(), 0, InferenceMode::Native)
        .await?;
    for _ in 0..if fixture.theme { 1 } else { 2 } {
        if started.elapsed() >= deadline {
            return Err(Error::GateClosed);
        }
        let before = driver.snapshot().await?.turn_number;
        driver.control(&id(), Control::Step).await?;
        loop {
            let snapshot = driver.snapshot().await?;
            if !snapshot.run_intent {
                if snapshot.turn_number <= before || snapshot.pause_reason.is_some() {
                    return Err(Error::GateClosed);
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    Ok(())
}
