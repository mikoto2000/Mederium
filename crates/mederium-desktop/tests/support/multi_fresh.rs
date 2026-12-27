use super::*;

#[test]
fn comparison_limits_cover_three_residents_with_an_independent_memory_allowance() {
    let short = ComparisonLimits::new(2, 2, 4096, 1, 180, MEMORY_REQUESTS).unwrap();
    assert_eq!(short.preparation, 24);
    assert_eq!(short.turns, 32);
    assert_eq!(short.memory, 512);
    assert_eq!(short.requests(), 568);
    assert_eq!(short.trials, 4);
    assert_eq!(short.total_tokens(), 4 * 568 * 4096);
    assert_eq!(short.total_seconds(), 4 * (2 + 568 * 180 + 14_200 + 120));
    assert!(ComparisonLimits::new(101, 2, 4096, 1, 180, MEMORY_REQUESTS).is_err());
    let maximum = ComparisonLimits::new(100, 2, 4096, 1, 180, MEMORY_REQUESTS).unwrap();
    assert_eq!(
        (maximum.requests(), maximum.trials * maximum.requests()),
        (2_136, 8_544)
    );
    assert!(ComparisonLimits::new(1, 3, 4096, 1, 180, MEMORY_REQUESTS).is_err());
}

use super::super::tests::{fixture, Wire};
use crate::{
    local_evaluation::LocalEvaluation,
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};
use tokio::sync::Notify;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandoffPhase {
    Published,
    Verified,
}

#[derive(Default)]
pub(crate) struct ComparisonProbe {
    pub(crate) phase: Option<HandoffPhase>,
    pub(crate) arrived: Notify,
    pub(crate) resume: Notify,
    paused: AtomicBool,
    fail_account: bool,
    hold_database: bool,
    pub(super) defer_parent_handoff: bool,
    pub(super) defer_child_result: bool,
    pub(super) defer_child_handoff: bool,
    pub(super) review_at_utc_ms: Option<i64>,
    pub(in crate::local_evaluation) small_memory: bool,
    pub(super) memory_allowance: Option<u32>,
    audits: Mutex<Vec<TrialAudit>>,
}

struct TrialAudit {
    id: String,
    preparations: Vec<i64>,
    reservations: i64,
    later_reservations: i64,
    dispatches: i64,
    later_dispatches: i64,
    turn_retries: i64,
    memory_revisions: i64,
    kept_experiences: i64,
}

impl ComparisonProbe {
    #[cfg(feature = "app-shell")]
    pub(crate) fn at(phase: HandoffPhase) -> Self {
        Self {
            phase: Some(phase),
            ..Default::default()
        }
    }

    pub(super) async fn pause(&self, phase: HandoffPhase) {
        if self.phase == Some(phase) && !self.paused.swap(true, Ordering::AcqRel) {
            self.arrived.notify_one();
            self.resume.notified().await;
        }
    }

    pub(super) async fn before_run(
        &self,
        store: &Generation2Store,
        directory: &Path,
    ) -> Option<fs::File> {
        *store.trial_preparations.lock().unwrap() = Some(vec![]);
        if self.fail_account {
            sqlx::query(
                "CREATE TEMP TRIGGER test_fail_one_account BEFORE INSERT ON resource_account_receipts
                 WHEN NEW.account='World' BEGIN SELECT RAISE(ABORT,'SyntheticAccountFailure'); END",
            ).execute(&store.resources().pool).await.unwrap();
        }
        self.hold_database.then(|| {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
            fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .open(directory.join("generation-2/mederium.db"))
                .unwrap()
        })
    }

    pub(super) async fn audit(&self, store: &Generation2Store, directory: &Path) {
        let pool = &store.resources().pool;
        let (reservations, later_reservations, dispatches, later_dispatches): (i64, i64, i64, i64) =
            sqlx::query_as(
                "SELECT count(*), count(*) FILTER(WHERE e.turn_id IS NOT NULL AND (t.number>2 OR t.id IS NULL)),
                 count(d.execution_id), count(d.execution_id) FILTER(WHERE e.turn_id IS NOT NULL AND (t.number>2 OR t.id IS NULL))
                 FROM resource_executions e LEFT JOIN simulation_turns t ON t.id=e.turn_id
                 LEFT JOIN resource_dispatch_claims d ON d.execution_id=e.id",
            ).fetch_one(pool).await.unwrap();
        let (turn_retries, memory_revisions, kept_experiences): (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM selected_evaluation_retries),
             (SELECT count(*) FROM memory_heads WHERE revision>0),
             (SELECT count(*) FROM agent_experiences)",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        self.audits.lock().unwrap().push(TrialAudit {
            id: directory.file_name().unwrap().to_str().unwrap().into(),
            preparations: store.trial_preparations.lock().unwrap().take().unwrap(),
            reservations,
            later_reservations,
            dispatches,
            later_dispatches,
            turn_retries,
            memory_revisions,
            kept_experiences,
        });
    }
}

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
async fn comparison_preview_accepts_long_utf8_definitions() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let service = service(&scratch, Arc::new(Wire::default()));
    let mut draft = self::selection(&selection.profile_id);
    let body = format!("{}xx", "あ".repeat(12_380));
    assert_eq!(body.len(), 37_142);
    draft.residents[0].soul.markdown = body.clone();
    let preview = service.preview_comparison(&source, draft).await.unwrap();
    assert_eq!(
        preview.plan["definition"]["residents"][0]["soul"]["markdown"],
        body
    );
}

#[tokio::test]
async fn comparison_preview_and_start_bound_utf8_and_escaped_plan_separately() {
    use crate::local_evaluation::definition_limits::{json_size, DEFINITION_LIMIT, PLAN_LIMIT};

    let sizes: Value = serde_json::from_str(include_str!(
        "../../../../scripts/tests/evaluation_size_cases.json"
    ))
    .unwrap();
    let scratch = Scratch::new();
    let (source, single) = fixture().await;
    let wire = Arc::new(Wire::default());
    let service = service(&scratch, wire.clone());
    let baseline = selection(&single.profile_id);
    for key in ["world", "place", "soul"] {
        for bytes in sizes["definition"].as_array().unwrap() {
            let bytes = bytes.as_u64().unwrap() as usize;
            let mut draft = baseline.clone();
            let raw = format!("{}{}", "あ".repeat(bytes / 3), "x".repeat(bytes % 3));
            match key {
                "world" => {
                    for condition in &mut draft.conditions {
                        condition.world.markdown = raw.clone();
                    }
                }
                "place" => draft.conditions[0].place.markdown = raw,
                _ => draft.residents[0].soul.markdown = raw,
            }
            match service.preview_comparison(&source, draft).await {
                Ok(_) => assert!(bytes <= DEFINITION_LIMIT),
                Err(error) => {
                    assert!(bytes > DEFINITION_LIMIT);
                    assert_eq!(error, Error::EvaluationDefinitionTooLarge(bytes));
                }
            }
        }
    }

    let mut draft = baseline;
    for condition in &mut draft.conditions {
        condition.world.markdown = "w".repeat(DEFINITION_LIMIT);
        condition.place.markdown = "p".repeat(DEFINITION_LIMIT);
    }
    for resident in &mut draft.residents {
        resident.soul.markdown = "x".repeat(DEFINITION_LIMIT);
    }
    let plain = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let plain_bytes = json_size(&plain.plan).unwrap();
    assert!(plain_bytes > 7 * DEFINITION_LIMIT);

    for bytes in sizes["plan"].as_array().unwrap() {
        let bytes = bytes.as_u64().unwrap() as usize;
        let escaped = bytes - plain_bytes;
        draft.residents[0].soul.markdown = format!(
            "{}{}",
            "\"".repeat(escaped),
            "x".repeat(DEFINITION_LIMIT - escaped)
        );
        let preview = service.preview_comparison(&source, draft.clone()).await;
        if bytes <= PLAN_LIMIT {
            let preview = preview.unwrap();
            assert_eq!(json_size(&preview.plan).unwrap(), bytes);
            assert_eq!(
                service
                    .start_comparison(source.clone(), draft.clone(), &preview.confirmation, false)
                    .await
                    .err()
                    .as_deref(),
                Some("EvaluationCostConfirmationRequired")
            );
        } else {
            assert_eq!(preview.err(), Some(Error::EvaluationPlanTooLarge(bytes)));
            assert_eq!(
                service
                    .start_comparison(source.clone(), draft.clone(), &plain.confirmation, true)
                    .await
                    .err()
                    .as_deref(),
                Some("EvaluationPlanTooLarge:8388609:8388608")
            );
        }
    }
    assert!(!scratch.0.join("local-evaluation").exists());
    assert!(wire.seen.lock().unwrap().is_empty());
}

