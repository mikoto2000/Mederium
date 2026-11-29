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
impl RandomSource for FixedRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        Ok(0)
    }
}
fn main() {
    if run().is_err() {
        eprintln!("Fictional product campaign failed; no raw provider error is logged.");
        std::process::exit(1);
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 || !matches!(args[0].as_str(), "--authorized-campaign" | "--prepare-only") {
        return Err("Explicit authorization and new absolute directory required".into());
    }
    let dir = PathBuf::from(&args[1]);
    let prepare_only = args[0] == "--prepare-only";
    let started = Instant::now();
    if !dir.is_absolute() || dir.exists() {
        return Err("Directory must be new and absolute".into());
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("campaign.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"prepareOnly":prepare_only,"endpoint":ENDPOINT,"model":MODEL,"authentication":"none","maximumRequests":10,"maximumOutputTokens":1024,"deadlineSeconds":1800,"serial":true,"automaticRetry":false,"fictionalOnly":true,"externalPaidForwarding":false}),
        )?,
    )?;
    let (driver, world, profile, connection) = tauri::async_runtime::block_on(async {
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
        let (world, profile, connection) = configure(&store, now)
            .await
            .map_err(|_| "Fixture configuration failed")?;
        let driver = Arc::new(
            Driver::with_datastore_lock(store, Box::new(clock), Box::new(FixedRandom), lock)
                .await
                .map_err(|_| "Driver unavailable")?,
        );
        Ok::<_, Box<dyn std::error::Error>>((driver, world, profile, connection))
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
                let result =
                    execute(&driver, &directory, &world, &profile, &connection, started).await;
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
async fn execute(
    driver: &Arc<Driver>,
    dir: &std::path::Path,
    world: &str,
    profile: &str,
    connection: &str,
    started: Instant,
) -> Result<(), Error> {
    let background = tauri::async_runtime::spawn(driver.clone().run_background());
    let result = tokio::time::timeout(
        Duration::from_secs(1800).saturating_sub(started.elapsed()),
        campaign(driver, dir, world, profile, connection, started),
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
async fn configure(store: &SqliteStore, now: i64) -> Result<(String, String, String), Error> {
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
            url: ENDPOINT.into(),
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
        expires_at_ms: now.checked_add(1_800_000).ok_or(Error::Overflow)?,
    };
    store
        .save_model_contract(
            &id(),
            &ModelContractSettingDto {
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
        store.save_agent_dto(agent.clone()).await?;
        store
            .accept_management(
                &id(),
                Change::ActivityBudget(activity(agent.id.clone(), "3")),
                0,
                0,
            )
            .await?;
        store.set_member(&id(), &agent.id, true, 0).await?;
    }
    store
        .accept_management(
            &id(),
            Change::ConnectionTestBudget(activity(world_id.clone(), "1")),
            0,
            0,
        )
        .await?;
    Ok((world_id, profile, connection))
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
    world: &str,
    profile: &str,
    connection: &str,
    started: Instant,
) -> Result<(), Error> {
    let review = driver.review_connection_route(connection, 1, None).await?;
    std::fs::write(
        dir.join("route-review.json"),
        serde_json::to_vec_pretty(&review).map_err(|_| Error::Storage)?,
    )
    .map_err(|_| Error::Storage)?;
    driver
        .approve_connection_route(&id(), &review.review_id, PlaintextConsent::BodyOnly)
        .await?;
    let test = driver.review_connection_test(world, profile).await?;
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
    driver
        .set_inference_mode(&id(), 0, InferenceMode::Native)
        .await?;
    for _ in 0..2 {
        if started.elapsed() >= Duration::from_secs(1800) {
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
