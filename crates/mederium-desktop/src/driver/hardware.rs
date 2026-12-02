//! Opt-in hardware checks. No synthetic power message or suspend API is used.
use super::*;
// Historical actor fixture only. Production power composition owns no legacy
// actor dependency; this adapter leaves the old test intact until its mapped
// actor is retired in the next independently verified step.
impl crate::power::NativePowerSink for Driver {
    fn on_power(&self, event: crate::runtime::PowerEvent) {
        self.notify_power(match event {
            crate::runtime::PowerEvent::Suspend => PowerEvent::Suspend,
            crate::runtime::PowerEvent::Resume => PowerEvent::Resume,
        });
    }
}
use crate::{process_lock::DatastoreLock, runtime::SystemClock};
use mederium_engine::gateway::FakeLlm;
use mederium_engine::turn::Decision;
use std::{sync::mpsc, time::Duration};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct HardwareRandom;
impl RandomSource for HardwareRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        Ok(50)
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

async fn native_cycle(driver: &Driver, ready: &mpsc::Sender<()>) -> Result<(), Error> {
    let mut events = driver.power.subscribe();
    let baseline = *events.borrow();
    ready.send(()).map_err(|_| Error::Storage)?;
    tokio::time::timeout(Duration::from_secs(600), async {
        loop {
            let event = *events.borrow_and_update();
            if event.closing {
                return Err(Error::GateClosed);
            }
            if event.suspend_events > baseline.suspend_events
                && event.resume_events > baseline.resume_events
                && !event.suspended
            {
                return Ok(());
            }
            events.changed().await.map_err(|_| Error::Storage)?;
        }
    })
    .await
    .map_err(|_| Error::GateClosed)?
}

async fn scenario(stage: &str, driver: Arc<Driver>, id: String, ready: mpsc::Sender<()>) {
    let mut fake = FakeLlm::default();
    match stage {
        "idle" => {
            driver.state.lock().await.continuous_verified = true;
            driver
                .control("hardware-start", Control::Start)
                .await
                .unwrap();
            fake.script.push_back(Ok(Response {
                text: r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"聞いていたい","currentActivity":null}"#.into(),
                account_targets: vec![(format!("mock:{id}"), 1)],
            }));
            driver.run_one(&mut fake).await.unwrap();
            assert!(driver.snapshot().await.unwrap().waiting_millis.unwrap() > 0);
            native_cycle(&driver, &ready).await.unwrap();
        }
        "preparing" => {
            driver
                .control("hardware-step", Control::Step)
                .await
                .unwrap();
            let pool = driver.state.lock().await.store.pool.clone();
            let blocker = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
            let run = driver.run_one(&mut fake);
            tokio::pin!(run);
            tokio::select! { _ = &mut run => panic!("preparation bypassed the held connection"), _=tokio::time::sleep(Duration::from_millis(50))=>{} }
            native_cycle(&driver, &ready).await.unwrap();
            blocker.commit().await.unwrap();
            assert!(!run.await.unwrap());
        }
        "inference" => {
            struct Waiting {
                driver: Arc<Driver>,
                ready: mpsc::Sender<()>,
            }
            impl LlmGateway for Waiting {
                async fn infer(&mut self, _: &Request) -> Result<Response, Error> {
                    native_cycle(&self.driver, &self.ready).await?;
                    Err(Error::GateClosed)
                }
            }
            driver
                .control("hardware-step", Control::Step)
                .await
                .unwrap();
            driver
                .run_one(&mut Waiting {
                    driver: driver.clone(),
                    ready,
                })
                .await
                .unwrap();
            let snapshot = driver.snapshot().await.unwrap();
            assert_eq!(snapshot.agents[0].unknown_requests, 1);
            assert_eq!(snapshot.agents[0].consumed_requests, 0);
        }
        "commit" => {
            driver
                .control("hardware-step", Control::Step)
                .await
                .unwrap();
            let state = driver.state.lock().await;
            let a = state
                .store
                .catalog()
                .await
                .unwrap()
                .agents
                .into_iter()
                .find(|a| a.id == id)
                .unwrap();
            let plan = TurnSnapshot {
                world: "sample".into(),
                place: "sample".into(),
                agents: vec![AgentInput {
                    current_activity: None,
                    id: id.clone(),
                    name: a.name,
                    soul: a.markdown,
                    energy: 100,
                    can_decide: true,
                    can_speak: true,
                    experiences: vec![],
                }],
            };
            state
                .store
                .begin_simulation_turn("hardware-turn", &plan)
                .await
                .unwrap();
            let mut machine = TurnMachine::new(plan, &[0]).unwrap();
            machine
                .record_decision(
                    &id,
                    Ok(Decision {
                        current_activity: None,
                        wants: true,
                        desire: 100,
                        reason: "話したい".into(),
                    }),
                    99,
                    true,
                )
                .unwrap();
            machine.arbitrate(0).unwrap();
            machine.take_utterance().unwrap();
            machine
                .finish_utterance(Ok("not-public-after-sleep".into()))
                .unwrap();
            let epoch = driver.power.borrow().epoch;
            let blocker = state
                .store
                .pool
                .begin_with("BEGIN IMMEDIATE")
                .await
                .unwrap();
            let commit =
                state
                    .store
                    .commit_simulation_turn_checked("hardware-turn", &mut machine, || {
                        driver.power.borrow().epoch == epoch
                    });
            tokio::pin!(commit);
            tokio::select! { _ = &mut commit => panic!("publication bypassed the held connection"), _=tokio::time::sleep(Duration::from_millis(50))=>{} }
            native_cycle(&driver, &ready).await.unwrap();
            blocker.commit().await.unwrap();
            commit.await.unwrap();
            assert_eq!(
                state.store.turn_outcome("hardware-turn").await.unwrap(),
                Some("interrupted".into())
            );
        }
        _ => unreachable!(),
    }
    let calls = fake.requests.len();
    for _ in 0..3 {
        assert!(!driver.run_one(&mut fake).await.unwrap());
    }
    assert_eq!(fake.requests.len(), calls);
    let snapshot = driver.snapshot().await.unwrap();
    assert_eq!(snapshot.lifecycle, "Paused");
    assert!(!snapshot.run_intent);
    assert!(!snapshot
        .timeline
        .iter()
        .any(|e| e.kind == "UtterancePublished"));
    let state = driver.state.lock().await;
    let active: i64 =
        sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
            .fetch_one(&state.store.pool)
            .await
            .unwrap();
    assert_eq!(active, 0);
    eprintln!("PASS hardware {stage}: native suspend+resume, Paused, no new dispatch; no network");
}

