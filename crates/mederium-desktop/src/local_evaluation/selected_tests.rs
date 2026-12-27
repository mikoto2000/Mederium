use super::*;
use crate::{
    catalog::PlaceDto,
    generation2::DefinitionTarget,
    local_evaluation::LocalEvaluation,
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU8},
};

const URL: &str = "http://192.168.55.44:18743/v1";

pub(crate) async fn fixture() -> (Arc<Generation2Store>, Selection) {
    fixture_for(URL, "192.168.55.44:18743", PlaintextConsent::BodyOnly).await
}

pub(crate) fn long_soul() -> String {
    let suffix = "😀e\u{301}\r\n\r\\  ";
    let remain = 37_142 - suffix.len();
    format!(
        "{}{}{suffix}",
        "あ".repeat(remain / 3),
        "x".repeat(remain % 3)
    )
}

pub(crate) async fn long_fixture() -> (Arc<Generation2Store>, Selection) {
    let (source, selected) = fixture_on(
        Generation2Store::memory().await.unwrap(),
        URL,
        "192.168.55.44:18743",
        PlaintextConsent::BodyOnly,
        131_072,
    )
    .await;
    let catalog = source.catalog().await.unwrap();
    let body = long_soul();
    let resident = catalog
        .agents
        .iter()
        .find(|agent| agent.id == selected.resident_id)
        .unwrap();
    source
        .correct_definition(
            DefinitionTarget::Soul,
            &resident.id,
            resident.revision,
            &body,
        )
        .await
        .unwrap();
    let world = catalog.world.unwrap();
    source
        .correct_definition(
            DefinitionTarget::World,
            &world.id,
            world.revision,
            &"w".repeat(49_000),
        )
        .await
        .unwrap();
    source
        .save_place(PlaceDto {
            markdown: "p".repeat(49_000),
            ..catalog.place.unwrap()
        })
        .await
        .unwrap();
    assert_eq!(
        source
            .catalog()
            .await
            .unwrap()
            .agents
            .iter()
            .find(|agent| agent.id == selected.resident_id)
            .unwrap()
            .markdown
            .as_bytes(),
        body.as_bytes(),
    );
    (source, selected)
}

async fn fixture_for(
    url: &str,
    address: &str,
    plaintext: PlaintextConsent,
) -> (Arc<Generation2Store>, Selection) {
    fixture_on(
        Generation2Store::memory().await.unwrap(),
        url,
        address,
        plaintext,
        4096,
    )
    .await
}

pub(crate) async fn fixture_on_disk(
    source: Generation2Store,
    context_limit: u32,
) -> (Arc<Generation2Store>, Selection) {
    fixture_on(
        source,
        URL,
        "192.168.55.44:18743",
        PlaintextConsent::BodyOnly,
        context_limit,
    )
    .await
}

