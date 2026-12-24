use super::*;
use crate::resource_probe::{FormatAccounting, FormatResultReason, FormatTrial, ModelFormatResult};
use serde_json::{json, Value};
use std::collections::VecDeque;

type Reply = Result<(u16, Value), TransportFailure>;
type WireRequest = (ModelEndpoint, Value);

struct FormatWire {
    replies: std::sync::Mutex<VecDeque<Reply>>,
    requests: std::sync::Mutex<Vec<WireRequest>>,
}
impl FormatWire {
    fn new(replies: Vec<Reply>) -> Arc<Self> {
        Arc::new(Self {
            replies: std::sync::Mutex::new(replies.into()),
            requests: Default::default(),
        })
    }
}
impl RawWire for FormatWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        self.requests
            .lock()
            .unwrap()
            .push((endpoint, serde_json::from_slice(body).unwrap()));
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected POST")
            .map(|(status, body)| (status, serde_json::to_vec(&body).unwrap()))
    }
}

const MODEL: &str = "fixture-2026-01-01";
const URL: &str = "http://127.0.0.1:1/v1";
fn now() -> Result<ClockReading, Error> {
    Ok(ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    })
}
fn usage() -> Value {
    json!({"input_tokens":9,"output_tokens":3,"total_tokens":12})
}
fn responses(report: Value) -> Reply {
    Ok((
        200,
        json!({
            "status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
                "content":[{"type":"output_text","text":"固定の応答です。"}]}],
            "usage": report,
        }),
    ))
}
fn denied(model: &str, report: Value) -> Reply {
    Ok((
        404,
        json!({
            "error":{"code":"fixture_model_api_format_unsupported","model":model,"endpoint":"responses",
                "generation_started":false},
            "usage":report,
        }),
    ))
}
fn chat() -> Reply {
    Ok((
        200,
        json!({
            "choices":[{"index":0,"message":{"role":"assistant","content":"固定の応答です。"},
                        "finish_reason":"stop"}],
            "usage":{"prompt_tokens":9,"completion_tokens":3,"total_tokens":12}
        }),
    ))
}

async fn fixture(
    url: &str,
) -> (
    Generation2Store,
    Arc<PermitSignal>,
    crate::catalog::ProfileDto,
) {
    let (store, signal) = crate::resource_binding::tests::fixture_with_url(
        Generation2Store::memory().await.unwrap(),
        url,
    )
    .await;
    let catalog = store.catalog().await.unwrap();
    let mut profile = catalog.profiles[0].clone();
    profile.id = uuid::Uuid::new_v4().to_string();
    profile.revision = 0;
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision = 1;
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    approve_route(&store, &profile.connection_id, url).await;
    (store, signal, profile)
}

async fn approve_route(store: &Generation2Store, connection: &str, url: &str) {
    let url_parts = url::Url::parse(url).unwrap();
    let address = SocketAddr::from(([127, 0, 0, 1], url_parts.port().unwrap()));
    let route = RouteSnapshot::new(url, &[address], "test-loopback", Some(1)).unwrap();
    let routes = RouteConsentService::new();
    let review = routes
        .review(store.native_catalog(), connection, 1, &route, 0)
        .await
        .unwrap();
    routes
        .approve_generation2(
            store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::BodyOnly,
            &route,
            1,
        )
        .await
        .unwrap();
}

async fn clock(store: &Generation2Store) -> ResourceClockSession {
    let mut clock = store.resources().clock_session().await.unwrap();
    store
        .resources()
        .observe_clock(&mut clock, now().unwrap())
        .await
        .unwrap();
    clock
}

