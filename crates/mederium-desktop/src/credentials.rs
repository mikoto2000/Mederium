use mederium_domain::{configuration::ConnectionId, Error};
use zeroize::Zeroizing;

#[cfg(target_os = "linux")]
#[path = "credentials/linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "credentials/keychain.rs"]
mod platform;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use platform::{native_delete, native_read, native_set};

pub(crate) type StoreBinding = [u8; 32];
#[cfg(any(target_os = "linux", target_os = "macos"))]
const STORE_MARKER_ACCOUNT: &str = "store-binding-v1";

#[cfg(any(test, target_os = "linux", target_os = "macos"))]
fn store_fingerprint(platform: &[u8], path: &[u8], marker: &[u8]) -> Result<StoreBinding, Error> {
    use sha2::{Digest, Sha256};

    let marker = std::str::from_utf8(marker).map_err(|_| Error::CredentialUnavailable)?;
    let id = uuid::Uuid::parse_str(marker).map_err(|_| Error::CredentialUnavailable)?;
    if id.is_nil() || id.to_string() != marker || path.is_empty() || path.contains(&0) {
        return Err(Error::CredentialUnavailable);
    }
    // Only the OS object path and the non-secret store marker are hashed.
    let mut digest = Sha256::new();
    digest.update(platform);
    digest.update([0]);
    digest.update(path);
    digest.update([0]);
    digest.update(id.as_bytes());
    Ok(digest.finalize().into())
}
#[cfg(feature = "local-evaluation-cli")]
const GENERATION2_NAMESPACE: &str = "Mederium.LocalEvaluationCli.Generation2";
#[cfg(feature = "experiment-dev")]
const GENERATION2_NAMESPACE: &str = "Mederium.Experiment.Generation2";
#[cfg(all(feature = "diagnostic-dev", not(debug_assertions)))]
const GENERATION2_NAMESPACE: &str = "Mederium.Simulation.Generation2";
#[cfg(all(feature = "diagnostic-dev", debug_assertions))]
const GENERATION2_NAMESPACE: &str = concat!(
    "Mederium.Simulation.Generation2.Worktree.",
    env!("MEDERIUM_WORKTREE_ID")
);

#[cfg(all(
    not(feature = "experiment-dev"),
    not(feature = "local-evaluation-cli"),
    not(feature = "diagnostic-dev"),
    feature = "memory-inspector",
    not(debug_assertions)
))]
const GENERATION2_NAMESPACE: &str = "Mederium.MemoryInspector.Generation2";
#[cfg(all(
    not(feature = "experiment-dev"),
    not(feature = "local-evaluation-cli"),
    not(feature = "diagnostic-dev"),
    not(feature = "memory-inspector"),
    not(debug_assertions)
))]
const GENERATION2_NAMESPACE: &str = "Mederium.Desktop.Generation2";
#[cfg(all(
    not(feature = "experiment-dev"),
    not(feature = "local-evaluation-cli"),
    not(feature = "diagnostic-dev"),
    feature = "memory-inspector",
    debug_assertions
))]
const GENERATION2_NAMESPACE: &str = concat!(
    "Mederium.MemoryInspector.Generation2.Worktree.",
    env!("MEDERIUM_WORKTREE_ID")
);
#[cfg(all(
    not(feature = "experiment-dev"),
    not(feature = "local-evaluation-cli"),
    not(feature = "diagnostic-dev"),
    not(feature = "memory-inspector"),
    debug_assertions
))]
const GENERATION2_NAMESPACE: &str = concat!(
    "Mederium.Desktop.Generation2.Worktree.",
    env!("MEDERIUM_WORKTREE_ID")
);
#[test]
fn credential_namespace_is_fixed_by_the_build_and_never_selected_at_runtime() {
    let base = if cfg!(feature = "local-evaluation-cli") {
        "Mederium.LocalEvaluationCli.Generation2"
    } else if cfg!(feature = "experiment-dev") {
        "Mederium.Experiment.Generation2"
    } else if cfg!(feature = "diagnostic-dev") {
        "Mederium.Simulation.Generation2"
    } else if cfg!(feature = "memory-inspector") {
        "Mederium.MemoryInspector.Generation2"
    } else {
        "Mederium.Desktop.Generation2"
    };
    assert!(Generation2CredentialVault::NAMESPACE.starts_with(base));
    assert_ne!(Generation2CredentialVault::NAMESPACE, "Mederium.Desktop");
    assert_ne!(
        Generation2CredentialVault::NAMESPACE,
        "Mederium.MemoryInspector"
    );
    if cfg!(debug_assertions)
        && !cfg!(any(
            feature = "experiment-dev",
            feature = "local-evaluation-cli"
        ))
    {
        let id = env!("MEDERIUM_WORKTREE_ID");
        assert_eq!(id.len(), 64);
        assert_eq!(
            Generation2CredentialVault::NAMESPACE,
            format!("{base}.Worktree.{id}")
        );
    } else {
        assert_eq!(Generation2CredentialVault::NAMESPACE, base);
    }
}

