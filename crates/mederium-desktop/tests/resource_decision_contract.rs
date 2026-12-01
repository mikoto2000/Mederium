use mederium_desktop::{
    resource_decision_contract::{decision_system, parse_decision_v4, utterance_system},
    response_contract::ResultFailure,
};
use mederium_domain::resources::{
    activity::{Activity, ActivityKind, ActivityUpdate},
    energy::{Fatigue, CAPACITIES},
};
fn body() -> serde_json::Value {
    serde_json::json!({"wantsToSpeak":false,"speakingDesire":0,"reason":"静かに過ごしたい","currentActivity":null,"activityKind":null})
}
#[test]
fn both_nullable_fields_are_required_and_the_five_key_contract_is_closed() {
    let b = body();
    assert!(matches!(
        parse_decision_v4(&b.to_string(), None, &[])
            .unwrap()
            .update(),
        ActivityUpdate::Keep
    ));
    for key in [
        "wantsToSpeak",
        "speakingDesire",
        "reason",
        "currentActivity",
        "activityKind",
    ] {
        let mut invalid = b.clone();
        invalid.as_object_mut().unwrap().remove(key);
        assert!(parse_decision_v4(&invalid.to_string(), None, &[]).is_err());
    }
    let mut extra = b;
    extra["energy"] = serde_json::json!(12345);
    assert!(parse_decision_v4(&extra.to_string(), None, &[]).is_err());
    for text in [
        r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"x","currentActivity":null,"activityKind":null,"activityKind":"REST"}"#,
        r#"{"wantsToSpeak":false,"speakingDesire":1.0,"reason":"x","currentActivity":null,"activityKind":null}"#,
    ] {
        assert!(parse_decision_v4(text, None, &[]).is_err());
    }
}
#[test]
fn a_kind_change_requires_a_new_valid_body_and_never_mutates_the_committed_action() {
    let current = Activity::new("本を読んでいる".into(), ActivityKind::Normal).unwrap();
    let mut b = body();
    b["currentActivity"] = serde_json::json!(current.text());
    b["activityKind"] = serde_json::json!("REST");
    assert!(parse_decision_v4(&b.to_string(), Some(&current), &[]).is_err());
    b["activityKind"] = serde_json::json!("NORMAL");
    assert!(matches!(
        parse_decision_v4(&b.to_string(), Some(&current), &[])
            .unwrap()
            .update(),
        ActivityUpdate::Keep
    ));
    b["currentActivity"] = serde_json::json!("椅子で休んでいる");
    b["activityKind"] = serde_json::json!("REST");
    let parsed = parse_decision_v4(&b.to_string(), Some(&current), &[]).unwrap();
    assert!(matches!(parsed.update(),ActivityUpdate::Set(a) if a.kind()==ActivityKind::Rest));
    assert_eq!(current.text(), "本を読んでいる");
    assert_eq!(current.kind(), ActivityKind::Normal);
    for (text, kind) in [
        (serde_json::Value::Null, serde_json::json!("REST")),
        (serde_json::json!("休憩中"), serde_json::Value::Null),
        (serde_json::json!("休憩中"), serde_json::json!("SLEEP")),
        (serde_json::json!("休憩\n中"), serde_json::json!("REST")),
    ] {
        b["currentActivity"] = text;
        b["activityKind"] = kind;
        assert!(parse_decision_v4(&b.to_string(), Some(&current), &[]).is_err());
    }
}
#[test]
fn desire_and_reason_bounds_and_decoded_secret_exclusion_apply_without_forcing_speech() {
    let mut b = body();
    b["speakingDesire"] = serde_json::json!(100);
    assert!(parse_decision_v4(&b.to_string(), None, &[]).is_ok());
    b["speakingDesire"] = serde_json::json!(101);
    assert!(parse_decision_v4(&b.to_string(), None, &[]).is_err());
    b = body();
    b["reason"] = serde_json::json!(" ");
    assert!(parse_decision_v4(&b.to_string(), None, &[]).is_err());
    b["reason"] = serde_json::json!("x".repeat(501));
    assert!(parse_decision_v4(&b.to_string(), None, &[]).is_err());
    let secret = uuid::Uuid::new_v4().to_string();
    b = body();
    b["currentActivity"] = serde_json::json!(&secret);
    b["activityKind"] = serde_json::json!("NORMAL");
    assert!(matches!(
        parse_decision_v4(&b.to_string(), None, &[&secret]),
        Err(ResultFailure::CredentialEcho)
    ));
}
#[test]
fn decision_and_utterance_use_only_qualitative_fatigue_and_utterance_uses_own_staging() {
    let own = Activity::new("窓辺で休んでいる".into(), ActivityKind::Rest).unwrap();
    for fatigue in [
        Fatigue::Full,
        Fatigue::Ordinary,
        Fatigue::SomewhatTired,
        Fatigue::VeryTired,
    ] {
        let d = decision_system(fatigue);
        let u = utterance_system(fatigue, Some(&own));
        assert!(d.contains(fatigue.label()) && u.contains(fatigue.label()));
        assert!(d.contains("activityKind"));
        assert!(u.contains(own.text()));
        assert!(!u.contains("REST"));
        for cap in CAPACITIES {
            assert!(!d.contains(&cap.to_string()) && !u.contains(&cap.to_string()));
        }
    }
}