#[test]
#[ignore = "requires the #268 synthetic maximum-generation fixture"]
fn comparison_large_history_profile() {
    let root = PathBuf::from(std::env::var_os("MEDERIUM_ISSUE_268_SYNTHETIC_ROOT").unwrap());
    let start = Instant::now();
    let page = super::super::resume_service::history(&root, 0).unwrap();
    let entries = page["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let generations: BTreeSet<_> = entries
        .iter()
        .map(|entry| {
            assert_eq!(entry["kind"], "comparison");
            assert_eq!(entry["status"], "stopped");
            entry["generation"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(generations, BTreeSet::from([2, 64]));
    println!(
        "comparison_history_elapsed_ms={}",
        start.elapsed().as_millis()
    );
}

#[tokio::test]
async fn comparison_native_matrix_uses_fresh_storage_and_three_disjoint_souls() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(Wire::default());
    let mut service = service(&scratch, wire.clone());
    let probe = Arc::new(ComparisonProbe::default());
    service.observe_comparison(probe.clone());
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
            .as_ref()
            .err()
            .map(String::as_str),
        Some("EvaluationConfirmationChanged")
    );
    assert_eq!(
        service
            .start_comparison(source.clone(), draft.clone(), &preview.confirmation, false)
            .await
            .as_ref()
            .err()
            .map(String::as_str),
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
    {
        let audits = probe.audits.lock().unwrap();
        assert_eq!(audits.len(), 4);
        for (audit, trial) in audits.iter().zip(&completed.trials) {
            assert_eq!(audit.id, trial.trial_id);
            assert!(audit.preparations.contains(&1) && audit.preparations.contains(&2));
            assert_eq!(
                audit
                    .preparations
                    .iter()
                    .filter(|number| **number > 2)
                    .count(),
                0
            );
            assert_eq!((audit.reservations, audit.later_reservations), (13, 0));
            assert_eq!((audit.dispatches, audit.later_dispatches), (13, 0));
        }
    }
    let root = scratch.0.join("local-evaluation");
    let collection = root.join(&completed.comparison_id);
    let parent = read(&collection.join("initial-deadline.json"));
    let started = read(&collection.join("comparison-started.json"));
    assert_eq!(parent["scopeId"], completed.comparison_id);
    assert_eq!(parent["startedSha256"], value_digest(&started).unwrap());
    let parent_start = parent["window"]["startedAtUtcMs"].as_i64().unwrap();
    let parent_deadline = parent["window"]["deadlineAtUtcMs"].as_i64().unwrap();
    assert_eq!(
        parent_deadline - parent_start,
        preview.plan["total"]["deadlineSeconds"].as_i64().unwrap() * 1000,
    );
    let mut previous_start = parent_start;
    let mut local_ids = BTreeSet::new();
    for trial in &completed.trials {
        let path = root.join(&trial.trial_id);
        let child = read(&path.join("initial-deadline.json"));
        let started = read(&path.join("selected-started.json"));
        assert_eq!(child["scopeId"], trial.trial_id);
        assert_eq!(child["startedSha256"], value_digest(&started).unwrap());
        let child_start = child["window"]["startedAtUtcMs"].as_i64().unwrap();
        let child_deadline = child["window"]["deadlineAtUtcMs"].as_i64().unwrap();
        assert!(previous_start <= child_start && child_start < child_deadline);
        assert!(child_deadline <= parent_deadline);
        previous_start = child_start;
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
            .as_ref()
            .err()
            .map(String::as_str),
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
async fn comparison_rechecks_origin_connection_after_claim_without_handoff() {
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
        .start_comparison(source.clone(), draft, &preview.confirmation, true)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), wire.entered.notified())
        .await
        .unwrap();
    let mut connection = source.catalog().await.unwrap().connections.remove(0);
    connection.url = "http://127.0.0.1:18744/v1".into();
    let changed = source.save_connection(connection).await;
    wire.release.notify_one();
    let view = finished(&service).await;
    changed.unwrap();
    assert!(!wire.dispatched.load(Ordering::Acquire));
    let root = scratch.0.join("local-evaluation");
    assert_no_later_trials(&root, &view);
    let result = read(
        &root
            .join(&view.trials[0].trial_id)
            .join("selected-result.json"),
    );
    assert_eq!(result["result"]["usage"]["requests"], 1);
    assert_eq!(result["result"]["usage"]["unknown"], 0);
    assert_eq!(result["result"]["usage"]["settled"], true);
    assert_eq!(
        result["result"]["retryEvidence"]["chains"][0]["attempts"][0]["terminal"],
        "unsent"
    );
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

pub(in crate::local_evaluation::selected) fn python(args: &[&str]) -> std::process::Output {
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
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome,terminal_result)
                 VALUES (?,1,'{}','[]','interrupted',NULL),(?,2,'{}','[]','silent',?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&turn)
    .bind(json!({"outcome": "silent", "proposalHash": "a".repeat(64)}).to_string())
    .execute(&mut *tx)
    .await
    .unwrap();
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
    assert_eq!(turns[0]["number"], 1);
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
from scripts.tests.experience_evaluation_material import verify_native_export
verify_native_export(root, spec, events)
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
        MEMORY_REQUESTS,
    )
    .await
    .unwrap();
    let isolated = Generation2Store::memory().await.unwrap();
    let (_keep, stop) = watch::channel(false);

    super::intake::install(&isolated).await.unwrap();
    let mut tx = isolated.resources().pool.begin().await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO world_token_settings
           (world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period)
         VALUES ('fixture-world',1,'Capped',65536,'Manual','UTC',0,20,'period');
         INSERT INTO world_token_periods
           (id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision)
         VALUES ('period','fixture-world',0,NULL,'Manual','UTC',65536,0,0,1);
         INSERT INTO resource_executions
           (id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms)
         VALUES ('summary-1','wave','fixture-world','period','World','Summary',1,'{}',1),
                ('summary-2','wave','fixture-world','period','World','Summary',1,'{}',1),
                ('summary-3','wave','fixture-world','period','World','Summary',1,'{}',1),
                ('decision-1','turn','fixture-world','period','World','Decision',1,'{}',1);",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let budget = RequestBudget::new(
        TrialLimits::comparison(2, 4096, 2).unwrap(),
        InitialDeadline::now(Duration::from_secs(15)).unwrap(),
    )
    .bind_comparison(source, &comparison.model, stop);
    assert_eq!(
        budget
            .authorize(&isolated, "summary-1", TokenPurpose::Decision, 1)
            .await,
        Err(Error::GateClosed)
    );
    assert!(
        sqlx::query("INSERT INTO resource_send_intents VALUES('summary-1',1)")
            .execute(&isolated.resources().pool)
            .await
            .is_err()
    );
    budget
        .authorize(&isolated, "summary-1", TokenPurpose::Summary, 1)
        .await
        .unwrap();
    assert_eq!(
        budget
            .authorize(&isolated, "summary-1", TokenPurpose::Summary, 1)
            .await,
        Err(Error::AlreadySent)
    );
    budget
        .authorize(&isolated, "summary-2", TokenPurpose::Summary, 1)
        .await
        .unwrap();
    assert_eq!(
        budget
            .authorize(&isolated, "summary-3", TokenPurpose::Summary, 1)
            .await,
        Err(Error::BudgetInsufficient)
    );
    assert_eq!(super::intake::used(&isolated).await.unwrap(), 2);
    assert_eq!(
        budget
            .authorize(&isolated, "decision-1", TokenPurpose::Decision, 1)
            .await,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LegacySummary {
    Corrected,
    Exhausted,
    StillTooLarge,
    Deadline,
    Stopped,
    Unreported,
}

impl LegacySummary {
    fn terminals(self) -> &'static [&'static str] {
        match self {
            Self::Corrected => &["format", "capacityExceeded", "format", "valid"],
            Self::Exhausted => &["format", "format", "format", "capacityExceeded"],
            Self::StillTooLarge => &["capacityExceeded", "capacityExceeded"],
            Self::Deadline | Self::Stopped => &["capacityExceeded"],
            Self::Unreported => &["valid"],
        }
    }
}

#[derive(Default)]
struct MemoryWire {
    assessed: Wire,
    ratings: Mutex<Vec<Value>>,
    summaries: Mutex<Vec<Value>>,
    legacy: Option<LegacySummary>,
    invalid_rating_once: AtomicBool,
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
        let legacy = self
            .legacy
            .filter(|_| system == crate::memory::payload::SUMMARY_SYSTEM);
        let reply = if system == crate::memory::h1::SYSTEM {
            self.ratings.lock().unwrap().push(input.clone());
            if self.invalid_rating_once.swap(false, Ordering::AcqRel) {
                "{}".into()
            } else {
                json!({"items": input.as_array().unwrap().iter()
                    .map(|row| json!({"id": row["id"], "importance": 3})).collect::<Vec<_>>()})
                .to_string()
            }
        } else if system == crate::memory::payload::SUMMARY_SYSTEM {
            let mut summaries = self.summaries.lock().unwrap();
            summaries
                .push(serde_json::from_str(input["ownMemorySource"].as_str().unwrap()).unwrap());
            match self.legacy.unwrap().terminals().get(summaries.len() - 1) {
                Some(&"format") => String::new(),
                Some(&"capacityExceeded") => "私の長い覚え書きです。".repeat(12),
                Some(&"valid") if legacy == Some(LegacySummary::Unreported) => {
                    "私の長い覚え書きです。".repeat(12)
                }
                Some(&"valid") => "OWN-0-記憶".into(),
                _ => panic!("unexpected additional legacy summary"),
            }
        } else if input["world"].is_string() {
            json!({"wantsToSpeak":false,"speakingDesire":0,"reason":"静かに過ごす",
                "currentActivity":"花を見る","activityKind":"NORMAL"})
            .to_string()
        } else {
            return self.assessed.respond(endpoint, body);
        };
        let mut response = json!({
            "choices":[{"index":0,"message":{"role":"assistant","content":reply},"finish_reason":"stop"}],
        });
        if legacy != Some(LegacySummary::Unreported) {
            response["usage"] =
                json!({"prompt_tokens":50,"completion_tokens":10,"total_tokens":60});
        }
        Ok((200, serde_json::to_vec(&response).unwrap()))
    }
}

#[tokio::test]
async fn comparison_native_memory_charges_normal_and_pressure_ratings_to_the_memory_allowance() {
    for pressure in [false, true] {
        Box::pin(memory_case(pressure, false, None)).await;
    }
}

#[tokio::test]
async fn comparison_retries_the_same_memory_step_and_preserves_the_other_heads() {
    for pressure in [false, true] {
        Box::pin(memory_case(pressure, true, None)).await;
    }
}

#[tokio::test]
async fn selected_capacity_correction_shares_its_memory_retry_chain() {
    Box::pin(memory_case(false, false, Some(LegacySummary::Corrected))).await;
}

#[tokio::test]
async fn selected_capacity_correction_respects_retry_count_one_correction_and_deadline() {
    for legacy in [
        LegacySummary::Exhausted,
        LegacySummary::StillTooLarge,
        LegacySummary::Deadline,
    ] {
        Box::pin(memory_case(false, false, Some(legacy))).await;
    }
}

#[tokio::test]
async fn selected_capacity_correction_requires_reported_usage_and_active_trial() {
    for legacy in [LegacySummary::Unreported, LegacySummary::Stopped] {
        Box::pin(memory_case(false, false, Some(legacy))).await;
    }
}

// This fixture starts with synthetic experience to drive the two real Native jobs quickly.
async fn memory_case(pressure: bool, retry: bool, legacy: Option<LegacySummary>) {
    let (source, previous) = fixture().await;
    let mut draft = selection(&previous.profile_id);
    if pressure {
        for condition in &mut draft.conditions {
            condition.world.markdown = "背景".repeat(850);
        }
    }
    let comparison = Comparison::read(&source, Path::new("C:/unused"), draft, MEMORY_REQUESTS)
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

    super::intake::install(&isolated).await.unwrap();
    let wire = Arc::new(MemoryWire {
        legacy,
        ..Default::default()
    });
    wire.invalid_rating_once.store(retry, Ordering::Release);
    let (send_stop, stop) = watch::channel(false);
    let window_seconds = if legacy == Some(LegacySummary::Deadline) {
        10
    } else {
        150
    };
    let budget = RequestBudget::new(
        comparison.limits.per_trial,
        InitialDeadline::now(Duration::from_secs(window_seconds)).unwrap(),
    )
    .bind_comparison(source, &comparison.model, stop.clone())
    .with_mock_retry_clock(legacy != Some(LegacySummary::Stopped));
    let backend = SelectedBackend {
        store: &isolated,
        time: &clock,
        budget: &budget,
        wire: Some(wire.clone()),
    };
    Box::pin(backend.start(&driver, &setup.residents, &stop, false))
        .await
        .unwrap();
    let pool = &isolated.resources().pool;
    for number in 1..=2 {
        let turn = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO simulation_turns (id,number,snapshot,participant_ids,outcome,terminal_result)
                     VALUES (?,?,'{}','[]','silent',?)",
        )
        .bind(&turn)
        .bind(number)
        .bind(json!({"outcome":"silent","proposalHash":"a".repeat(64)}).to_string())
        .execute(pool)
        .await
        .unwrap();
        for (index, resident) in setup.residents.iter().enumerate() {
            let event = Uuid::new_v4().to_string();
            let reason = if pressure && number == 2 {
                "私は庭を静かに眺めていました。".repeat(260)
            } else if legacy.is_some() && index == 0 {
                "私は庭を静かに眺めていました。".repeat(4)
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
    if legacy.is_some() {
        let owner = &setup.residents[0].id;
        sqlx::query("UPDATE resident_memory_traits SET long_capacity=20 WHERE agent_id=?")
            .bind(owner)
            .execute(pool)
            .await
            .unwrap();
        isolated
            .begin_legacy_memory_job_fixture(&Uuid::new_v4().to_string(), owner, false)
            .await
            .unwrap()
            .unwrap();
    }
    let stop_after_rejection = (legacy == Some(LegacySummary::Stopped)).then(|| {
        let pool = pool.clone();
        let send_stop = send_stop.clone();
        tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    let rejected: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM memory_attempts
                          WHERE state='Rejected' AND failure='MemoryLongCapacityExceeded')",
                    )
                    .fetch_one(&pool)
                    .await
                    .unwrap();
                    if rejected {
                        send_stop.send(true).unwrap();
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
        })
    });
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
    if let Some(wait) = stop_after_rejection {
        wait.await.unwrap();
    }
    if let Some(legacy) = legacy {
        assert_legacy_capacity(&isolated, &budget, &wire, legacy).await;
        if legacy != LegacySummary::Corrected {
            assert!(outcome.is_err(), "{legacy:?}: {outcome:?}");
            let head = isolated
                .native_catalog()
                .memory_head(&setup.residents[0].id)
                .await
                .unwrap();
            assert_eq!(head.revision, 0);
            assert!(head.summary.is_empty());
            driver.control(ResourceControl::Stop, false).await.unwrap();
            return;
        }
    }
    assert!(
        matches!(outcome, Ok(Some(ResourceTurnOutcome::Completed { ref receipt, failure: None })) if receipt.number == 3),
        "pressure={pressure}: {outcome:?}, h1 calls: {}",
        wire.ratings.lock().unwrap().len()
    );
    driver.control(ResourceControl::Stop, false).await.unwrap();
    {
        let ratings = wire.ratings.lock().unwrap();
        assert_eq!(
            ratings.len(),
            3 + usize::from(retry) - usize::from(legacy.is_some())
        );
        if retry {
            assert_eq!(ratings[0], ratings[1]);
        }
    }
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
    assert_eq!(
        super::intake::used(&isolated).await.unwrap(),
        12 + u32::from(retry) + 3 * u32::from(legacy.is_some())
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(pool)
            .await
            .unwrap(),
        0
    );
}

