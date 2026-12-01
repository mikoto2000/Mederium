use mederium_domain::{configuration::ConnectionId, Error};
use zeroize::Zeroizing;
#[cfg(all(feature = "memory-inspector", not(debug_assertions)))]
const SERVICE_NAMESPACE: &str = "Mederium.MemoryInspector.Generation2";
#[cfg(all(not(feature = "memory-inspector"), not(debug_assertions)))]
const SERVICE_NAMESPACE: &str = "Mederium.Desktop.Generation2";
#[cfg(all(feature = "memory-inspector", debug_assertions))]
const SERVICE_NAMESPACE: &str = concat!(
    "Mederium.MemoryInspector.Generation2.Worktree.",
    env!("MEDERIUM_WORKTREE_ID")
);
#[cfg(all(not(feature = "memory-inspector"), debug_assertions))]
const SERVICE_NAMESPACE: &str = concat!(
    "Mederium.Desktop.Generation2.Worktree.",
    env!("MEDERIUM_WORKTREE_ID")
);
#[test]
fn credential_namespace_is_fixed_by_the_build_and_never_selected_at_runtime() {
    let base = if cfg!(feature = "memory-inspector") {
        "Mederium.MemoryInspector.Generation2"
    } else {
        "Mederium.Desktop.Generation2"
    };
    assert!(SERVICE_NAMESPACE.starts_with(base));
    assert_ne!(SERVICE_NAMESPACE, "Mederium.Desktop");
    assert_ne!(SERVICE_NAMESPACE, "Mederium.MemoryInspector");
    if cfg!(debug_assertions) {
        let id = option_env!("MEDERIUM_WORKTREE_ID")
            .expect("Every native debug build needs an isolated source identity");
        assert_eq!(id.len(), 64);
        assert_eq!(SERVICE_NAMESPACE, format!("{base}.Worktree.{id}"));
    } else {
        assert_eq!(SERVICE_NAMESPACE, base);
    }
}

/// Set/delete only. No Serialize, Debug, return-secret or plaintext fallback.
pub struct CredentialVault;
impl CredentialVault {
    pub(crate) fn read_for_dispatch(
        &self,
        connection: &str,
        generation: i64,
    ) -> Result<Zeroizing<String>, Error> {
        ConnectionId::parse(connection)?;
        if generation <= 0 {
            return Err(Error::InvalidInput);
        }
        native_read(connection, generation)
    }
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
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        native_delete(connection, revision)
    }
}

#[cfg(windows)]
fn os_result<T>(result: keyring_core::Result<T>) -> Result<T, Error> {
    // Even encoding/validation errors may contain input bytes. Never forward
    // their Display/Debug/source to IPC, logs or persistence.
    result.map_err(|_| Error::CredentialUnavailable)
}

#[cfg(windows)]
fn entry(connection: &str, revision: i64) -> Result<keyring_core::Entry, Error> {
    // The slot identifies one OS entry. Credential-operation metadata binds
    // its generation to a connection configuration revision. The credential
    // service and application actor serialize entry operations, including delete.
    let target = format!("{SERVICE_NAMESPACE}.{connection}.{revision}");
    let modifiers =
        std::collections::HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
    let store = os_result(windows_native_keyring_store::Store::new())?;
    keyring_core::set_default_store(store);
    os_result(keyring_core::Entry::new_with_modifiers(
        SERVICE_NAMESPACE,
        connection,
        &modifiers,
    ))
}
#[cfg(windows)]
fn native_read(connection: &str, generation: i64) -> Result<Zeroizing<String>, Error> {
    os_result(entry(connection, generation)?.get_password()).map(Zeroizing::new)
}
#[cfg(not(windows))]
fn native_read(_: &str, _: i64) -> Result<Zeroizing<String>, Error> {
    Err(Error::CredentialUnavailable)
}
#[cfg(windows)]
fn native_set(connection: &str, revision: i64, secret: &str) -> Result<(), Error> {
    os_result(entry(connection, revision)?.set_password(secret))
}
#[cfg(windows)]
fn native_delete(connection: &str, revision: i64) -> Result<(), Error> {
    match entry(connection, revision)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(_) => Err(Error::CredentialUnavailable),
    }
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
    fn deleting_invalid_revision_never_reaches_os_store() {
        assert_eq!(
            CredentialVault.delete("11111111-1111-4111-8111-111111111111", 0),
            Err(Error::InvalidInput)
        );
    }
    #[test]
    #[cfg(windows)]
    fn all_os_failure_details_are_discarded() {
        use keyring_core::Error as OsError;
        let marker = "DUMMY-SECRET-IN-OS-ERROR";
        let platform =
            || Box::new(std::io::Error::other(marker)) as Box<dyn std::error::Error + Send + Sync>;
        let failures = [
            OsError::PlatformFailure(platform()),
            OsError::NoStorageAccess(platform()),
            OsError::NoEntry,
            OsError::BadEncoding(marker.as_bytes().to_vec()),
            OsError::BadDataFormat(marker.as_bytes().to_vec(), platform()),
            OsError::BadStoreFormat(marker.into()),
            OsError::TooLong(marker.into(), 1),
            OsError::Invalid(marker.into(), marker.into()),
            OsError::Ambiguous(vec![]),
            OsError::NoDefaultStore,
            OsError::NotSupportedByStore(marker.into()),
        ];
        for failure in failures {
            let result = os_result::<()>(Err(failure));
            assert_eq!(result, Err(Error::CredentialUnavailable));
            assert!(!format!("{result:?}").contains(marker));
        }
    }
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