async fn fixture_on(
    source: Generation2Store,
    url: &str,
    address: &str,
    plaintext: PlaintextConsent,
    context_limit: u32,
) -> (Arc<Generation2Store>, Selection) {
    let (store, _) =
        crate::resource_binding::tests::fixture_with_context(source, url, context_limit).await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let agent = &catalog.agents[0];
    let model = &catalog.profiles[0];
    let place = Uuid::new_v4().to_string();
    store
        .save_place(PlaceDto {
            id: place.clone(),
            world_id: world.id.clone(),
            name: "合成の場".into(),
            markdown: "PLACE-A".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let other = crate::catalog::AgentDto {
        id: Uuid::new_v4().to_string(),
        world_id: world.id.clone(),
        name: "Other synthetic".into(),
        markdown: "OTHER_PRIVATE_SOUL".into(),
        revision: 0,
        model_profile_id: None,
        icon_data_url: None,
    };
    store.save_agent(other).await.unwrap();
    store
        .native_catalog()
        .set_inference_mode(&Uuid::new_v4().to_string(), 0, InferenceMode::Native)
        .await
        .unwrap();
    let route = RouteSnapshot::new(
        url,
        &[address.parse().unwrap()],
        "selected-fixture",
        Some(1),
    )
    .unwrap();
    let consents = RouteConsentService::new();
    let review = consents
        .review(store.native_catalog(), &model.connection_id, 1, &route, 0)
        .await
        .unwrap();
    consents
        .approve_generation2(
            &store,
            &Uuid::new_v4().to_string(),
            &review.review_id,
            plaintext,
            &route,
            1,
        )
        .await
        .unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    // A synthetic prior observation row must not be read as a Fresh experience.
    let earlier = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                  VALUES (?,1,'{}','[]','silent')",
    )
    .bind(&earlier)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
                  VALUES (?,?,'Self','OwnDecision','{\"text\":\"OBSERVATION_PRIVATE_MEMORY\"}')",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(earlier)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    // Keep the configured period short for bounded in-process testing.
    store
        .save_world(crate::catalog::WorldDto {
            interval_seconds: 1,
            ..world.clone()
        })
        .await
        .unwrap();
    (
        Arc::new(store),
        Selection {
            world_id: world.id,
            place_id: place,
            resident_id: agent.id.clone(),
            profile_id: model.id.clone(),
            max_turns: 2,
        },
    )
}

#[derive(Default)]
pub(crate) struct Wire {
    pub(crate) seen: Mutex<Vec<Value>>,
    pub(crate) unknown: AtomicBool,
    invalid_stamina: AtomicU8,
    invalid_traits: AtomicU8,
    invalid_decisions: AtomicU8,
    pub(crate) invalid_utterances: AtomicU8,
    omit_usage: AtomicBool,
    overrun: AtomicBool,
    endpoints: Mutex<Vec<ModelEndpoint>>,
    pause: Option<SendPause>,
    delay: Duration,
}

#[derive(Default)]
struct SendPause {
    used: AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

fn fail_next(remaining: &AtomicU8) -> bool {
    remaining
        .try_update(Ordering::AcqRel, Ordering::Acquire, |left| {
            left.checked_sub(1)
        })
        .is_ok()
}

impl RawWire for Wire {
    fn before_send(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if let Some(pause) = self
                .pause
                .as_ref()
                .filter(|pause| !pause.used.swap(true, Ordering::AcqRel))
            {
                pause.entered.notify_one();
                pause.release.notified().await;
            }
        })
    }

    fn response_delay(&self) -> Duration {
        self.delay
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let request: Value = serde_json::from_slice(body).unwrap();
        let messages = match endpoint {
            ModelEndpoint::ChatCompletions => &request["messages"],
            ModelEndpoint::Responses => &request["input"],
            _ => panic!("unexpected endpoint: {endpoint:?}"),
        };
        let input: Value = serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
        let prompt = messages[0]["content"].as_str().unwrap();
        self.endpoints.lock().unwrap().push(endpoint);
        self.seen.lock().unwrap().push(input.clone());
        if self.unknown.load(Ordering::Acquire) {
            return Err(TransportFailure::Connect);
        }
        let text = if prompt == crate::memory_trait_contract::SYSTEM {
            if fail_next(&self.invalid_traits) {
                "{}"
            } else {
                r#"{"shortTermMemory":{"level":1,"basis":"supported"},"longTermMemory":{"level":1,"basis":"supported"}}"#
            }
        } else if input["name"].is_null() {
            if fail_next(&self.invalid_stamina) {
                "{}"
            } else {
                r#"{"staminaLevel":3,"reason":"合成応答"}"#
            }
        } else if input["ownDecision"].is_object() {
            if fail_next(&self.invalid_utterances) {
                ""
            } else {
                "合成発話"
            }
        } else if fail_next(&self.invalid_decisions) {
            "{}"
        } else if !input["experiences"].to_string().contains("合成発話") {
            r#"{"wantsToSpeak":true,"speakingDesire":90,"reason":"庭にいる","currentActivity":"花を見る","activityKind":"NORMAL"}"#
        } else {
            r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"花を見た","currentActivity":"石を見る","activityKind":"NORMAL"}"#
        };
        let input_tokens = if self.overrun.load(Ordering::Acquire) {
            4094
        } else {
            9
        };
        let mut response = if endpoint == ModelEndpoint::Responses {
            json!({
                "status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                    "content":[{"type":"output_text","text":text}]}],
                "usage":{"input_tokens":input_tokens,"output_tokens":3,"total_tokens":input_tokens + 3}
            })
        } else {
            json!({
                "choices":[{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],
                "usage":{"prompt_tokens":input_tokens,"completion_tokens":3,"total_tokens":input_tokens + 3}
            })
        };
        if self.omit_usage.load(Ordering::Acquire) {
            response.as_object_mut().unwrap().remove("usage");
        }
        Ok((200, serde_json::to_vec(&response).unwrap()))
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("selected-{}", Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

async fn terminal_run(service: &LocalEvaluation) -> SelectedRun {
    tokio::time::timeout(Duration::from_secs(25), async {
        loop {
            let status = service.selected_status().unwrap();
            if !matches!(status.state, "running" | "stopping") {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .unwrap()
}

fn payload(view: &SelectedRun) -> Value {
    serde_json::from_slice(&std::fs::read(view.result_path.as_ref().unwrap()).unwrap()).unwrap()
}

#[tokio::test]
async fn selected_fresh_reconfirms_and_projects_two_distinct_trials() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let wire = Arc::new(Wire::default());
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let first_preview = service.preview_selected(&source, &selection).await.unwrap();
    assert!(
        first_preview.problem.is_none(),
        "{:?}",
        first_preview.problem
    );
    assert!(!service.root.exists());
    assert!(matches!(
        service
            .start_selected(
                source.clone(),
                selection.clone(),
                &first_preview.confirmation,
                false
            )
            .await,
        Err(error) if error == "EvaluationCostConfirmationRequired"
    ));
    let _ = service
        .start_selected(
            source.clone(),
            selection.clone(),
            &first_preview.confirmation,
            true,
        )
        .await
        .unwrap();
    assert!(matches!(service.start(), Err("EvaluationAlreadyRunning")));
    let first_run = terminal_run(&service).await;
    let first = payload(&first_run);
    assert_eq!(first_run.state, "completed", "{first}");
    assert_eq!(first["result"]["turns"][0]["outcome"], "spoken");
    assert_eq!(first["result"]["turns"][1]["outcome"], "silent");
    let record = TrialStorage::read_document(
        Path::new(&first_run.directory),
        "initial-deadline.json",
        4096,
    )
    .unwrap();
    assert_eq!(record["scopeId"], first_run.trial_id);
    let started = TrialStorage::read_document(
        Path::new(&first_run.directory),
        "selected-started.json",
        128 * 1024,
    )
    .unwrap();
    assert_eq!(record["startedSha256"], value_digest(&started).unwrap());
    let timing = &record["window"];
    assert_eq!(
        timing["deadlineAtUtcMs"].as_i64().unwrap() - timing["startedAtUtcMs"].as_i64().unwrap(),
        started["plan"]["deadlineSeconds"].as_i64().unwrap() * 1000,
    );
    let first_wire = std::mem::take(&mut *wire.seen.lock().unwrap());

    let catalog = source.catalog().await.unwrap();
    source
        .correct_definition(
            DefinitionTarget::World,
            &selection.world_id,
            catalog.world.as_ref().unwrap().revision,
            "WORLD-B",
        )
        .await
        .unwrap();
    source
        .save_place(PlaceDto {
            markdown: "PLACE-B".into(),
            ..catalog.place.unwrap()
        })
        .await
        .unwrap();
    source
        .correct_definition(
            DefinitionTarget::Soul,
            &selection.resident_id,
            catalog
                .agents
                .iter()
                .find(|a| a.id == selection.resident_id)
                .unwrap()
                .revision,
            "SOUL-B",
        )
        .await
        .unwrap();
    assert!(matches!(
        service
            .start_selected(
                source.clone(),
                selection.clone(),
                &first_preview.confirmation,
                true
            )
            .await,
        Err(error) if error == "EvaluationConfirmationChanged"
    ));
    assert!(wire.seen.lock().unwrap().is_empty());
    let mut model = source
        .catalog()
        .await
        .unwrap()
        .profiles
        .into_iter()
        .find(|model| model.id == selection.profile_id)
        .unwrap();
    model.count_towards_world_budget = false;
    source.save_profile(model).await.unwrap();
    source
        .save_token_model(
            &Uuid::new_v4().to_string(),
            crate::resource_model::TokenModelSetting {
                profile_id: selection.profile_id.clone(),
                profile_revision: 2,
                connection_revision: 1,
                revision: 1,
                model_name: "synthetic Responses".into(),
                adapter: "OpenAIResponses".into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: "isolated fixture".into(),
                reasoning: Default::default(),
            },
        )
        .await
        .unwrap();
    let next = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source.clone(), selection.clone(), &next.confirmation, true)
        .await
        .unwrap();
    let second_run = terminal_run(&service).await;
    let second = payload(&second_run);
    assert_eq!(second_run.state, "completed", "{second}");
    assert_ne!(first_run.trial_id, second_run.trial_id);
    assert_ne!(first["planSha256"], second["planSha256"]);
    let second_wire = std::mem::take(&mut *wire.seen.lock().unwrap());
    assert_eq!(
        &*wire.endpoints.lock().unwrap(),
        &[
            vec![ModelEndpoint::ChatCompletions; 5],
            vec![ModelEndpoint::Responses; 5]
        ]
        .concat()
    );

    for (frames, world, place, soul) in [
        (
            first_wire,
            "WORLD must not enter stamina",
            "PLACE-A",
            "own SOUL",
        ),
        (second_wire, "WORLD-B", "PLACE-B", "SOUL-B"),
    ] {
        assert_eq!(frames.len(), 5, "{frames:?}");
        assert_eq!(frames[0], json!({"soul": soul}));
        assert_eq!(frames[1], json!({"soul": soul}));
        assert_eq!(frames[2]["world"], world);
        assert_eq!(frames[2]["place"], place);
        assert_eq!(frames[2]["soul"], soul);
        let first_experience = frames[2]["experiences"].as_array().unwrap();
        assert_eq!(first_experience.len(), 1, "{first_experience:?}");
        assert!(first_experience[0]["text"]
            .as_str()
            .unwrap()
            .contains("が場に加わった"));
        assert!(frames[4]["experiences"].to_string().contains("合成発話"));
        let serial = json!(frames).to_string();
        assert!(
            !serial.contains("OTHER_PRIVATE_SOUL")
                && !serial.contains("OBSERVATION_PRIVATE_MEMORY")
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM simulation_turns")
            .fetch_one(&source.resources().pool)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
            .fetch_one(&source.resources().pool)
            .await
            .unwrap(),
        0
    );

    if let Some(path) = std::env::var_os("MEDERIUM_SELECTED_FIXTURE_EXPORT") {
        for view in [first_run, second_run] {
            let result = PathBuf::from(view.result_path.unwrap());
            let out = PathBuf::from(&path).join(&view.trial_id);
            std::fs::create_dir(&out).unwrap();
            for name in ["selected-started.json", "selected-result.json"] {
                std::fs::copy(result.parent().unwrap().join(name), out.join(name)).unwrap();
            }
        }
    }
}

#[tokio::test]
async fn selected_unknown_keeps_claim_without_retry() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let wire = Arc::new(Wire::default());
    wire.unknown.store(true, Ordering::Release);
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source.clone(), selection, &preview.confirmation, true)
        .await
        .unwrap();
    let run = terminal_run(&service).await;
    let result = payload(&run);
    assert_eq!(result["result"]["usage"]["unknown"], 1, "{result}");
    assert_eq!(result["result"]["usage"]["knownTokens"], 0);
    assert_eq!(result["result"]["completion"]["missing"], 2);
    assert_ne!(run.state, "completed");
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
    drop(service);
    let restarted = LocalEvaluation::in_product_data(&scratch.0);
    let preview = restarted
        .preview_evaluation_resume(
            &source,
            serde_json::from_value(json!({
                "kind":"single","id":run.trial_id,
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "blocked");
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
    assert_eq!(payload(&run), result);
}

#[tokio::test]
async fn selected_retries_the_failed_decision_using_the_same_material() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let wire = Arc::new(Wire::default());
    wire.invalid_decisions.store(1, Ordering::Release);
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    let run = terminal_run(&service).await;
    assert_eq!(run.state, "completed");
    let result = payload(&run);
    assert_eq!(result["result"]["completion"]["normal"], 2, "{result}");
    assert_eq!(result["result"]["usage"]["unknown"], 0, "{result}");
    let seen = wire.seen.lock().unwrap();
    assert_eq!(seen[2], seen[3]);
    assert_eq!(
        seen.iter()
            .filter(|input| input["name"].is_string())
            .count(),
        4,
        "{seen:?}"
    );
}

#[tokio::test]
async fn selected_turn_retry_restores_the_same_utterance_or_exhausts_three_slots() {
    for failures in [2, 3, 4] {
        let scratch = Scratch::new();
        let (source, mut selection) = fixture().await;
        selection.max_turns = 1;
        let wire = Arc::new(Wire::default());
        wire.invalid_utterances.store(failures, Ordering::Release);
        let mut service = LocalEvaluation::in_product_data(&scratch.0);
        service.selected.wire = Some(wire.clone());
        service.selected.fixture_ports = true;
        let preview = service.preview_selected(&source, &selection).await.unwrap();
        service
            .start_selected(source, selection, &preview.confirmation, true)
            .await
            .unwrap();
        let view = terminal_run(&service).await;
        let result = payload(&view);
        let accepted = failures < 4;
        assert_eq!(view.state, if accepted { "completed" } else { "anomaly" });
        assert_eq!(result["result"]["completion"]["normal"], u8::from(accepted));
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(Path::new(&view.directory).join("generation-2/mederium.db"))
                .read_only(true),
        )
        .await
        .unwrap();
        let attempts = sqlx::query_as::<_, (String, String, String, i64)>(
            "SELECT execution_id,root_execution_id,previous_execution_id,wait_ms
             FROM selected_evaluation_retries ORDER BY ordinal",
        )
        .fetch_all(&db)
        .await;
        db.close().await;
        let attempts = attempts.unwrap();
        assert_eq!(attempts.len(), usize::from(failures.min(3)));
        let mut previous = &attempts[0].1;
        let root = previous;
        for ((id, recorded_root, prior, wait), planned) in
            attempts.iter().zip([10000, 30000, 60000])
        {
            assert_eq!(recorded_root, root);
            assert_eq!(prior, previous);
            assert_eq!(*wait, planned);
            assert_ne!(id, root);
            previous = id;
        }
        let seen = wire.seen.lock().unwrap();
        assert!(seen[3..].iter().all(|request| request == &seen[3]));
        assert_eq!(seen.len(), 4 + attempts.len());
    }
}

#[tokio::test]
async fn selected_stop_before_first_dispatch_preserves_the_trial() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let wire = Arc::new(Wire::default());
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    assert_eq!(service.stop_selected().unwrap().state, "stopping");
    let run = terminal_run(&service).await;
    assert_eq!(run.state, "stopped");
    let result = payload(&run);
    assert_eq!(
        result["result"]["completion"],
        json!({"state":"stopped","normal":0,"missing":2})
    );
    assert!(wire.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn selected_metered_or_unverified_route_refuses_before_storage_or_wire() {
    let scratch = Scratch::new();
    let (source, selection) = fixture_for(
        "https://8.8.8.8:18743/v1",
        "8.8.8.8:18743",
        PlaintextConsent::Denied,
    )
    .await;
    let wire = Arc::new(Wire::default());
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    assert_eq!(preview.problem, Some("EvaluationPriceEvidenceRequired"));
    assert!(preview.plan["costCeiling"]["amountMicros"].is_null());
    assert!(matches!(
        service
            .start_selected(source, selection, &preview.confirmation, true)
            .await,
        Err(error) if error == "EvaluationPriceEvidenceRequired"
    ));
    assert!(!service.root.exists());
    assert!(wire.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn selected_stops_before_next_send_after_reported_overrun() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let wire = Arc::new(Wire::default());
    wire.overrun.store(true, Ordering::Release);
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    let run = terminal_run(&service).await;
    let result = payload(&run);
    assert_eq!(run.state, "budget", "{result}");
    assert_eq!(result["result"]["usage"]["knownTokens"], 4097);
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn selected_preview_binds_a_finite_deadline_for_a_hundred_turns() {
    let scratch = Scratch::new();
    let (source, mut selection) = fixture().await;
    selection.max_turns = 100;
    let service = LocalEvaluation::in_product_data(&scratch.0);
    let mut world = source.catalog().await.unwrap().world.unwrap();
    world.interval_seconds = 180;
    source.save_world(world).await.unwrap();
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let seconds = preview.plan["deadlineSeconds"]
        .as_u64()
        .expect("visible deadline");
    assert!(seconds > 99 * 180);
    let generation_timeout = preview.plan["model"]["generationTimeoutSeconds"]
        .as_u64()
        .unwrap();
    assert_eq!(
        seconds,
        100 * 180 + 1632 * generation_timeout + 100 * 408 + 120
    );
    assert_eq!(preview.plan["requestLimit"], 1632);
    let mut world = source.catalog().await.unwrap().world.unwrap();
    world.interval_seconds = 90;
    source.save_world(world).await.unwrap();
    let shorter = service.preview_selected(&source, &selection).await.unwrap();
    assert!(shorter.plan["deadlineSeconds"].as_u64().unwrap() < seconds);
    assert_ne!(shorter.confirmation, preview.confirmation);
}

#[tokio::test]
async fn selected_stop_at_the_wire_boundary_distinguishes_unsent_from_unknown() {
    for event in [
        "stop",
        "stopAfterSend",
        "suspend",
        "resume",
        "close",
        "deadline",
    ] {
        let started = event == "stopAfterSend";
        let scratch = Scratch::new();
        let (source, selection) = fixture().await;
        let wire = Arc::new(Wire {
            pause: (!started).then(SendPause::default),
            delay: if started {
                Duration::from_secs(10)
            } else {
                Duration::ZERO
            },
            ..Wire::default()
        });
        let mut service = LocalEvaluation::in_product_data(&scratch.0);
        service.selected.wire = Some(wire.clone());
        if event == "deadline" {
            service.selected.duration_override = Some(Duration::from_secs(4));
        }
        let preview = service.preview_selected(&source, &selection).await.unwrap();
        service
            .start_selected(
                source.clone(),
                selection.clone(),
                &preview.confirmation,
                true,
            )
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(8), async {
            if let Some(pause) = &wire.pause {
                pause.entered.notified().await;
            } else {
                while wire.seen.lock().unwrap().is_empty() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
        })
        .await
        .unwrap();
        let expected = match event {
            "stop" | "stopAfterSend" => {
                assert_eq!(service.stop_selected().unwrap().state, "stopping");
                "stopped"
            }
            "suspend" => {
                service.notify_selected_power(true);
                "interrupted"
            }
            "resume" => {
                service.notify_selected_power(true);
                service.notify_selected_power(false);
                "interrupted"
            }
            "close" => {
                service.shutdown_selected();
                "interrupted"
            }
            "deadline" => "budget",
            _ => unreachable!(),
        };
        if event != "deadline" {
            if let Some(pause) = &wire.pause {
                pause.release.notify_one();
            }
        }
        tokio::time::timeout(Duration::from_secs(6), service.wait_selected_idle())
            .await
            .unwrap();
        let run = terminal_run(&service).await;
        assert_eq!(run.state, expected, "{event}");
        let result = payload(&run);
        assert_eq!(
            result["result"]["usage"]["unknown"],
            u8::from(started),
            "{result}"
        );
        assert_eq!(wire.seen.lock().unwrap().len(), usize::from(started));
        let trial = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(Path::new(&run.directory).join("generation-2/mederium.db"))
                .read_only(true),
        )
        .await
        .unwrap();
        let facts: Vec<String> =
            sqlx::query_scalar("SELECT evidence FROM resource_transport_failures")
                .fetch_all(&trial)
                .await
                .unwrap();
        assert_eq!(
            facts,
            [if started { "Unknown" } else { "NotDispatched" }],
            "{event}"
        );
        let intake = sqlx::query_as::<_, (String, String)>(
            "SELECT i.purpose, e.purpose FROM selected_evaluation_intake i
             JOIN resource_executions e ON e.id=i.execution_id",
        )
        .fetch_all(&trial)
        .await;
        let window = sqlx::query_as::<_, (String, i64)>(
            "SELECT trial_id,deadline_at_utc_ms FROM selected_evaluation_initial_window",
        )
        .fetch_one(&trial)
        .await;
        trial.close().await;
        assert_eq!(
            window.unwrap(),
            (
                run.trial_id.clone(),
                result["window"]["deadlineAtUtcMs"].as_i64().unwrap()
            )
        );
        assert_eq!(
            intake.unwrap(),
            [("Stamina".into(), "Stamina".into())],
            "{event}"
        );
        assert_eq!(result["result"]["usage"]["requests"], 1, "{event}");

        if matches!(event, "close" | "suspend") {
            assert!(matches!(
                service
                    .start_selected(source, selection, &preview.confirmation, true)
                    .await,
                Err(error) if error == "EvaluationUnavailable"
            ));
        }
    }
}

#[tokio::test]
async fn selected_trial_stops_before_another_send_if_usage_was_only_estimated() {
    let scratch = Scratch::new();
    let (source, selection) = fixture().await;
    let wire = Arc::new(Wire::default());
    wire.omit_usage.store(true, Ordering::Release);
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let plan = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source, selection, &plan.confirmation, true)
        .await
        .unwrap();
    let view = terminal_run(&service).await;
    assert_eq!(view.state, "interrupted");
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
    assert_eq!(view.turns.len(), 0);
    let result = payload(&view);
    assert_eq!(result["result"]["usage"]["unknown"], 1);
    assert_eq!(result["result"]["usage"]["knownTokens"], 0);
}

#[tokio::test]
async fn selected_retries_both_preparation_stages_without_replaying_a_completed_stage() {
    let scratch = Scratch::new();
    let (source, mut selection) = fixture().await;
    selection.max_turns = 1;
    let wire = Arc::new(Wire::default());
    wire.invalid_stamina.store(3, Ordering::Release);
    wire.invalid_traits.store(3, Ordering::Release);
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    service.selected.fixture_ports = true;
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    let view = terminal_run(&service).await;
    assert_eq!(view.state, "completed");
    assert_eq!(view.turns.len(), 1);
    let result = payload(&view);
    assert_eq!(result["result"]["usage"]["requests"], 10);
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(Path::new(&view.directory).join("generation-2/mederium.db"))
            .read_only(true),
    )
    .await
    .unwrap();
    let facts = sqlx::query_as::<_, (i64, i64, i64, i64)>(
        "SELECT (SELECT count(*) FROM stamina_attempts),
                (SELECT count(*) FROM resident_assessments),
                (SELECT count(*) FROM resource_executions WHERE purpose='MemoryTraits'),
                (SELECT count(*) FROM resident_memory_traits WHERE origin='Assessed')",
    )
    .fetch_one(&db)
    .await;
    db.close().await;
    assert_eq!(facts.unwrap(), (4, 1, 4, 1));
    let seen = wire.seen.lock().unwrap();
    assert_eq!(seen.len(), 10);
    assert_eq!(seen[..8], vec![json!({"soul": "own SOUL"}); 8]);
}

struct TimeoutBeforeSendWire {
    wire: Wire,
    remaining: AtomicU8,
    entered: tokio::sync::Notify,
}
impl TimeoutBeforeSendWire {
    fn new(attempts: u8) -> Self {
        Self {
            wire: Wire::default(),
            remaining: AtomicU8::new(attempts),
            entered: tokio::sync::Notify::new(),
        }
    }
}
impl RawWire for TimeoutBeforeSendWire {
    fn before_send(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if fail_next(&self.remaining) {
                self.entered.notify_one();
                std::future::pending::<()>().await;
            }
        })
    }
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        self.wire.respond(endpoint, body)
    }
}

#[tokio::test]
async fn selected_retries_only_after_the_wire_proves_it_did_not_start() {
    let scratch = Scratch::new();
    let (source, mut selection) = fixture().await;
    selection.max_turns = 1;
    let wire = Arc::new(TimeoutBeforeSendWire::new(1));
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    service.selected.fixture_ports = true;
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let seconds = preview.plan["model"]["generationTimeoutSeconds"]
        .as_u64()
        .unwrap();
    service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), wire.entered.notified())
        .await
        .unwrap();
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(seconds + 1)).await;
    tokio::time::resume();

    let view = terminal_run(&service).await;
    let result = payload(&view);
    assert_eq!(view.state, "completed", "{result}");
    assert_eq!(result["result"]["usage"]["unknown"], 0);
    assert_eq!(result["result"]["usage"]["requests"], 5);
    assert_eq!(wire.wire.seen.lock().unwrap().len(), 4);
    let chain = &result["result"]["retryEvidence"]["chains"][0];
    assert_eq!(chain["attempts"][0]["terminal"], "retryableUnsent");
    assert_eq!(chain["attempts"][0]["usage"], "unsent");
    assert_eq!(chain["attempts"][1]["terminal"], "valid");
    let output =
        multi::tests::python(&["-m", "scripts.evaluation.selected_result", &view.directory]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[tokio::test]
async fn selected_rechecks_the_origin_after_claim_and_before_the_first_wire_poll() {
    for setting in ["definition", "connection"] {
        let scratch = Scratch::new();
        let (source, mut selection) = fixture().await;
        selection.max_turns = 1;
        let wire = Arc::new(Wire {
            pause: Some(SendPause::default()),
            ..Wire::default()
        });
        let mut service = LocalEvaluation::in_product_data(&scratch.0);
        service.selected.wire = Some(wire.clone());
        service.selected.fixture_ports = true;
        let plan = service.preview_selected(&source, &selection).await.unwrap();
        service
            .start_selected(source.clone(), selection, &plan.confirmation, true)
            .await
            .unwrap();
        let pause = wire.pause.as_ref().unwrap();
        tokio::time::timeout(Duration::from_secs(5), pause.entered.notified())
            .await
            .unwrap();

        let catalog = source.catalog().await.unwrap();
        let updated = if setting == "definition" {
            let mut world = catalog.world.unwrap();
            world.markdown.push_str(" synthetic revision");
            source.save_world(world).await
        } else {
            let connection = &catalog.connections[0];
            let current = plan.plan["model"]["generationTimeoutSeconds"]
                .as_u64()
                .unwrap() as u16;
            source
                .resources()
                .set_generation_timeout(&connection.id, connection.revision, current, 180)
                .await
        };
        pause.release.notify_one();
        let run = terminal_run(&service).await;
        updated.unwrap();
        assert!(wire.seen.lock().unwrap().is_empty(), "{setting}");
        let result = payload(&run);
        assert_eq!(result["result"]["usage"]["requests"], 1);
        assert_eq!(result["result"]["usage"]["unknown"], 0);
        assert_eq!(result["result"]["usage"]["settled"], true);
        let attempts = &result["result"]["retryEvidence"]["chains"][0]["attempts"];
        assert_eq!(attempts.as_array().unwrap().len(), 1);
        assert_eq!(attempts[0]["terminal"], "unsent");
        assert!(run.turns.is_empty());
    }
}

#[tokio::test]
async fn selected_reports_verified_unsent_retry_exhaustion() {
    let scratch = Scratch::new();
    let (source, mut selection) = fixture().await;
    selection.max_turns = 1;
    let wire = Arc::new(TimeoutBeforeSendWire::new(4));
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    service.selected.fixture_ports = true;
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let seconds = preview.plan["model"]["generationTimeoutSeconds"]
        .as_u64()
        .unwrap();
    service
        .start_selected(source, selection, &preview.confirmation, true)
        .await
        .unwrap();
    for _ in 0..4 {
        tokio::time::timeout(Duration::from_secs(8), wire.entered.notified())
            .await
            .unwrap();
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(seconds + 1)).await;
        tokio::time::resume();
    }
    let run = terminal_run(&service).await;
    let report = payload(&run);
    assert!(matches!(run.state, "interrupted" | "anomaly"));
    assert_eq!(run.stop_reason, Some("retryExhausted"));
    assert_eq!(report["result"]["stopReason"], "retryExhausted");
    assert_eq!(report["result"]["usage"]["requests"], 4);
    assert_eq!(report["result"]["usage"]["settled"], true);
    assert_eq!(report["result"]["usage"]["unknown"], 0);
    assert!(wire.wire.seen.lock().unwrap().is_empty());
    let attempts = report["result"]["retryEvidence"]["chains"][0]["attempts"]
        .as_array()
        .unwrap();
    assert_eq!(attempts.len(), 4);
    for (attempt, delay) in attempts.iter().zip([0, 10, 30, 60]) {
        assert_eq!(attempt["terminal"], "retryableUnsent");
        assert_eq!(attempt["waitSeconds"], delay);
    }
    let output =
        multi::tests::python(&["-m", "scripts.evaluation.selected_result", &run.directory]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[tokio::test]
async fn selected_finalizes_only_successful_chains_and_keeps_usage_separate() {
    let store = Generation2Store::memory().await.unwrap();
    intake::install(&store).await.unwrap();
    let pool = &store.resources().pool;
    let mut setup = pool.begin().await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO world_token_settings
           (world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period)
         VALUES ('fixture-world',1,'Capped',65536,'Manual','UTC',0,20,'period');
         INSERT INTO world_token_periods
           (id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision)
         VALUES ('period','fixture-world',0,NULL,'Manual','UTC',65536,0,0,1);",
    ).execute(&mut *setup).await.unwrap();
    setup.commit().await.unwrap();
    for (id, status, communication, result, tokens) in [
        ("ok", 200, "Response", "Valid", 11),
        ("rejected", 429, "Response", "Invalid", 13),
        ("interrupted", 200, "Interrupted", "Missing", 29),
        ("settlement-pending", 200, "Response", "Valid", 7),
    ] {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO resource_executions
             (id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms)
             VALUES (?,'fixture','fixture-world','period','World','Summary',1,'{}',1)",
        ).bind(id).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO selected_evaluation_intake(execution_id,purpose,admitted_ms,primary_request) VALUES (?,'Summary',1,1)")
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_send_intents VALUES (?,1)")
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES (?,1)")
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_header_facts VALUES (?,?)")
            .bind(id)
            .bind(status)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_communication_facts VALUES (?,?)")
            .bind(id)
            .bind(communication)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_result_facts VALUES (?,?)")
            .bind(id)
            .bind(result)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO resource_usage_facts VALUES (?,'Known',?,json_object('reported',json_object('total',?)))",
        ).bind(id).bind(tokens).bind(tokens).execute(&mut *tx).await.unwrap();
        if id == "settlement-pending" {
            sqlx::query("INSERT INTO resource_required_accounts VALUES (?,'World')")
                .bind(id)
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
    }
    let budget = RequestBudget::new(
        TrialLimits::single(1, 4096).unwrap(),
        InitialDeadline::now(Duration::from_secs(60)).unwrap(),
    );
    let (usage, facts, _) = evidence::report(&store, &budget, 1).await.unwrap();
    assert_eq!(
        (
            usage.requests,
            usage.known,
            usage.unknown,
            usage.unreported,
            usage.settled
        ),
        (4, 31, 2, 0, false)
    );
    let chains = facts["chains"].as_array().unwrap();
    for (chain, terminal, reported, resolved) in [
        (&chains[0], "valid", Some(11), true),
        (&chains[1], "rejected", Some(13), true),
        (&chains[2], "unconfirmed", None, false),
        (&chains[3], "valid", Some(7), false),
    ] {
        let attempt = &chain["attempts"][0];
        assert_eq!(attempt["terminal"], terminal);
        assert_eq!(
            attempt["usage"],
            if reported.is_some() {
                "reported"
            } else {
                "unknown"
            }
        );
        assert_eq!(attempt["tokens"], json!(reported));
        assert_eq!(attempt["resolved"], resolved);
    }
    assert_eq!(
        evidence::completion_state("completed", &json!({"chains": &chains[..1]})),
        "completed"
    );
    assert_eq!(
        evidence::completion_state("completed", &json!({"chains": &chains[..2]})),
        "anomaly"
    );
    assert_eq!(evidence::completion_state("stopped", &facts), "stopped");
    assert_eq!(
        evidence::completion_state("interrupted", &facts),
        "interrupted"
    );
}