async fn assert_legacy_capacity(
    store: &Generation2Store,
    budget: &RequestBudget,
    wire: &MemoryWire,
    legacy: LegacySummary,
) {
    let terminals = legacy.terminals();
    let summaries = wire.summaries.lock().unwrap().clone();
    assert_eq!(summaries.len(), terminals.len());
    for (index, input) in summaries.iter().enumerate().skip(1) {
        assert_eq!(input["data"], summaries[0]["data"]);
        assert_eq!(
            input["sizeGoal"] != summaries[index - 1]["sizeGoal"],
            terminals[index - 1] == "capacityExceeded",
        );
    }

    let pool = &store.resources().pool;
    let rows: Vec<(i64, String, i64, i64)> = sqlx::query_as(
        "SELECT ordinal,failure,wait_ms,elapsed_ms FROM selected_evaluation_retries ORDER BY ordinal",
    ).fetch_all(pool).await.unwrap();
    assert_eq!(rows.len(), terminals.len() - 1);
    for (index, (ordinal, failure, wait, elapsed)) in rows.into_iter().enumerate() {
        assert_eq!(ordinal, (index + 1) as i64);
        assert_eq!(wait, [10000, 30000, 60000][index]);
        assert!(elapsed >= wait);
        assert_eq!(
            failure,
            if terminals[index] == "format" {
                "Empty"
            } else {
                "MemoryLongCapacityExceeded"
            }
        );
    }
    let corrections: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_capacity_retries")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(
        corrections,
        i64::from(matches!(
            legacy,
            LegacySummary::Corrected | LegacySummary::StillTooLarge
        ))
    );

    let (evidence, boundaries) = super::super::evidence::snapshot(store, budget.limits)
        .await
        .unwrap();
    let mut capacity_chains =
        evidence["chains"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|chain| {
                chain["purpose"] == "Summary"
                    && chain["attempts"].as_array().unwrap().iter().any(|row| {
                        row["terminal"] == "capacityExceeded" || row["usage"] == "unknown"
                    })
            });
    let chain = capacity_chains.next().unwrap();
    assert!(capacity_chains.next().is_none());
    assert_eq!(chain["purpose"], "Summary");
    let attempts = chain["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), terminals.len());
    for (index, (attempt, terminal)) in attempts.iter().zip(terminals.iter()).enumerate() {
        assert_eq!(attempt["terminal"], *terminal);
        assert_eq!(attempt["primary"], index == 0);
        let reported = legacy != LegacySummary::Unreported;
        assert_eq!(
            attempt["usage"],
            if reported { "reported" } else { "unknown" }
        );
        assert_eq!(attempt["resolved"], reported);
    }
    if legacy == LegacySummary::Corrected {
        assert_eq!(
            evidence["admittedByPurpose"]["Summary"],
            json!({"primary":3,"requests":6})
        );
        assert_eq!(boundaries.as_array().unwrap().len(), 3);
    }
    if legacy == LegacySummary::Exhausted {
        assert_eq!(
            super::super::evidence::stop_reason("anomaly", 0, &evidence),
            "retryExhausted"
        );
    }
    if legacy == LegacySummary::Deadline {
        assert!(budget.denied.load(Ordering::Acquire));
    }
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
    assert_eq!(outcome["result"]["usage"]["unknown"], 1);
    assert_eq!(outcome["result"]["usage"]["unconfirmedReportedUsage"], 1);
    assert_eq!(outcome["result"]["usage"]["settled"], false);
    assert_eq!(wire.0.seen.lock().unwrap().len(), 1);
    assert!(view
        .trials
        .iter()
        .skip(1)
        .all(|trial| trial.state == "unstarted" && !root.join(&trial.trial_id).exists()));
}