async fn run_case(
    store: &Generation2Store,
    signal: &Arc<PermitSignal>,
    profile: &crate::catalog::ProfileDto,
    replies: Vec<Reply>,
    try_chat: bool,
    try_none: bool,
) -> (ModelFormatResult, Vec<WireRequest>) {
    let mut clock = clock(store).await;
    let permit = signal.permit();
    let prepared = store
        .prepare_model_format_check(
            &profile.id,
            profile.revision,
            1,
            try_chat,
            try_none,
            permit.clone(),
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    let wire = FormatWire::new(replies);
    let mut gateway = ResourceGateway::new(store, &Loopback, &Loopback, &now, native::limits());
    gateway.test_wire = Some(wire.clone());
    let (_cancel, receiver) = watch::channel(false);
    let result = gateway
        .execute_model_format_check(
            prepared,
            &uuid::Uuid::new_v4().to_string(),
            &permit,
            &mut clock,
            receiver,
        )
        .await
        .unwrap();
    assert!(wire.replies.lock().unwrap().is_empty(), "{result:?}");
    let requests = std::mem::take(&mut *wire.requests.lock().unwrap());
    for (attempt, (endpoint, body)) in result.attempts.iter().zip(&requests) {
        assert_eq!(body["model"], MODEL);
        let (messages, output) = match endpoint {
            ModelEndpoint::Responses => (&body["input"], &body["max_output_tokens"]),
            ModelEndpoint::ChatCompletions => (&body["messages"], &body["max_tokens"]),
            _ => panic!("unexpected metadata request"),
        };
        assert_eq!(messages.as_array().unwrap().len(), 2);
        assert_eq!(messages[0]["content"], crate::resource_probe::PROBE_SYSTEM);
        assert_eq!(messages[1]["content"], crate::resource_probe::PROBE_INPUT);
        assert_eq!(output, profile.max_output);
        if attempt.trial == FormatTrial::ResponsesNone {
            assert_eq!(body["reasoning"], json!({"effort":"none"}));
        } else {
            assert!(body.get("reasoning").is_none());
        }
    }
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(claims, requests.len() as i64);
    assert!(requests.len() <= 2);
    let accounts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT a.account,e.reservation_total FROM resource_required_accounts a
         JOIN resource_executions e ON e.id=a.execution_id",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    // Verify the actual executed reservation and its scope, independent of world policy.
    let executions: Vec<(String, String, i64)> =
        sqlx::query_as("SELECT id,scope,reservation_total FROM resource_executions ORDER BY rowid")
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(executions.len(), requests.len());
    for ((id, scope, bound), attempt) in executions.iter().zip(&result.attempts) {
        assert_eq!(id, &attempt.execution_id);
        assert_eq!(scope, "ConnectionTest");
        assert_eq!(*bound, i64::from(profile.context_limit));
    }
    assert_eq!(accounts.len(), requests.len());
    assert!(accounts
        .iter()
        .all(|(account, _)| account == "ConnectionTest"));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    (result, requests)
}

#[tokio::test]
async fn format_check_responses_first_and_chat_only_after_settled_typed_rejection() {
    for (replies, try_chat, try_none, expected) in [
        (
            vec![responses(usage())],
            true,
            false,
            Some("OpenAIResponses"),
        ),
        (
            vec![denied(MODEL, usage()), chat()],
            true,
            true,
            Some("OpenAIChatCompletions"),
        ),
        (
            vec![
                denied(MODEL, usage()),
                Ok((
                    200,
                    json!({"choices":[],"usage":{"prompt_tokens":9,"completion_tokens":3,"total_tokens":12}}),
                )),
            ],
            true,
            true,
            None,
        ),
        (vec![denied(MODEL, usage())], false, true, None),
    ] {
        let (store, signal, profile) = fixture(URL).await;
        let (result, requests) = Box::pin(run_case(
            &store, &signal, &profile, replies, try_chat, try_none,
        ))
        .await;
        assert_eq!(
            result.candidate.as_ref().map(|candidate| candidate.adapter),
            expected
        );
        assert_eq!(requests[0].0, ModelEndpoint::Responses);
        if requests.len() == 2 {
            assert_eq!(requests[1].0, ModelEndpoint::ChatCompletions);
            assert_ne!(
                result.attempts[0].execution_id,
                result.attempts[1].execution_id
            );
            assert_eq!(
                result.attempts[0].reason,
                FormatResultReason::FormatUnsupported
            );
            assert_eq!(result.attempts[0].accounting, FormatAccounting::Settled);
        }
        store.resources().recover_connection_issues().await.unwrap();
        let held = store
            .resources()
            .resource_connection_hold(&profile.connection_id)
            .await
            .unwrap();
        assert_eq!(
            held.is_some_and(|hold| hold.active),
            requests.len() == 2 && expected.is_none()
        );
        assert!(matches!(
            store.load_token_model(&profile.id).await,
            Err(Error::ModelContractMissing)
        ));
        store.close().await;
    }
}

#[tokio::test]
async fn format_check_stops_on_unknown_overrun_transport_or_unproven_rejection() {
    let mut overrun = usage();
    overrun["output_tokens"] = json!(513);
    overrun["total_tokens"] = json!(522);
    for (reply, account, reason) in [
        (
            responses(Value::Null),
            FormatAccounting::Unknown,
            FormatResultReason::Accepted,
        ),
        (
            denied(MODEL, json!({"input_tokens":9})),
            FormatAccounting::Unknown,
            FormatResultReason::FormatUnsupported,
        ),
        (
            denied(MODEL, overrun),
            FormatAccounting::Overrun,
            FormatResultReason::FormatUnsupported,
        ),
        (
            denied("other-model", usage()),
            FormatAccounting::Settled,
            FormatResultReason::EndpointOrModelUnknown,
        ),
        (
            Ok((
                404,
                json!({"error":{"message":"unsupported"},"usage":usage()}),
            )),
            FormatAccounting::Settled,
            FormatResultReason::EndpointOrModelUnknown,
        ),
        (
            Ok((405, json!({"usage":usage()}))),
            FormatAccounting::Settled,
            FormatResultReason::EndpointOrModelUnknown,
        ),
        (
            Ok((401, json!({"usage":usage()}))),
            FormatAccounting::Settled,
            FormatResultReason::Authentication,
        ),
        (
            Ok((403, json!({"usage":usage()}))),
            FormatAccounting::Settled,
            FormatResultReason::Authentication,
        ),
        (
            Ok((429, json!({"usage":usage()}))),
            FormatAccounting::Settled,
            FormatResultReason::RateLimited,
        ),
        (
            Ok((503, json!({"usage":usage()}))),
            FormatAccounting::Settled,
            FormatResultReason::ProviderUnavailable,
        ),
        (
            Err(TransportFailure::TotalTimeout),
            FormatAccounting::Unknown,
            FormatResultReason::Timeout,
        ),
    ] {
        let (store, signal, profile) = fixture(URL).await;
        let (result, requests) =
            Box::pin(run_case(&store, &signal, &profile, vec![reply], true, true)).await;
        assert_eq!(requests.len(), 1);
        assert!(result.candidate.is_none());
        assert_eq!(
            (result.attempts[0].accounting, result.attempts[0].reason),
            (account, reason)
        );
        let history = store
            .resources()
            .usage_history(&result.attempts[0].execution_id)
            .await
            .unwrap();
        let held: i64 = sqlx::query_scalar("SELECT held FROM resource_probe_holds")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(
            history[0].total.is_none(),
            account == FormatAccounting::Unknown
        );
        assert_eq!(held > 0, account == FormatAccounting::Unknown);
        store.close().await;
    }
}

#[tokio::test]
async fn format_check_none_uses_only_explicit_zero_and_preserves_first_result() {
    let mut zero = usage();
    zero["output_tokens_details"] = json!({"reasoning_tokens":0});
    let mut null = usage();
    null["output_tokens_details"] = json!({"reasoning_tokens":null});
    let mut positive = usage();
    positive["output_tokens_details"] = json!({"reasoning_tokens":2});
    let mut invalid = usage();
    invalid["output_tokens_details"] = json!({"reasoning_tokens":-1});
    let mut truncated = responses(usage()).unwrap().1;
    truncated["status"] = json!("incomplete");
    for (reply, expected) in [
        (responses(zero), true),
        (responses(usage()), false),
        (responses(null), false),
        (responses(positive), false),
        (responses(invalid), false),
        (
            Ok((
                400,
                json!({"error":{"code":"unsupported_value","param":"reasoning.effort"},"usage":usage()}),
            )),
            false,
        ),
        (Ok((200, truncated)), false),
        (responses(Value::Null), false),
    ] {
        let (store, signal, profile) = fixture(URL).await;
        let (result, requests) = Box::pin(run_case(
            &store,
            &signal,
            &profile,
            vec![responses(usage()), reply],
            true,
            true,
        ))
        .await;
        assert_eq!(requests[1].0, ModelEndpoint::Responses);
        let candidate = result.candidate.unwrap();
        assert_eq!(candidate.adapter, "OpenAIResponses");
        assert_eq!(
            candidate.summary_non_reasoning, expected,
            "{:?}",
            result.attempts
        );
        if expected {
            use crate::resource_model::{
                ConfirmedReasoning, PurposeReasoning, ReasoningEvidenceSource, ReasoningMode,
            };
            let value = TokenModelSetting {
                profile_id: profile.id.clone(),
                profile_revision: 1,
                connection_revision: 1,
                revision: 0,
                model_name: MODEL.into(),
                adapter: candidate.adapter.into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: String::new(),
                reasoning: PurposeReasoning {
                    summary: ReasoningMode::NonReasoning,
                    confirmed: Some(ConfirmedReasoning {
                        source: ReasoningEvidenceSource::ModelFormatCheck,
                        efforts: [ReasoningMode::NonReasoning].into_iter().collect(),
                    }),
                    ..Default::default()
                },
            };
            assert!(matches!(
                store
                    .save_token_model(&uuid::Uuid::new_v4().to_string(), value.clone())
                    .await,
                Err(Error::StaleBudgetSnapshot)
            ));
            store
                .save_token_model_with_candidate(
                    &uuid::Uuid::new_v4().to_string(),
                    value,
                    Some(&candidate),
                )
                .await
                .unwrap();
            let saved = store.load_token_model(&profile.id).await.unwrap();
            use crate::resource_ledger::TokenPurpose;
            assert_eq!(
                saved.reasoning_for(TokenPurpose::Summary),
                ReasoningMode::NonReasoning
            );
            assert_eq!(
                saved.reasoning_for(TokenPurpose::Decision),
                ReasoningMode::Default
            );
            assert_eq!(
                saved.reasoning_for(TokenPurpose::Utterance),
                ReasoningMode::Default
            );
            let summary = crate::resource_payload::FrozenResourcePayload::for_summary(
                MODEL,
                512,
                "固定の記憶",
            )
            .unwrap();
            let summary = crate::resource_binding::bind_payload(&saved, summary).unwrap();
            let body: Value = serde_json::from_slice(summary.generation_body()).unwrap();
            assert_eq!(body["reasoning"], json!({"effort":"none"}));
        }
        store.close().await;
    }
}

#[tokio::test]
async fn format_check_driver_requires_a_current_review_and_rejects_old_binding() {
    let (store, signal, profile) = fixture(URL).await;
    let store = Arc::new(store);
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let context = driver.operation_context();
    let arbitrary = uuid::Uuid::new_v4().to_string();
    assert!(driver
        .execute_model_format(&arbitrary, &arbitrary, true, &context)
        .await
        .is_err());
    assert!(driver
        .review_model_format(&profile.id, 1, 1, true, false, &context)
        .await
        .is_err());
    let single = driver
        .review_model_format(&profile.id, 1, 1, false, true, &context)
        .await
        .unwrap();
    assert_eq!(single.max_generations, 1);
    assert!(!single.try_none);
    let review = driver
        .review_model_format(&profile.id, 1, 1, true, true, &context)
        .await
        .unwrap();
    assert_eq!(review.max_generations, 2);
    assert!(driver
        .execute_model_format(&review.review_id, &arbitrary, false, &context)
        .await
        .is_err());
    driver
        .cancel_model_format_review(&review.review_id)
        .await
        .unwrap();
    assert!(driver
        .execute_model_format(&review.review_id, &arbitrary, true, &context)
        .await
        .is_err());

    let (result, _) = Box::pin(run_case(
        &store,
        &signal,
        &profile,
        vec![responses(usage())],
        false,
        false,
    ))
    .await;
    let candidate = result.candidate.unwrap();
    approve_route(&store, &profile.connection_id, URL).await;
    let mut tx = store.resources().pool.begin().await.unwrap();
    assert!(!crate::resource_probe::format_binding_current(
        &mut tx,
        &profile.id,
        &candidate.binding
    )
    .await
    .unwrap());
    tx.commit().await.unwrap();
    let calls: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(calls, 1);
}

#[tokio::test]
#[cfg(not(feature = "experiment-dev"))]
async fn format_check_posts_only_the_fixed_input_to_an_approved_loopback_responses_path() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let url = format!("http://{address}/v1");
    let (store, signal, profile) = fixture(&url).await;
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut socket = BufReader::new(socket);
        let mut line = String::new();
        socket.read_line(&mut line).await.unwrap();
        assert_eq!(line, "POST /v1/responses HTTP/1.1\r\n");
        let mut size = None;
        loop {
            line.clear();
            assert!(socket.read_line(&mut line).await.unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            let header = line.to_ascii_lowercase();
            assert!(!header.starts_with("authorization:"));
            if let Some(value) = header.strip_prefix("content-length:") {
                size = Some(value.trim().parse::<usize>().unwrap());
            }
        }
        let mut body = vec![0; size.unwrap()];
        socket.read_exact(&mut body).await.unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["model"], MODEL);
        assert_eq!(
            body["input"][1]["content"],
            crate::resource_probe::PROBE_INPUT
        );
        assert_eq!(body["max_output_tokens"], 512);
        assert!(body.get("reasoning").is_none());
        let response = responses(usage()).unwrap().1.to_string();
        socket
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                    response.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
    });
    let mut clock = clock(&store).await;
    let permit = signal.permit();
    let draft = store
        .prepare_model_format_check(
            &profile.id,
            1,
            1,
            false,
            false,
            permit.clone(),
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    let gateway = ResourceGateway::new(&store, &Loopback, &Loopback, &now, native::limits());
    let (_cancel, receiver) = watch::channel(false);
    let result = Box::pin(gateway.execute_model_format_check(
        draft,
        &uuid::Uuid::new_v4().to_string(),
        &permit,
        &mut clock,
        receiver,
    ))
    .await
    .unwrap();
    server.await.unwrap();
    assert_eq!(result.candidate.unwrap().adapter, "OpenAIResponses");
    store.close().await;
}

