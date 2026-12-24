use super::*;

#[test]
fn comparison_limits_cover_three_residents_with_an_independent_memory_allowance() {
    let short = ComparisonLimits::new(2, 2, 4096, 1, 180).unwrap();
    assert_eq!(short.preparation, 6);
    assert_eq!(short.turns, 14);
    assert_eq!(short.memory, 128);
    assert_eq!(short.requests(), 148);
    assert_eq!(short.trials, 4);
    assert_eq!(short.total_tokens(), 4 * 148 * 4096);
    assert_eq!(short.total_seconds(), 4 * (2 + 148 * 180 + 120));
    assert!(ComparisonLimits::new(101, 2, 4096, 1, 180).is_err());
    assert!(ComparisonLimits::new(1, 3, 4096, 1, 180).is_err());
}

use super::super::tests::{fixture, Wire};
use crate::{
    local_evaluation::LocalEvaluation,
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};
use tokio::sync::Notify;

pub(crate) fn selection(profile: &str) -> ComparisonSelection {
    serde_json::from_value(json!({
        "formatVersion": 1, "profileId": profile, "repetitions": 2, "maxTurns": 2,
        "turnIntervalSeconds": 1, "differences": ["place"],
        "conditions": [
            {"world":{"name":"Garden","markdown":"SHARED-WORLD"}, "place":{"name":"A","markdown":"ONLY-PLACE-A"}},
            {"world":{"name":"Garden","markdown":"SHARED-WORLD"}, "place":{"name":"B","markdown":"ONLY-PLACE-B"}},
        ],
        "residents": (1..=3).map(|n| json!({
            "residentKey": format!("resident-{n}"),
            "soul": {"name": format!("Resident {n}"), "markdown": format!("SOUL-ONLY-{n}")},
        })).collect::<Vec<_>>(),
    })).unwrap()
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("multi-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn service(scratch: &Scratch, wire: Arc<dyn RawWire>) -> LocalEvaluation {
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire);
    service.selected.fixture_ports = true;
    service
}