#[tokio::test]
async fn comparison_rechecks_published_events_before_creating_the_next_trial() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let mut service = service(&scratch, Arc::new(Wire::default()));
    let probe = Arc::new(ComparisonProbe {
        phase: Some(HandoffPhase::Published),
        ..Default::default()
    });
    service.observe_comparison(probe.clone());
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
    tokio::time::timeout(Duration::from_secs(10), probe.arrived.notified())
        .await
        .unwrap();
    let root = scratch.0.join("local-evaluation");
    let events = root
        .join(&started.trials[0].trial_id)
        .join("public-events.jsonl");
    let mut bytes = fs::read(&events).unwrap();
    bytes[0] = b'[';
    fs::write(&events, bytes).unwrap();
    probe.resume.notify_one();
    let view = finished(&service).await;
    assert_eq!(view.state, "storageFailed");
    assert_eq!(view.trials[0].state, "storageFailed");
    assert_eq!(view.trials[0].normal_turns, 1);
    assert_no_later_trials(&root, &view);
}

#[tokio::test]
async fn comparison_publishes_a_settled_provider_rejection_without_handoff() {
    #[derive(Default)]
    struct RejectedWire(Mutex<usize>);
    impl RawWire for RejectedWire {
        fn respond(&self, _: ModelEndpoint, _: &[u8]) -> Result<(u16, Vec<u8>), TransportFailure> {
            *self.0.lock().unwrap() += 1;
            Ok((
                429,
                serde_json::to_vec(&json!({
                    "error": {"message": "Synthetic rejection"},
                    "usage": {"prompt_tokens": 10, "completion_tokens": 3, "total_tokens": 13},
                }))
                .unwrap(),
            ))
        }
    }
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(RejectedWire::default());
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
    assert!(
        matches!(view.state, "anomaly" | "interrupted"),
        "{}",
        json!(view)
    );
    assert_eq!(*wire.0.lock().unwrap(), 1);
    let root = scratch.0.join("local-evaluation");
    assert_no_later_trials(&root, &view);
    let child = read(
        &root
            .join(&view.trials[0].trial_id)
            .join("selected-result.json"),
    );
    let result = &child["result"];
    assert_eq!(result["completion"]["normal"], 0);
    assert_eq!(result["usage"]["knownTokens"], 13);
    assert_eq!(result["usage"]["unknown"], 0);
    assert_eq!(result["usage"]["settled"], true);
    assert_eq!(
        result["retryEvidence"]["chains"][0]["attempts"][0]["terminal"],
        "rejected"
    );
    let output = python(&[
        "-m",
        "scripts.evaluation.comparison_result",
        &view.directory,
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

fn assert_no_later_trials(root: &Path, view: &ComparisonRun) {
    let first = &view.trials[0];
    assert!(root
        .join(&first.trial_id)
        .join("generation-2/mederium.db")
        .is_file());
    assert!(Path::new(&view.directory)
        .join("trial-1-intent.json")
        .is_file());
    for (index, trial) in view.trials.iter().enumerate().skip(1) {
        assert_eq!(trial.state, "unstarted");
        assert!(!Path::new(&view.directory)
            .join(format!("trial-{}-intent.json", index + 1))
            .exists());
        assert!(!root.join(&trial.trial_id).exists());
    }
}

#[tokio::test]
async fn comparison_handoff_checks_deadline_after_readback_and_stop_or_suspend_after_completion() {
    for (phase, expected) in [
        (HandoffPhase::Published, "budget"),
        (HandoffPhase::Verified, "stopped"),
        (HandoffPhase::Verified, "interrupted"),
    ] {
        let scratch = Scratch::new();
        let (source, previous) = fixture().await;
        let wire = Arc::new(Wire::default());
        let mut service = service(&scratch, wire.clone());
        let probe = Arc::new(ComparisonProbe {
            phase: Some(phase),
            ..Default::default()
        });
        service.observe_comparison(probe.clone());
        if expected == "budget" {
            service.selected.duration_override = Some(Duration::from_secs(7));
        }
        let mut draft = selection(&previous.profile_id);
        draft.max_turns = 1;
        let plan = service
            .preview_comparison(&source, draft.clone())
            .await
            .unwrap();
        let start = service
            .start_comparison(source, draft, &plan.confirmation, true)
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(12), probe.arrived.notified())
            .await
            .unwrap();
        let root = scratch.0.join("local-evaluation");
        let report = root
            .join(&start.trials[0].trial_id)
            .join("selected-result.json");
        let original = fs::read(&report).unwrap();
        assert_eq!(read(&report)["result"]["completion"]["state"], "completed");
        match expected {
            "budget" => tokio::time::sleep(Duration::from_secs(7)).await,
            "stopped" => assert_eq!(service.stop_comparison().unwrap().state, "stopping"),
            _ => service.notify_selected_power(true),
        }
        probe.resume.notify_one();
        let done = finished(&service).await;
        assert_eq!(done.state, expected, "{}", json!(done));
        assert_no_later_trials(&root, &done);
        assert_eq!(probe.audits.lock().unwrap().len(), 1);
        let reopened = self::service(&scratch, wire.clone());
        assert!(reopened.comparison_status().unwrap().is_none());
        assert_eq!(fs::read(&report).unwrap(), original);
        assert_eq!(wire.seen.lock().unwrap().len(), 10);
    }
}

#[tokio::test]
async fn comparison_account_failure_or_held_database_cannot_handoff() {
    for fail_account in [true, false] {
        let scratch = Scratch::new();
        let (source, previous) = fixture().await;
        let wire = Arc::new(Wire::default());
        let mut service = service(&scratch, wire.clone());
        let probe = Arc::new(ComparisonProbe {
            fail_account,
            hold_database: !fail_account,
            ..Default::default()
        });
        service.observe_comparison(probe.clone());
        let mut draft = selection(&previous.profile_id);
        draft.max_turns = 1;
        let plan = service
            .preview_comparison(&source, draft.clone())
            .await
            .unwrap();
        service
            .start_comparison(source.clone(), draft.clone(), &plan.confirmation, true)
            .await
            .unwrap();
        let view = finished(&service).await;
        assert_eq!(view.state, "interrupted", "{}", json!(view));
        let root = scratch.0.join("local-evaluation");
        assert_no_later_trials(&root, &view);
        let report = root
            .join(&view.trials[0].trial_id)
            .join("selected-result.json");
        let original = fs::read(&report).unwrap();
        let report_data = read(&report);
        assert_eq!(
            report_data["result"]["completion"]["databaseReleased"],
            fail_account
        );
        assert_eq!(report_data["result"]["usage"]["settled"], !fail_account);
        assert_eq!(probe.audits.lock().unwrap().len(), 1);
        let sends = if fail_account { 1 } else { 10 };
        assert_eq!(wire.seen.lock().unwrap().len(), sends);
        let reopened = self::service(&scratch, wire.clone());
        assert_eq!(
            reopened.comparison_status().unwrap().unwrap().state,
            "unconfirmed"
        );
        assert_eq!(fs::read(&report).unwrap(), original);
        assert_eq!(
            reopened
                .start_comparison(source.clone(), draft, &plan.confirmation, true)
                .await
                .as_ref()
                .err()
                .map(String::as_str),
            Some("EvaluationComparisonUnresolved")
        );
        assert_eq!(wire.seen.lock().unwrap().len(), sends);
        if fail_account {
            use super::super::resume_service::Mode;
            let path = root
                .join(&view.trials[0].trial_id)
                .join("generation-2/mederium.db");
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(path)
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Persist),
            )
            .await
            .unwrap();
            sqlx::query(
                "CREATE TRIGGER test_fail_recovery BEFORE INSERT ON resource_account_receipts
                 WHEN NEW.account='World' BEGIN SELECT RAISE(ABORT,'SyntheticAccountFailure'); END",
            )
            .execute(&db)
            .await
            .unwrap();
            db.close().await;
            let reference = || {
                serde_json::from_value(json!({"kind":"comparison", "id":view.comparison_id}))
                    .unwrap()
            };
            let preview = reopened
                .preview_evaluation_resume(&source, reference())
                .await
                .unwrap();
            assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
            let approval = preview["decision"]["confirmationId"].as_str().unwrap();
            assert!(reopened
                .confirm_evaluation_resume(
                    source.clone(),
                    reference(),
                    approval,
                    Mode::Resume,
                    true
                )
                .await
                .is_err());
            reopened
                .confirm_evaluation_resume(source, reference(), approval, Mode::Publish, false)
                .await
                .unwrap();
            assert_eq!(finished(&reopened).await.state, "storageFailed");
            assert_eq!(wire.seen.lock().unwrap().len(), sends);
            let db = comparison_ledger(&root.join(&view.trials[0].trial_id));
            let (usage, settled, cancelled): (i64, i64, i64) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM resource_usage_facts WHERE status='Known'),
                 (SELECT count(*) FROM resource_account_versions), (SELECT count(*) FROM resource_unsent_receipts)",
            ).fetch_one(&db).await.unwrap();
            assert_eq!((usage, settled, cancelled), (1, 0, 0));
            db.close().await;
        }
    }
}

