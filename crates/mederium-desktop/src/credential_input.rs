//! Secret-bearing IPC is decoded here; serde errors never cross the boundary.
use crate::credential_commands::CredentialMutation;
use mederium_domain::{configuration::ConnectionId, Error};
use serde::{Deserialize, Deserializer};
use zeroize::Zeroizing;

// No Debug/Serialize/Clone, including on the partially decoded secret field.
struct SecretText(Zeroizing<String>);
impl<'de> Deserialize<'de> for SecretText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|text| Self(Zeroizing::new(text)))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetWire {
    command_id: String,
    connection_id: String,
    connection_revision: i64,
    credential_revision: i64,
    secret: SecretText,
}
pub(crate) struct CredentialSetInput {
    command: CredentialMutation,
    secret: Zeroizing<String>,
}
impl CredentialSetInput {
    pub(crate) fn into_parts(self) -> (CredentialMutation, Zeroizing<String>) {
        (self.command, self.secret)
    }
}
fn validate(command: &CredentialMutation) -> Result<(), Error> {
    ConnectionId::parse(&command.command_id)?;
    ConnectionId::parse(&command.connection_id)?;
    if command.connection_revision <= 0 || command.credential_revision < 0 {
        return Err(Error::InvalidInput);
    }
    Ok(())
}
pub(crate) fn decode_set(bytes: &[u8]) -> Result<CredentialSetInput, Error> {
    if bytes.len() > 131072 {
        return Err(Error::InvalidInput);
    }
    let wire: SetWire = serde_json::from_slice(bytes).map_err(|_| Error::InvalidInput)?;
    let command = CredentialMutation {
        command_id: wire.command_id,
        connection_id: wire.connection_id,
        connection_revision: wire.connection_revision,
        credential_revision: wire.credential_revision,
    };
    validate(&command)?;
    if wire.secret.0.is_empty()
        || wire.secret.0.len() > 16384
        || !wire.secret.0.bytes().all(|byte| byte.is_ascii_graphic())
        || wire.secret.0.as_str() == command.command_id
        || wire.secret.0.as_str() == command.connection_id
    {
        return Err(Error::InvalidInput);
    }
    Ok(CredentialSetInput {
        command,
        secret: wire.secret.0,
    })
}
pub(crate) fn decode_delete(bytes: &[u8]) -> Result<CredentialMutation, Error> {
    if bytes.len() > 4096 {
        return Err(Error::InvalidInput);
    }
    let command: CredentialMutation =
        serde_json::from_slice(bytes).map_err(|_| Error::InvalidInput)?;
    validate(&command)?;
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    const MARKER: &str = "DUMMY-IPC-SECRET-NOT-A-KEY";
    fn valid() -> serde_json::Value {
        serde_json::json!({"commandId":"11111111-1111-4111-8111-111111111111","connectionId":"22222222-2222-4222-8222-222222222222","connectionRevision":1,"credentialRevision":0,"secret":MARKER})
    }
    #[test]
    fn valid_secret_is_separate_from_only_serializable_operation_metadata() {
        let input = decode_set(&serde_json::to_vec(&valid()).unwrap()).unwrap();
        let (command, secret) = input.into_parts();
        assert_eq!(secret.as_str(), MARKER);
        assert_eq!(command.connection_revision, 1);
        assert_eq!(command.credential_revision, 0);
        assert!(!serde_json::to_string(&command).unwrap().contains(MARKER));
        let mut deletion = valid();
        deletion.as_object_mut().unwrap().remove("secret");
        assert!(decode_delete(&serde_json::to_vec(&deletion).unwrap()).is_ok());
    }
    #[test]
    fn errors_do_not_echo_a_secret_placed_in_any_typed_field_or_field_name() {
        for field in [
            "commandId",
            "connectionId",
            "connectionRevision",
            "credentialRevision",
            "secret",
        ] {
            let mut input = valid();
            input[field] = serde_json::json!({MARKER:MARKER});
            let bytes = serde_json::to_vec(&input).unwrap();
            let error = decode_set(&bytes).err().unwrap();
            assert_eq!(format!("{error:?}"), "InvalidInput");
            assert!(!format!("{error:?}").contains(MARKER));
            assert!(decode_delete(&bytes).is_err());
        }
        let mut input = valid();
        input[MARKER] = MARKER.into();
        assert_eq!(
            decode_set(&serde_json::to_vec(&input).unwrap()).err(),
            Some(mederium_domain::Error::InvalidInput)
        );
        for field in [
            "commandId",
            "connectionId",
            "connectionRevision",
            "credentialRevision",
        ] {
            let mut input = valid();
            input[field] = MARKER.into();
            assert_eq!(
                decode_set(&serde_json::to_vec(&input).unwrap()).err(),
                Some(Error::InvalidInput)
            );
        }
    }
    #[test]
    fn invalid_utf8_duplicate_unknown_missing_and_oversized_inputs_are_closed() {
        let mut duplicate = serde_json::to_string(&valid()).unwrap();
        duplicate.pop();
        duplicate.push_str(",\"secret\":\"DUMMY-SECOND-SECRET\"}");
        for bytes in [
            vec![255],
            b"[]".to_vec(),
            b"{}".to_vec(),
            duplicate.into_bytes(),
            vec![b' '; 131073],
        ] {
            assert_eq!(
                decode_set(&bytes).err(),
                Some(mederium_domain::Error::InvalidInput)
            );
            assert_eq!(
                decode_delete(&bytes).err(),
                Some(mederium_domain::Error::InvalidInput)
            );
        }
        for secret in [
            "".to_owned(),
            "a\r\nAuthorization: bad".to_owned(),
            "秘密".to_owned(),
            "x".repeat(16385),
        ] {
            let mut input = valid();
            input["secret"] = secret.into();
            assert_eq!(
                decode_set(&serde_json::to_vec(&input).unwrap()).err(),
                Some(mederium_domain::Error::InvalidInput)
            );
        }
    }
    #[test]
    fn a_uuid_shaped_secret_cannot_be_copied_into_operation_metadata() {
        for field in ["commandId", "connectionId"] {
            let mut input = valid();
            input["secret"] = input[field].clone();
            assert_eq!(
                decode_set(&serde_json::to_vec(&input).unwrap()).err(),
                Some(Error::InvalidInput)
            );
        }
    }
}
