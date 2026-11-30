include!("support/inference_fixture.rs");
use mederium_desktop::response_contract::parse_chat_response;
#[tokio::test]
async fn registering_exact_count_policy_alone_cannot_reserve_or_claim_an_execution() {
    let (store, world, profile_id, mut profile, mut setting, route, _) = binding_fixture().await;
    profile.model_id = "fixture-2026-03-17".into();
    store.save_profile(profile).await.unwrap();
    setting.profile_revision = 2;
    setting.spec.adapter = "OpenAIResponses".into();
    setting.spec.output_parameter = "max_output_tokens".into();
    setting.spec.estimation.policy = "OpenAIExactInputTokens".into();
    setting.spec.estimation.bytes_per_token = 0;
    setting.spec.estimation.fixed_overhead_tokens = 0;
    setting.spec.estimation.safety_margin_tokens = 0;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    let before = freeze(&store).await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    assert!(matches!(
        store.prepare_inference(&request, &owner, &route, 100).await,
        Err(Error::GateClosed)
    ));
    assert_eq!(
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    assert_eq!(freeze(&store).await, before);
    assert!(store.accounting_executions().await.unwrap().is_empty());
}
#[tokio::test]
async fn unsupported_paid_billing_keeps_money_unknown_and_blocks_the_connection() {
    let (store, world, profile_id, profile, mut setting, route, activity) = binding_fixture().await;
    let _before = freeze(&store).await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    store
        .record_bound_send_intent(&prepared, 100)
        .await
        .unwrap();
    let claim = store
        .claim_bound_dispatch(&request.execution_id, &route, 100)
        .await
        .unwrap();
    let response=parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1,"new_billed_component":1}}"#);
    assert!(response.unsupported_billing);
    store
        .record_native_response(&claim, 200, &response)
        .await
        .unwrap();
    assert!(store
        .connection_hold(&profile.connection_id)
        .await
        .unwrap()
        .is_some_and(|hold| hold.active));
    assert!(matches!(
        store.load_validated_model_contract(&profile.id, 100).await,
        Err(Error::GateClosed)
    ));
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
    for id in &IDS[1..] {
        assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
    }
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        None
    );
    setting.spec.capabilities.source = "manual fixture reconfirmed after billing failure".into();
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    store
        .load_validated_model_contract(&profile.id, 100)
        .await
        .unwrap();
    assert_eq!(store.balance(IDS[1]).await.unwrap(), (10, 0, 3));
    assert!(store
        .connection_hold(&profile.connection_id)
        .await
        .unwrap()
        .is_some_and(|hold| hold.active));
}
#[tokio::test]
async fn recovering_unfinished_native_dispatch_holds_the_connection_only_once() {
    let (store, world, profile_id, profile, _, route, activity) = binding_fixture().await;
    let before = freeze(&store).await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    store
        .record_bound_send_intent(&prepared, 100)
        .await
        .unwrap();
    store
        .claim_bound_dispatch(&request.execution_id, &route, 100)
        .await
        .unwrap();
    for _ in 0..2 {
        store.recover().await.unwrap();
        let hold = store
            .connection_hold(&profile.connection_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(hold.revision, 1);
        assert_eq!(hold.reason, "RecoveredUnknown");
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
        assert!(matches!(
            store
                .prepare_approved_inference(&test_request(), &owner, 100)
                .await,
            Err(Error::GateClosed)
        ));
    }
    for account in before.into_iter().skip(1) {
        assert_eq!(
            store.balance(&account.account_id).await.unwrap(),
            (10, 0, 3)
        );
    }
}
#[tokio::test]
async fn credential_preflight_failure_is_known_zero_but_keeps_a_durable_connection_hold() {
    use mederium_desktop::transport::TransportFailure;
    let (store, world, profile_id, profile, _, route, activity) = binding_fixture().await;
    let before = freeze(&store).await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    for _ in 0..2 {
        store
            .record_native_preflight_failure(&prepared, TransportFailure::CredentialUnavailable)
            .await
            .unwrap();
    }
    assert_eq!(
        store.cancel_bound_before_claim(&prepared).await,
        Err(Error::Conflict)
    );
    let hold = store
        .connection_hold(&profile.connection_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(hold.revision, 1);
    assert_eq!(hold.reason, "CredentialUnavailable");
    assert_eq!(
        store.record_bound_send_intent(&prepared, 100).await,
        Err(Error::GateClosed)
    );
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        Some(0)
    );
    for account in before {
        assert_eq!(
            store.balance(&account.account_id).await.unwrap(),
            (10, 0, 0)
        );
    }
}
#[tokio::test]
async fn transport_hold_survives_recovery_and_blocks_prepared_and_new_executions() {
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    let (store, world, profile_id, profile, _, route, _) = binding_fixture().await;
    let before = freeze(&store).await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let first = test_request();
    let next = test_request();
    let prepared = store
        .prepare_inference(&first, &owner, &route, 100)
        .await
        .unwrap();
    let pending = store
        .prepare_inference(&next, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    store
        .record_bound_send_intent(&prepared, 100)
        .await
        .unwrap();
    let claim = store
        .claim_bound_dispatch(&first.execution_id, &route, 100)
        .await
        .unwrap();
    let failure = TransportError {
        kind: TransportFailure::Connect,
        evidence: RequestEvidence::Unknown,
    };
    store.record_native_failure(&claim, &failure).await.unwrap();
    let hold = store
        .connection_hold(&profile.connection_id)
        .await
        .unwrap()
        .unwrap();
    assert!(hold.active);
    assert_eq!(hold.revision, 1);
    store.record_native_failure(&claim, &failure).await.unwrap();
    store.recover().await.unwrap();
    assert_eq!(
        store
            .connection_hold(&profile.connection_id)
            .await
            .unwrap()
            .unwrap()
            .revision,
        1
    );
    assert!(matches!(
        store.prepare_approved_inference(&next, &owner, 100).await,
        Err(Error::GateClosed)
    ));
    assert_eq!(
        store.reserve_prepared_inference(&pending, 100).await,
        Err(Error::GateClosed)
    );
    for account in before.into_iter().skip(1) {
        assert_eq!(
            store.balance(&account.account_id).await.unwrap(),
            (10, 0, 3)
        );
    }
}
#[tokio::test]
async fn profile_or_tariff_change_makes_the_whole_reservation_stale() {
    let (store, world, profile_id, _, mut setting, route, activity) = binding_fixture().await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    setting.spec.pricing = PricingDto::FixedRequest {
        money_per_request: "0.000000008".into(),
        evidence: basis(),
    };
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    assert!(matches!(
        store.reserve_prepared_inference(&prepared, 100).await,
        Err(Error::StaleBudgetSnapshot)
    ));
    assert_eq!(store.balance(&activity).await.unwrap().2, 0);
    for entry in freeze(&store).await {
        assert_eq!(store.balance(&entry.account_id).await.unwrap().2, 0);
    }
}
#[tokio::test]
async fn archived_fee_survives_unknown_recovery_new_model_tariff_and_expiry() {
    let (store, world, profile_id, mut profile, mut setting, route, activity) =
        binding_fixture().await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    assert!(matches!(
        store.reserve_prepared_inference(&prepared, 100).await,
        Err(Error::Conflict)
    ));
    store
        .record_send_intent(&request.execution_id)
        .await
        .unwrap();
    store.recover().await.unwrap();
    profile.model_id = "edited".into();
    store.save_profile(profile).await.unwrap();
    setting.profile_revision = 2;
    setting.spec.pricing = PricingDto::FixedRequest {
        money_per_request: "0.000000008".into(),
        evidence: basis(),
    };
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    assert!(matches!(
        store.load_validated_model_contract(&setting.id, 2000).await,
        Err(Error::GateClosed)
    ));
    assert_eq!(
        store
            .frozen_execution_pricing(&request.execution_id)
            .await
            .unwrap(),
        mederium_domain::budget::Pricing::FixedRequest(3)
    );
    let response=parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    store
        .record_bound_inference_evidence(&request.execution_id, 1, &response, true)
        .await
        .unwrap();
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
    for id in &IDS[1..] {
        assert_eq!(store.balance(id).await.unwrap(), (10, 3, 0));
    }
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        Some(3)
    );
}
#[tokio::test]
async fn new_consent_invalidates_a_prepared_execution_and_owner_purpose_cannot_be_swapped() {
    let (store, world, profile_id, profile, _, route, activity) = binding_fixture().await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let mut request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    let service = RouteConsentService::new();
    let review = service
        .review(&store, &profile.connection_id, 1, &route, 2)
        .await
        .unwrap();
    service
        .approve(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::BodyOnly,
            &route,
            3,
        )
        .await
        .unwrap();
    assert!(matches!(
        store.reserve_prepared_inference(&prepared, 100).await,
        Err(Error::StaleBudgetSnapshot)
    ));
    request.purpose = Purpose::Decision;
    assert!(matches!(
        store.prepare_inference(&request, &owner, &route, 100).await,
        Err(Error::InvalidInput)
    ));
    assert_eq!(store.balance(&activity).await.unwrap().2, 0);
}

#[tokio::test]
async fn agent_profile_and_frozen_turn_membership_choose_the_activity_owner() {
    use mederium_domain::turn::Lifecycle;
    use mederium_engine::turn::{AgentInput, TurnSnapshot};
    let (store, _, profile_id, _, _, route, test_activity) = binding_fixture().await;
    let mut agents = store.catalog().await.unwrap().agents;
    let first = agents[0].id.clone();
    let other = agents[1].id.clone();
    for agent in &mut agents[..2] {
        agent.model_profile_id = Some(profile_id.clone());
        store.save_agent_dto(agent.clone()).await.unwrap();
    }
    store
        .set_member("join-fixture", &first, true, 0)
        .await
        .unwrap();
    store
        .save_lifecycle(Lifecycle::Running, true)
        .await
        .unwrap();
    let turn = uuid::Uuid::new_v4().to_string();
    store
        .begin_simulation_turn(
            &turn,
            &TurnSnapshot {
                world: "fictional world".into(),
                place: "fictional place".into(),
                agents: vec![AgentInput {
                    current_activity: None,
                    id: first.clone(),
                    name: "fixture".into(),
                    soul: "fictional soul".into(),
                    energy: 100,
                    can_decide: true,
                    can_speak: true,
                    experiences: vec![],
                }],
            },
        )
        .await
        .unwrap();
    let mut request = test_request();
    request.purpose = Purpose::Decision;
    let inactive = InferenceOwner::Agent {
        agent_id: other,
        turn_id: Some(turn.clone()),
    };
    assert!(matches!(
        store
            .prepare_inference(&request, &inactive, &route, 100)
            .await,
        Err(Error::GateClosed)
    ));
    let active = InferenceOwner::Agent {
        agent_id: first,
        turn_id: Some(turn),
    };
    let prepared = store
        .prepare_inference(&request, &active, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    assert_eq!(store.balance(IDS[0]).await.unwrap(), (10, 0, 1));
    assert_eq!(store.balance(&test_activity).await.unwrap(), (10, 0, 0));
}

#[tokio::test]
async fn dispatch_claim_is_durable_once_only_and_recovery_never_resends_it() {
    let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    assert!(matches!(
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await,
        Err(Error::GateClosed)
    ));
    store
        .record_send_intent(&request.execution_id)
        .await
        .unwrap();
    let claim = store
        .claim_bound_dispatch(&request.execution_id, &route, 100)
        .await
        .unwrap();
    assert_eq!(claim.execution_id(), request.execution_id);
    assert!(matches!(
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await,
        Err(Error::AlreadySent)
    ));
    store.recover().await.unwrap();
    assert!(matches!(
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await,
        Err(Error::AlreadySent)
    ));
    assert_eq!(
        store
            .reservation_state(&request.execution_id, &activity)
            .await
            .unwrap(),
        "Unknown"
    );
    assert_eq!(store.balance(&activity).await.unwrap().2, 1);
}

#[tokio::test]
async fn profile_and_network_are_rechecked_after_send_intent_without_releasing_unknowns() {
    let (store, world, profile_id, mut profile, _, route, activity) = binding_fixture().await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    store
        .record_send_intent(&request.execution_id)
        .await
        .unwrap();
    let changed = RouteSnapshot::new(
        route.base_url(),
        route.addresses(),
        "different-network",
        route.interface(),
    )
    .unwrap();
    assert!(matches!(
        store
            .claim_bound_dispatch(&request.execution_id, &changed, 100)
            .await,
        Err(Error::GateClosed)
    ));
    profile.model_id = "edited-after-intent".into();
    store.save_profile(profile).await.unwrap();
    assert!(matches!(
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await,
        Err(Error::StaleBudgetSnapshot)
    ));
    assert_eq!(store.balance(&activity).await.unwrap().2, 1);
    for id in &IDS[1..] {
        assert_eq!(store.balance(id).await.unwrap().2, 3);
    }
}

#[tokio::test]
async fn verified_header_fact_settles_only_the_known_request_and_survives_recovery() {
    let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let request = test_request();
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    store
        .record_send_intent(&request.execution_id)
        .await
        .unwrap();
    let claim = store
        .claim_bound_dispatch(&request.execution_id, &route, 100)
        .await
        .unwrap();
    store.record_native_headers(&claim, 200).await.unwrap();
    store.record_native_headers(&claim, 200).await.unwrap();
    assert!(matches!(
        store.record_native_headers(&claim, 201).await,
        Err(Error::Conflict)
    ));
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
    for id in &IDS[1..] {
        assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
    }
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        None
    );
    store.recover().await.unwrap();
    assert_eq!(
        store
            .reservation_state(&request.execution_id, &activity)
            .await
            .unwrap(),
        "Settled"
    );
    for id in &IDS[1..] {
        assert_eq!(
            store
                .reservation_state(&request.execution_id, id)
                .await
                .unwrap(),
            "Unknown"
        );
    }
    let response=parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
    store
        .record_bound_inference_evidence(&request.execution_id, 1, &response, true)
        .await
        .unwrap();
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
    for id in &IDS[1..] {
        assert_eq!(store.balance(id).await.unwrap(), (10, 3, 0));
    }
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        Some(3)
    );
}