#[tokio::test]
async fn comparison_memory_exhaustion_preserves_the_prior_turn_and_does_not_handoff() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(Wire::default());
    let mut service = service(&scratch, wire.clone());
    let probe = Arc::new(ComparisonProbe {
        small_memory: true,
        memory_allowance: Some(0),
        ..Default::default()
    });
    service.observe_comparison(probe.clone());
    let draft = selection(&previous.profile_id);
    let plan = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    assert_eq!(plan.plan["perTrial"]["memoryRequests"], 0);
    assert_eq!(plan.plan["perTrial"]["requests"], 56);
    assert_eq!(plan.plan["total"]["requests"], 224);
    service
        .start_comparison(source, draft, &plan.confirmation, true)
        .await
        .unwrap();
    let view = finished(&service).await;
    assert_eq!(view.state, "budget", "{}", json!(view));
    assert_eq!(view.trials[0].normal_turns, 1);
    assert_no_later_trials(&scratch.0.join("local-evaluation"), &view);
    let audits = probe.audits.lock().unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].memory_revisions, 0);
    assert!(audits[0].kept_experiences >= 3);
    assert_eq!(audits[0].dispatches, 10);
    assert_eq!(wire.seen.lock().unwrap().len(), 10);
}

#[derive(Default)]
struct CorrectionWire(Wire);

impl RawWire for CorrectionWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let (status, response) = self.0.respond(endpoint, body)?;
        let request: Value = serde_json::from_slice(body).unwrap();
        let system = request["messages"][0]["content"].as_str().unwrap();
        let input: Value =
            serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
        if input["world"].is_string()
            && input["ownDecision"].is_null()
            && !system.contains("前回の生成は")
        {
            let response = json!({
                "choices":[{"index":0,"message":{"role":"assistant","content":"{}"},"finish_reason":"length"}],
                "usage":{"prompt_tokens":12,"completion_tokens":512,"total_tokens":524,
                    "completion_tokens_details":{"reasoning_tokens":0}}
            });
            return Ok((status, serde_json::to_vec(&response).unwrap()));
        }
        Ok((status, response))
    }
}

#[tokio::test]
async fn comparison_decision_corrections_use_the_whole_turn_allowance_once_per_resident() {
    let scratch = Scratch::new();
    let (source, previous) = fixture().await;
    let wire = Arc::new(CorrectionWire::default());
    let mut service = service(&scratch, wire.clone());
    let probe = Arc::new(ComparisonProbe::default());
    service.observe_comparison(probe.clone());
    let mut draft = selection(&previous.profile_id);
    draft.max_turns = 1;
    let plan = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    assert_eq!(plan.plan["perTrial"]["turnRequests"], 16);
    assert_eq!(plan.plan["perTrial"]["requests"], 552);
    assert_eq!(plan.plan["total"]["requests"], 2208);
    service
        .start_comparison(source, draft, &plan.confirmation, true)
        .await
        .unwrap();
    let view = finished(&service).await;
    assert_eq!(view.state, "completed", "{}", json!(view));
    let audits = probe.audits.lock().unwrap();
    assert_eq!(audits.len(), 4);
    for audit in &*audits {
        assert!(audit.preparations.contains(&1));
        assert_eq!(
            audit
                .preparations
                .iter()
                .filter(|number| **number > 1)
                .count(),
            0
        );
        assert_eq!(
            (audit.turn_retries, audit.reservations, audit.dispatches),
            (3, 13, 13)
        );
    }
    assert_eq!(wire.0.seen.lock().unwrap().len(), 52);
}

