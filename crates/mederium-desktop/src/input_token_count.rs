//! Numeric evidence only. A decoded number is not an admission authorization.
use crate::response_contract::ResultFailure;
use serde::Deserialize;

/// Structural evidence from a count response. Deliberately has no Serialize,
/// Debug or Clone and carries no authority to reserve or dispatch a generation.
/// Native composition must bind it to its own immutable input and HTTP claim.
pub struct InputCountEvidence {
    input_tokens: i64,
}
impl InputCountEvidence {
    pub fn input_tokens(&self) -> i64 {
        self.input_tokens
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountReply {
    object: String,
    input_tokens: i64,
}
pub fn parse_input_count(body: &[u8]) -> Result<InputCountEvidence, ResultFailure> {
    if body.len() > 16 * 1024 {
        return Err(ResultFailure::Malformed);
    }
    let value: CountReply = serde_json::from_slice(body).map_err(|_| ResultFailure::Malformed)?;
    if value.object != "response.input_tokens" || value.input_tokens < 0 {
        return Err(ResultFailure::Malformed);
    }
    Ok(InputCountEvidence {
        input_tokens: value.input_tokens,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn count_reply_preserves_exact_integer_evidence_without_becoming_a_payload_proof() {
        let evidence = parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":9007199254740993}"#,
        )
        .unwrap();
        assert_eq!(evidence.input_tokens(), 9007199254740993);
    }
    #[test]
    fn count_reply_rejects_ambiguous_or_unsupported_numeric_contracts() {
        for raw in [
            r#"{"object":"response.input_tokens","input_tokens":-1}"#,
            r#"{"object":"response.input_tokens","input_tokens":1.0}"#,
            r#"{"object":"response.input_tokens","input_tokens":1e3}"#,
            r#"{"object":"response.input_tokens","input_tokens":true}"#,
            r#"{"object":"response.input_tokens","input_tokens":"1"}"#,
            r#"{"object":"response.input_tokens","input_tokens":9223372036854775808}"#,
            r#"{"object":"response.input_tokens","input_tokens":1,"input_tokens":2}"#,
            r#"{"object":"response","input_tokens":1}"#,
            r#"{"object":"response.input_tokens","input_tokens":1,"error":"untrusted"}"#,
            r#"{"object":"response.input_tokens"}"#,
        ] {
            assert!(parse_input_count(raw.as_bytes()).is_err());
        }
        assert!(parse_input_count(&vec![b' '; 16 * 1024 + 1]).is_err());
    }
}
