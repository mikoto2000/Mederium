use mederium_desktop::{catalog::ProfileDto, model_contract::*};
use mederium_domain::{
    budget::{MoneyBound, Pricing},
    Error,
};

fn evidence() -> EvidenceDto {
    EvidenceDto {
        source: "manual: isolated fictitious server contract".into(),
        confirmed_at_ms: 100,
        expires_at_ms: 1000,
    }
}
fn fixture() -> (ProfileDto, ModelContractDto) {
    let profile = ProfileDto {
        id: uuid::Uuid::new_v4().to_string(),
        connection_id: uuid::Uuid::new_v4().to_string(),
        model_id: "fictitious-model".into(),
        context_limit: 8192,
        max_output: 1024,
        billing_class: "VerifiedNoCharge".into(),
        verification: "Manual".into(),
        source: "manual fixture".into(),
        confirmed_at: "1970-01-01T00:00:00Z".into(),
        revision: 1,
    };
    let contract = ModelContractDto {
        adapter: "CompatibleChatCompletions".into(),
        output_parameter: "max_tokens".into(),
        capabilities: evidence(),
        estimation: InputEstimationDto {
            policy: "UnverifiedUtf8Bytes".into(),
            bytes_per_token: 4,
            fixed_overhead_tokens: 100,
            safety_margin_tokens: 20,
            evidence: evidence(),
        },
        pricing: PricingDto::VerifiedNoCharge {
            evidence: evidence(),
        },
    };
    (profile, contract)
}
#[test]
fn verified_zero_price_is_distinct_from_missing_price_and_unverified_token_bound() {
    let (profile, mut contract) = fixture();
    let frozen = ValidatedModelContract::new(&profile, &contract, 200).unwrap();
    assert_eq!(frozen.pricing(), Pricing::VerifiedNoCharge);
    let estimate = frozen.estimate(401, 1024).unwrap();
    assert_eq!(estimate.input_tokens, 221);
    assert!(!estimate.token_bound_guaranteed);
    assert_eq!(estimate.max_money_nano_usd, None);
    contract.pricing = PricingDto::Unknown;
    assert_eq!(
        ValidatedModelContract::new(&profile, &contract, 200)
            .unwrap()
            .pricing(),
        Pricing::Unknown
    );
}
#[test]
fn expired_or_future_evidence_and_mismatched_billing_never_enable_a_model() {
    let (mut profile, mut contract) = fixture();
    assert!(matches!(
        ValidatedModelContract::new(&profile, &contract, 1000),
        Err(Error::GateClosed)
    ));
    assert!(matches!(
        ValidatedModelContract::new(&profile, &contract, 99),
        Err(Error::GateClosed)
    ));
    contract.capabilities.source.clear();
    assert!(ValidatedModelContract::new(&profile, &contract, 200).is_err());
    contract.capabilities = evidence();
    profile.billing_class = "Paid".into();
    assert!(ValidatedModelContract::new(&profile, &contract, 200).is_err());
    contract.pricing = PricingDto::FixedRequest {
        money_per_request: "0.000000003".into(),
        evidence: evidence(),
    };
    let frozen = ValidatedModelContract::new(&profile, &contract, 200).unwrap();
    assert_eq!(
        frozen.estimate(100, 1024).unwrap().max_money_nano_usd,
        Some(MoneyBound::FixedRequest(3))
    );
    assert!(frozen.estimate(1024 * 1024 + 1, 1024).is_err());
    assert!(frozen.estimate(100, 1025).is_err());
    profile.verification = "Unknown".into();
    assert!(matches!(
        ValidatedModelContract::new(&profile, &contract, 200),
        Err(Error::GateClosed)
    ));
}
#[test]
fn tariff_is_frozen_and_arbitrary_provider_contracts_are_not_silently_accepted() {
    let (mut profile, mut contract) = fixture();
    profile.billing_class = "Paid".into();
    contract.pricing = PricingDto::FixedRequest {
        money_per_request: "0.25".into(),
        evidence: evidence(),
    };
    let frozen = ValidatedModelContract::new(&profile, &contract, 200).unwrap();
    contract.pricing = PricingDto::FixedRequest {
        money_per_request: "0.5".into(),
        evidence: evidence(),
    };
    assert_eq!(frozen.pricing(), Pricing::FixedRequest(250000000));
    contract.output_parameter = "unbounded_output".into();
    assert!(ValidatedModelContract::new(&profile, &contract, 200).is_err());
    contract.output_parameter = "max_tokens".into();
    contract.adapter = "Responses".into();
    assert!(ValidatedModelContract::new(&profile, &contract, 200).is_err());
}

#[test]
fn every_basis_expires_independently_and_ui_cannot_assert_a_guaranteed_bound() {
    let (profile, contract) = fixture();
    for field in 0..3 {
        let mut candidate = contract.clone();
        match field {
            0 => candidate.capabilities.expires_at_ms = 150,
            1 => candidate.estimation.evidence.expires_at_ms = 150,
            _ => {
                candidate.pricing = PricingDto::VerifiedNoCharge {
                    evidence: EvidenceDto {
                        expires_at_ms: 150,
                        ..evidence()
                    },
                }
            }
        }
        assert!(matches!(
            ValidatedModelContract::new(&profile, &candidate, 200),
            Err(Error::GateClosed)
        ));
    }
    let mut json = serde_json::to_value(&contract).unwrap();
    json["estimation"]["tokenBoundGuaranteed"] = true.into();
    assert!(serde_json::from_value::<ModelContractDto>(json).is_err());
    let mut candidate = contract;
    candidate.estimation.policy = "GuaranteedByCheckbox".into();
    assert!(ValidatedModelContract::new(&profile, &candidate, 200).is_err());
}