async fn stop_at_one(service: &LocalEvaluation, slot: usize) -> ComparisonRun {
    tokio::time::timeout(Duration::from_secs(25), async {
        loop {
            let view = service.comparison_status().unwrap().unwrap();
            if view.trials[slot].normal_turns == 1 && view.trials[slot].state == "running" {
                service.stop_comparison().unwrap();
                return finished(service).await;
            }
            assert_eq!(view.state, "running", "{}", json!(view));
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn comparison_resume_finishes_a_before_b_then_keeps_a_untouched() {
    use super::super::resume_service::Mode;

    let scratch = Scratch::new();
    let (source, single) = super::super::tests::long_fixture().await;
    let wire = Arc::new(Wire::default());
    let initial = service(&scratch, wire.clone());
    let mut draft = selection(&single.profile_id);
    draft.repetitions = 1;
    let soul = super::super::tests::long_soul();
    draft.residents[0].soul.markdown = soul.clone();
    for condition in &mut draft.conditions {
        condition.world.markdown = "w".repeat(49_000);
    }
    let preview = initial
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let started = initial
        .start_comparison(source.clone(), draft, &preview.confirmation, true)
        .await
        .unwrap();
    let a_stopped = stop_at_one(&initial, 0).await;
    let root = scratch.0.join("local-evaluation");
    let a_path = root.join(&started.trials[0].trial_id);
    let b_path = root.join(&started.trials[1].trial_id);
    assert_eq!(a_stopped.trials[1].state, "unstarted");
    assert!(!b_path.exists());
    let manifest = root
        .join(&started.comparison_id)
        .join("comparison-started.json");
    let initial_manifest = fs::read(&manifest).unwrap();
    assert!(initial_manifest.len() > 128 * 1024);
    let a_first = fs::read(a_path.join("selected-result.json")).unwrap();
    let a_events = fs::read(a_path.join("public-events.jsonl")).unwrap();
    drop(initial);

    let approve = |preview: &Value| {
        preview["decision"]["confirmationId"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let reference = || {
        serde_json::from_value(json!({
            "kind":"comparison","id":started.comparison_id,
        }))
        .unwrap()
    };
    let first_restart = service(&scratch, wire.clone());
    let sends = wire.seen.lock().unwrap().len();
    let preview = first_restart
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["slot"], "A1", "{preview}");
    assert_eq!(preview["decision"]["kind"], "resume", "{preview}");
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    first_restart
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            &approve(&preview),
            Mode::Resume,
            true,
        )
        .await
        .unwrap();
    let b_stopped = stop_at_one(&first_restart, 1).await;
    assert_eq!(b_stopped.trials[0].state, "completed");
    let a_final = fs::read(a_path.join("selected-result-g0002.json")).unwrap();
    let a_db = fs::metadata(a_path.join("generation-2/mederium.db"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(
        fs::read(a_path.join("selected-result.json")).unwrap(),
        a_first
    );
    assert_eq!(
        fs::read(a_path.join("public-events.jsonl")).unwrap(),
        a_events
    );
    drop(first_restart);

    let second_restart = service(&scratch, wire.clone());
    let sends = wire.seen.lock().unwrap().len();
    let preview = second_restart
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["slot"], "B1", "{preview}");
    assert_eq!(preview["decision"]["kind"], "resume", "{preview}");
    second_restart
        .confirm_evaluation_resume(source, reference(), &approve(&preview), Mode::Resume, true)
        .await
        .unwrap();
    let completed = finished(&second_restart).await;
    assert_eq!(completed.state, "completed", "{}", json!(completed));
    assert_eq!(completed.comparison_id, started.comparison_id);
    assert_eq!(
        completed.trials[0].result_sha256,
        b_stopped.trials[0].result_sha256
    );
    assert_eq!(completed.trials[1].trial_id, started.trials[1].trial_id);
    assert_eq!(wire.seen.lock().unwrap().len(), sends + 3);
    assert_eq!(
        fs::read(a_path.join("selected-result-g0002.json")).unwrap(),
        a_final
    );
    assert_eq!(
        fs::metadata(a_path.join("generation-2/mederium.db"))
            .unwrap()
            .modified()
            .unwrap(),
        a_db
    );
    assert!(b_path.join("public-events-g0002.jsonl").is_file());

    let history = second_restart.evaluation_history(0).unwrap();
    assert_eq!(history["entries"][0]["status"], "completed", "{history}");
    assert_eq!(history["entries"][0]["generation"], 3);
    let corrupt = root
        .join(&started.comparison_id)
        .join("comparison-result-g0003.json");
    let saved = fs::read(&corrupt).unwrap();
    fs::write(&corrupt, b"{}").unwrap();
    let history = second_restart.evaluation_history(0).unwrap();
    assert_eq!(history["entries"][0]["status"], "unconfirmed");
    assert!(history["entries"][0]["generation"].is_null());
    fs::write(corrupt, saved).unwrap();
    let bundle = read_with_python(
        "scripts.evaluation.comparison_result",
        &root.join(&started.comparison_id),
    );
    assert_eq!(bundle["manifest"]["result"]["state"], "completed");
    assert_eq!(
        bundle["manifest"]["plan"]["definition"]["residents"][0]["soul"]["markdown"],
        soul
    );
    assert_eq!(fs::read(manifest).unwrap(), initial_manifest);
    let seen = wire.seen.lock().unwrap();
    for condition in ["ONLY-PLACE-A", "ONLY-PLACE-B"] {
        assert!(seen
            .iter()
            .any(|call| call["soul"] == soul && call.to_string().contains(condition)));
    }
    assert!(seen
        .iter()
        .filter_map(|call| call["soul"].as_str())
        .all(|body| body.starts_with("SOUL-ONLY-") || body.as_bytes() == soul.as_bytes()));
    assert_eq!(
        bundle["public"][0]["report"]["result"]["completion"]["normal"],
        2
    );
    assert_eq!(
        bundle["public"][1]["report"]["result"]["completion"]["normal"],
        2
    );
}

pub(in crate::local_evaluation::selected) fn read_with_python(module: &str, path: &Path) -> Value {
    let output = std::process::Command::new("python")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["-B", "-m", module])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

const CRASH_FIXTURE: &str = "MEDERIUM_EVALUATION_RESUME_TEST_ROOT";

#[tokio::test]
#[ignore = "spawned with an isolated root by the process interruption test"]
async fn single_resume_process_fixture() {
    let Some(path) = std::env::var_os(CRASH_FIXTURE) else {
        return;
    };
    let path = PathBuf::from(path);
    let origin = Generation2Store::open(&path).await.unwrap();
    let (source, mut selection) = super::super::tests::fixture_on_disk(origin, 4096).await;
    let mut world = source.catalog().await.unwrap().world.unwrap();
    world.interval_seconds = 60;
    source.save_world(world).await.unwrap();
    selection.max_turns = 2;
    let mut service = LocalEvaluation::in_product_data(&path);
    service.selected.wire = Some(Arc::new(Wire::default()));
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let run = service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    let trial = serde_json::to_value(&run).unwrap()["trialId"]
        .as_str()
        .unwrap()
        .to_owned();
    loop {
        let run = service.selected_status().unwrap();
        let view = serde_json::to_value(run).unwrap();
        if view["turns"].as_array().unwrap().len() == 1 {
            fs::write(path.join("ready"), &trial).unwrap();
            std::future::pending::<()>().await;
        }
        assert_eq!(view["state"], "running");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

struct FixtureChild(std::process::Child);
impl Drop for FixtureChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
#[ignore = "spawned with an isolated comparison root by the interruption test"]
async fn comparison_crash_process_fixture() {
    let Some(path) = std::env::var_os("MEDERIUM_COMPARISON_CRASH_FIXTURE") else {
        return;
    };
    let path = PathBuf::from(path);
    let origin = Generation2Store::open(&path).await.unwrap();
    let (source, single) = super::super::tests::fixture_on_disk(origin, 4096).await;
    let mut service = LocalEvaluation::in_product_data(&path);
    service.selected.wire = Some(Arc::new(Wire::default()));
    service.selected.fixture_ports = true;
    let mut draft = selection(&single.profile_id);
    draft.repetitions = 1;
    let preview = service
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let started = service
        .start_comparison(source, draft, &preview.confirmation, true)
        .await
        .unwrap();
    fs::write(
        path.join("comparison-ready"),
        serde_json::to_vec(&started).unwrap(),
    )
    .unwrap();
    std::future::pending::<()>().await;
}

async fn crash_comparison(scratch: &Scratch, stage: &str) -> (Value, String) {
    let mut child = FixtureChild(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "local_evaluation::selected::multi::tests::comparison_crash_process_fixture",
                "--exact",
                "--ignored",
            ])
            .env("MEDERIUM_COMPARISON_CRASH_FIXTURE", &scratch.0)
            .env("MEDERIUM_COMPARISON_CRASH_STAGE", stage)
            .spawn()
            .unwrap(),
    );
    let (started, old) = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let (Ok(started), Ok(old)) = (
                fs::read(scratch.0.join("comparison-ready")),
                fs::read_to_string(scratch.0.join("execution-ready")),
            ) {
                if let Ok(started) = serde_json::from_slice::<Value>(&started) {
                    if Uuid::parse_str(&old).is_ok() {
                        break (started, old);
                    }
                }
            }
            assert!(child.0.try_wait().unwrap().is_none());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());

    (started, old)
}

fn comparison_ledger(path: &Path) -> sqlx::SqlitePool {
    sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_lazy_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(path.join("generation-2/mederium.db"))
                .read_only(true),
        )
}

#[tokio::test]
async fn comparison_recovers_stamina_reserved_before_intake_after_process_exit() {
    assert_comparison_reservation_recovery("reserved", false).await;
}

#[tokio::test]
async fn comparison_finishes_a_previously_cancelled_stamina_reservation_once() {
    assert_comparison_reservation_recovery("reserved", true).await;
}

#[tokio::test]
async fn comparison_preview_rolls_back_hot_sqlite_journal_without_cancelling() {
    assert_comparison_reservation_recovery("hotJournal", false).await;
}

async fn assert_comparison_reservation_recovery(stage: &str, cancel_before_restart: bool) {
    use super::super::resume_service::Mode;

    let scratch = Scratch::new();
    let (started, old) = crash_comparison(&scratch, stage).await;
    let id = started["comparisonId"].as_str().unwrap();
    let root = scratch.0.join("local-evaluation");
    let a = root.join(started["trials"][0]["trialId"].as_str().unwrap());
    let b = root.join(started["trials"][1]["trialId"].as_str().unwrap());
    if stage == "hotJournal" {
        let journal = fs::read(a.join("generation-2/mederium.db-journal")).unwrap();
        assert_eq!(
            &journal[..8],
            &[0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]
        );
    }
    assert!(!b.exists());

    if cancel_before_restart {
        let db = comparison_ledger(&a);
        let store_id: String = sqlx::query_scalar("SELECT id FROM resource_store_identity")
            .fetch_one(&db)
            .await
            .unwrap();
        db.close().await;
        let ledger = crate::resource_ledger::ResourceLedger::open_existing_trial(
            &a.join("generation-2/mederium.db"),
            &store_id,
            false,
        )
        .await
        .unwrap();
        ledger.cancel_unclaimed(&old).await.unwrap();
        ledger.close().await;
    }

    let source = Arc::new(Generation2Store::open(&scratch.0).await.unwrap());
    let wire = Arc::new(Wire::default());
    let restarted = service(&scratch, wire.clone());
    let reference = || serde_json::from_value(json!({"kind":"comparison","id":id})).unwrap();
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
    let db = comparison_ledger(&a);
    assert_eq!(sqlx::query_as::<_, (i64, i64, i64, i64, i64, i64, i64)>(
        "SELECT (SELECT count(*) FROM resource_executions WHERE id=?),
        (SELECT count(*) FROM selected_evaluation_intake), (SELECT count(*) FROM resource_send_intents),
        (SELECT count(*) FROM resource_dispatch_claims), (SELECT count(*) FROM resource_usage_facts),
        (SELECT count(*) FROM simulation_turns), (SELECT count(*) FROM sqlite_schema WHERE name='test_hot_rollback')",
    ).bind(&old).fetch_one(&db).await.unwrap(), (1, 0, 0, 0, 0, 0, 0));
    let before_saving: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_unsent_receipts), (SELECT count(*) FROM stamina_completions)",
    ).fetch_one(&db).await.unwrap();
    assert_eq!(before_saving, (i64::from(cancel_before_restart), 0));
    db.close().await;
    let save = preview["decision"]["confirmationId"].as_str().unwrap();
    restarted
        .confirm_evaluation_resume(source.clone(), reference(), save, Mode::Publish, false)
        .await
        .unwrap();
    let partial = finished(&restarted).await;
    assert_eq!(partial.state, "interrupted", "{}", json!(partial));
    assert!(wire.seen.lock().unwrap().is_empty());
    assert!(!b.exists());
    assert!(restarted
        .confirm_evaluation_resume(source.clone(), reference(), save, Mode::Publish, false)
        .await
        .is_err());
    let db = comparison_ledger(&a);
    assert_eq!(sqlx::query_as::<_, (i64, i64, i64)>(
        "SELECT (SELECT count(*) FROM resource_unsent_receipts WHERE execution_id=?1 AND released=0),
         (SELECT count(*) FROM stamina_completions WHERE execution_id=?1 AND successful=0),
         (SELECT count(*) FROM resource_account_versions WHERE execution_id=?1)",
    ).bind(&old).fetch_one(&db).await.unwrap(), (1, 1, 0));
    db.close().await;
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "resume", "{preview}");
    let approve = preview["decision"]["confirmationId"].as_str().unwrap();
    assert!(restarted
        .confirm_evaluation_resume(source.clone(), reference(), approve, Mode::Resume, false)
        .await
        .is_err());
    assert!(wire.seen.lock().unwrap().is_empty());
    restarted
        .confirm_evaluation_resume(source.clone(), reference(), approve, Mode::Resume, true)
        .await
        .unwrap();
    let complete = finished(&restarted).await;
    assert_eq!(complete.comparison_id, id);
    assert_eq!(complete.state, "completed", "{}", json!(complete));
    for (index, trial) in complete.trials.iter().enumerate() {
        assert_eq!(
            trial.trial_id,
            started["trials"][index]["trialId"].as_str().unwrap()
        );
    }
    let db = comparison_ledger(&a);
    assert_eq!(sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM stamina_attempts a JOIN selected_evaluation_intake i USING(execution_id)
         WHERE a.execution_id<>? AND i.segment=2 AND i.primary_request=1",
    ).bind(&old).fetch_one(&db).await.unwrap(), 3);
    db.close().await;
    let bundle = read_with_python("scripts.evaluation.comparison_result", &root.join(id));
    for child in bundle["public"].as_array().unwrap() {
        assert_eq!(child["report"]["result"]["completion"]["missing"], 0);
    }
    source.resources().close().await;
}

