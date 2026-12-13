//! Instrumentation linked only into the DEV library test executable.
use super::{admission::Ledger, run_args, Uuid};
use crate::credentials::Generation2CredentialVault;
use std::{collections::HashMap, ffi::OsString, sync::Mutex};
use zeroize::Zeroizing;

pub(crate) fn active() -> bool {
    std::env::var_os("MEDERIUM_IR06_MODE").is_some()
}

pub(crate) fn worker() -> bool {
    std::env::var_os("MEDERIUM_IR06_MODE").is_some_and(|mode| mode == "worker")
}

pub(crate) fn hit(label: &str) {
    if active() {
        eprintln!("IR06 {label}");
    }
}

static CREDENTIALS: std::sync::LazyLock<Mutex<HashMap<(String, i64), String>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn credential(
    method: &str,
    connection: &str,
    generation: i64,
    value: Option<&str>,
) -> Option<Result<Option<Zeroizing<String>>, mederium_domain::Error>> {
    if !active() {
        return None;
    }
    hit("credential-access");
    hit(method);
    let mut vault = CREDENTIALS.lock().unwrap();
    let key = (connection.to_owned(), generation);
    Some(match method {
        "credential-read" => vault
            .get(&key)
            .cloned()
            .map(|value| Some(Zeroizing::new(value)))
            .ok_or(mederium_domain::Error::CredentialUnavailable),
        "credential-set" => {
            if vault.insert(key, value.unwrap().into()).is_some() {
                hit("credential-update");
            }
            Ok(None)
        }
        "credential-delete" => {
            vault.remove(&key);
            Ok(None)
        }
        _ => unreachable!("fixed credential methods"),
    })
}

#[test]
fn worker_process() {
    let Ok(args) = std::env::var("MEDERIUM_IR06_WORKER_ARGS") else {
        return;
    };
    assert!(worker());
    let args: Vec<String> = serde_json::from_str(&args).unwrap();
    hit("process-start");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 * 1024 * 1024)
        .build()
        .unwrap();
    let exit = runtime.block_on(run_args(args.into_iter().map(OsString::from)));
    drop(runtime);
    hit("process-end");
    std::process::exit(i32::from(exit != std::process::ExitCode::SUCCESS));
}

#[test]
fn credential_fixture() {
    if !active() {
        return;
    }
    crate::credentials::bind_experiment_trial(Uuid::new_v4(), Uuid::new_v4()).unwrap();
    let id = Uuid::new_v4().to_string();
    let vault = Generation2CredentialVault;
    for text in ["synthetic-one", "synthetic-two"] {
        vault.set(&id, 1, Zeroizing::new(text.into())).unwrap();
        assert_eq!(vault.read_for_dispatch(&id, 1).unwrap().as_str(), text);
    }
    vault.delete(&id, 1).unwrap();
    assert!(vault.read_for_dispatch(&id, 1).is_err());
    assert!(CREDENTIALS.lock().unwrap().is_empty());
}

#[tokio::test]
async fn ledger_fixture() {
    use sqlx::{ConnectOptions, Connection};
    let trial = super::isolation::Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
    if active() {
        // The instrumented build never resolves the user's shared ledger path.
        assert!(trial.admission_path().is_err());
    }
    let path = std::env::temp_dir().join(format!("mederium-ir06-{}.sqlite", Uuid::new_v4()));
    let (grant, _) = super::admission_contract::fixture();
    let ledger = Ledger::create(&path, &grant).await.unwrap();
    ledger.close().await;
    let mut connection = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .connect()
        .await
        .unwrap();
    // Simulate a prior version on this newly created fixture.
    sqlx::raw_sql(
        "DROP TABLE unsent_releases; DROP TABLE usage_reconciliations; PRAGMA user_version=7",
    )
    .execute(&mut connection)
    .await
    .unwrap();
    connection.close().await.unwrap();
    let before = super::research_seed::hash(&std::fs::read(&path).unwrap());
    let ledger = Ledger::open(&path).await.unwrap();
    let found = ledger.load_grant(grant.id, grant.version).await.unwrap();
    assert_eq!(found.id, grant.id);
    ledger.close().await;
    let after = super::research_seed::hash(&std::fs::read(&path).unwrap());
    assert_ne!(before, after);
    if active() {
        eprintln!(
            "IR06-DATA {}",
            serde_json::json!({"ledgerBefore": before, "ledgerAfter": after})
        );
    }
    std::fs::remove_file(path).unwrap();
}
