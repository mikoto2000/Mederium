use super::{emit, workspace::absolute};
use crate::{
    catalog::WorldDto,
    credential_commands::CredentialMutation,
    generation2::Generation2Store,
    resource_driver::ResourceDriver,
    route_policy::{AddressClass, PlaintextConsent},
    runtime::{SystemClock, SystemRandom},
    storage::SqliteStore,
};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal, Write},
    path::Path,
    sync::Arc,
};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::HANDLE,
    System::Console::{
        GetConsoleMode, GetStdHandle, ReadConsoleW, SetConsoleMode, ENABLE_ECHO_INPUT,
        ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT, STD_INPUT_HANDLE,
    },
};
use zeroize::Zeroizing;

type Driver = ResourceDriver<SystemClock, SystemRandom>;

fn safe(error: mederium_domain::Error) -> String {
    // Domain errors contain fixed variants and numeric limits only.
    format!("{error:?}")
}

pub(super) async fn apply(store: Arc<Generation2Store>, file: &Path) -> Result<Value, String> {
    use super::super::selected::multi::import::with_plan_text;
    let file = absolute(file).map_err(|_| "EvaluationSettingsInvalid")?;
    let settings = with_plan_text(&file, |_, source| {
        serde_json::from_str(source).map_err(|_| "EvaluationSettingsInvalid".into())
    })?;
    let receipt = store
        .apply_local_evaluation_settings(settings)
        .await
        .map_err(safe)?;
    serde_json::to_value(receipt).map_err(|_| "EvaluationSettingsUnavailable".into())
}

async fn driver(store: Arc<Generation2Store>) -> Result<Arc<Driver>, String> {
    ResourceDriver::new(store, SystemClock::default(), SystemRandom)
        .await
        .map_err(safe)
}

fn approve(prompt: &str, word: &str) -> Result<(), &'static str> {
    if !io::stdin().is_terminal() {
        return Err("EvaluationInteractiveConsoleRequired");
    }
    eprint!("{prompt} [{word}]: ");
    io::stderr()
        .flush()
        .map_err(|_| "EvaluationConsoleUnavailable")?;
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|_| "EvaluationConsoleUnavailable")?;
    if line.trim_end_matches(['\n', '\r']) != word {
        return Err("EvaluationApprovalRequired");
    }
    Ok(())
}

pub(super) async fn route(
    store: Arc<Generation2Store>,
    id: &str,
    interface: Option<u32>,
) -> Result<Value, String> {
    let connection = store
        .catalog()
        .await
        .map_err(safe)?
        .connections
        .into_iter()
        .find(|c| c.id == id)
        .ok_or("EvaluationConnectionUnavailable")?;
    let driver = driver(store).await?;
    let review = driver
        .review_connection_route(id, connection.revision, interface, true)
        .await
        .map_err(safe)?;
    emit(&serde_json::to_value(&review).map_err(|_| "EvaluationRouteUnavailable")?)?;
    let (consent, text) = match (review.plaintext, review.auth_mode.as_str()) {
        (true, "bearer") => (
            PlaintextConsent::DedicatedKeyAndBody,
            "approve-dedicated-key-and-body",
        ),
        (true, _) => (PlaintextConsent::BodyOnly, "approve-body-only"),
        (false, _) => (PlaintextConsent::Denied, "approve"),
    };
    approve("Approve the reviewed connection route", text)?;
    let receipt = driver
        .approve_connection_route(
            &Uuid::new_v4().to_string(),
            &review.review_id,
            consent,
            true,
        )
        .await
        .map_err(safe)?;
    serde_json::to_value(receipt).map_err(|_| "EvaluationRouteUnavailable".into())
}

