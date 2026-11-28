use mederium_domain::{
    budget::{CachePricing, MoneyBound, Pricing, TokenPrices, TokenUsage},
    Error,
};

#[test]
fn guaranteed_money_bounds_cover_cache_partitions_and_per_bucket_rounding() {
    for rate in [1, 3, 999_999, 1_000_000, 1_000_001] {
        for cached_rate in [0, 1, 3, 999_999].into_iter().filter(|v| *v <= rate) {
            let pricing = Pricing::Tokens(
                TokenPrices::new(rate, 1, CachePricing::Discount(cached_rate), 0).unwrap(),
            );
            for input in 0..10 {
                let Some(MoneyBound::Tokens(bound)) =
                    pricing.reservation_bound(input, 4, true).unwrap()
                else {
                    panic!("token bound required");
                };
                let unknown = Pricing::Tokens(
                    TokenPrices::new(rate, 1, CachePricing::UnknownDiscount, 0).unwrap(),
                );
                let Some(MoneyBound::Tokens(unknown_bound)) =
                    unknown.reservation_bound(input, 4, true).unwrap()
                else {
                    panic!("token bound required");
                };
                for cached in 0..=input {
                    for output in 0..=4 {
                        let usage = TokenUsage::new(input, output, Some(cached), None).unwrap();
                        let fee = pricing
                            .settlement_money(true, Some(usage))
                            .unwrap()
                            .unwrap();
                        assert!(fee<=bound&&fee<=unknown_bound,"rate={rate},cached_rate={cached_rate},input={input},cached={cached},output={output}");
                    }
                }
            }
        }
    }
}

#[test]
fn cache_and_reasoning_are_subsets_not_additional_consumption() {
    let usage = TokenUsage::new(100, 50, Some(40), Some(20)).unwrap();
    assert_eq!(usage.total_tokens().unwrap(), 150);
    assert!(TokenUsage::new(100, 50, Some(101), None).is_err());
    assert!(TokenUsage::new(100, 50, None, Some(51)).is_err());
    assert!(TokenUsage::new(-1, 50, None, None).is_err());
    assert_eq!(
        TokenUsage::new(i64::MAX, 1, None, None)
            .unwrap()
            .total_tokens(),
        Err(Error::Overflow)
    );
}

#[test]
fn token_estimate_never_anticipates_cache_discounts_and_actual_details_are_not_double_counted() {
    let pricing = Pricing::Tokens(
        TokenPrices::new(
            1_000_000_000,
            2_000_000_000,
            CachePricing::Discount(500_000_000),
            100,
        )
        .unwrap(),
    );
    assert_eq!(
        pricing.reservation_bound(100, 50, true).unwrap(),
        Some(MoneyBound::Tokens(200_100))
    );
    let usage = TokenUsage::new(100, 50, Some(40), Some(20)).unwrap();
    assert_eq!(
        pricing.settlement_money(true, Some(usage)).unwrap(),
        Some(180_100)
    );
    assert_eq!(
        pricing.reservation_bound(100, 50, false),
        Err(Error::GateClosed)
    );
}

#[test]
fn incomplete_cache_evidence_or_unknown_prices_keep_money_unknown_instead_of_zero() {
    let discount = Pricing::Tokens(
        TokenPrices::new(1_000_000_000, 2_000_000_000, CachePricing::Discount(0), 0).unwrap(),
    );
    assert_eq!(
        discount
            .settlement_money(true, Some(TokenUsage::new(100, 50, None, None).unwrap()))
            .unwrap(),
        None
    );
    let unknown = Pricing::Tokens(
        TokenPrices::new(
            1_000_000_000,
            2_000_000_000,
            CachePricing::UnknownDiscount,
            0,
        )
        .unwrap(),
    );
    assert_eq!(
        unknown
            .settlement_money(
                true,
                Some(TokenUsage::new(100, 50, Some(40), None).unwrap())
            )
            .unwrap(),
        None
    );
    assert_eq!(
        unknown
            .settlement_money(true, Some(TokenUsage::new(100, 50, Some(0), None).unwrap()))
            .unwrap(),
        Some(200_000)
    );
    assert_eq!(
        Pricing::Unknown.reservation_bound(100, 50, true),
        Err(Error::GateClosed)
    );
    assert_eq!(Pricing::Unknown.settlement_money(true, None).unwrap(), None);
}

#[test]
fn fixed_request_prices_work_without_token_bounds_but_require_transport_evidence_to_settle() {
    let pricing = Pricing::FixedRequest(123);
    assert_eq!(
        pricing.reservation_bound(100, 50, false).unwrap(),
        Some(MoneyBound::FixedRequest(123))
    );
    assert_eq!(pricing.settlement_money(true, None).unwrap(), Some(123));
    assert_eq!(pricing.settlement_money(false, None).unwrap(), None);
    assert!(Pricing::FixedRequest(0)
        .reservation_bound(100, 50, false)
        .is_err());
    assert_eq!(
        Pricing::VerifiedNoCharge
            .reservation_bound(100, 50, false)
            .unwrap(),
        None
    );
    assert_eq!(
        Pricing::VerifiedNoCharge
            .settlement_money(false, None)
            .unwrap(),
        Some(0)
    );
}

#[test]
fn each_billing_bucket_rounds_up_without_float_or_unrepresentable_credit() {
    let pricing = Pricing::Tokens(TokenPrices::new(1, 1, CachePricing::NoDiscount, 0).unwrap());
    assert_eq!(
        pricing.reservation_bound(1, 1, true).unwrap(),
        Some(MoneyBound::Tokens(2))
    );
    assert_eq!(
        pricing
            .settlement_money(true, Some(TokenUsage::new(1, 1, None, None).unwrap()))
            .unwrap(),
        Some(2)
    );
    let huge =
        Pricing::Tokens(TokenPrices::new(i64::MAX, i64::MAX, CachePricing::NoDiscount, 0).unwrap());
    assert_eq!(
        huge.reservation_bound(i64::MAX, i64::MAX, true),
        Err(Error::Overflow)
    );
    assert!(TokenPrices::new(-1, 1, CachePricing::NoDiscount, 0).is_err());
    assert!(TokenPrices::new(1, 1, CachePricing::Discount(2), 0).is_err());
    assert!(TokenPrices::new(0, 0, CachePricing::NoDiscount, 0).is_err());
}
