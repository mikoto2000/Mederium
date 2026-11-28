//! Private dispatch-only secret. No Serialize, Debug, Clone or IPC accessor.
use crate::route_policy::RouteSnapshot;
use mederium_domain::Error;
use zeroize::Zeroizing;

pub(crate) struct CredentialLease {
    secret: Zeroizing<String>,
    route: RouteSnapshot,
    consent_revision: i64,
}
impl CredentialLease {
    pub(crate) fn new(
        secret: Zeroizing<String>,
        route: RouteSnapshot,
        consent_revision: i64,
    ) -> Result<Self, Error> {
        if consent_revision <= 0
            || secret.is_empty()
            || secret.len() > 16384
            || !secret.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Error::CredentialUnavailable);
        }
        Ok(Self {
            secret,
            route,
            consent_revision,
        })
    }
    pub(crate) fn authorization(
        &self,
        route: &RouteSnapshot,
        consent_revision: i64,
    ) -> Result<reqwest::header::HeaderValue, Error> {
        if &self.route != route || self.consent_revision != consent_revision {
            return Err(Error::GateClosed);
        }
        let buffer = Zeroizing::new(format!("Bearer {}", self.secret.as_str()));
        let mut value = reqwest::header::HeaderValue::from_bytes(buffer.as_bytes())
            .map_err(|_| Error::CredentialUnavailable)?;
        value.set_sensitive(true);
        Ok(value)
    }
    pub(crate) fn contains_echo(&self, body: &[u8]) -> bool {
        if body
            .windows(self.secret.len())
            .any(|bytes| bytes == self.secret.as_bytes())
        {
            return true;
        }
        // An escaped JSON string must not bypass the check before later JSON
        // decoding makes the secret visible. Raw malformed bodies never reach
        // the domain/UI, and the direct-byte check still covers literal echoes.
        serde_json::from_slice::<serde_json::Value>(body)
            .ok()
            .is_some_and(|value| decoded_echo(&value, self.secret.as_str(), 4))
    }
}
fn decoded_echo(value: &serde_json::Value, secret: &str, remaining_decodings: u8) -> bool {
    match value {
        serde_json::Value::String(s) => {
            s.contains(secret)
                || (remaining_decodings > 0
                    && serde_json::from_str::<serde_json::Value>(s)
                        .ok()
                        .is_some_and(|inner| decoded_echo(&inner, secret, remaining_decodings - 1)))
        }
        serde_json::Value::Array(values) => values
            .iter()
            .any(|value| decoded_echo(value, secret, remaining_decodings)),
        serde_json::Value::Object(values) => values.iter().any(|(key, value)| {
            key.contains(secret) || decoded_echo(value, secret, remaining_decodings)
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn route(path: &str) -> RouteSnapshot {
        RouteSnapshot::new(
            &format!("https://api.example/{path}"),
            &["8.8.8.8:443".parse().unwrap()],
            "fixture-network",
            None,
        )
        .unwrap()
    }
    #[test]
    fn header_is_sensitive_and_bound_to_the_entire_route_and_consent_revision() {
        let r = route("v1");
        let lease = CredentialLease::new(Zeroizing::new("DUMMY-KEY".into()), r.clone(), 4)
            .unwrap_or_else(|_| panic!("fixture lease rejected"));
        let header = lease.authorization(&r, 4).unwrap();
        assert!(header.is_sensitive());
        assert_eq!(header.as_bytes(), b"Bearer DUMMY-KEY");
        assert!(lease.authorization(&route("v2"), 4).is_err());
        assert!(lease.authorization(&r, 5).is_err());
        assert!(!format!("{header:?}").contains("DUMMY-KEY"));
    }
    #[test]
    fn raw_and_json_escaped_echoes_in_values_and_keys_are_rejected() {
        let lease = CredentialLease::new(Zeroizing::new("DUMMY-KEY".into()), route("v1"), 1)
            .unwrap_or_else(|_| panic!("fixture lease rejected"));
        for body in [
            br#"{"error":"DUMMY-KEY"}"#.as_slice(),
            br#"{"text":"\u0044UMMY-KEY"}"#.as_slice(),
            br#"{"\u0044UMMY-KEY":false}"#.as_slice(),
            b"invalid json with DUMMY-KEY".as_slice(),
        ] {
            assert!(lease.contains_echo(body));
        }
        assert!(!lease.contains_echo(br#"{"text":"ordinary fixture","usage":{"prompt_tokens":2}}"#));
    }
    #[test]
    fn invalid_os_values_and_absent_consent_never_become_a_lease() {
        for secret in ["", "DUMMY\r\nINJECTION", "DUMMY あ"] {
            assert!(CredentialLease::new(Zeroizing::new(secret.into()), route("v1"), 1).is_err());
        }
        assert!(CredentialLease::new(Zeroizing::new("DUMMY-KEY".into()), route("v1"), 0).is_err());
    }

    #[test]
    fn escaped_secret_in_a_nested_decision_json_string_is_rejected_before_later_decoding() {
        let lease = CredentialLease::new(Zeroizing::new("DUMMY-KEY".into()), route("v1"), 1)
            .unwrap_or_else(|_| panic!("fixture lease rejected"));
        let inner = r#"{"reason":"\u0044UMMY-KEY"}"#;
        let body = serde_json::json!({"choices":[{"message":{"content":inner}}]}).to_string();
        assert!(lease.contains_echo(body.as_bytes()));
    }
}