#[test]
#[ignore = "Requires one manual Windows S3 sleep/wake; set MEDERIUM_SLEEP_STAGE and run one explicit case"]
fn manual_windows_power_stage() {
    let stage = std::env::var("MEDERIUM_SLEEP_STAGE")
        .expect("Choose idle/preparing/inference/commit before starting");
    assert!(["idle", "preparing", "inference", "commit"].contains(&stage.as_str()));
    let runtime = Arc::new(tokio::runtime::Runtime::new().unwrap());
    let dir = std::env::temp_dir().join(format!("mederium-hardware-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let (driver, id) = runtime.block_on(async {
        // A single connection lets the test hold the exact write boundary.
        let store = SqliteStore::hardware_fixture(&dir.join("hardware.db"))
            .await
            .unwrap();
        store.load_samples().await.unwrap();
        let id = store.catalog().await.unwrap().agents.remove(0).id;
        store
            .set_member("hardware-join", &id, true, 0)
            .await
            .unwrap();
        let driver = Driver::with_datastore_lock(
            store,
            Box::<SystemClock>::default(),
            Box::new(HardwareRandom),
            DatastoreLock::acquire(&dir).unwrap(),
        )
        .await
        .unwrap();
        (Arc::new(driver), id)
    });
    let class = wide("STATIC");
    let title = wide(&format!("Mederium G2 test — {stage} — preparing"));
    // SAFETY: a built-in class and owned strings stay valid through creation.
    // The HWND is used and destroyed only by this test's UI thread.
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            100,
            100,
            650,
            160,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!window.is_null());
    // SAFETY: window belongs to this calling thread and is destroyed below.
    unsafe {
        crate::power::install(window, driver.clone()).unwrap();
        ShowWindow(window, SW_SHOW);
    }
    let (ready_tx, ready_rx) = mpsc::channel();
    let work_driver = driver.clone();
    let work_stage = stage.clone();
    let work_runtime = runtime.clone();
    let worker = std::thread::spawn(move || {
        work_runtime.block_on(scenario(&work_stage, work_driver, id, ready_tx))
    });
    let mut ready = false;
    while !worker.is_finished() {
        // SAFETY: MSG is initialized; only this test thread's messages are pumped.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if IsWindow(window) == 0 {
                driver.request_shutdown();
            }
        }
        if !ready && ready_rx.try_recv().is_ok() {
            ready = true;
            let label = wide(&format!(
                "Mederium G2 — {stage} READY — 手動でスリープして復帰してください"
            ));
            // SAFETY: the title buffer is valid for this synchronous owned-window call.
            unsafe {
                if IsWindow(window) != 0 {
                    SetWindowTextW(window, label.as_ptr());
                }
            }
            eprintln!("READY hardware {stage}: manually sleep/wake Windows once; close test window to cancel");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // SAFETY: the owned subscription tears down on WM_NCDESTROY; no HWND escapes.
    unsafe {
        if IsWindow(window) != 0 {
            DestroyWindow(window);
        }
    }
    let result = worker.join();
    let pool = runtime.block_on(async { driver.state.lock().await.store.pool.clone() });
    drop(driver);
    runtime.block_on(pool.close());
    drop(pool);
    // Only these exact files in this test's unique directory are removed.
    // No recursive removal and no application datastore path is accepted.
    for name in [
        "mederium.lock",
        "hardware.db",
        "hardware.db-wal",
        "hardware.db-shm",
    ] {
        std::fs::remove_file(dir.join(name))
            .or_else(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(e)
                }
            })
            .unwrap();
    }
    std::fs::remove_dir(&dir).unwrap();
    result.unwrap();
}