/// Set/delete only. No Serialize, Debug, return-secret or plaintext fallback.
pub(crate) struct Generation2CredentialVault;
impl Generation2CredentialVault {
    const NAMESPACE: &'static str = GENERATION2_NAMESPACE;

    pub(crate) fn capture_store_binding(&self) -> Result<StoreBinding, Error> {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            platform::capture_store_binding(Self::NAMESPACE)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        Err(Error::CredentialUnavailable)
    }

    pub(crate) fn read_bound(
        &self,
        connection: &str,
        generation: i64,
        binding: Option<&StoreBinding>,
    ) -> Result<Zeroizing<String>, Error> {
        ConnectionId::parse(connection)?;
        if generation <= 0 {
            return Err(Error::InvalidInput);
        }
        native_read(Self::NAMESPACE, connection, generation, binding)
    }

    pub(crate) fn set_bound(
        &self,
        connection: &str,
        revision: i64,
        secret: Zeroizing<String>,
        binding: Option<&StoreBinding>,
    ) -> Result<(), Error> {
        ConnectionId::parse(connection)?;
        if revision <= 0
            || secret.is_empty()
            || secret.len() > 16384
            || !secret.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Error::InvalidInput);
        }
        native_set(
            Self::NAMESPACE,
            connection,
            revision,
            secret.as_str(),
            binding,
        )
    }

    pub(crate) fn delete_bound(
        &self,
        connection: &str,
        revision: i64,
        binding: Option<&StoreBinding>,
    ) -> Result<(), Error> {
        ConnectionId::parse(connection)?;
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        native_delete(Self::NAMESPACE, connection, revision, binding)
    }

    #[cfg(all(windows, any(test, feature = "experiment-dev")))]
    pub(crate) fn read_for_dispatch(
        &self,
        connection: &str,
        generation: i64,
    ) -> Result<Zeroizing<String>, Error> {
        self.read_bound(connection, generation, None)
    }

    #[cfg(all(windows, any(test, feature = "experiment-dev")))]
    pub fn set(
        &self,
        connection: &str,
        revision: i64,
        secret: Zeroizing<String>,
    ) -> Result<(), Error> {
        self.set_bound(connection, revision, secret, None)
    }

    #[cfg(all(windows, any(test, feature = "experiment-dev")))]
    pub fn delete(&self, connection: &str, revision: i64) -> Result<(), Error> {
        self.delete_bound(connection, revision, None)
    }
}

#[cfg(windows)]
fn os_result<T>(result: keyring_core::Result<T>) -> Result<T, Error> {
    // Even encoding/validation errors may contain input bytes. Never forward
    // their Display/Debug/source to IPC, logs or persistence.
    result.map_err(|_| Error::CredentialUnavailable)
}

#[cfg(all(windows, feature = "experiment-dev"))]
static TRIAL: std::sync::OnceLock<(uuid::Uuid, uuid::Uuid)> = std::sync::OnceLock::new();