#[tokio::test]
async fn proven_cancellation_before_a_claim_releases_all_origins_and_records_zero_fee() {
    for record_intent in [false, true] {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let request = test_request();
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        if record_intent {
            store
                .record_send_intent(&request.execution_id)
                .await
                .unwrap();
        }
        store.cancel_bound_before_claim(&prepared).await.unwrap();
        store.cancel_bound_before_claim(&prepared).await.unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 0, 0));
        }
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(0)
        );
        assert!(matches!(
            store
                .claim_bound_dispatch(&request.execution_id, &route, 100)
                .await,
            Err(Error::GateClosed)
        ));
    }
}

#[tokio::test]
async fn unknown_transport_cannot_be_downgraded_to_unsent_and_headers_preserve_known_quantities() {
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    for has_headers in [false, true] {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let request = test_request();
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_send_intent(&request.execution_id)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        if has_headers {
            store.record_native_headers(&claim, 200).await.unwrap();
        }
        let failure = TransportError {
            kind: TransportFailure::BodyIdleTimeout,
            evidence: if has_headers {
                RequestEvidence::ResponseHeaders { status: 200 }
            } else {
                RequestEvidence::Unknown
            },
        };
        store.record_native_failure(&claim, &failure).await.unwrap();
        store.record_native_failure(&claim, &failure).await.unwrap();
        let false_unsent = TransportError {
            kind: TransportFailure::Cancelled,
            evidence: RequestEvidence::NotDispatched,
        };
        assert!(matches!(
            store.record_native_failure(&claim, &false_unsent).await,
            Err(Error::Conflict)
        ));
        assert!(matches!(
            store.cancel_bound_before_claim(&prepared).await,
            Err(Error::Conflict)
        ));
        if has_headers {
            assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
            for id in &IDS[1..] {
                assert_eq!(store.balance(id).await.unwrap(), (10, 3, 0));
            }
            assert_eq!(
                store
                    .execution_money_total(&request.execution_id)
                    .await
                    .unwrap(),
                Some(3)
            );
        } else {
            assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
            for id in &IDS[1..] {
                assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
            }
            assert_eq!(
                store
                    .execution_money_total(&request.execution_id)
                    .await
                    .unwrap(),
                None
            );
        }
    }
}