#[tokio::test]
async fn single_resume_reopens_the_same_trial_without_repeating_confirmed_work() {
    let scratch = Scratch::new();
    let (source, mut selection) = long_fixture().await;
    selection.max_turns = 3;
    let wire = Arc::new(Wire::default());
    let root = scratch.0.join("local-evaluation");
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let original_body = long_soul();
    assert_eq!(
        preview.plan["definitions"]["resident"]["markdown"],
        original_body
    );
    let original = service
        .start_selected(source.clone(), selection, &preview.confirmation, true)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if service
                .selected_status()
                .is_some_and(|run| run.turns.len() == 1)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    service.stop_selected().unwrap();
    let stopped = terminal_run(&service).await;
    let first = payload(&stopped);
    let start_path = Path::new(&original.directory).join("selected-started.json");
    let started_bytes = std::fs::read(&start_path).unwrap();
    assert!(started_bytes.len() > 128 * 1024);
    assert_eq!(
        first["plan"]["definitions"]["resident"]["markdown"],
        original_body
    );
    assert!(wire
        .seen
        .lock()
        .unwrap()
        .iter()
        .all(|call| call["soul"] == original_body));
    assert_eq!(first["result"]["completion"]["normal"], 1);
    let sends = wire.seen.lock().unwrap().len();
    let reference = json!({"kind":"single","id":original.trial_id});

    drop(service);
    let mut restarted = LocalEvaluation::in_product_data(&scratch.0);
    restarted.selected.wire = Some(wire.clone());
    assert_eq!(restarted.selected_status().map(|run| run.state), None);
    assert_eq!(
        restarted.evaluation_history(0).unwrap()["entries"][0]["id"],
        original.trial_id
    );
    let preview = restarted
        .preview_evaluation_resume(&source, serde_json::from_value(reference.clone()).unwrap())
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "resume", "{preview}");
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    let confirmation = preview["decision"]["confirmationId"].as_str().unwrap();
    assert_eq!(
        restarted
            .confirm_evaluation_resume(
                source.clone(),
                serde_json::from_value(reference.clone()).unwrap(),
                "stale",
                resume_service::Mode::Resume,
                true,
            )
            .await,
        Err("EvaluationConfirmationChanged")
    );
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    let invalid_marker = json!({
        "number": 2, "previousResultSha256": first["resultSha256"],
        "atUtcMs": first["window"]["startedAtUtcMs"], "normalBefore": 1, "action": "resume",
    });
    let repeated_key = format!(
        "{},\"generation\":2,\"generation\":2}}",
        invalid_marker.to_string().trim_end_matches('}')
    );
    for (name, contents) in [
        ("resume-g0065.json", "{}"),
        ("resume-g0003.pending", "{}"),
        ("Resume-g0002.json", "{}"),
        ("selected-result-g0002.json", "{}"),
        ("resume-g0002.json", repeated_key.as_str()),
    ] {
        let bad = Path::new(&original.directory).join(name);
        std::fs::write(&bad, contents).unwrap();
        let invalid = restarted
            .preview_evaluation_resume(&source, serde_json::from_value(reference.clone()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            invalid["decision"]["reason"], "inconsistentEvidence",
            "{name}: {invalid}"
        );
        assert!(restarted
            .confirm_evaluation_resume(
                source.clone(),
                serde_json::from_value(reference.clone()).unwrap(),
                confirmation,
                resume_service::Mode::Resume,
                true,
            )
            .await
            .is_err());
        assert_eq!(std::fs::read(&bad).unwrap(), contents.as_bytes());
        assert_eq!(wire.seen.lock().unwrap().len(), sends);
        std::fs::remove_file(bad).unwrap();
    }
    restarted
        .confirm_evaluation_resume(
            source.clone(),
            serde_json::from_value(reference.clone()).unwrap(),
            confirmation,
            resume_service::Mode::Resume,
            true,
        )
        .await
        .unwrap();
    let completed = terminal_run(&restarted).await;
    assert_eq!(completed.state, "completed");
    assert_eq!(completed.trial_id, original.trial_id);
    let final_result = payload(&completed);
    assert_eq!(final_result["window"], first["window"]);
    assert_eq!(final_result["plan"], first["plan"]);
    assert_eq!(final_result["result"]["completion"]["normal"], 3);
    assert_eq!(
        final_result["result"]["turns"][0],
        first["result"]["turns"][0]
    );
    assert_eq!(
        final_result["result"]["normalBoundary"][0],
        first["result"]["normalBoundary"][0]
    );
    assert_eq!(
        final_result["result"]["usage"]["requests"]
            .as_u64()
            .unwrap(),
        first["result"]["usage"]["requests"].as_u64().unwrap() + 2
    );
    assert_eq!(wire.seen.lock().unwrap().len(), sends + 2);
    assert!(final_result["result"]["turns"].as_array().unwrap()[1..]
        .iter()
        .all(|turn| turn["outcome"] == "silent"));
    assert_eq!(payload(&stopped), first);
    let result_path = PathBuf::from(completed.result_path.unwrap());
    let saved = std::fs::read(&result_path).unwrap();
    let published_copy = result_path.with_file_name("fixture-saved-resumed-result.json");
    std::fs::rename(&result_path, &published_copy).unwrap();
    let stage = result_path.with_extension("pending");
    std::fs::write(&stage, b"partial result after resumed turns").unwrap();
    let recovery = restarted
        .preview_evaluation_resume(&source, serde_json::from_value(reference.clone()).unwrap())
        .await
        .unwrap();
    assert_eq!(recovery["decision"]["kind"], "publish", "{recovery}");
    restarted
        .confirm_evaluation_resume(
            source.clone(),
            serde_json::from_value(reference.clone()).unwrap(),
            recovery["decision"]["confirmationId"].as_str().unwrap(),
            resume_service::Mode::Publish,
            false,
        )
        .await
        .unwrap();
    let recovered = terminal_run(&restarted).await;
    assert_eq!(recovered.state, "completed");
    assert_eq!(std::fs::read(&result_path).unwrap(), saved);
    assert_eq!(std::fs::read(&published_copy).unwrap(), saved);
    assert_eq!(
        std::fs::read(stage).unwrap(),
        b"partial result after resumed turns"
    );
    assert_eq!(wire.seen.lock().unwrap().len(), sends + 2);
    let independent = multi::tests::read_with_python(
        "scripts.evaluation.selected_result",
        Path::new(&recovered.directory),
    );
    assert_eq!(
        independent["plan"]["definitions"]["resident"]["markdown"],
        original_body
    );
    assert_eq!(std::fs::read(start_path).unwrap(), started_bytes);
    let preview = restarted
        .selected
        .preview_resume(&root, &source, serde_json::from_value(reference).unwrap())
        .await
        .unwrap();
    assert_eq!(
        preview["decision"]["reason"], "alreadyComplete",
        "{preview}"
    );
}