#[tokio::test]
async fn comparison_claimed_stamina_after_process_exit_blocks_new_generation() {
    use super::super::resume_service::Mode;

    let scratch = Scratch::new();
    let (started, old) = crash_comparison(&scratch, "claimed").await;
    let id = started["comparisonId"].as_str().unwrap();
    let root = scratch.0.join("local-evaluation");
    let a = root.join(started["trials"][0]["trialId"].as_str().unwrap());
    let b = root.join(started["trials"][1]["trialId"].as_str().unwrap());
    let db = comparison_ledger(&a);
    let counts = || {
        sqlx::query_as::<_, (i64, i64, i64, i64, i64, i64)>(
            "SELECT (SELECT count(*) FROM selected_evaluation_intake WHERE execution_id=?1),
         (SELECT count(*) FROM resource_send_intents WHERE execution_id=?1),
         (SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?1),
         (SELECT count(*) FROM resource_communication_facts),
         (SELECT count(*) FROM resource_usage_facts),
         (SELECT count(*) FROM resource_unsent_receipts)",
        )
        .bind(&old)
        .fetch_one(&db)
    };
    assert_eq!(counts().await.unwrap(), (1, 1, 1, 0, 0, 0));
    let source = Arc::new(Generation2Store::open(&scratch.0).await.unwrap());
    let wire = Arc::new(Wire::default());
    let restarted = service(&scratch, wire.clone());
    let reference = || serde_json::from_value(json!({"kind":"comparison","id":id})).unwrap();
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(
        preview["decision"],
        json!({"kind":"blocked", "reason":"terminalUnconfirmed"})
    );
    for mode in [Mode::Publish, Mode::Resume] {
        assert!(restarted
            .confirm_evaluation_resume(source.clone(), reference(), "", mode, true)
            .await
            .is_err());
    }
    assert_eq!(counts().await.unwrap(), (1, 1, 1, 0, 0, 0));
    assert!(wire.seen.lock().unwrap().is_empty());
    assert!(!b.exists());
    db.close().await;
    source.resources().close().await;
}

#[tokio::test]
async fn single_resume_after_process_exit_reads_the_durable_native_checkpoint() {
    use super::super::resume_service::Mode;

    let scratch = Scratch::new();
    let mut child = FixtureChild(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "local_evaluation::selected::multi::tests::single_resume_process_fixture",
                "--exact",
                "--ignored",
            ])
            .env(CRASH_FIXTURE, &scratch.0)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    let trial = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Ok(id) = fs::read_to_string(scratch.0.join("ready")) {
                if crate::local_evaluation::storage::evaluation_id(&id) {
                    break id;
                }
            }
            assert!(child.0.try_wait().unwrap().is_none());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());

    let source = Arc::new(Generation2Store::open(&scratch.0).await.unwrap());
    let wire = Arc::new(Wire::default());
    let mut restarted = LocalEvaluation::in_product_data(&scratch.0);
    restarted.selected.wire = Some(wire.clone());
    let directory = scratch.0.join("local-evaluation").join(&trial);
    assert!(!directory.join("selected-result.json").exists());
    let reference = || serde_json::from_value(json!({"kind":"single","id":trial})).unwrap();
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["progress"]["normal"], 1, "{preview}");
    assert_eq!(preview["decision"]["kind"], "resume", "{preview}");
    assert!(wire.seen.lock().unwrap().is_empty());
    restarted
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            preview["decision"]["confirmationId"].as_str().unwrap(),
            Mode::Resume,
            true,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(25), restarted.selected.wait_idle())
        .await
        .unwrap();
    let complete = serde_json::to_value(restarted.selected_status().unwrap()).unwrap();
    assert_eq!(complete["state"], "completed", "{complete}");
    assert_eq!(complete["trialId"], trial);
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
    let result = read_with_python("scripts.evaluation.selected_result", &directory);
    assert_eq!(result["result"]["turns"][0]["outcome"], "spoken");
    assert_eq!(result["result"]["turns"][1]["outcome"], "silent");
    source.resources().close().await;
}

