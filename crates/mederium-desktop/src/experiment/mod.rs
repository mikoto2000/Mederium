//! Phase 1a worker over inherited UTF-8 JSON Lines pipes.
mod isolation;

use crate::{
    catalog::{normalize_agent, normalize_place, normalize_world, AgentDto, PlaceDto, WorldDto},
    generation2::Generation2Store,
    resource_driver::ResourceDriver,
    runtime::{SystemClock, SystemRandom},
};
use isolation::Trial;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, value::RawValue, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{self, BufRead, Read, Write},
    os::windows::io::AsRawHandle,
    process::ExitCode,
    sync::Arc,
};
use uuid::Uuid;
use windows_sys::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_PIPE};

const MAX_LINE: usize = 1024 * 1024;
const VERSION: u32 = 1;
type Driver = ResourceDriver<SystemClock, SystemRandom>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request<'a> {
    protocol_version: u32,
    trial_id: Uuid,
    operation_id: Uuid,
    expected_revision: Option<u64>,
    method: &'a str,
    params: &'a RawValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoParams {}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Initialize {
    definitions_digest: String,
    settings_version: u32,
    approval_ref: Uuid,
    definitions: Definitions,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Definitions {
    world: WorldDto,
    place: PlaceDto,
    agents: Vec<AgentDto>,
}

impl Initialize {
    fn approved(self) -> Result<Definitions, Error> {
        let definitions = self.definitions;
        let canonical = serde_json::to_value(&definitions).map_err(|_| Error::InvalidInput)?;
        let canonical = serde_json::to_vec(&canonical).map_err(|_| Error::InvalidInput)?;
        if self.settings_version != 1
            || self.approval_ref.is_nil()
            || self.definitions_digest != format!("{:x}", Sha256::digest(canonical))
            || definitions.world.revision != 0
            || definitions.place.revision != 0
            || definitions.place.world_id != definitions.world.id
            || definitions.agents.is_empty()
            || definitions.agents.len() > 32
        {
            return Err(Error::InvalidInput);
        }
        let world = normalize_world(definitions.world)?;
        let place = normalize_place(definitions.place)?;
        let mut ids = HashSet::new();
        let mut agents = Vec::new();
        for agent in definitions.agents {
            if agent.revision != 0 || agent.model_profile_id.is_some() || agent.world_id != world.id
            {
                return Err(Error::InvalidInput);
            }
            let agent = normalize_agent(agent)?;
            if !ids.insert(agent.id.clone()) {
                return Err(Error::InvalidInput);
            }
            agents.push(agent);
        }
        Ok(Definitions {
            world,
            place,
            agents,
        })
    }
}

struct InitializationReceipt {
    operation_id: Uuid,
    digest: String,
    result: Value,
}

struct Worker {
    trial: Trial,
    trial_id: Uuid,
    owner_epoch: Uuid,
    revision: u64,
    driver: Option<Arc<Driver>>,
    blocked: bool,
    initialization: Option<InitializationReceipt>,
}