#[tokio::test]
async fn single_resume_publishes_the_native_goal_after_publication_was_interrupted() {
    let scratch = Scratch::new();
    let (source, mut selection) = fixture().await;
    selection.max_turns = 1;
    let wire = Arc::new(Wire::default());
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let first = service
        .start_selected(source.clone(), selection, &preview.confirmation, true)
        .await
        .unwrap();
    let completed = terminal_run(&service).await;
    assert_eq!(completed.state, "completed");
    let original = payload(&completed);
    let published = PathBuf::from(completed.result_path.unwrap());
    std::fs::rename(
        &published,
        published.with_file_name("fixture-preserved.json"),
    )
    .unwrap();
    let sends = wire.seen.lock().unwrap().len();
    drop(service);

    let directory = Path::new(&first.directory);
    let stage = directory.join("resume-g0002.pending");
    let base_stage = directory.join("selected-result.pending");
    std::fs::write(&stage, b"partial intent").unwrap();
    std::fs::write(&base_stage, b"partial base result").unwrap();
    let mut restarted = LocalEvaluation::in_product_data(&scratch.0);
    restarted.selected.wire = Some(wire.clone());
    let reference =
        || serde_json::from_value(json!({"kind":"single","id":first.trial_id})).unwrap();
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
    assert_eq!(preview["progress"]["normal"], 1);
    restarted
        .confirm_evaluation_resume(
            source.clone(),
            reference(),
            preview["decision"]["confirmationId"].as_str().unwrap(),
            resume_service::Mode::Publish,
            false,
        )
        .await
        .unwrap();
    let restored = terminal_run(&restarted).await;
    assert_eq!(restored.state, "completed");
    assert_eq!(std::fs::read(&stage).unwrap(), b"partial intent");
    assert_eq!(std::fs::read(&base_stage).unwrap(), b"partial base result");
    let result_file = PathBuf::from(restored.result_path.unwrap());
    let saved = std::fs::read(&result_file).unwrap();
    std::fs::rename(&result_file, directory.join("fixture-numbered-result.json")).unwrap();
    let stages = [
        (
            "selected-result-g0002.pending",
            b"partial numbered result".as_slice(),
        ),
        (
            "selected-result-g0002.recovery.pending",
            b"interrupted first repair".as_slice(),
        ),
        (
            "selected-result-g0002.recovery-0002.pending",
            b"interrupted second repair".as_slice(),
        ),
    ];
    for (name, bytes) in stages {
        std::fs::write(directory.join(name), bytes).unwrap();
    }
    drop(restarted);

    let mut restarted = LocalEvaluation::in_product_data(&scratch.0);
    restarted.selected.wire = Some(wire.clone());
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["decision"]["kind"], "publish", "{preview}");
    restarted
        .confirm_evaluation_resume(
            source,
            reference(),
            preview["decision"]["confirmationId"].as_str().unwrap(),
            resume_service::Mode::Publish,
            false,
        )
        .await
        .unwrap();
    let restored = terminal_run(&restarted).await;
    assert_eq!(restored.state, "completed");
    assert_eq!(std::fs::read(result_file).unwrap(), saved);
    for (name, bytes) in stages {
        assert_eq!(std::fs::read(directory.join(name)).unwrap(), bytes);
    }
    let result = payload(&restored);
    assert_eq!(result["result"]["turns"], original["result"]["turns"]);
    assert_eq!(result["result"]["usage"], original["result"]["usage"]);
    assert_eq!(result["result"]["segment"]["number"], 1);
    assert_eq!(wire.seen.lock().unwrap().len(), sends);
    assert!(!published.exists());
    multi::tests::read_with_python(
        "scripts.evaluation.selected_result",
        Path::new(&restored.directory),
    );
}

