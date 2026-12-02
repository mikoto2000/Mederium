//! Finite current-Native timing. Setup/log drain/clock advancement are outside
//! each measured tick. Never run together with builds, CI or another benchmark.
use super::*;
use crate::profile::{Ids, Operation, ProfileRun};
use std::time::Instant;
type Driver = ResourceDriver<GameTime, GameRandom>;
struct Fixture {
    driver: Arc<Driver>,
    cycle: Cycle,
    time: GameTime,
    wire: Arc<ScriptWire>,
    words: Arc<SyncMutex<Vec<u64>>>,
}
async fn fixture() -> Fixture {
    let (store, network) = configured().await;
    let time = GameTime::new();
    let words = Arc::new(SyncMutex::new(Vec::new()));
    let driver = ResourceDriver::new(
        Arc::new(store),
        time.clone(),
        GameRandom {
            state: 1,
            words: words.clone(),
        },
    )
    .await
    .unwrap();
    let wire = Arc::new(ScriptWire::default());
    let agent = driver.store.catalog().await.unwrap().agents[0].id.clone();
    driver
        .run_stopped(
            Assessment {
                agent: agent.clone(),
                time: time.clone(),
                wire: wire.clone(),
            },
            ResourceNetworkSession::fixture(network.clone()),
            network.clone(),
            true,
        )
        .await
        .unwrap();
    driver
        .accept_change(
            &command(),
            ResourceChange::Member {
                agent_id: agent,
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    wire.long.store(true, Ordering::Relaxed); // step0: wants=true/desire70/Normal, stable action
    driver.start_fixture(network).await.unwrap();
    let cycle = Cycle {
        store: driver.store.clone(),
        time: time.clone(),
        wire: wire.clone(),
    };
    Fixture {
        driver,
        cycle,
        time,
        wire,
        words,
    }
}
#[tokio::test]
async fn current_native_profile_observes_committed_recovery_and_independent_energy_settlement() {
    let f = fixture().await;
    let directory = std::env::temp_dir().join(format!("mederium-c5-profile-{}", command()));
    let run = ProfileRun::start(&directory, true).unwrap();
    let profile = run.profile();
    f.time.elapsed.fetch_add(180000, Ordering::AcqRel);
    let ResourceTurnOutcome::Completed { receipt, failure } = profile
        .measure(Operation::TurnPoll, Ids::default(), f.driver.tick(&f.cycle))
        .await
        .unwrap()
        .unwrap()
    else {
        panic!("actual Native cycle required")
    };
    assert!(failure.is_none());
    drop(profile);
    run.finish();
    let text = std::fs::read_to_string(directory.join("profile-0.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let ended: Vec<_> = rows.iter().filter(|r| r["event"] == "spanEnd").collect();
    assert!(
        ended
            .iter()
            .any(|r| r["operation"] == "energyRecovery" && r["turnId"] == receipt.turn_id),
        "real recovery transaction work must have a correlated metadata span"
    );
    assert_eq!(
        ended
            .iter()
            .filter(|r| r["operation"] == "energySettle")
            .count(),
        2
    );
    assert_eq!(
        ended
            .iter()
            .filter(|r| r["operation"] == "budgetReserve")
            .count(),
        2,
        "actual Native decision and utterance reservations must be measured"
    );
    assert!(ended
        .iter()
        .any(|r| r["operation"] == "turnCommit" && r["turnId"] == receipt.turn_id));
    for r in rows {
        for forbidden in [
            "raw",
            "capacity",
            "reason",
            "payload",
            "memory",
            "activityKind",
            "usage",
        ] {
            assert!(r.get(forbidden).is_none());
        }
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[tokio::test]
#[ignore = "finite 5x10 current Native benchmark; explicit invocation, no parallel CI/build"]
async fn current_native_profile_benchmark() {
    let temporary = std::env::temp_dir().join(format!("mederium-c5-benchmark-{}", command()));
    let root = std::env::var_os("MEDERIUM_C5_BENCH_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| temporary.clone());
    assert!(root.is_absolute());
    std::fs::create_dir_all(&root).unwrap();
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let mut cases = Vec::new();
    let mut expected = None;
    for profile_on in [false, true] {
        for trace_on in [false, true] {
            let mut durations = Vec::new();
            let mut rounds = Vec::new();
            for round in 0..5 {
                let f = fixture().await;
                let name = format!("{build}-profile-{profile_on}-trace-{trace_on}-round-{round}");
                let output = root.join(&name);
                let diagnostic = DiagnosticRun::start(
                    &output.join("diagnostic"),
                    f.driver.diagnostic_run_id(),
                    trace_on,
                )
                .unwrap();
                f.driver
                    .store
                    .resources()
                    .attach_diagnostics(diagnostic.link());
                let run = ProfileRun::start(&output.join("profile"), profile_on).unwrap();
                let profile = run.profile();
                let generations = f.wire.generations.load(Ordering::Relaxed);
                let metadata = f.wire.metadata.load(Ordering::Relaxed);
                let mut times = Vec::new();
                for _ in 0..10 {
                    f.time.elapsed.fetch_add(180000, Ordering::AcqRel);
                    let start = Instant::now();
                    let outcome = profile
                        .measure(Operation::TurnPoll, Ids::default(), f.driver.tick(&f.cycle))
                        .await
                        .unwrap()
                        .unwrap();
                    let elapsed = start.elapsed().as_micros();
                    let ResourceTurnOutcome::Completed { receipt, failure } = outcome else {
                        panic!("normal current Native cycle required")
                    };
                    assert!(failure.is_none());
                    assert_eq!(receipt.outcome, "spoken");
                    times.push(elapsed);
                }
                drop(profile);
                run.finish();
                diagnostic.finish();
                assert_eq!(f.wire.generations.load(Ordering::Relaxed) - generations, 20);
                assert_eq!(f.wire.metadata.load(Ordering::Relaxed) - metadata, 20);
                assert_eq!(f.wire.summaries.load(Ordering::Relaxed), 0);
                let agent = f.driver.store.catalog().await.unwrap().agents[0].id.clone();
                let energy = f
                    .driver
                    .store
                    .resources()
                    .resource_resident(&agent)
                    .await
                    .unwrap()
                    .unwrap()
                    .energy
                    .unwrap();
                let world = f.driver.store.catalog().await.unwrap().world.unwrap().id;
                let balance = f
                    .driver
                    .store
                    .resources()
                    .world(&world)
                    .await
                    .unwrap()
                    .unwrap();
                let meaning = serde_json::json!({"raw":energy.raw(),"held":energy.held(),"worldConsumed":balance.consumed,"worldHeld":balance.held,"randomWords":*f.words.lock().unwrap(),"clockReads":f.time.reads.load(Ordering::Relaxed)});
                if let Some(expected) = &expected {
                    assert_eq!(&meaning, expected);
                } else {
                    expected = Some(meaning);
                }
                if profile_on {
                    assert!(output.join("profile/profile-0.jsonl").is_file());
                } else {
                    assert!(!output.join("profile").exists());
                }
                if trace_on {
                    let text =
                        std::fs::read_to_string(output.join("diagnostic/diagnostic-0.jsonl"))
                            .unwrap();
                    let end: serde_json::Value =
                        serde_json::from_str(text.lines().last().unwrap()).unwrap();
                    assert_eq!(end["complete"], true);
                }
                rounds.push(serde_json::json!({"round":round,"turnTimesUs":times,"generations":20,"metadata":20,"summaries":0,"randomWords":f.words.lock().unwrap().len()}));
                durations.extend(times);
            }
            durations.sort_unstable();
            let len = durations.len();
            let result = serde_json::json!({"build":build,"profile":profile_on,"diagnostic":trace_on,"turns":len,"p50Us":durations[len/2],"p95Us":durations[(len*95/100).min(len-1)],"meanUs":durations.iter().sum::<u128>()/len as u128,"generations":100,"metadata":100,"summaries":0,"rounds":rounds});
            println!("C5_BENCH {result}");
            cases.push(result);
        }
    }
    let report = serde_json::json!({"schemaVersion":1,"scope":"Current Native Driver/cycle, one assessed present resident, in-memory SQLite, fixed injected GameClock/SplitMix64, raw Fake input37/output3, maxOutput512/context4096, no HTTP/GUI/summary, setup/clock advancement/log drain excluded","meaningEqualAcrossAllConditions":true,"realApi":0,"cases":cases});
    std::fs::write(
        root.join(format!("benchmark-{build}.json")),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    if root == temporary {
        std::fs::remove_dir_all(temporary).unwrap();
    }
}