impl Worker {
    async fn initialize(
        &mut self,
        params: Initialize,
        operation_id: Uuid,
        digest: String,
    ) -> Result<Value, &'static str> {
        if self.blocked {
            return Err("ReadinessBlocked");
        }
        if self.driver.is_some() {
            return Err("IdConflict");
        }
        let definitions = params.approved().map_err(|_| "InvalidInput")?;
        let receipt = InitializationReceipt {
            operation_id,
            digest,
            result: self.status_value("Paused"),
        };
        match self.initialize_store(definitions, &receipt).await {
            Ok(driver) => {
                self.driver = Some(driver);
                self.revision = 1;
                let result = receipt.result.clone();
                self.initialization = Some(receipt);
                Ok(result)
            }
            Err(_) => {
                self.blocked = true;
                self.revision = 1;
                Err("ReadinessBlocked")
            }
        }
    }

    async fn initialize_store(
        &mut self,
        definitions: Definitions,
        receipt: &InitializationReceipt,
    ) -> Result<Arc<Driver>, Error> {
        let store = Arc::new(Generation2Store::open(self.trial.prepare_database()?).await?);
        let driver =
            ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom).await?;
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| Error::Storage)?;
        let empty: bool = sqlx::query_scalar(
            "SELECT NOT (
                EXISTS(SELECT 1 FROM simulation_turns) OR
                EXISTS(SELECT 1 FROM experienced_turns) OR
                EXISTS(SELECT 1 FROM simulation_events) OR
                EXISTS(SELECT 1 FROM memory_sources) OR
                EXISTS(SELECT 1 FROM resource_executions)
            )",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
        if !empty {
            return Err(Error::InvariantViolation);
        }
        Generation2Store::register_definitions_in(
            &mut tx,
            definitions.world,
            definitions.place,
            definitions.agents,
        )
        .await?;
        sqlx::query(
            "CREATE TABLE experiment_initialization (
                singleton INTEGER PRIMARY KEY CHECK (singleton=1),
                operation_id TEXT NOT NULL,
                digest TEXT NOT NULL CHECK(length(digest)=64),
                receipt TEXT NOT NULL
            ) STRICT",
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO experiment_initialization VALUES (1, ?, ?, ?)")
            .bind(receipt.operation_id.to_string())
            .bind(&receipt.digest)
            .bind(receipt.result.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        Ok(driver)
    }

    async fn reopen(&mut self) -> Result<(), Error> {
        let store = Arc::new(Generation2Store::open(self.trial.existing_database()?).await?);
        let saved: (String, String, String) = sqlx::query_as(
            "SELECT operation_id,digest,receipt FROM experiment_initialization WHERE singleton=1",
        )
        .fetch_one(&store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
        let operation_id = uuid_arg(saved.0.into()).ok_or(Error::InvariantViolation)?;
        let result: Value = serde_json::from_str(&saved.2).map_err(|_| Error::Storage)?;
        if saved.1.len() != 64
            || !saved.1.bytes().all(|byte| byte.is_ascii_hexdigit())
            || result["trialId"] != self.trial_id.to_string()
            || result["state"] != "Paused"
        {
            return Err(Error::InvariantViolation);
        }
        self.driver = Some(ResourceDriver::new(store, SystemClock::default(), SystemRandom).await?);
        self.revision = 1;
        self.initialization = Some(InitializationReceipt {
            operation_id,
            digest: saved.1,
            result,
        });
        Ok(())
    }

    async fn status(&self) -> Result<Value, &'static str> {
        let state = if self.blocked {
            "Blocked"
        } else if self.driver.is_some() {
            "Paused"
        } else {
            "Empty"
        };
        let mut result = self.status_value(state);
        if let Some(driver) = &self.driver {
            let progress = driver
                .experiment_progress()
                .await
                .map_err(|_| "ReadinessBlocked")?;
            result["completedTurns"] = json!(progress.completed_turns);
            result["lastTurnNumber"] = json!(progress.last_turn_number);
            result["readyStopped"] = json!(!self.blocked && progress.ready_stopped);
            result["runIntent"] = json!(progress.run_intent);
        }
        Ok(result)
    }

    fn status_value(&self, state: &str) -> Value {
        json!({
            "state": state, "trialId": self.trial_id, "ownerEpoch": self.owner_epoch,
            "completedTurns": 0, "lastTurnNumber": null, "runIntent": false, "readyStopped": false,
        })
    }

    async fn handle(&mut self, request: Request<'_>) -> (Value, bool) {
        let id = request.operation_id;
        let result = self.execute(&request).await;
        match result {
            Ok(value) => (
                json!({"operationId": id, "stateRevision": self.revision,
                    "status": "completed", "result": value}),
                request.method == "shutdown",
            ),
            Err(code) => (rejected(Some(id), self.revision, code), false),
        }
    }

    fn validate_request(&self, request: &Request<'_>) -> Result<(), &'static str> {
        if request.protocol_version != VERSION {
            return Err("VersionMismatch");
        }
        if request.trial_id != self.trial_id || request.operation_id.is_nil() {
            return Err("InvalidInput");
        }
        if request.method == "initialize" && request.expected_revision.is_none() {
            return Err("InvalidInput");
        }
        Ok(())
    }

    async fn execute(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
        self.validate_request(request)?;
        if request.method == "initialize" {
            let params: Initialize =
                serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            let canonical = json!({
                "method": request.method,
                "expectedRevision": request.expected_revision,
                "params": params,
            });
            let encoded = serde_json::to_vec(&canonical).map_err(|_| "InvalidInput")?;
            let digest = format!("{:x}", Sha256::digest(encoded));
            if let Some(receipt) = self
                .initialization
                .as_ref()
                .filter(|receipt| receipt.operation_id == request.operation_id)
            {
                return if receipt.digest == digest {
                    Ok(receipt.result.clone())
                } else {
                    Err("IdConflict")
                };
            }
            self.check_revision(request)?;
            return self.initialize(params, request.operation_id, digest).await;
        }
        if self
            .initialization
            .as_ref()
            .is_some_and(|receipt| receipt.operation_id == request.operation_id)
        {
            return Err("IdConflict");
        }
        self.check_revision(request)?;
        let no_params =
            || serde_json::from_str::<NoParams>(request.params.get()).map_err(|_| "InvalidInput");
        match request.method {
            "hello" => {
                no_params()?;
                Ok(json!({
                    "protocolVersion": VERSION,
                    "capabilities": ["hello", "status", "initialize", "shutdown"],
                    "progressUnits": ["completed_turn"],
                    "ownerEpoch": self.owner_epoch, "realApi": false,
                }))
            }
            "status" => {
                no_params()?;
                self.status().await
            }
            "shutdown" => {
                no_params()?;
                self.close().await;
                self.status().await
            }
            _ => Err("UnsupportedCapability"),
        }
    }

    fn check_revision(&self, request: &Request<'_>) -> Result<(), &'static str> {
        if request
            .expected_revision
            .is_some_and(|revision| revision != self.revision)
        {
            return Err("StaleRevision");
        }
        Ok(())
    }

    async fn close(&self) {
        if let Some(driver) = &self.driver {
            driver.request_shutdown();
            driver.wait_idle().await;
        }
    }
}

fn rejected(operation_id: Option<Uuid>, revision: u64, code: &str) -> Value {
    json!({"operationId": operation_id, "stateRevision": revision,
           "status": "rejected", "error": {"code": code}})
}

async fn serve(
    worker: &mut Worker,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    loop {
        let mut line = Vec::new();
        let mut limited = (&mut input).take((MAX_LINE + 1) as u64);
        if limited.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let overlong = line.len() > MAX_LINE;
        let (response, shutdown) = if overlong || !line.ends_with(b"\n") {
            (rejected(None, worker.revision, "InvalidInput"), true)
        } else {
            match serde_json::from_slice::<Request<'_>>(&line) {
                Ok(request) => worker.handle(request).await,
                Err(_) => (rejected(None, worker.revision, "InvalidInput"), false),
            }
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
        if shutdown {
            return Ok(());
        }
    }
}

fn uuid_arg(arg: std::ffi::OsString) -> Option<Uuid> {
    let text = arg.to_str()?;
    let id = Uuid::parse_str(text).ok()?;
    (!id.is_nil() && id.hyphenated().to_string() == text).then_some(id)
}

pub async fn run() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let stdin = io::stdin();
    let stdout = io::stdout();
    // SAFETY: the console handles are owned by the process and not closed here.
    let pipes = unsafe {
        GetFileType(stdin.as_raw_handle()) == FILE_TYPE_PIPE
            && GetFileType(stdout.as_raw_handle()) == FILE_TYPE_PIPE
    };
    let (Some(experiment_id), Some(trial_id), true) = (
        args.next().and_then(uuid_arg),
        args.next().and_then(uuid_arg),
        pipes,
    ) else {
        eprintln!("InvalidInput");
        return ExitCode::FAILURE;
    };
    let reopen = match args.next() {
        None => false,
        Some(flag) if flag == "--reopen" && args.next().is_none() => true,
        _ => {
            eprintln!("InvalidInput");
            return ExitCode::FAILURE;
        }
    };
    let trial = match Trial::claim(experiment_id, trial_id, reopen) {
        Ok(trial) => trial,
        Err(error) => {
            eprintln!(
                "{}",
                if error == Error::Conflict {
                    "IdConflict"
                } else {
                    "ResourceUnavailable"
                }
            );
            return ExitCode::FAILURE;
        }
    };
    let mut worker = Worker {
        trial,
        trial_id,
        owner_epoch: Uuid::new_v4(),
        revision: 0,
        driver: None,
        blocked: false,
        initialization: None,
    };
    if reopen && worker.reopen().await.is_err() {
        eprintln!("ReadinessBlocked");
        return ExitCode::FAILURE;
    }
    let result = serve(&mut worker, stdin.lock(), stdout.lock()).await;
    worker.close().await;
    if result.is_err() {
        eprintln!("TransportClosed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
pub(crate) async fn fresh_test_store() -> (impl Sized, Generation2Store) {
    let mut trial = Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
    let store = Generation2Store::open(trial.prepare_database().unwrap())
        .await
        .unwrap();
    (trial, store)
}
