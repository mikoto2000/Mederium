use super::*;
use crate::{
    network_observation::{NativeNetworkSource, OsAddressResolver},
    resource_binding::PHASE3_SUMMARY_EXPERIMENT,
    resource_driver::{ResourceControl, ResourceDriver},
    resource_payload::PHASE3C_SUMMARY_CANDIDATE,
    transport::{TransportLimits, TransportResponse},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

static TRACE: OnceLock<PathBuf> = OnceLock::new();

fn emit(event: Value) {
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(TRACE.get().unwrap())
        .unwrap();
    writeln!(log, "{event}").unwrap();
    log.sync_data().unwrap();
}

pub(crate) fn record_response(draft: &NativeResourceDraft, response: &TransportResponse) {
    if TRACE.get().is_none() {
        return;
    }
    let Ok(request) = serde_json::from_slice::<Value>(draft.payload().generation_body()) else {
        return;
    };
    if request["reasoning"]["effort"] != "none" {
        return;
    }
    let payload: Value = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
    let system = request["input"][0]["content"].as_str().unwrap();
    use sha2::{Digest, Sha256};
    let input: Value = request["input"][1]["content"]
        .as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|frame| serde_json::from_str(frame["ownMemorySource"].as_str()?).ok())
        .unwrap_or(Value::Null);
    emit(json!({
        "event":"provider_response", "sizeGoal":input["sizeGoal"],
        "systemSha256":format!("{:x}", Sha256::digest(system)), "atUnixMs":SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64, "executionId":draft.generation_id(),
        "http":response.status, "status":payload["status"],
        "usage":payload["usage"], "incompleteDetails":payload["incomplete_details"],
        "requestBytes":draft.payload().generation_body().len(),
        "model":request["model"], "reasoning":request["reasoning"],
        "maxOutput":request["max_output_tokens"], "stream":request["stream"],
        "outputTypes":payload["output"].as_array().map(|items| items.iter().map(|item| item["type"].clone()).collect::<Vec<_>>()),
    }));
}

#[derive(Deserialize)]
struct Plan {
    root: PathBuf,
    agent: String,
    connection: String,
    model: String,
    profile: String,
    probe: bool,
    pressure: bool,
    #[serde(default)]
    candidate: bool,
    #[serde(default)]
    product_reasoning: bool,
    cycles: Vec<Vec<String>>,
}

#[derive(Clone)]
struct Time(Instant);
impl mederium_engine::Clock for Time {
    fn monotonic_millis(&self) -> u64 {
        self.0.elapsed().as_millis().try_into().unwrap()
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap())
    }
}
struct Random;
impl mederium_engine::RandomSource for Random {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("the experiment never advances an observation turn")
    }
}