async fn finished(service: &LocalEvaluation) -> ComparisonRun {
    tokio::time::timeout(Duration::from_secs(40), async {
        loop {
            let view = service.comparison_status().unwrap().unwrap();
            if !matches!(view.state, "running" | "stopping") {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("comparison settled")
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn comparison_definition_requires_the_declared_difference_and_distinct_shared_residents() {
    let mut draft = selection(&Uuid::new_v4().to_string());
    draft.validate().unwrap();
    draft.conditions[1].world.markdown = "WORLD-B".into();
    assert_eq!(draft.validate(), Err(Error::InvalidInput));
    draft.differences.push(ChangedDefinition::World);
    draft.validate().unwrap();
    draft.residents[1].resident_key = draft.residents[0].resident_key.clone();
    assert_eq!(draft.validate(), Err(Error::InvalidInput));
}

#[tokio::test]
async fn comparison_native_matrix_uses_fresh_storage_and_three_disjoint_souls() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(Wire::default());
    let service = service(&scratch, wire.clone());
    let draft = selection(&previous.profile_id);
    let preview = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    assert!(preview.problem.is_none(), "{:?}", preview.problem);
    let mut changed = draft.clone();
    changed.conditions[1].place.markdown.push_str(" changed");
    assert_eq!(
        service
            .start_comparison(source.clone(), changed, &preview.confirmation, true)
            .await
            .err(),
        Some("EvaluationConfirmationChanged")
    );
    assert_eq!(
        service
            .start_comparison(source.clone(), draft.clone(), &preview.confirmation, false)
            .await
            .err(),
        Some("EvaluationCostConfirmationRequired")
    );
    assert!(wire.seen.lock().unwrap().is_empty());
    assert!(!scratch.0.join("local-evaluation").exists());

    service
        .start_comparison(source.clone(), draft, &preview.confirmation, true)
        .await
        .unwrap();
    let completed = finished(&service).await;
    assert_eq!(completed.state, "completed", "{}", json!(completed));
    assert_eq!(completed.trials.len(), 4);
    assert_eq!(
        completed
            .trials
            .iter()
            .map(|trial| (trial.condition, trial.repetition, trial.normal_turns))
            .collect::<Vec<_>>(),
        [("A", 1, 2), ("B", 1, 2), ("A", 2, 2), ("B", 2, 2)]
    );
    let root = scratch.0.join("local-evaluation");
    let mut local_ids = BTreeSet::new();
    for trial in &completed.trials {
        let path = root.join(&trial.trial_id);
        assert!(path.join("generation-2/mederium.db").is_file());
        assert!(path.join("generation-2/mederium.db-journal").is_file());
        let report = read(&path.join("selected-result.json"));
        assert_eq!(report["result"]["usage"]["requests"], 13, "{report}");
        assert_eq!(report["result"]["turns"][0]["outcome"], "spoken");
        assert_eq!(report["result"]["turns"][1]["outcome"], "silent");
        for id in report["residentKeys"].as_object().unwrap().keys() {
            assert!(local_ids.insert(id.clone()));
        }
        let events = fs::read_to_string(path.join("public-events.jsonl")).unwrap();
        let events: Vec<Value> = events
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(
            events.iter().filter(|e| e["kind"] == "AgentJoined").count(),
            3
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| e["kind"] == "ActivityChanged"
                    && e["turnId"] == report["result"]["turns"][0]["turnId"])
                .count(),
            3
        );
        assert_eq!(events.iter().filter(|e| e["kind"] == "UtterancePublished" && e["subjectResidentKey"].is_string()).count(), 1);
    }
    let seen = wire.seen.lock().unwrap();
    assert_eq!(seen.len(), 52);
    for (index, calls) in seen.chunks_exact(13).enumerate() {
        let expected_place = ["ONLY-PLACE-A", "ONLY-PLACE-B"][index % 2];
        for call in &calls[..6] {
            assert!(call["soul"].as_str().unwrap().starts_with("SOUL-ONLY-"));
        }
        let decisions: Vec<_> = calls[6..]
            .iter()
            .filter(|call| call["ownDecision"].is_null())
            .collect();
        assert_eq!(decisions.len(), 6);
        for (position, call) in decisions.into_iter().enumerate() {
            let encoded = call.to_string();
            assert!(encoded.contains(expected_place));
            assert!(!encoded.contains("OBSERVATION_PRIVATE_MEMORY"));
            assert!(!encoded.contains("OTHER_PRIVATE_SOUL"));
            let soul = call["soul"].as_str().unwrap();
            assert_eq!(encoded.matches("SOUL-ONLY-").count(), 1);
            assert!(soul.starts_with("SOUL-ONLY-"));
            assert_eq!(call["participants"].as_array().unwrap().len(), 3);
            assert_eq!(
                call["experiences"].to_string().contains("合成発話"),
                position >= 3
            );
        }
    }
    drop(seen);
    assert!(!root.join("comparison-open.json").exists());
    let output = python(&[
        "-m",
        "scripts.evaluation.comparison_result",
        &completed.directory,
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let evidence: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(evidence["public"].as_array().unwrap().len(), 4);
    let first = root
        .join(&completed.trials[0].trial_id)
        .join("public-events.jsonl");
    let raw = fs::read(&first).unwrap();
    fs::write(&first, &raw[..raw.len() - 1]).unwrap();
    assert!(!python(&[
        "-m",
        "scripts.evaluation.comparison_result",
        &completed.directory
    ])
    .status
    .success());
}

#[tokio::test]
async fn comparison_unknown_blocks_next_trial_and_restart() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(Wire::default());
    wire.unknown.store(true, Ordering::Release);
    let service = service(&scratch, wire.clone());
    let draft = selection(&previous.profile_id);
    let preview = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let start = service
        .start_comparison(source.clone(), draft.clone(), &preview.confirmation, true)
        .await
        .unwrap();
    let view = finished(&service).await;
    assert_eq!(view.state, "interrupted", "{}", json!(view));
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
    let root = scratch.0.join("local-evaluation");
    for trial in view.trials.iter().skip(1) {
        assert_eq!(trial.state, "unstarted");
        assert!(!root.join(&trial.trial_id).exists());
    }
    let report = read(
        &root
            .join(&view.trials[0].trial_id)
            .join("selected-result.json"),
    );
    assert_eq!(report["result"]["usage"]["unknown"], 1);
    let restarted = LocalEvaluation::in_product_data(&scratch.0);
    let restored = restarted.comparison_status().unwrap().unwrap();
    assert_eq!(restored.state, "unconfirmed");
    assert_eq!(restored.comparison_id, start.comparison_id);
    assert_eq!(
        restarted
            .start_comparison(source, draft, &preview.confirmation, true)
            .await
            .err(),
        Some("EvaluationComparisonUnresolved")
    );
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
}

#[derive(Default)]
struct PausedWire {
    entered: Notify,
    release: Notify,
    dispatched: AtomicBool,
    suspended_once: AtomicBool,
    answer: Option<Wire>,
}

impl RawWire for PausedWire {
    fn before_send(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if !self.suspended_once.swap(true, Ordering::AcqRel) {
                self.entered.notify_one();
                self.release.notified().await;
            }
        })
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        self.dispatched.store(true, Ordering::Release);
        self.answer
            .as_ref()
            .ok_or(TransportFailure::Connect)?
            .respond(endpoint, body)
    }
}

#[tokio::test]
async fn comparison_stop_and_suspend_before_dispatch_create_no_next_trial() {
    for suspend in [false, true] {
        let scratch = Scratch::new();
        let (source, previous) = fixture().await;
        let wire = Arc::new(PausedWire::default());
        let service = service(&scratch, wire.clone());
        let draft = selection(&previous.profile_id);
        let preview = service
            .preview_comparison(&source, draft.clone())
            .await
            .unwrap();
        service
            .start_comparison(source, draft, &preview.confirmation, true)
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), wire.entered.notified())
            .await
            .unwrap();
        if suspend {
            service.notify_selected_power(true);
        } else {
            assert_eq!(service.stop_comparison().unwrap().state, "stopping");
        }
        wire.release.notify_one();
        let view = finished(&service).await;
        assert_eq!(
            view.state,
            if suspend { "interrupted" } else { "stopped" },
            "{}",
            json!(view)
        );
        assert!(!wire.dispatched.load(Ordering::Acquire));
        for trial in view.trials.iter().skip(1) {
            assert_eq!(trial.state, "unstarted");
            assert!(!scratch
                .0
                .join("local-evaluation")
                .join(&trial.trial_id)
                .exists());
        }
    }
}

