use mederium_desktop::budget_amounts::{format_budget_amount, parse_budget_amount};
use mederium_domain::{budget::BudgetUnit, Error};

#[test]
fn money_is_exact_to_nano_usd_including_values_beyond_javascript_integer_precision() {
    for (input, amount, display) in [
        ("0", 0, "0"),
        ("0.000000001", 1, "0.000000001"),
        ("1.234567890", 1_234_567_890, "1.23456789"),
        ("9223372036.854775807", i64::MAX, "9223372036.854775807"),
    ] {
        assert_eq!(
            parse_budget_amount(BudgetUnit::MoneyNanoUsd, input),
            Ok(amount)
        );
        assert_eq!(
            format_budget_amount(BudgetUnit::MoneyNanoUsd, amount),
            display
        );
        let json =
            serde_json::json!({"amount":format_budget_amount(BudgetUnit::MoneyNanoUsd,amount)});
        assert!(json["amount"].is_string());
    }
    assert_eq!(
        parse_budget_amount(BudgetUnit::MoneyNanoUsd, "9223372036.854775808"),
        Err(Error::Overflow)
    );
}

#[test]
fn token_and_request_quantities_are_decimal_integer_text_without_float_conversion() {
    for unit in [BudgetUnit::Tokens, BudgetUnit::Requests] {
        for (input, quantity) in [
            ("0", 0),
            ("100", 100),
            ("9007199254740993", 9_007_199_254_740_993),
            ("9223372036854775807", i64::MAX),
        ] {
            assert_eq!(parse_budget_amount(unit, input), Ok(quantity));
            assert_eq!(format_budget_amount(unit, quantity), input);
        }
        assert_eq!(
            parse_budget_amount(unit, "9223372036854775808"),
            Err(Error::Overflow)
        );
        assert_eq!(parse_budget_amount(unit, "1.5"), Err(Error::InvalidInput));
    }
}

#[test]
fn malformed_negative_or_overprecise_input_is_not_rounded_into_free_credit() {
    for invalid in [
        "",
        "-1",
        "-0",
        "+1",
        "1e9",
        "NaN",
        "Infinity",
        "1,000",
        "1_000",
        "0x10",
        "１",
        "1..2",
        ".1",
        "1.",
        "0.0000000001",
    ] {
        assert_eq!(
            parse_budget_amount(BudgetUnit::MoneyNanoUsd, invalid),
            Err(Error::InvalidInput),
            "{invalid}"
        );
    }
    assert_eq!(
        parse_budget_amount(BudgetUnit::Requests, &"0".repeat(1000)),
        Err(Error::InvalidInput)
    );
}

#[test]
fn negative_balances_remain_visible_including_i64_min_without_absolute_value_overflow() {
    assert_eq!(
        format_budget_amount(BudgetUnit::MoneyNanoUsd, -1),
        "-0.000000001"
    );
    assert_eq!(
        format_budget_amount(BudgetUnit::MoneyNanoUsd, i64::MIN),
        "-9223372036.854775808"
    );
    assert_eq!(
        format_budget_amount(BudgetUnit::Requests, i64::MIN),
        "-9223372036854775808"
    );
}
