//! Native text decoding uses pure domain validation for simulation rules.
use mederium_domain::Error;
use mederium_engine::turn::Decision;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DecisionBody {
    wants_to_speak: bool,
    speaking_desire: u8,
    reason: String,
}
pub(crate) fn parse_decision(text: &str) -> Result<Decision, Error> {
    let d: DecisionBody = serde_json::from_str(text).map_err(|_| Error::InvalidInput)?;
    let d = Decision {
        wants: d.wants_to_speak,
        desire: d.speaking_desire,
        reason: d.reason,
    };
    d.validate()?;
    Ok(d)
}
