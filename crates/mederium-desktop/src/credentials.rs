use mederium_domain::{configuration::ConnectionId, Error};
use zeroize::Zeroizing;

/// Set/delete only. No Serialize, Debug, return-secret or plaintext fallback.
pub struct CredentialVault;
impl CredentialVault {
    pub fn set(
        &self,
        connection: &str,
        revision: i64,
        secret: Zeroizing<String>,
    ) -> Result<(), Error> {
        ConnectionId::parse(connection)?;
        if revision <= 0
            || secret.is_empty()
            || secret.len() > 16384
            || !secret.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Error::InvalidInput);
        }
        native_set(connection, revision, secret.as_str())
    }
    pub fn delete(&self, connection: &str, revision: i64) -> Result<(), Error> {
        ConnectionId::parse(connection)?;
        native_delete(connection, revision)
    }
}

#[cfg(windows)]
fn entry(connection: &str, revision: i64) -> Result<keyring_core::Entry, Error> {
    // A revision binds a key to one exact normalized URL/auth configuration.
    // The application actor serializes entry operations, including delete.
    let target = format!("Mederium.Desktop.{connection}.{revision}");
    let modifiers =
        std::collections::HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
    let store =
        windows_native_keyring_store::Store::new().map_err(|_| Error::CredentialUnavailable)?;
    keyring_core::set_default_store(store);
    keyring_core::Entry::new_with_modifiers("Mederium.Desktop", connection, &modifiers)
        .map_err(|_| Error::CredentialUnavailable)
}
#[cfg(windows)]
fn native_set(connection: &str, revision: i64, secret: &str) -> Result<(), Error> {
    entry(connection, revision)?
        .set_password(secret)
        .map_err(|_| Error::CredentialUnavailable)
}
#[cfg(windows)]
fn native_delete(connection: &str, revision: i64) -> Result<(), Error> {
    entry(connection, revision)?
        .delete_credential()
        .map_err(|_| Error::CredentialUnavailable)
}
#[cfg(not(windows))]
fn native_set(_: &str, _: i64, _: &str) -> Result<(), Error> {
    Err(Error::CredentialUnavailable)
}
#[cfg(not(windows))]
fn native_delete(_: &str, _: i64) -> Result<(), Error> {
    Err(Error::CredentialUnavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_secret_never_reaches_os_store() {
        assert_eq!(
            CredentialVault.set(
                "11111111-1111-4111-8111-111111111111",
                1,
                Zeroizing::new("dummy\r\ninjected".into())
            ),
            Err(Error::InvalidInput)
        );
    }
    #[test]
    #[ignore = "Requires explicit OS credential access; dummy-only, never a real API key"]
    #[cfg(windows)]
    fn windows_dummy_set_only_local_binding() {
        let id = uuid::Uuid::new_v4().to_string();
        let vault = CredentialVault;
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = CredentialVault.delete(&self.0, 1);
            }
        }
        let _cleanup = Cleanup(id.clone());
        vault
            .set(
                &id,
                1,
                Zeroizing::new("MEDERIUM-PRODUCT-DUMMY-NOT-A-KEY".into()),
            )
            .unwrap();
        let e = entry(&id, 1).unwrap();
        assert_eq!(
            e.get_attributes().unwrap()["persistence"].to_lowercase(),
            "local"
        );
        assert!(entry(&id, 2).unwrap().get_password().is_err());
        assert!(e.get_password().unwrap() == "MEDERIUM-PRODUCT-DUMMY-NOT-A-KEY");
        vault.delete(&id, 1).unwrap();
        assert!(e.get_password().is_err());
    }
}