fn python(args: &[&str]) -> std::process::Output {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::process::Command::new("python")
        .arg("-B")
        .args(args)
        .current_dir(repository)
        .output()
        .expect("Independent Python reader")
}

#[tokio::test]
async fn comparison_export_captures_over_one_thousand_events_with_an_independent_reader() {
    let scratch = Scratch::new();
    let store = Generation2Store::memory().await.unwrap();
    let root = scratch.0.join("local-evaluation");
    let files = TrialStorage::new(&root, &Uuid::new_v4().to_string()).unwrap();
    let world = Uuid::new_v4().to_string();
    let resident = Uuid::new_v4().to_string();
    let turn = Uuid::new_v4().to_string();
    store
        .save_world(WorldDto {
            id: world.clone(),
            name: "Synthetic".into(),
            markdown: "Synthetic world".into(),
            revision: 0,
            interval_seconds: 1,
        })
        .await
        .unwrap();
    store
        .save_agent(AgentDto {
            id: resident.clone(),
            world_id: world,
            name: "Synthetic".into(),
            markdown: "Synthetic soul".into(),
            revision: 0,
            icon_data_url: None,
            model_profile_id: None,
        })
        .await
        .unwrap();

    let mut tx = store.resources().pool.begin().await.unwrap();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES (?,1,'{}','[]','silent')")
        .bind(&turn).execute(&mut *tx).await.unwrap();
    let mut expected = Vec::new();
    for index in 0..1201 {
        if index % 127 == 0 {
            sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES (?,?,'Self','OwnDecision','{\"text\":\"PRIVATE-SENTINEL\"}')")
                .bind(Uuid::new_v4().to_string()).bind(&turn).execute(&mut *tx).await.unwrap();
        }
        let id = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES (?,?,?,'Place',?,?)")
            .bind(&id).bind(&turn)
            .bind((index < 1200).then_some(&resident))
            .bind(if index < 1200 { "AgentJoined" } else { "SilenceRecorded" })
            .bind(if index < 1200 { json!({"text": format!("Synthetic publication {index}")}) } else { json!({"text": "Silence"}) }.to_string())
            .execute(&mut *tx).await.unwrap();
        expected.push(id);
    }
    tx.commit().await.unwrap();
    let (turns, meta) = result::write_events(
        &store,
        &files,
        &BTreeMap::from([(resident, "resident-1".into())]),
        1,
    )
    .await
    .unwrap();
    assert_eq!(meta["count"], 1201);
    let spec = json!({"turns": turns, "meta": meta});
    files.publish("export-fixture", &spec).unwrap();
    let script = r#"
import json, sys
from pathlib import Path
from scripts.evaluation.comparison_result import verify_events
root = Path(sys.argv[1])
spec = json.loads((root / 'export-fixture.json').read_text(encoding='utf-8'))
events = verify_events(root / 'public-events.jsonl', spec['meta'], spec['turns'], {'resident-1'})
assert all('PRIVATE-SENTINEL' not in event['text'] for event in events)
assert events[-1]['kind'] == 'SilenceRecorded' and events[-1]['subjectResidentKey'] is None
print(json.dumps([event['eventId'] for event in events]))
"#;
    let output = python(&["-c", script, files.directory.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Vec<String>>(&output.stdout).unwrap(),
        expected
    );
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
                 VALUES (?,?,'Management','AgentJoined','{}')",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&turn)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    let malformed =
        TrialStorage::new(&scratch.0.join("malformed"), &Uuid::new_v4().to_string()).unwrap();
    assert_eq!(
        result::write_events(&store, &malformed, &BTreeMap::new(), 1).await,
        Err(Error::InvariantViolation)
    );
    assert!(!malformed.directory.join("public-events.jsonl").exists());
}

#[tokio::test]
async fn comparison_deadline_prevents_sends_and_any_later_trial() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(Wire::default());
    let mut service = service(&scratch, wire.clone());
    service.selected.duration_override = Some(Duration::ZERO);
    let draft = selection(&previous.profile_id);
    let plan = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    service
        .start_comparison(source, draft, &plan.confirmation, true)
        .await
        .unwrap();
    let view = finished(&service).await;
    assert_eq!(view.state, "budget", "{}", json!(view));
    assert!(wire.seen.lock().unwrap().is_empty());
    assert!(view
        .trials
        .iter()
        .skip(1)
        .all(|trial| trial.state == "unstarted"
            && !scratch
                .0
                .join("local-evaluation")
                .join(&trial.trial_id)
                .exists()));
}

