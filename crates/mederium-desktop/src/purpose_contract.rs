//! Versioned, closed decision contracts; connection probes retain their old contract.
#[cfg(test)]
use mederium_domain::Error;
use mederium_engine::turn::Decision;
use serde::Deserialize;

#[cfg(test)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DecisionBody {
    wants_to_speak: bool,
    speaking_desire: u8,
    reason: String,
    #[serde(deserialize_with = "required_nullable")]
    current_activity: Option<String>,
}
#[cfg(test)]
fn required_nullable<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(d)
}
#[cfg(test)]
pub(crate) fn parse_decision(text: &str) -> Result<Decision, Error> {
    let d: DecisionBody = serde_json::from_str(text).map_err(|_| Error::InvalidInput)?;
    let d = Decision {
        wants: d.wants_to_speak,
        desire: d.speaking_desire,
        reason: d.reason,
        current_activity: d.current_activity,
    };
    d.validate()?;
    Ok(d)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConnectionBody {
    wants_to_speak: bool,
    speaking_desire: u8,
    reason: String,
}
pub(crate) fn valid_connection_decision(text: &str) -> bool {
    serde_json::from_str::<ConnectionBody>(text)
        .ok()
        .is_some_and(|d| {
            Decision {
                wants: d.wants_to_speak,
                desire: d.speaking_desire,
                reason: d.reason,
                current_activity: None,
            }
            .validate()
            .is_ok()
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_contract_is_required_nullable_closed_and_bounded() {
        let body = serde_json::json!({"wantsToSpeak":false,"speakingDesire":0,"reason":"private","currentActivity":null});
        assert!(parse_decision(&body.to_string()).is_ok());
        for activity in [
            serde_json::json!("本を読んでいる"),
            serde_json::json!("窓の外を眺めている"),
        ] {
            let mut value = body.clone();
            value["currentActivity"] = activity;
            assert!(parse_decision(&value.to_string()).is_ok());
        }
        for activity in [
            serde_json::json!(""),
            serde_json::json!(42),
            serde_json::json!("a".repeat(65)),
            serde_json::json!("「長い台詞」"),
            serde_json::json!("読書\n休憩"),
        ] {
            let mut value = body.clone();
            value["currentActivity"] = activity;
            assert!(parse_decision(&value.to_string()).is_err());
        }
        let mut missing = body.clone();
        missing.as_object_mut().unwrap().remove("currentActivity");
        assert!(parse_decision(&missing.to_string()).is_err());
        assert!(valid_connection_decision(&missing.to_string()));
        let mut extra = body;
        extra["mood"] = serde_json::json!("secret");
        assert!(parse_decision(&extra.to_string()).is_err());
    }
}