#[tokio::test]
async fn format_check_revalidates_after_first_settlement_and_rejects_a_new_clock_session() {
    let (store, signal, profile) = fixture(URL).await;
    let mut original_clock = clock(&store).await;
    let permit = signal.permit();
    let draft = store
        .prepare_model_format_check(
            &profile.id,
            1,
            1,
            true,
            true,
            permit.clone(),
            &original_clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    let mut replacement = clock(&store).await;
    let wire = FormatWire::new(vec![responses(usage())]);
    let mut gateway = ResourceGateway::new(&store, &Loopback, &Loopback, &now, native::limits());
    gateway.test_wire = Some(wire.clone());
    let (_cancel, receive) = watch::channel(false);
    assert!(Box::pin(gateway.execute_model_format_check(
        draft,
        &uuid::Uuid::new_v4().to_string(),
        &permit,
        &mut replacement,
        receive,
    ))
    .await
    .is_err());
    assert!(wire.requests.lock().unwrap().is_empty());

    original_clock = replacement;
    let draft = store
        .prepare_model_format_check(
            &profile.id,
            1,
            1,
            true,
            true,
            permit.clone(),
            &original_clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    sqlx::raw_sql(
        "CREATE TRIGGER change_mode_revision_after_first_account
        AFTER INSERT ON resource_account_receipts
        WHEN NEW.account='ConnectionTest'
        BEGIN UPDATE inference_mode SET revision=revision+1; END;",
    )
    .execute(&store.resources().pool)
    .await
    .unwrap();
    let (_cancel, receive) = watch::channel(false);
    let result = Box::pin(gateway.execute_model_format_check(
        draft,
        &uuid::Uuid::new_v4().to_string(),
        &permit,
        &mut original_clock,
        receive,
    ))
    .await
    .unwrap();
    assert!(result.stopped_before_second);
    assert!(result.candidate.is_none());
    assert_eq!(result.attempts[0].accounting, FormatAccounting::Settled);
    assert_eq!(wire.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn format_check_does_not_send_again_when_known_usage_cannot_be_settled() {
    let (store, signal, profile) = fixture(URL).await;
    let mut clock = clock(&store).await;
    let permit = signal.permit();
    let draft = store
        .prepare_model_format_check(
            &profile.id,
            1,
            1,
            true,
            true,
            permit.clone(),
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    sqlx::raw_sql(
        "CREATE TRIGGER refuse_format_settlement BEFORE INSERT ON resource_account_receipts
        WHEN NEW.account='ConnectionTest' BEGIN SELECT RAISE(ABORT,'fixture'); END;",
    )
    .execute(&store.resources().pool)
    .await
    .unwrap();
    let wire = FormatWire::new(vec![denied(MODEL, usage())]);
    let mut gateway = ResourceGateway::new(&store, &Loopback, &Loopback, &now, native::limits());
    gateway.test_wire = Some(wire.clone());
    let (_cancel, receive) = watch::channel(false);
    assert_eq!(
        Box::pin(gateway.execute_model_format_check(
            draft,
            &uuid::Uuid::new_v4().to_string(),
            &permit,
            &mut clock,
            receive,
        ))
        .await
        .unwrap_err(),
        ResourceGatewayFailure::Admission(Error::Storage)
    );
    assert_eq!(wire.requests.lock().unwrap().len(), 1);
    let pending: (Option<i64>, i64) = sqlx::query_as(
        "SELECT u.total,h.held FROM resource_usage_facts u JOIN resource_probe_holds h USING(execution_id)",
    ).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(pending, (Some(12), i64::from(profile.context_limit)));
    assert!(
        store
            .resources()
            .resource_connection_hold(&profile.connection_id)
            .await
            .unwrap()
            .unwrap()
            .active
    );
}

#[tokio::test]
async fn format_check_independent_scope_is_summary_only() {
    use crate::resource_model::{
        ConfirmedReasoning, PurposeReasoning, ReasoningEvidenceSource, ReasoningMode,
    };
    let (store, signal, profile) = fixture(URL).await;
    let mut zero = usage();
    zero["output_tokens_details"] = json!({"reasoning_tokens":0});
    let (result, _) = Box::pin(run_case(
        &store,
        &signal,
        &profile,
        vec![responses(usage()), responses(zero)],
        false,
        true,
    ))
    .await;
    let candidate = result.candidate.unwrap();
    assert!(candidate.summary_non_reasoning);
    let mut value = TokenModelSetting {
        profile_id: profile.id.clone(),
        profile_revision: 1,
        connection_revision: 1,
        revision: 0,
        model_name: MODEL.into(),
        adapter: candidate.adapter.into(),
        input_method: "Unavailable".into(),
        total_output_confirmed: false,
        evidence_source: String::new(),
        reasoning: PurposeReasoning {
            summary: ReasoningMode::NonReasoning,
            confirmed: Some(ConfirmedReasoning {
                source: ReasoningEvidenceSource::ModelFormatCheck,
                efforts: [ReasoningMode::NonReasoning].into_iter().collect(),
            }),
            ..Default::default()
        },
    };
    for (decision, utterance) in [
        (ReasoningMode::NonReasoning, ReasoningMode::Default),
        (ReasoningMode::Default, ReasoningMode::NonReasoning),
    ] {
        let mut invalid = value.clone();
        invalid.reasoning.decision = decision;
        invalid.reasoning.utterance = utterance;
        let saved = store
            .save_token_model_with_candidate(
                &uuid::Uuid::new_v4().to_string(),
                invalid,
                Some(&candidate),
            )
            .await;
        assert_eq!(saved, Err(Error::ModelReasoningUnavailable));
    }

    let receipt = store
        .save_token_model_with_candidate(
            &uuid::Uuid::new_v4().to_string(),
            value.clone(),
            Some(&candidate),
        )
        .await
        .unwrap();
    value.revision = receipt.revision;
    value.reasoning.decision = ReasoningMode::NonReasoning;
    assert_eq!(
        store
            .save_token_model(&uuid::Uuid::new_v4().to_string(), value)
            .await,
        Err(Error::ModelReasoningUnavailable),
    );
    store.close().await;
}

#[tokio::test]
#[cfg(not(feature = "experiment-dev"))]
async fn format_check_independent_abandoned_first_post_is_not_replayed() {
    let parent = std::env::temp_dir().canonicalize().unwrap();
    let root = parent.join(format!("mederium-format-review-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (store, signal) = crate::resource_binding::tests::fixture_with_url(
        Generation2Store::open(&root).await.unwrap(),
        &url,
    )
    .await;
    let mut profile = store.catalog().await.unwrap().profiles[0].clone();
    profile.id = uuid::Uuid::new_v4().to_string();
    profile.revision = 0;
    store.save_profile(profile.clone()).await.unwrap();
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    approve_route(&store, &profile.connection_id, &url).await;
    assert!(matches!(
        Generation2Store::open(&root).await,
        Err(Error::Conflict)
    ));
    let mut clock = clock(&store).await;
    let permit = signal.permit();
    let draft = store
        .prepare_model_format_check(
            &profile.id,
            1,
            1,
            true,
            true,
            permit.clone(),
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    let review_id = draft.review().review_id.clone();
    let gateway = ResourceGateway::new(&store, &Loopback, &Loopback, &now, native::limits());
    let (_cancel, receive) = watch::channel(false);
    let command = uuid::Uuid::new_v4().to_string();
    let mut operation =
        Box::pin(gateway.execute_model_format_check(draft, &command, &permit, &mut clock, receive));
    let received = async {
        let (socket, _) = listener.accept().await.unwrap();
        let mut socket = BufReader::new(socket);
        let mut line = String::new();
        socket.read_line(&mut line).await.unwrap();
        assert_eq!(line, "POST /v1/responses HTTP/1.1\r\n");
        socket
    };
    let socket = tokio::select! {
        result = &mut operation => panic!("format operation ended before interruption: {result:?}"),
        socket = tokio::time::timeout(Duration::from_secs(4), received) => socket.unwrap(),
    };
    drop(operation);
    drop(socket);
    store.close().await;

    let store = Arc::new(Generation2Store::open(&root).await.unwrap());
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    assert!(driver
        .execute_model_format(&review_id, &command, true, &driver.operation_context())
        .await
        .is_err());
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT u.status, h.held FROM resource_dispatch_claims c
         JOIN resource_usage_facts u USING(execution_id)
         JOIN resource_probe_holds h USING(execution_id)",
    )
    .fetch_all(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [("Unknown".to_string(), i64::from(profile.context_limit))]
    );
    let approvals: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_probe_approvals")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(approvals, 1);
    assert!(
        tokio::time::timeout(Duration::from_millis(200), listener.accept())
            .await
            .is_err()
    );
    drop(driver);
    let store = Arc::try_unwrap(store).ok().unwrap();
    store.close().await;
    assert_eq!(
        root.canonicalize().unwrap().parent(),
        Some(parent.as_path())
    );
    std::fs::remove_dir_all(root).unwrap();
}