#[tokio::test]
async fn comparison_reserves_generation_by_purpose_and_cannot_spend_turn_quota_on_memory() {
    use crate::resource_ledger::TokenPurpose;
    let (source, previous) = fixture().await;
    let comparison = Comparison::read(
        &source,
        Path::new("C:/unused"),
        selection(&previous.profile_id),
    )
    .await
    .unwrap();
    let isolated = Generation2Store::memory().await.unwrap();
    let (_keep, stop) = watch::channel(false);
    let budget = RequestBudget::new(148, 148 * 4096, 4096, Duration::from_secs(15))
        .bind_comparison(source, &comparison.model, stop, [6, 14, 128]);
    for _ in 0..128 {
        budget
            .authorize(&isolated, TokenPurpose::Summary)
            .await
            .unwrap();
    }
    assert_eq!(
        budget.authorize(&isolated, TokenPurpose::Summary).await,
        Err(Error::BudgetInsufficient)
    );
    assert_eq!(budget.used(), 128);
    assert_eq!(
        budget.authorize(&isolated, TokenPurpose::Decision).await,
        Err(Error::BudgetInsufficient)
    );
}

#[tokio::test]
async fn comparison_publication_failure_preserves_a_closed_trial_and_blocks_the_next() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(PausedWire {
        answer: Some(Wire::default()),
        ..Default::default()
    });
    let service = service(&scratch, wire.clone());
    let mut draft = selection(&previous.profile_id);
    draft.max_turns = 1;
    let plan = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let started = service
        .start_comparison(source, draft, &plan.confirmation, true)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), wire.entered.notified())
        .await
        .unwrap();
    let root = scratch.0.join("local-evaluation");
    let first = root.join(&started.trials[0].trial_id);
    fs::write(
        first.join("selected-result.pending"),
        b"synthetic write failure",
    )
    .unwrap();
    wire.release.notify_one();
    let view = finished(&service).await;
    assert_eq!(view.state, "storageFailed", "{}", json!(view));
    assert_eq!(view.trials[0].normal_turns, 1);
    assert!(!first.join("selected-result.json").exists());
    assert_eq!(
        fs::read(first.join("selected-result.pending")).unwrap(),
        b"synthetic write failure"
    );
    assert!(first.join("generation-2/mederium.db").is_file());
    assert_eq!(wire.answer.as_ref().unwrap().seen.lock().unwrap().len(), 10);
    for trial in view.trials.iter().skip(1) {
        assert_eq!(trial.state, "unstarted");
        assert!(!root.join(&trial.trial_id).exists());
    }
    let reopened = LocalEvaluation::in_product_data(&scratch.0)
        .comparison_status()
        .unwrap()
        .unwrap();
    assert_eq!(reopened.state, "unconfirmed");
    assert_eq!(reopened.trials[0].state, "unconfirmed");
    assert_eq!(reopened.trials[1].state, "unstarted");
}