#[cfg(all(windows, feature = "experiment-dev"))]
pub(crate) fn bind_experiment_trial(
    experiment: uuid::Uuid,
    trial: uuid::Uuid,
) -> Result<(), Error> {
    #[cfg(all(test, feature = "experiment-dev", windows))]
    crate::experiment::ir06::hit("credential-bind");
    TRIAL.set((experiment, trial)).map_err(|_| Error::Conflict)
}

#[cfg(all(windows, feature = "local-evaluation-cli"))]
static CLI_WORKSPACE: std::sync::OnceLock<uuid::Uuid> = std::sync::OnceLock::new();

#[cfg(all(windows, feature = "local-evaluation-cli"))]
pub(crate) fn bind_evaluation_workspace(workspace: &str) -> Result<(), Error> {
    let id = uuid::Uuid::parse_str(workspace).map_err(|_| Error::InvalidInput)?;
    if id.is_nil() || id.to_string() != workspace {
        return Err(Error::InvalidInput);
    }
    CLI_WORKSPACE.set(id).map_err(|_| Error::Conflict)
}

#[cfg(windows)]
fn entry(
    namespace: &'static str,
    connection: &str,
    revision: i64,
) -> Result<keyring_core::Entry, Error> {
    // The slot identifies one OS entry. Credential-operation metadata binds
    // its generation to a connection configuration revision. The credential
    // service and application actor serialize entry operations, including delete.
    let target = format!("{namespace}.{connection}.{revision}");
    #[cfg(feature = "experiment-dev")]
    let target = match TRIAL.get() {
        Some((experiment, trial)) => format!("{target}.{experiment}.{trial}"),
        None if cfg!(test) => target,
        None => return Err(Error::CredentialUnavailable),
    };
    #[cfg(feature = "local-evaluation-cli")]
    let target = {
        let workspace = CLI_WORKSPACE.get().ok_or(Error::CredentialUnavailable)?;
        format!("{target}.{workspace}")
    };
    let modifiers =
        std::collections::HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
    let store: std::sync::Arc<keyring_core::CredentialStore> =
        os_result(windows_native_keyring_store::Store::new())?;
    os_result(keyring_core::Entry::new_in_store_with_modifiers(
        &store, namespace, connection, &modifiers,
    ))
}

#[cfg(windows)]
fn native_read(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    binding: Option<&StoreBinding>,
) -> Result<Zeroizing<String>, Error> {
    if binding.is_some() {
        return Err(Error::CredentialUnavailable);
    }
    #[cfg(all(test, feature = "experiment-dev", windows))]
    if let Some(result) =
        crate::experiment::ir06::credential("credential-read", connection, generation, None)
    {
        return result.and_then(|secret| secret.ok_or(Error::CredentialUnavailable));
    }
    os_result(entry(namespace, connection, generation)?.get_password()).map(Zeroizing::new)
}
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn native_read(
    _: &'static str,
    _: &str,
    _: i64,
    _: Option<&StoreBinding>,
) -> Result<Zeroizing<String>, Error> {
    Err(Error::CredentialUnavailable)
}
#[cfg(windows)]
fn native_set(
    namespace: &'static str,
    connection: &str,
    revision: i64,
    secret: &str,
    binding: Option<&StoreBinding>,
) -> Result<(), Error> {
    if binding.is_some() {
        return Err(Error::CredentialUnavailable);
    }
    #[cfg(all(test, feature = "experiment-dev", windows))]
    if let Some(result) =
        crate::experiment::ir06::credential("credential-set", connection, revision, Some(secret))
    {
        return result.map(|_| ());
    }
    os_result(entry(namespace, connection, revision)?.set_password(secret))
}
#[cfg(windows)]
fn native_delete(
    namespace: &'static str,
    connection: &str,
    revision: i64,
    binding: Option<&StoreBinding>,
) -> Result<(), Error> {
    if binding.is_some() {
        return Err(Error::CredentialUnavailable);
    }
    #[cfg(all(test, feature = "experiment-dev", windows))]
    if let Some(result) =
        crate::experiment::ir06::credential("credential-delete", connection, revision, None)
    {
        return result.map(|_| ());
    }
    finish_delete(entry(namespace, connection, revision)?.delete_credential())
}

