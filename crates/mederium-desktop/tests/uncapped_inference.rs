#![allow(dead_code)]
include!("support/inference_fixture.rs");
use mederium_desktop::{
    money_policy::MoneyPolicyChoice,
    response_contract::{ParsedResponse, UsageEvidence},
};
struct FixturePermit;
impl mederium_desktop::dispatch_permit::DispatchPermit for FixturePermit {
    fn is_current(&self) -> bool {
        true
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}
#[tokio::test]
async fn uncapped_unknown_tariff_and_missing_usage_settle_only_one_request() {
    let (s, world, id, _profile, mut spec, route, activity) = binding_fixture().await;
    spec.spec.pricing = PricingDto::Unknown;
    s.save_model_contract(&uuid::Uuid::new_v4().to_string(), &spec, 100)
        .await
        .unwrap();
    let owner = InferenceOwner::ConnectionTest {
        world_id: world.clone(),
        profile_id: id.clone(),
    };
    assert!(s
        .prepare_inference(&test_request(), &owner, &route, 100)
        .await
        .is_err());
    s.save_money_policy(
        &uuid::Uuid::new_v4().to_string(),
        &MoneyPolicyChoice {
            world_id: world.clone(),
            profile_id: Some(id.clone()),
            mode: "Uncapped".into(),
            revision: 0,
            confirmed: true,
            profile_revision: Some(1),
            connection_revision: Some(1),
            contract_revision: Some(2),
        },
        100,
    )
    .await
    .unwrap();
    let prepared = s
        .prepare_inference(&test_request(), &owner, &route, 100)
        .await
        .unwrap();
    let execution = prepared.execution_id().to_owned();
    s.reserve_prepared_inference(&prepared, 100).await.unwrap();
    s.record_bound_send_intent(&prepared, 100).await.unwrap();
    let claim = s
        .claim_bound_dispatch(&execution, &route, 100)
        .await
        .unwrap();
    s.record_native_response(
        &claim,
        200,
        &ParsedResponse {
            reported_fee_nano_usd: None,
            result: Ok(
                r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"fictional bird"}"#.into(),
            ),
            usage: UsageEvidence::Missing,
            unsupported_billing: false,
            billing_rejection: Default::default(),
        },
    )
    .await
    .unwrap();
    assert_eq!(s.balance(&activity).await.unwrap(), (10, 1, 0));
    assert_eq!(s.execution_money_total(&execution).await.unwrap(), None);
    let fees = s.fee_summary().await.unwrap();
    assert_eq!(fees.known_nano_usd, "0");
    assert_eq!(fees.unknown_requests, 1);
    let known = s
        .prepare_inference(&test_request(), &owner, &route, 100)
        .await
        .unwrap();
    s.reserve_prepared_inference(&known, 100).await.unwrap();
    s.record_bound_send_intent(&known, 100).await.unwrap();
    let known_claim = s
        .claim_bound_dispatch(known.execution_id(), &route, 100)
        .await
        .unwrap();
    s.record_native_response(
        &known_claim,
        200,
        &ParsedResponse {
            reported_fee_nano_usd: Some(7),
            result: Ok(r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"bird"}"#.into()),
            usage: UsageEvidence::Missing,
            unsupported_billing: false,
            billing_rejection: Default::default(),
        },
    )
    .await
    .unwrap();
    let mixed = s.fee_summary().await.unwrap();
    assert_eq!(mixed.known_nano_usd, "0.000000007");
    assert_eq!(mixed.unknown_requests, 1);

