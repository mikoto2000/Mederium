use mederium_domain::{configuration::ConnectionId, Error};
use zeroize::Zeroizing;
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
macro_rules! fixed_vault {
    ($vault:ty,$namespace:expr) => {
        impl $vault {
            const NAMESPACE: &'static str = $namespace;
            pub(crate) fn read_for_dispatch(
                &self,
                connection: &str,
                generation: i64,
            ) -> Result<Zeroizing<String>, Error> {
                ConnectionId::parse(connection)?;
                if generation <= 0 {
                    return Err(Error::InvalidInput);
                }
                native_read(Self::NAMESPACE, connection, generation)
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
                native_set(Self::NAMESPACE, connection, revision, secret.as_str())
            }
            pub fn delete(&self, connection: &str, revision: i64) -> Result<(), Error> {
                ConnectionId::parse(connection)?;
                if revision <= 0 {
                    return Err(Error::InvalidInput);
                }
                native_delete(Self::NAMESPACE, connection, revision)
            }
        }
    };
}
fixed_vault!(Generation2CredentialVault, GENERATION2_NAMESPACE);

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
    let store = os_result(windows_native_keyring_store::Store::new())?;
    keyring_core::set_default_store(store);
    os_result(keyring_core::Entry::new_with_modifiers(
        namespace, connection, &modifiers,
    ))
}
#[cfg(windows)]
fn native_read(
    namespace: &'static str,
    connection: &str,
    generation: i64,
) -> Result<Zeroizing<String>, Error> {
    #[cfg(all(test, feature = "experiment-dev", windows))]
    if let Some(result) =
        crate::experiment::ir06::credential("credential-read", connection, generation, None)
    {
        return result.and_then(|secret| secret.ok_or(Error::CredentialUnavailable));
    }
    os_result(entry(namespace, connection, generation)?.get_password()).map(Zeroizing::new)
}
#[cfg(not(windows))]
fn native_read(_: &'static str, _: &str, _: i64) -> Result<Zeroizing<String>, Error> {
    Err(Error::CredentialUnavailable)
}
#[cfg(windows)]
fn native_set(
    namespace: &'static str,
    connection: &str,
    revision: i64,
    secret: &str,
) -> Result<(), Error> {
    #[cfg(all(test, feature = "experiment-dev", windows))]
    if let Some(result) =
        crate::experiment::ir06::credential("credential-set", connection, revision, Some(secret))
    {
        return result.map(|_| ());
    }
    os_result(entry(namespace, connection, revision)?.set_password(secret))
}
#[cfg(windows)]
fn native_delete(namespace: &'static str, connection: &str, revision: i64) -> Result<(), Error> {
    #[cfg(all(test, feature = "experiment-dev", windows))]
    if let Some(result) =
        crate::experiment::ir06::credential("credential-delete", connection, revision, None)
    {
        return result.map(|_| ());
    }
    match entry(namespace, connection, revision)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(_) => Err(Error::CredentialUnavailable),
    }
}
#[cfg(not(windows))]
fn native_set(_: &'static str, _: &str, _: i64, _: &str) -> Result<(), Error> {
    Err(Error::CredentialUnavailable)
}
#[cfg(not(windows))]
fn native_delete(_: &'static str, _: &str, _: i64) -> Result<(), Error> {
    Err(Error::CredentialUnavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deleting_invalid_revision_never_reaches_os_store() {
        assert_eq!(
            Generation2CredentialVault.delete("11111111-1111-4111-8111-111111111111", 0),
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
            Generation2CredentialVault.set(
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