async fn replay(store: &Generation2Store, agent: &str, turns: &[String]) {
    let mut tx = store.resources().pool.begin().await.unwrap();
    for turn in turns {
        sqlx::query("INSERT OR IGNORE INTO experienced_turns(agent_id,turn_id) VALUES(?,?)")
            .bind(agent)
            .bind(turn)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "isolated, explicitly authorized 707e benchmark"]
async fn phase3_native_memory() {
    use mederium_engine::Clock;
    let file = std::env::var_os("MEDERIUM_PHASE3_PLAN").expect("explicit experiment plan");
    let plan: Plan = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(plan.model, "DeepSeek-V4.1-Flash-1017");
    assert!(plan.root.join("phase3-isolated.marker").is_file());
    let trace = plan.root.join("native-events.jsonl");
    assert!(
        !trace.exists(),
        "prepare a fresh isolated database before running"
    );
    TRACE.set(trace).unwrap();
    assert!(!(plan.candidate && plan.product_reasoning));
    if !plan.product_reasoning {
        PHASE3_SUMMARY_EXPERIMENT
            .set((plan.connection.clone(), plan.model))
            .unwrap();
    }

    let store = Arc::new(Generation2Store::open(Path::new(&plan.root)).await.unwrap());
    let binding: (String, String) = sqlx::query_as(
        "SELECT json_extract(data,'$.name'),json_extract(data,'$.url') FROM connections WHERE id=?",
    )
    .bind(&plan.connection)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(binding.0, "707e");
    assert_eq!(
        binding.1.trim_end_matches('/'),
        "http://gx10-707e.local:8888"
    );
    if plan.candidate {
        PHASE3C_SUMMARY_CANDIDATE.set(()).unwrap();
    }

    let time = Time(Instant::now());
    let driver = ResourceDriver::new(store.clone(), time.clone(), Random)
        .await
        .unwrap();
    let mut settings = if plan.product_reasoning {
        use crate::resource_model::{ReasoningMode, ReasoningSupport, TokenModelSetting};
        let data: String = sqlx::query_scalar(
            "SELECT data FROM resource_token_model_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1",
        )
        .bind(&plan.profile)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        let mut setting: TokenModelSetting = serde_json::from_str(&data).unwrap();
        setting.reasoning.support = ReasoningSupport::ResponsesNone;
        setting.reasoning.summary = ReasoningMode::NonReasoning;
        setting.reasoning.decision = ReasoningMode::Default;
        setting.reasoning.utterance = ReasoningMode::Default;
        let revision = driver
            .save_token_model(&uuid::Uuid::new_v4().to_string(), setting.clone())
            .await
            .expect("save reasoning on the normal driver")
            .revision;
        setting.revision = revision;
        emit(json!({"event":"product_reasoning_saved","settingRevision":revision}));
        Some(setting)
    } else {
        None
    };
    if plan.probe {
        let review = driver
            .review_connection_probe(&plan.profile, 1_000_000, true)
            .await
            .expect("review probe");
        let review = &review.budget.review_id;
        driver
            .approve_connection_probe(&uuid::Uuid::new_v4().to_string(), review, true)
            .await
            .expect("approve probe");
        let result = driver.execute_approved_connection_probe(review, true).await;
        emit(json!({"event":"connection_probe","result":format!("{result:?}")}));
        result.expect("native connection probe");
    }
    driver
        .control(ResourceControl::Start, true)
        .await
        .expect("start observation controller");

    let now = || {
        Ok(ClockReading {
            utc_ms: time.accounting_utc_seconds()? * 1000,
            monotonic_ms: time.monotonic_millis(),
        })
    };
    let mut clock = store.resources().clock_session().await.unwrap();
    let gateway = ResourceGateway::new(
        &store,
        &OsAddressResolver,
        &NativeNetworkSource,
        &now,
        TransportLimits {
            connect: Duration::from_secs(10),
            body_idle: Duration::from_secs(30),
            total: Duration::from_secs(120),
            max_body: 1024 * 1024,
        },
    );
    gateway.refresh(&mut clock).await.unwrap();
    let signal = Arc::new(PermitSignal::new());
    signal.activate();
    let (_cancel, cancel) = watch::channel(false);

    for (index, turns) in plan.cycles.iter().enumerate() {
        let cycle = index + 1;
        replay(&store, &plan.agent, turns).await;
        let before = store
            .native_catalog()
            .memory_head(&plan.agent)
            .await
            .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let job = store
            .begin_legacy_memory_job_fixture(&id, &plan.agent, plan.pressure)
            .await
            .expect("plan native memory")
            .expect("the replay must reach the planner threshold");
        emit(json!({"event":"start","cycle":cycle,"job":job.id,
            "revision":before.revision,"covered":before.compacted_through,
            "sourceTurnCount":job.source_turn_count,"plannedThrough":job.compacted_through,
            "beforeChars":before.summary.chars().count(),
            "sourceChars":job.sources.iter().map(|source| source.text.chars().count()).sum::<usize>()}));
        let started = Instant::now();
        let outcome = run_resource_memory_jobs(
            &store,
            &gateway,
            &[job.id],
            signal.permit(),
            &signal.permit(),
            &mut clock,
            cancel.clone(),
        )
        .await;
        let elapsed = started.elapsed().as_secs_f64();
        let after = store
            .native_catalog()
            .memory_head(&plan.agent)
            .await
            .unwrap();
        let mut rebound = false;
        if matches!(outcome, Ok(ResourceMemoryBatchOutcome::Committed)) {
            let turn = store.prepare_turn(&uuid::Uuid::new_v4().to_string()).await;
            if let Ok(turn) = turn {
                let drafts = store.prepare_decision_drafts(&turn, signal.permit()).await;
                if let Ok(drafts) = drafts {
                    rebound = drafts
                        .iter()
                        .filter(|draft| draft.agent_id() == plan.agent)
                        .any(|draft| {
                            let body: Value =
                                serde_json::from_slice(draft.payload().generation_body()).unwrap();
                            fn contains(value: &Value, summary: &str) -> bool {
                                match value {
                                    Value::String(text) => {
                                        text.contains(summary)
                                            || serde_json::to_string(summary).is_ok_and(|quoted| {
                                                text.contains(quoted.trim_matches('"'))
                                            })
                                    }
                                    Value::Array(items) => {
                                        items.iter().any(|item| contains(item, summary))
                                    }
                                    Value::Object(items) => {
                                        items.values().any(|item| contains(item, summary))
                                    }
                                    _ => false,
                                }
                            }
                            !after.summary.is_empty()
                                && body["reasoning"].is_null()
                                && contains(&body, &after.summary)
                        });
                }
            }
            fs::write(
                plan.root.join(format!("summary-{cycle:02}.md")),
                &after.summary,
            )
            .unwrap();
        }
        emit(
            json!({"event":"finish","cycle":cycle,"seconds":elapsed,"outcome":format!("{outcome:?}"),
            "revision":after.revision,"covered":after.compacted_through,
            "afterChars":after.summary.chars().count(),"nextDecisionBound":rebound,
            "preservedOnFailure": before.revision==after.revision && before.summary==after.summary && before.compacted_through==after.compacted_through}),
        );
        assert!(
            matches!(outcome, Ok(ResourceMemoryBatchOutcome::Committed)),
            "{outcome:?}"
        );
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(after.compacted_through, job.compacted_through);
        assert!(
            rebound,
            "cycle {cycle}: the next decision must use the committed summary"
        );
    }
    driver.control(ResourceControl::Stop, true).await.unwrap();
    if let Some(ref mut setting) = settings {
        use crate::{
            resource_binding::bind_payload, resource_model::ReasoningMode,
            resource_payload::FrozenResourcePayload,
        };
        setting.reasoning.summary = ReasoningMode::Default;
        driver
            .save_token_model(&uuid::Uuid::new_v4().to_string(), setting.clone())
            .await
            .expect("return the isolated profile to default");
        let model = store.load_token_model(&plan.profile).await.unwrap();
        let draft = || {
            FrozenResourcePayload::for_summary(&model.profile().model_id, 128, "isolation check")
                .unwrap()
        };
        let bound = bind_payload(&model, draft()).unwrap();
        assert_eq!(bound.generation_body(), draft().generation_body());
        emit(json!({"event":"product_reasoning_reset","legacySummaryBytesMatch":true}));
    }
}