#[derive(Default)]
struct MemoryWire {
    assessed: Wire,
    ratings: Mutex<Vec<Value>>,
}

impl RawWire for MemoryWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(endpoint, ModelEndpoint::ChatCompletions);
        let request: Value = serde_json::from_slice(body).unwrap();
        let messages = &request["messages"];
        let system = messages[0]["content"].as_str().unwrap();
        let input: Value = serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
        let reply = if system == crate::memory::h1::SYSTEM {
            self.ratings.lock().unwrap().push(input.clone());
            json!({"items": input.as_array().unwrap().iter()
                .map(|row| json!({"id": row["id"], "importance": 3})).collect::<Vec<_>>()})
            .to_string()
        } else if input["world"].is_string() {
            json!({"wantsToSpeak":false,"speakingDesire":0,"reason":"静かに過ごす",
                "currentActivity":"花を見る","activityKind":"NORMAL"})
            .to_string()
        } else {
            return self.assessed.respond(endpoint, body);
        };
        let response = json!({
            "choices":[{"index":0,"message":{"role":"assistant","content":reply},"finish_reason":"stop"}],
            "usage":{"prompt_tokens":50,"completion_tokens":10,"total_tokens":60}
        });
        Ok((200, serde_json::to_vec(&response).unwrap()))
    }
}

#[tokio::test]
async fn comparison_native_memory_charges_normal_and_pressure_ratings_to_the_memory_allowance() {
    for pressure in [false, true] {
        Box::pin(memory_case(pressure)).await;
    }
}