#[cfg(windows)]
fn finish_delete(result: keyring_core::Result<()>) -> Result<(), Error> {
    match result {
        Err(keyring_core::Error::NoEntry) => Ok(()),
        result => os_result(result),
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn native_set(
    _: &'static str,
    _: &str,
    _: i64,
    _: &str,
    _: Option<&StoreBinding>,
) -> Result<(), Error> {
    Err(Error::CredentialUnavailable)
}
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn native_delete(_: &'static str, _: &str, _: i64, _: Option<&StoreBinding>) -> Result<(), Error> {
    Err(Error::CredentialUnavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_store_fingerprint_requires_both_path_and_marker() {
        let marker = b"11111111-1111-4111-8111-111111111111";
        let fingerprint = store_fingerprint(b"fixture", b"/A", marker).unwrap();
        for (path, marker) in [
            (b"/B".as_slice(), marker.as_slice()),
            (
                b"/A".as_slice(),
                b"22222222-2222-4222-8222-222222222222".as_slice(),
            ),
        ] {
            assert_ne!(
                store_fingerprint(b"fixture", path, marker).unwrap(),
                fingerprint
            );
        }
        assert_eq!(
            store_fingerprint(b"fixture", b"/A", b"invalid"),
            Err(Error::CredentialUnavailable)
        );
    }

    #[test]
    #[cfg(windows)]
    fn delete_is_idempotent_only_for_missing_entries() {
        use keyring_core::Error as OsError;

        assert_eq!(finish_delete(Ok(())), Ok(()));
        assert_eq!(finish_delete(Err(OsError::NoEntry)), Ok(()));
        for error in [
            OsError::NoStorageAccess(Box::new(std::io::Error::other("synthetic access error"))),
            OsError::PlatformFailure(Box::new(std::io::Error::other("synthetic store error"))),
            OsError::Ambiguous(Vec::new()),
        ] {
            assert_eq!(finish_delete(Err(error)), Err(Error::CredentialUnavailable));
        }
    }

    #[test]
    #[cfg(all(
        windows,
        not(any(feature = "experiment-dev", feature = "local-evaluation-cli"))
    ))]
    fn windows_entry_keeps_the_legacy_target_and_local_persistence_without_accessing_the_vault() {
        // The fixed version constructs an entry in memory. Only its credential
        // operations call Credential Manager.
        let namespace = Generation2CredentialVault::NAMESPACE;
        let connection = "11111111-1111-4111-8111-111111111111";
        let entry = entry(namespace, connection, 7).unwrap();
        let descriptor = format!("{entry:?}");
        assert!(descriptor.contains(&format!("target_name: \"{namespace}.{connection}.7\"")));
        assert!(descriptor.contains("persistence: Local"));
    }
    #[test]
    fn deleting_invalid_revision_never_reaches_os_store() {
        assert_eq!(
            Generation2CredentialVault.delete_bound(
                "11111111-1111-4111-8111-111111111111",
                0,
                None
            ),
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
            Generation2CredentialVault.set_bound(
                "11111111-1111-4111-8111-111111111111",
                1,
                Zeroizing::new("dummy\r\ninjected".into()),
                None,
            ),
            Err(Error::InvalidInput)
        );
    }
    #[test]
    #[ignore = "Requires explicit OS credential access; dummy-only, never a real API key"]
    #[cfg(windows)]
    fn windows_dummy_set_only_local_binding() {
        let id = uuid::Uuid::new_v4().to_string();
        let vault = Generation2CredentialVault;
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = Generation2CredentialVault.delete(&self.0, 1);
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
        let e = entry(Generation2CredentialVault::NAMESPACE, &id, 1).unwrap();
        assert_eq!(
            e.get_attributes().unwrap()["persistence"].to_lowercase(),
            "local"
        );
        assert!(entry(Generation2CredentialVault::NAMESPACE, &id, 2)
            .unwrap()
            .get_password()
            .is_err());
        assert!(e.get_password().unwrap() == "MEDERIUM-PRODUCT-DUMMY-NOT-A-KEY");
        vault.delete(&id, 1).unwrap();
        assert!(e.get_password().is_err());
    }
}