#[tokio::test]
async fn final_response_and_claimed_unsent_proof_are_idempotent_and_mutually_exclusive() {
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    for unsent in [false, true] {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let request = test_request();
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_send_intent(&request.execution_id)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        let response=parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        let cancellation = TransportError {
            kind: TransportFailure::Cancelled,
            evidence: RequestEvidence::NotDispatched,
        };
        if unsent {
            store
                .record_native_failure(&claim, &cancellation)
                .await
                .unwrap();
            store
                .record_native_failure(&claim, &cancellation)
                .await
                .unwrap();
            assert!(matches!(
                store.record_native_response(&claim, 200, &response).await,
                Err(Error::Conflict)
            ));
            assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
            assert_eq!(
                store
                    .execution_money_total(&request.execution_id)
                    .await
                    .unwrap(),
                Some(0)
            );
        } else {
            store
                .record_native_response(&claim, 200, &response)
                .await
                .unwrap();
            store
                .record_native_response(&claim, 200, &response)
                .await
                .unwrap();
            assert!(matches!(
                store.record_native_failure(&claim, &cancellation).await,
                Err(Error::Conflict)
            ));
            assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
            assert_eq!(
                store
                    .execution_money_total(&request.execution_id)
                    .await
                    .unwrap(),
                Some(3)
            );
        }
    }
}