pub(super) async fn model_check(store: Arc<Generation2Store>, id: &str) -> Result<Value, String> {
    let model = store.load_token_model(id).await.map_err(safe)?;
    let connection = model.connection();
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| "EvaluationCatalogUnavailable")?;
    let route = SqliteStore::approved_route_in(&mut tx, &connection.id, connection.revision)
        .await
        .map_err(safe)?;
    tx.commit()
        .await
        .map_err(|_| "EvaluationCatalogUnavailable")?;
    if !matches!(route.class(), AddressClass::Loopback | AddressClass::Lan) {
        return Err("EvaluationPriceEvidenceRequired".into());
    }
    if !io::stdin().is_terminal() {
        return Err("EvaluationInteractiveConsoleRequired".into());
    }
    if store.catalog().await.map_err(safe)?.world.is_none() {
        // The shared probe records a receipt against a world. A comparison
        // never reads this catalog world as input to either Fresh condition.
        store
            .save_world(WorldDto {
                id: Uuid::new_v4().to_string(),
                name: "CLI connection check".into(),
                markdown: "Workspace for fixed model response checks.".into(),
                revision: 0,
                interval_seconds: 60,
            })
            .await
            .map_err(safe)?;
    }
    let driver = driver(store).await?;
    let review = driver
        .review_connection_probe(id, i64::from(model.profile().context_limit), true)
        .await
        .map_err(safe)?;
    emit(&serde_json::to_value(&review).map_err(|_| "EvaluationProbeUnavailable")?)?;
    approve(
        "Send the fixed response check to the reviewed self-managed non-metered endpoint",
        "send",
    )?;
    driver
        .approve_connection_probe(&Uuid::new_v4().to_string(), &review.budget.review_id, true)
        .await
        .map_err(safe)?;
    driver
        .execute_approved_connection_probe(&review.budget.review_id, true)
        .await
        .map_err(|error| safe(error.public_error()))?;
    Ok(json!({"profileId": id, "state":"responseConfirmed"}))
}

struct ConsoleMode {
    handle: HANDLE,
    previous: u32,
}
impl Drop for ConsoleMode {
    fn drop(&mut self) {
        // SAFETY: this handle belongs to the process console. We borrow it.
        unsafe {
            SetConsoleMode(self.handle, self.previous);
        }
    }
}

fn read_secret() -> Result<Zeroizing<String>, &'static str> {
    // SAFETY: only the process standard input handle is used. GetConsoleMode
    // fails for pipes and files before a byte of secret data is collected.
    let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut previous = 0;
    if unsafe { GetConsoleMode(handle, &mut previous) } == 0
        || unsafe {
            SetConsoleMode(
                handle,
                (previous | ENABLE_LINE_INPUT) & !(ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT),
            )
        } == 0
    {
        return Err("EvaluationInteractiveConsoleRequired");
    }
    let mode = ConsoleMode { handle, previous };
    eprint!("API key: ");
    io::stderr()
        .flush()
        .map_err(|_| "EvaluationConsoleUnavailable")?;
    let mut input = Zeroizing::new(vec![0u16; 16_387]);
    let mut read = 0;
    // SAFETY: buffer and output length are live and correctly sized. Input
    // control is null, so the console uses its normal line-mode configuration.
    let ok = unsafe {
        ReadConsoleW(
            handle,
            input.as_mut_ptr().cast(),
            input.len() as u32,
            &mut read,
            std::ptr::null(),
        )
    };
    drop(mode);
    eprintln!();
    if ok == 0 {
        return Err("EvaluationConsoleUnavailable");
    }
    let line = &input[..read as usize];
    let value = line
        .strip_suffix(&[13, 10])
        .or_else(|| line.strip_suffix(&[10]))
        .ok_or("EvaluationCredentialInvalid")?;
    if value.is_empty() || value.len() > 16_384 || !value.iter().all(|c| (33..=126).contains(c)) {
        return Err("EvaluationCredentialInvalid");
    }
    let mut secret = Zeroizing::new(String::with_capacity(value.len()));
    secret.extend(value.iter().map(|c| char::from(*c as u8)));
    Ok(secret)
}

pub(super) async fn credential(
    store: &Generation2Store,
    connection: &str,
    set: bool,
) -> Result<Value, String> {
    let state = store.credential_state(connection).await.map_err(safe)?;
    let command = CredentialMutation {
        command_id: Uuid::new_v4().to_string(),
        connection_id: connection.into(),
        connection_revision: state.connection_revision,
        credential_revision: state.revision,
    };
    let receipt = if set {
        store.store_credential(&command, read_secret()?).await
    } else {
        store.remove_credential(&command).await
    }
    .map_err(safe)?;
    serde_json::to_value(receipt).map_err(|_| "EvaluationCredentialUnavailable".into())
}
