use super::{emit, workspace::absolute};
use crate::{
    catalog::{normalize_connection, normalize_profile, ConnectionDto, ProfileDto, WorldDto},
    credential_commands::CredentialMutation,
    generation2::Generation2Store,
    inference_mode::InferenceMode,
    resource_driver::ResourceDriver,
    resource_ledger::DEFAULT_GENERATION_TIMEOUT_SECONDS,
    resource_model::TokenModelSetting,
    route_policy::{AddressClass, PlaintextConsent},
    runtime::{SystemClock, SystemRandom},
    storage::SqliteStore,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal, Write},
    path::Path,
    sync::Arc,
    time::Duration,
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
    kind: String,
    format_version: u8,
    command_id: String,
    connection: ConnectionDto,
    profile: ProfileDto,
    token_model: TokenModelSetting,
    generation_timeout_seconds: u16,
}

fn safe(error: mederium_domain::Error) -> String {
    // Domain errors contain fixed variants and numeric limits only.
    format!("{error:?}")
}

fn same_without_revision(
    saved: &impl Serialize,
    requested: &impl Serialize,
) -> Result<bool, String> {
    let mut a = serde_json::to_value(saved).map_err(|_| "EvaluationSettingsInvalid")?;
    let mut b = serde_json::to_value(requested).map_err(|_| "EvaluationSettingsInvalid")?;
    a["revision"] = Value::Null;
    b["revision"] = Value::Null;
    Ok(a == b)
}

pub(super) async fn apply(store: Arc<Generation2Store>, file: &Path) -> Result<Value, String> {
    use super::super::selected::multi::import::with_plan_text;
    let file = absolute(file).map_err(|_| "EvaluationSettingsInvalid")?;
    let mut settings: Settings = with_plan_text(&file, |_, source| {
        serde_json::from_str(source).map_err(|_| "EvaluationSettingsInvalid".into())
    })?;
    if settings.kind != "localEvaluationSettings"
        || settings.format_version != 1
        || !(120..=600).contains(&settings.generation_timeout_seconds)
        || !super::super::storage::evaluation_id(&settings.command_id)
        || !super::super::storage::evaluation_id(&settings.connection.id)
        || !super::super::storage::evaluation_id(&settings.profile.id)
        || settings.profile.connection_id != settings.connection.id
        || settings.token_model.profile_id != settings.profile.id
        || !settings.profile.count_towards_world_budget
    {
        return Err("EvaluationSettingsInvalid".into());
    }
    let connection = normalize_connection(settings.connection).map_err(safe)?;
    let profile = normalize_profile(settings.profile).map_err(safe)?;
    let catalog = store.catalog().await.map_err(safe)?;
    let saved_connection = catalog.connections.iter().find(|c| c.id == connection.id);
    let saved_profile = catalog.profiles.iter().find(|p| p.id == profile.id);
    let unchanged_connection = saved_connection
        .map(|saved| same_without_revision(saved, &connection))
        .transpose()?
        .unwrap_or(false);
    let unchanged_profile = saved_profile
        .map(|saved| same_without_revision(saved, &profile))
        .transpose()?
        .unwrap_or(false);
    if !unchanged_connection && saved_connection.map_or(0, |c| c.revision) != connection.revision
        || !unchanged_profile && saved_profile.map_or(0, |p| p.revision) != profile.revision
    {
        return Err("EvaluationSettingsChanged".into());
    }
    if !unchanged_connection {
        store
            .save_connection(connection.clone())
            .await
            .map_err(safe)?;
    }
    if !unchanged_profile {
        store.save_profile(profile.clone()).await.map_err(safe)?;
    }
    let catalog = store.catalog().await.map_err(safe)?;
    let connection = catalog
        .connections
        .iter()
        .find(|c| c.id == connection.id)
        .ok_or("EvaluationSettingsUnavailable")?;
    let profile = catalog
        .profiles
        .iter()
        .find(|p| p.id == profile.id)
        .ok_or("EvaluationSettingsUnavailable")?;
    settings.token_model.connection_revision = connection.revision;
    settings.token_model.profile_revision = profile.revision;
    let driver = driver(store.clone()).await?;
    let receipt = driver
        .save_token_model(&settings.command_id, settings.token_model)
        .await
        .map_err(safe)?;
    let previous_timeout = store
        .resources()
        .generation_timeout(
            &connection.id,
            Duration::from_secs(DEFAULT_GENERATION_TIMEOUT_SECONDS.into()),
        )
        .await
        .map_err(safe)?;
    let previous_timeout =
        u16::try_from(previous_timeout.as_secs()).map_err(|_| "EvaluationSettingsUnavailable")?;
    driver
        .save_generation_timeout(
            &connection.id,
            connection.revision,
            previous_timeout,
            settings.generation_timeout_seconds,
        )
        .await
        .map_err(safe)?;
    let mode = store
        .native_catalog()
        .inference_mode()
        .await
        .map_err(safe)?;
    if mode.mode != InferenceMode::Native {
        driver
            .enable_native_mode(&Uuid::new_v4().to_string(), mode.revision, true)
            .await
            .map_err(safe)?;
    }
    Ok(json!({
        "connectionId": connection.id, "connectionRevision": connection.revision,
        "profileId": profile.id, "profileRevision": profile.revision,
        "contractRevision": receipt.revision,
    }))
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