struct TimeoutNextDecision {
    wire: Wire,
    entered: tokio::sync::Notify,
    used: AtomicBool,
}

impl RawWire for TimeoutNextDecision {
    fn before_send(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if self.wire.seen.lock().unwrap().len() == 4 && !self.used.swap(true, Ordering::AcqRel)
            {
                self.entered.notify_one();
                std::future::pending::<()>().await;
            }
        })
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        self.wire.respond(endpoint, body)
    }
}

#[tokio::test]
async fn resume_during_verified_unsent_retry_wait_preserves_evidence_and_reports_primary_shortfall()
{
    let scratch = Scratch::new();
    let (source, mut selection) = fixture().await;
    selection.max_turns = 3;
    let wire = Arc::new(TimeoutNextDecision {
        wire: Wire::default(),
        entered: tokio::sync::Notify::new(),
        used: AtomicBool::new(false),
    });
    let mut service = LocalEvaluation::in_product_data(&scratch.0);
    service.selected.wire = Some(wire.clone());
    let preview = service.preview_selected(&source, &selection).await.unwrap();
    let first = service
        .start_selected(source.clone(), selection, &preview.confirmation, true)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(8), wire.entered.notified())
        .await
        .unwrap();
    let seconds = preview.plan["model"]["generationTimeoutSeconds"]
        .as_u64()
        .unwrap();
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(seconds + 1)).await;
    tokio::time::resume();
    let database = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(Path::new(&first.directory).join("generation-2/mederium.db"))
            .read_only(true),
    )
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM selected_evaluation_retryable_unsent)",
            )
            .fetch_one(&database)
            .await
            .unwrap();
            if waiting {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    service.stop_selected().unwrap();
    database.close().await;
    let stopped = terminal_run(&service).await;
    let before = payload(&stopped);
    assert_eq!(before["result"]["completion"]["normal"], 1);
    assert_eq!(before["result"]["usage"]["settled"], true);
    assert_eq!(before["result"]["usage"]["unknown"], 0);
    assert_eq!(wire.wire.seen.lock().unwrap().len(), 4);
    let chain = before["result"]["retryEvidence"]["chains"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(chain["attempts"][0]["terminal"], "retryableUnsent");
    assert_eq!(chain["attempts"].as_array().unwrap().len(), 1);
    let database_path = Path::new(&first.directory).join("generation-2/mederium.db");
    let stored = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&database_path)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Persist),
    )
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO memory_heads(agent_id,revision,compacted_through)
        SELECT id,2,0 FROM agents WHERE NOT EXISTS(SELECT 1 FROM memory_heads)",
    )
    .execute(&stored)
    .await
    .unwrap();
    stored.close().await;
    let persisted = snapshot_retry_checkpoint(&database_path).await;
    assert!(!persisted[0].is_empty() && !persisted[1].is_empty() && !persisted[2].is_empty());
    let ledger = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&database_path)
            .read_only(true),
    )
    .await
    .unwrap();
    let mut tx = ledger.begin().await.unwrap();
    assert!(
        accounting::require_transport_chain_in(&mut tx, "new-execution", 1)
            .await
            .is_err()
    );
    accounting::require_transport_chain_in(&mut tx, "new-execution", 2)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    ledger.close().await;
    drop(service);

    let mut restarted = LocalEvaluation::in_product_data(&scratch.0);
    restarted.selected.wire = Some(wire.clone());
    let reference =
        || serde_json::from_value(json!({"kind":"single","id":first.trial_id})).unwrap();
    let preview = restarted
        .preview_evaluation_resume(&source, reference())
        .await
        .unwrap();
    assert_eq!(preview["progress"], json!({"normal":1,"remaining":2}));
    assert_eq!(
        preview["decision"],
        json!({"kind":"blocked","reason":"capacityInsufficient"}),
        "{preview}"
    );
    assert!(restarted
        .confirm_evaluation_resume(
            source,
            reference(),
            "stale",
            resume_service::Mode::Resume,
            true
        )
        .await
        .is_err());
    assert_eq!(wire.wire.seen.lock().unwrap().len(), 4);
    assert_eq!(payload(&stopped), before);
    assert_eq!(snapshot_retry_checkpoint(&database_path).await, persisted);
}

async fn snapshot_retry_checkpoint(path: &Path) -> [Vec<String>; 4] {
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(path)
            .read_only(true),
    )
    .await
    .unwrap();
    let queries = [
        "SELECT concat_ws('|',agent_id,revision,COALESCE(summary_source_id,''),compacted_through) FROM memory_heads ORDER BY agent_id",
        "SELECT concat_ws('|',agent_id,event_id) FROM agent_experiences ORDER BY agent_id,event_id",
        "SELECT concat_ws('|',execution_id,account,usage_revision,target) FROM resource_account_versions ORDER BY execution_id,account,usage_revision",
        "SELECT concat_ws('|',execution_id,purpose,admitted_ms,primary_request,segment) FROM selected_evaluation_intake ORDER BY execution_id",
    ];
    let mut result = [const { Vec::new() }; 4];
    for (index, query) in queries.into_iter().enumerate() {
        result[index] = sqlx::query_scalar(query).fetch_all(&pool).await.unwrap();
    }
    pool.close().await;
    result
}