    assert!(s
        .connection_hold(&s.catalog().await.unwrap().connections[0].id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        s.claim_bound_dispatch(&execution, &route, 100).await.err(),
        Some(Error::AlreadySent)
    );
}
#[tokio::test]
async fn uncapped_consent_is_invalidated_by_new_contract_and_prepared_send_is_fenced() {
    let (s, world, id, _profile, mut spec, route, _) = binding_fixture().await;
    s.save_money_policy(
        &uuid::Uuid::new_v4().to_string(),
        &MoneyPolicyChoice {
            world_id: world.clone(),
            profile_id: Some(id.clone()),
            mode: "Uncapped".into(),
            revision: 0,
            confirmed: true,
            profile_revision: Some(1),
            connection_revision: Some(1),
            contract_revision: Some(1),
        },
        100,
    )
    .await
    .unwrap();
    let prepared = s
        .prepare_inference(
            &test_request(),
            &InferenceOwner::ConnectionTest {
                world_id: world.clone(),
                profile_id: id.clone(),
            },
            &route,
            100,
        )
        .await
        .unwrap();
    spec.spec.pricing = PricingDto::Unknown;
    s.save_model_contract(&uuid::Uuid::new_v4().to_string(), &spec, 100)
        .await
        .unwrap();
    assert!(s
        .money_policy(&world)
        .await
        .unwrap()
        .approved_profiles
        .is_empty());
    assert!(s.reserve_prepared_inference(&prepared, 100).await.is_err());
}
#[tokio::test]
async fn enabling_caps_counts_prior_known_spending_and_late_corrections_once() {
    let (s, world, id, _profile, _spec, route, activity) = binding_fixture().await;
    let choice = MoneyPolicyChoice {
        world_id: world.clone(),
        profile_id: Some(id.clone()),
        mode: "Uncapped".into(),
        revision: 0,
        confirmed: true,
        profile_revision: Some(1),
        connection_revision: Some(1),
        contract_revision: Some(1),
    };
    s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &choice, 100)
        .await
        .unwrap();
    let prepared = s
        .prepare_inference(
            &test_request(),
            &InferenceOwner::ConnectionTest {
                world_id: world.clone(),
                profile_id: id,
            },
            &route,
            100,
        )
        .await
        .unwrap();
    let execution = prepared.execution_id().to_owned();
    s.reserve_prepared_inference(&prepared, 100).await.unwrap();
    s.record_bound_send_intent(&prepared, 100).await.unwrap();
    let claim = s
        .claim_bound_dispatch(&execution, &route, 100)
        .await
        .unwrap();
    let mut response = ParsedResponse {
        reported_fee_nano_usd: None,
        result: Ok(r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"bird"}"#.into()),
        usage: UsageEvidence::Missing,
        unsupported_billing: false,
        billing_rejection: Default::default(),
    };
    s.record_native_response(&claim, 200, &response)
        .await
        .unwrap();
    let protected = MoneyPolicyChoice {
        mode: "Protected".into(),
        revision: 1,
        profile_id: None,
        ..choice
    };
    s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &protected, 100)
        .await
        .unwrap();
    for account in &IDS[1..] {
        assert_eq!(s.balance(account).await.unwrap().1, 3);
    }
    response.reported_fee_nano_usd = Some(5);
    s.record_bound_inference_evidence(&execution, 2, &response, true)
        .await
        .unwrap();
    s.record_bound_inference_evidence(&execution, 2, &response, true)
        .await
        .unwrap();
    for account in &IDS[1..] {
        assert_eq!(s.balance(account).await.unwrap().1, 5);
    }
    assert_eq!(s.balance(&activity).await.unwrap(), (10, 1, 0));
    assert_eq!(s.execution_money_total(&execution).await.unwrap(), Some(5));
}
#[tokio::test]
async fn uncapped_unknown_fees_cannot_be_ignored_when_enabling_caps() {
    let (s, world, id, _profile, mut spec, route, _) = binding_fixture().await;
    spec.spec.pricing = PricingDto::Unknown;
    s.save_model_contract(&uuid::Uuid::new_v4().to_string(), &spec, 100)
        .await
        .unwrap();
    let choice = MoneyPolicyChoice {
        world_id: world.clone(),
        profile_id: Some(id.clone()),
        mode: "Uncapped".into(),
        revision: 0,
        confirmed: true,
        profile_revision: Some(1),
        connection_revision: Some(1),
        contract_revision: Some(2),
    };
    s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &choice, 100)
        .await
        .unwrap();
    let prepared = s
        .prepare_inference(
            &test_request(),
            &InferenceOwner::ConnectionTest {
                world_id: world.clone(),
                profile_id: id,
            },
            &route,
            100,
        )
        .await
        .unwrap();
    s.reserve_prepared_inference(&prepared, 100).await.unwrap();
    s.record_bound_send_intent(&prepared, 100).await.unwrap();
    let claim = s
        .claim_bound_dispatch(prepared.execution_id(), &route, 100)
        .await
        .unwrap();
    s.record_native_response(
        &claim,
        200,
        &ParsedResponse {
            reported_fee_nano_usd: None,
            result: Ok("bird".into()),
            usage: UsageEvidence::Missing,
            unsupported_billing: false,
            billing_rejection: Default::default(),
        },
    )
    .await
    .unwrap();
    let protected = MoneyPolicyChoice {
        mode: "Protected".into(),
        revision: 1,
        profile_id: None,
        ..choice
    };
    assert_eq!(
        s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &protected, 100)
            .await,
        Err(Error::AccountingReviewRequired)
    );
    assert_eq!(s.money_policy(&world).await.unwrap().mode, "Uncapped");
    s.reconcile_execution(
        &uuid::Uuid::new_v4().to_string(),
        &mederium_desktop::reconciliation::ReconciliationInput {
            execution_id: prepared.execution_id().to_owned(),
            expected_revision: 1,
            source: mederium_desktop::reconciliation::ProofSource::BillingRecord,
            requests: None,
            tokens: None,
            money: Some("0.000000003".into()),
        },
        &FixturePermit,
    )
    .await
    .unwrap();
    s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &protected, 100)
        .await
        .unwrap();
    assert_eq!(s.money_policy(&world).await.unwrap().mode, "Protected");
    assert_eq!(s.fee_summary().await.unwrap().unknown_requests, 0);
}
#[tokio::test]
async fn age_keeps_tariffs_valid_but_explicit_unknown_change_still_needs_money_consent() {
    let (s, world, id, _profile, mut spec, route, _) = binding_fixture().await;
    if let PricingDto::FixedRequest { evidence, .. } = &mut spec.spec.pricing {
        evidence.expires_at_ms = 150;
    }
    s.save_model_contract(&uuid::Uuid::new_v4().to_string(), &spec, 100)
        .await
        .unwrap();
    let owner = InferenceOwner::ConnectionTest {
        world_id: world.clone(),
        profile_id: id.clone(),
    };
    let mut choice = MoneyPolicyChoice {
        world_id: world.clone(),
        profile_id: Some(id),
        mode: "Uncapped".into(),
        revision: 0,
        confirmed: true,
        profile_revision: Some(1),
        connection_revision: Some(1),
        contract_revision: Some(2),
    };
    s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &choice, 100)
        .await
        .unwrap();
    assert!(s
        .prepare_inference(&test_request(), &owner, &route, 200)
        .await
        .is_ok());
    // Age alone does not invalidate a tariff. An actual tariff change still
    // preserves the old version and requires consent for the new conditions.
    spec.revision = 2;
    spec.spec.pricing = PricingDto::Unknown;
    s.save_model_contract(&uuid::Uuid::new_v4().to_string(), &spec, 200)
        .await
        .unwrap();
    assert!(s
        .prepare_inference(&test_request(), &owner, &route, 200)
        .await
        .is_err());
    choice.revision = 1;
    choice.contract_revision = Some(3);
    s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &choice, 200)
        .await
        .unwrap();
    let prepared = s
        .prepare_inference(&test_request(), &owner, &route, 200)
        .await
        .unwrap();
    s.reserve_prepared_inference(&prepared, 200).await.unwrap();
    assert_eq!(
        s.frozen_execution_pricing(prepared.execution_id())
            .await
            .unwrap(),
        mederium_domain::budget::Pricing::Unknown
    );
}
#[tokio::test]
async fn consent_rejects_conditions_that_changed_after_the_confirmation_was_shown() {
    let (s, world, id, _profile, mut spec, _route, _) = binding_fixture().await;
    let choice = MoneyPolicyChoice {
        world_id: world.clone(),
        profile_id: Some(id.clone()),
        mode: "Uncapped".into(),
        revision: 0,
        confirmed: true,
        profile_revision: Some(1),
        connection_revision: Some(1),
        contract_revision: Some(1),
    };
    spec.spec.pricing = PricingDto::Unknown;
    s.save_model_contract(&uuid::Uuid::new_v4().to_string(), &spec, 100)
        .await
        .unwrap();
    assert_eq!(
        s.save_money_policy(&uuid::Uuid::new_v4().to_string(), &choice, 100)
            .await,
        Err(Error::StaleBudgetSnapshot)
    );
    assert_eq!(s.money_policy(&world).await.unwrap().mode, "Protected");
}