#[test]
fn token_pricing_needs_all_components_and_never_uses_unverified_estimates_for_paid_reservation() {
    let (mut profile, mut contract) = fixture();
    profile.billing_class = "Paid".into();
    contract.pricing = PricingDto::Tokens {
        input_per_million: "2".into(),
        output_per_million: "8".into(),
        cache: CachePricingDto::Discount {
            money_per_million: "1".into(),
        },
        request_fee: "0".into(),
        rounding: "PerBucketCeilingNanoUsd".into(),
        all_charged_components_known: true,
        evidence: evidence(),
    };
    let frozen = ValidatedModelContract::new(&profile, &contract, 200).unwrap();
    let estimate = frozen.estimate(100, 1024).unwrap();
    assert!(!estimate.token_bound_guaranteed);
    assert_eq!(estimate.max_money_nano_usd, None);
    if let PricingDto::Tokens {
        all_charged_components_known,
        ..
    } = &mut contract.pricing
    {
        *all_charged_components_known = false;
    }
    assert!(matches!(
        ValidatedModelContract::new(&profile, &contract, 200),
        Err(Error::GateClosed)
    ));
    if let PricingDto::Tokens {
        cache,
        all_charged_components_known,
        ..
    } = &mut contract.pricing
    {
        *all_charged_components_known = true;
        *cache = CachePricingDto::Discount {
            money_per_million: "3".into(),
        };
    }
    assert!(ValidatedModelContract::new(&profile, &contract, 200).is_err());
}

#[test]
fn exact_responses_policy_requires_native_count_and_never_uses_utf8_estimation() {
    use mederium_desktop::input_token_count::parse_input_count;
    let (mut profile, mut contract) = fixture();
    profile.billing_class = "Paid".into();
    profile.model_id = "fixture-2026-03-17".into();
    contract.adapter = "OpenAIResponses".into();
    contract.output_parameter = "max_output_tokens".into();
    contract.estimation.policy = "OpenAIExactInputTokens".into();
    contract.estimation.bytes_per_token = 0;
    contract.estimation.fixed_overhead_tokens = 0;
    contract.estimation.safety_margin_tokens = 0;
    contract.pricing = PricingDto::Tokens {
        input_per_million: "2".into(),
        output_per_million: "8".into(),
        cache: CachePricingDto::NoDiscount,
        request_fee: "0".into(),
        rounding: "PerBucketCeilingNanoUsd".into(),
        all_charged_components_known: true,
        evidence: evidence(),
    };
    for alias in [
        "fixture",
        "fixture-latest",
        "fixture-2026-02-30",
        "fixture-2026-03-17-latest",
        "2026-03-17",
    ] {
        let mut moving = profile.clone();
        moving.model_id = alias.into();
        assert!(matches!(
            ValidatedModelContract::new(&moving, &contract, 200),
            Err(Error::GateClosed)
        ));
    }
    let validated = ValidatedModelContract::new(&profile, &contract, 200).unwrap();
    assert!(validated.requires_input_count());
    assert!(validated.supports_exact_count_at("https://api.openai.com/v1"));
    for unsupported in [
        "http://api.openai.com/v1",
        "https://proxy.example/v1",
        "https://api.openai.com:8443/v1",
        "https://api.openai.com/v1/elsewhere",
        "https://api.openai.com.evil.example/v1",
        "https://user@api.openai.com/v1",
    ] {
        assert!(!validated.supports_exact_count_at(unsupported));
    }
    assert!(matches!(
        validated.estimate(1, 1024),
        Err(Error::GateClosed)
    ));
    let count =
        parse_input_count(br#"{"object":"response.input_tokens","input_tokens":300}"#).unwrap();
    let estimate = validated.estimate_from_count(&count, 1024).unwrap();
    assert_eq!(estimate.input_tokens, 300);
    assert_eq!(estimate.max_output_tokens, 1024);
    assert!(estimate.token_bound_guaranteed);
    assert_eq!(
        estimate.max_money_nano_usd,
        Some(MoneyBound::Tokens(8_792_000))
    );
    assert!(validated.estimate_from_count(&count, 1025).is_err());
    let overflow = parse_input_count(
        br#"{"object":"response.input_tokens","input_tokens":9223372036854775807}"#,
    )
    .unwrap();
    assert!(matches!(
        validated.estimate_from_count(&overflow, 1),
        Err(Error::Overflow)
    ));
    let too_large =
        parse_input_count(br#"{"object":"response.input_tokens","input_tokens":8192}"#).unwrap();
    assert!(matches!(
        validated.estimate_from_count(&too_large, 1),
        Err(Error::InvalidInput)
    ));
    for field in 0..5 {
        let mut invalid = contract.clone();
        match field {
            0 => invalid.adapter = "CompatibleChatCompletions".into(),
            1 => invalid.output_parameter = "max_tokens".into(),
            2 => invalid.estimation.bytes_per_token = 4,
            3 => invalid.estimation.fixed_overhead_tokens = 1,
            _ => invalid.estimation.safety_margin_tokens = 1,
        }
        assert!(ValidatedModelContract::new(&profile, &invalid, 200).is_err());
    }
    let (profile, legacy) = fixture();
    let legacy = ValidatedModelContract::new(&profile, &legacy, 200).unwrap();
    assert!(!legacy.requires_input_count());
    assert!(!legacy.supports_exact_count_at("https://api.openai.com/v1"));
    assert!(legacy.estimate_from_count(&count, 1).is_err());
}
