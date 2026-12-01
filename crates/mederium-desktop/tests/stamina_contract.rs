use mederium_desktop::{
    response_contract::ResultFailure,
    stamina_contract::{parse_stamina, stamina_prompt},
};
#[test]
fn stamina_v1_accepts_exactly_two_typed_fields_and_all_five_levels() {
    for level in 1..=5 {
        let body =
            serde_json::json!({"staminaLevel":level,"reason":"活動を続ける性質から判断した"})
                .to_string();
        let assessment = parse_stamina(&body, "活動持続力の記述", &[]).unwrap();
        assert_eq!(assessment.level().value(), level);
        assert_eq!(assessment.reason(), "活動を続ける性質から判断した");
    }
}
#[test]
fn empty_soul_requires_a_real_valid_level_three_response_and_failures_are_never_defaulted() {
    for soul in ["", " \n\t"] {
        for level in 1..=5 {
            let body = serde_json::json!({"staminaLevel":level,"reason":"判断材料がないため標準"})
                .to_string();
            assert_eq!(parse_stamina(&body, soul, &[]).is_ok(), level == 3);
        }
        assert!(parse_stamina("", soul, &[]).is_err());
        assert!(parse_stamina("{}", soul, &[]).is_err());
    }
}
#[test]
fn missing_extra_duplicate_fractional_or_unbounded_values_are_rejected() {
    for text in [
        r#"{"staminaLevel":3}"#,
        r#"{"staminaLevel":3,"reason":"ok","sociability":5}"#,
        r#"{"staminaLevel":3,"staminaLevel":4,"reason":"ok"}"#,
        r#"{"staminaLevel":3,"reason":"ok","reason":"again"}"#,
        r#"{"staminaLevel":3.0,"reason":"ok"}"#,
        r#"{"staminaLevel":3e0,"reason":"ok"}"#,
        r#"{"staminaLevel":"3","reason":"ok"}"#,
        r#"{"staminaLevel":0,"reason":"ok"}"#,
        r#"{"staminaLevel":6,"reason":"ok"}"#,
        r#"{"staminaLevel":-1,"reason":"ok"}"#,
        r#"{"staminaLevel":3,"reason":" \n\t"}"#,
        r#"{"staminaLevel":3,"reason":null}"#,
        r#"{"staminaLevel":3,"reason":4}"#,
        r#"{"schemaVersion":1,"staminaLevel":3,"reason":"ok"}"#,
        "```json\n{\"staminaLevel\":3,\"reason\":\"ok\"}\n```",
    ] {
        assert!(parse_stamina(text, "source", &[]).is_err());
    }
    for reason in ["a".repeat(501), "界".repeat(1000)] {
        assert!(parse_stamina(
            &serde_json::json!({"staminaLevel":3,"reason":reason}).to_string(),
            "source",
            &[]
        )
        .is_err());
    }
    let reason = "🦉".repeat(500);
    assert!(parse_stamina(
        &serde_json::json!({"staminaLevel":3,"reason":reason}).to_string(),
        "source",
        &[]
    )
    .is_ok());
    assert!(parse_stamina(&" ".repeat(16385), "source", &[]).is_err());
}
#[test]
fn a_decoded_credential_echo_cannot_become_a_persistable_assessment_reason() {
    let secret = uuid::Uuid::new_v4().to_string();
    let escaped = secret
        .chars()
        .map(|c| format!("\\u{:04x}", u32::from(c)))
        .collect::<String>();
    let body = format!("{{\"staminaLevel\":3,\"reason\":\"{escaped}\"}}");
    assert!(matches!(
        parse_stamina(&body, "source", &[&secret]),
        Err(ResultFailure::CredentialEcho)
    ));
}
#[test]
fn the_stamina_prompt_has_only_immutable_soul_input_and_does_not_reveal_capacity_rules() {
    let source = "唯一のSOUL記述";
    let prompt = stamina_prompt(source).unwrap();
    assert_eq!(prompt.version(), "stamina-v1");
    assert_eq!(prompt.soul(), source);
    assert!(
        prompt.system().contains("身体的")
            && prompt.system().contains("精神的")
            && prompt.system().contains("社交性")
    );
    for cap in mederium_domain::resources::energy::CAPACITIES {
        assert!(!prompt.system().contains(&cap.to_string()));
    }
    assert!(stamina_prompt(&"x".repeat(65537)).is_err());
}