#[tokio::test]
async fn comparison_resume_supplements_a_parent_reference_without_sending() {
    use super::super::resume_service::Mode;
    let scratch = Scratch::new();
    let (source, single) = fixture().await;
    let wire = Arc::new(Wire::default());
    let mut original = service(&scratch, wire.clone());
    original.observe_comparison(Arc::new(ComparisonProbe {
        defer_parent_handoff: true,
        ..Default::default()
    }));
    let mut draft = selection(&single.profile_id);
    draft.repetitions = 1;
    draft.max_turns = 1;
    let preview = original
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let started = original
        .start_comparison(source.clone(), draft, &preview.confirmation, true)
        .await
        .unwrap();
    let stopped = finished(&original).await;
    assert_eq!(stopped.state, "storageFailed");
    let root = scratch.0.join("local-evaluation");
    let a = root.join(&started.trials[0].trial_id);
    let b = root.join(&started.trials[1].trial_id);
    let parent = root.join(&started.comparison_id);
    let saved = fs::read(a.join("comparison-handoff.json")).unwrap();
    let sends = wire.seen.lock().unwrap().len();
    assert!(!parent.join("trial-1-handoff.json").exists());
    assert!(!b.exists());
    drop(original);

    let restarted = service(&scratch, wire.clone());
    let reference =
        || serde_json::from_value(json!({"kind":"comparison","id":started.comparison_id})).unwrap();
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["slot"], "A1", "{preview}");
    assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
    restarted
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            preview["decision"]["confirmationId"].as_str().unwrap(),
            Mode::Publish,
            false,
        )
        .await
        .unwrap();
    let supplemented = finished(&restarted).await;
    assert_eq!(supplemented.state, "interrupted");
    assert_eq!(supplemented.trials[0].state, "completed");
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    assert!(!b.exists());
    assert_eq!(
        fs::read(parent.join("trial-1-handoff.json")).unwrap(),
        saved
    );
    assert_eq!(fs::read(a.join("comparison-handoff.json")).unwrap(), saved);
    let next = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(next["slot"], "B1", "{next}");
    assert_eq!(next["decision"]["kind"], "resume");
}

#[tokio::test]
async fn comparison_resume_rechecks_published_history_before_any_wire_call() {
    use super::super::resume_service::Mode;
    let scratch = Scratch::new();
    let (source, single) = fixture().await;
    let wire = Arc::new(Wire::default());
    let original = service(&scratch, wire.clone());
    let mut draft = selection(&single.profile_id);
    draft.repetitions = 1;
    let preview = original
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let started = original
        .start_comparison(source.clone(), draft, &preview.confirmation, true)
        .await
        .unwrap();
    stop_at_one(&original, 0).await;
    drop(original);
    let root = scratch.0.join("local-evaluation");
    let path = root.join(&started.trials[0].trial_id);
    let old = fs::read(path.join("public-events.jsonl")).unwrap();
    let reference =
        || serde_json::from_value(json!({"kind":"comparison","id":started.comparison_id})).unwrap();
    let restarted = service(&scratch, wire.clone());
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    let confirmation = preview["decision"]["confirmationId"].as_str().unwrap();

    let database = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(path.join("generation-2/mederium.db"))
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Persist),
    )
    .await
    .unwrap();
    assert_eq!(
        sqlx::query(
            "UPDATE simulation_events SET payload=json_set(payload,'$.text','changed fixture text')
         WHERE kind='UtterancePublished'",
        )
        .execute(&database)
        .await
        .unwrap()
        .rows_affected(),
        1
    );
    database.close().await;
    let sends = wire.seen.lock().unwrap().len();
    let accepted = restarted
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            confirmation,
            Mode::Resume,
            true,
        )
        .await;
    if accepted.is_ok() {
        finished(&restarted).await;
    }
    assert!(accepted.is_err());
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    assert_eq!(fs::read(path.join("public-events.jsonl")).unwrap(), old);
    assert!(!root.join(&started.trials[1].trial_id).exists());
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(
        preview["decision"]["reason"], "inconsistentEvidence",
        "{preview}"
    );
}

#[tokio::test]
async fn comparison_resume_reuses_published_delta_after_child_result_interruption() {
    use super::super::resume_service::Mode;
    let scratch = Scratch::new();
    let (source, single) = fixture().await;
    let wire = Arc::new(Wire::default());
    let initial = service(&scratch, wire.clone());
    let mut draft = selection(&single.profile_id);
    draft.repetitions = 1;
    let preview = initial
        .preview_comparison(&source, draft.clone())
        .await
        .unwrap();
    let started = initial
        .start_comparison(source.clone(), draft, &preview.confirmation, true)
        .await
        .unwrap();
    stop_at_one(&initial, 0).await;
    drop(initial);
    let root = scratch.0.join("local-evaluation");
    let path = root.join(&started.trials[0].trial_id);
    let original = fs::read(path.join("public-events.jsonl")).unwrap();
    let reference =
        || serde_json::from_value(json!({"kind":"comparison","id":started.comparison_id})).unwrap();

    let mut interrupted = service(&scratch, wire.clone());
    interrupted.observe_comparison(Arc::new(ComparisonProbe {
        defer_child_result: true,
        ..Default::default()
    }));
    let preview = interrupted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    interrupted
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            preview["decision"]["confirmationId"].as_str().unwrap(),
            Mode::Resume,
            true,
        )
        .await
        .unwrap();
    assert_eq!(finished(&interrupted).await.state, "storageFailed");
    let delta = path.join("public-events-g0002.jsonl");
    let saved = fs::read(&delta).unwrap();
    assert!(!path.join("selected-result-g0002.json").exists());
    let stage = path.join("selected-result-g0002.pending");
    fs::write(&stage, b"interrupted fixture stage").unwrap();
    let sends = wire.seen.lock().unwrap().len();
    drop(interrupted);

    let recovered = service(&scratch, wire.clone());
    let preview = recovered
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
    recovered
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            preview["decision"]["confirmationId"].as_str().unwrap(),
            Mode::Publish,
            false,
        )
        .await
        .unwrap();
    let restored = finished(&recovered).await;
    assert_eq!(restored.trials[0].state, "completed", "{}", json!(restored));
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    assert_eq!(fs::read(delta).unwrap(), saved);
    assert_eq!(fs::read(stage).unwrap(), b"interrupted fixture stage");
    assert_eq!(
        fs::read(path.join("public-events.jsonl")).unwrap(),
        original
    );
    assert!(!root.join(&started.trials[1].trial_id).exists());
    let bundle = read_with_python(
        "scripts.evaluation.comparison_result",
        &root.join(&started.comparison_id),
    );
    assert_eq!(
        bundle["public"][0]["report"]["result"]["segment"]["generation"],
        2
    );
    let next = recovered
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(next["slot"], "B1");
    assert_eq!(next["decision"]["kind"], "resume");
}

#[tokio::test]
async fn comparison_resume_rechecks_durable_child_completion_before_creating_handoff() {
    use super::super::resume_service::Mode;
    for expired in [false, true] {
        let scratch = Scratch::new();
        let (source, single) = fixture().await;
        let wire = Arc::new(Wire::default());
        let mut initial = service(&scratch, wire.clone());
        initial.observe_comparison(Arc::new(ComparisonProbe {
            defer_child_handoff: true,
            ..Default::default()
        }));
        let mut draft = selection(&single.profile_id);
        draft.repetitions = 1;
        draft.max_turns = 1;
        let preview = initial
            .preview_comparison(&source, draft.clone())
            .await
            .unwrap();
        let started = initial
            .start_comparison(source.clone(), draft, &preview.confirmation, true)
            .await
            .unwrap();
        let stopped = finished(&initial).await;
        assert_eq!(stopped.state, "storageFailed");
        let root = scratch.0.join("local-evaluation");
        let a = root.join(&started.trials[0].trial_id);
        let b = root.join(&started.trials[1].trial_id);
        let saved_result = fs::read(a.join("selected-result.json")).unwrap();
        assert!(!a.join("comparison-handoff.json").exists());
        assert!(!b.exists());
        let sends = wire.seen.lock().unwrap().len();
        drop(initial);

        let mut recovered = service(&scratch, wire.clone());
        if expired {
            let header = read(
                &root
                    .join(&started.comparison_id)
                    .join("comparison-started.json"),
            );
            let deadline = header["window"]["deadlineAtUtcMs"].as_i64().unwrap();
            recovered.observe_comparison(Arc::new(ComparisonProbe {
                review_at_utc_ms: Some(deadline + 1),
                ..Default::default()
            }));
        }

        let reference = || {
            serde_json::from_value(json!({"kind":"comparison","id":started.comparison_id})).unwrap()
        };
        let preview = recovered
            .preview_evaluation_resume(&source, reference())
            .await
            .unwrap();
        if expired {
            assert_eq!(preview["progress"]["normal"], 1, "{preview}");
            assert_eq!(
                preview["decision"]["reason"], "handoffUnconfirmed",
                "{preview}"
            );
            assert!(!a.join("comparison-handoff.json").exists());
        } else {
            assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
            recovered
                .confirm_evaluation_resume(
                    source,
                    reference(),
                    preview["decision"]["confirmationId"].as_str().unwrap(),
                    Mode::Publish,
                    false,
                )
                .await
                .unwrap();
            let restored = finished(&recovered).await;
            assert_eq!(restored.trials[0].state, "completed");
            assert!(a.join("comparison-handoff.json").exists());
        }
        assert!(!b.exists());
        assert_eq!(wire.seen.lock().unwrap().len(), sends);
        assert_eq!(
            fs::read(a.join("selected-result.json")).unwrap(),
            saved_result
        );
    }
}