// This fixture starts with synthetic experience to drive the two real Native jobs quickly.
async fn memory_case(pressure: bool) {
    let (source, previous) = fixture().await;
    let mut draft = selection(&previous.profile_id);
    if pressure {
        for condition in &mut draft.conditions {
            condition.world.markdown = "背景".repeat(850);
        }
    }
    let comparison = Comparison::read(&source, Path::new("C:/unused"), draft)
        .await
        .unwrap();
    let (setup, _) = comparison.frozen_trial(0);
    let isolated = Arc::new(Generation2Store::memory().await.unwrap());
    setup.install(&isolated).await.unwrap();
    isolated
        .native_catalog()
        .set_inference_mode(&Uuid::new_v4().to_string(), 0, InferenceMode::Native)
        .await
        .unwrap();
    let clock = TrialClock {
        clock: SystemClock::default(),
        fixture_utc: Some(1_800_000_000),
    };
    let driver = ResourceDriver::new(
        isolated.clone(),
        clock.clone(),
        TrialRandom { fixture: true },
    )
    .await
    .unwrap();
    driver
        .configure_world(
            &Uuid::new_v4().to_string(),
            &setup.world.id,
            0,
            PlayerWorldConfiguration {
                mode: "Capped".into(),
                limit: Some(setup.tokens.to_string()),
                cycle: "Manual".into(),
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
        )
        .await
        .unwrap();

    let wire = Arc::new(MemoryWire::default());
    let (_keep, stop) = watch::channel(false);
    let budget = RequestBudget::new(148, 148 * 4096, 4096, Duration::from_secs(30))
        .bind_comparison(source, &comparison.model, stop.clone(), [6, 14, 128]);
    let backend = SelectedBackend {
        store: &isolated,
        time: &clock,
        budget: &budget,
        wire: Some(wire.clone()),
    };
    Box::pin(backend.start(&driver, &setup.residents, &stop))
        .await
        .unwrap();
    let pool = &isolated.resources().pool;
    for number in 1..=2 {
        let turn = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO simulation_turns (id,number,snapshot,participant_ids,outcome)
                     VALUES (?,?,'{}','[]','silent')",
        )
        .bind(&turn)
        .bind(number)
        .execute(pool)
        .await
        .unwrap();
        for (index, resident) in setup.residents.iter().enumerate() {
            let event = Uuid::new_v4().to_string();
            let reason = if pressure && number == 2 {
                "私は庭を静かに眺めていました。".repeat(260)
            } else {
                String::new()
            };
            sqlx::query(
                "INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload)
                    VALUES (?,?,?,'Self','SpeakingIntentDeclared',?)",
            )
            .bind(&event)
            .bind(&turn)
            .bind(&resident.id)
            .bind(
                json!({"wantsToSpeak":false,"reason":format!("OWN-{index}-{number} {reason}")})
                    .to_string(),
            )
            .execute(pool)
            .await
            .unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(&resident.id)
                .bind(&event)
                .execute(pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
                .bind(&resident.id)
                .bind(&turn)
                .execute(pool)
                .await
                .unwrap();
            if pressure {
                sqlx::query("UPDATE resident_memory_traits SET short_capacity=12000,long_capacity=100 WHERE agent_id=?")
                    .bind(&resident.id).execute(pool).await.unwrap();
            } else {
                crate::resource_binding::tests::set_test_short_capacity(&isolated, &resident.id, 1)
                    .await;
            }
        }
    }
    let outcome = tokio::time::timeout(Duration::from_secs(18), async {
        loop {
            match Box::pin(driver.tick(&backend)).await {
                Ok(None) => tokio::time::sleep(Duration::from_millis(30)).await,
                finished => break finished,
            }
        }
    })
    .await
    .unwrap();
    assert!(
        matches!(outcome, Ok(Some(ResourceTurnOutcome::Completed { ref receipt, failure: None })) if receipt.number == 3),
        "pressure={pressure}: {outcome:?}, h1 calls: {}",
        wire.ratings.lock().unwrap().len()
    );
    driver.control(ResourceControl::Stop, false).await.unwrap();
    assert_eq!(wire.ratings.lock().unwrap().len(), 3);
    for (index, resident) in setup.residents.iter().enumerate() {
        let head = isolated
            .native_catalog()
            .memory_head(&resident.id)
            .await
            .unwrap();
        assert_eq!(head.revision, 1);
        assert!(head.summary.contains(&format!("OWN-{index}-")));
        for other in [0, 1, 2].into_iter().filter(|other| *other != index) {
            assert!(!head.summary.contains(&format!("OWN-{other}-")));
        }
    }
    let jobs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM memory_jobs WHERE status='Committed' AND json_extract(context_json,'$.options.tokenPressure')=?",
    )
    .bind(pressure)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(jobs, 3);
    assert!(handoff_settled(&isolated).await.unwrap());
    assert_eq!(budget.used(), 12);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(pool)
            .await
            .unwrap(),
        0
    );
}

#[derive(Default)]
struct MissingUsageWire(Wire);

impl RawWire for MissingUsageWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let (status, response) = self.0.respond(endpoint, body)?;
        let mut parsed: Value = serde_json::from_slice(&response).unwrap();
        parsed.as_object_mut().unwrap().remove("usage");
        Ok((status, serde_json::to_vec(&parsed).unwrap()))
    }
}

#[tokio::test]
async fn comparison_does_not_handoff_a_valid_response_without_usage() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(MissingUsageWire::default());
    let service = service(&scratch, wire.clone());
    let draft = selection(&previous.profile_id);
    let plan = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    service
        .start_comparison(source, draft, &plan.confirmation, true)
        .await
        .unwrap();
    let view = finished(&service).await;
    assert_eq!(view.state, "interrupted", "{}", json!(view));
    let root = scratch.0.join("local-evaluation");
    let outcome = read(
        &root
            .join(&view.trials[0].trial_id)
            .join("selected-result.json"),
    );
    assert_eq!(outcome["result"]["usage"]["unknown"], 0);
    assert_eq!(outcome["result"]["usage"]["unconfirmedReportedUsage"], 1);
    assert_eq!(outcome["result"]["usage"]["settled"], true);
    assert_eq!(wire.0.seen.lock().unwrap().len(), 1);
    assert!(view
        .trials
        .iter()
        .skip(1)
        .all(|trial| trial.state == "unstarted" && !root.join(&trial.trial_id).exists()));
}
