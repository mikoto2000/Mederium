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

#[derive(Deserialize)]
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

struct Worker {
    trial: Trial,
    trial_id: Uuid,
    owner_epoch: Uuid,
    revision: u64,
    driver: Option<Arc<Driver>>,
    blocked: bool,
}

impl Worker {
    async fn initialize(&mut self, params: Initialize) -> Result<Value, &'static str> {
        if self.blocked {
            return Err("ReadinessBlocked");
        }
        if self.driver.is_some() {
            return Err("IdConflict");
        }
        let definitions = params.approved().map_err(|_| "InvalidInput")?;
        match self.initialize_store(definitions).await {
            Ok(driver) => {
                self.driver = Some(driver);
                self.revision = 1;
                Ok(self.status())
            }
            Err(_) => {
                self.blocked = true;
                self.revision = 1;
                Err("ReadinessBlocked")
            }
        }
    }

    async fn initialize_store(&mut self, definitions: Definitions) -> Result<Arc<Driver>, Error> {
        let store = Generation2Store::open(self.trial.prepare_database()?).await?;
        store
            .register_definitions(definitions.world, definitions.place, definitions.agents)
            .await?;
        let empty: bool = sqlx::query_scalar(
            "SELECT NOT (
                EXISTS(SELECT 1 FROM simulation_turns) OR
                EXISTS(SELECT 1 FROM experienced_turns) OR
                EXISTS(SELECT 1 FROM simulation_events) OR
                EXISTS(SELECT 1 FROM memory_sources) OR
                EXISTS(SELECT 1 FROM resource_executions)
            )",
        )
        .fetch_one(&store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
        if !empty {
            return Err(Error::InvariantViolation);
        }
        ResourceDriver::new(Arc::new(store), SystemClock::default(), SystemRandom).await
    }

    fn status(&self) -> Value {
        let state = if self.blocked {
            "Blocked"
        } else if self.driver.is_some() {
            "Paused"
        } else {
            "Empty"
        };
        json!({
            "state": state, "trialId": self.trial_id, "ownerEpoch": self.owner_epoch,
            "completedTurns": 0, "lastTurnNumber": null, "runIntent": false,
        })
    }

    async fn handle(&mut self, request: Request<'_>) -> (Value, bool) {
        let id = request.operation_id;
        let result = match self.validate_request(&request) {
            Ok(()) => self.execute(&request).await,
            Err(code) => Err(code),
        };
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
        if request
            .expected_revision
            .is_some_and(|revision| revision != self.revision)
        {
            return Err("StaleRevision");
        }
        Ok(())
    }

    async fn execute(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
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
                Ok(self.status())
            }
            "initialize" => {
                let params =
                    serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
                self.initialize(params).await
            }
            "shutdown" => {
                no_params()?;
                self.close().await;
                Ok(self.status())
            }
            _ => Err("UnsupportedCapability"),
        }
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
    let (Some(experiment_id), Some(trial_id), None, true) = (
        args.next().and_then(uuid_arg),
        args.next().and_then(uuid_arg),
        args.next(),
        pipes,
    ) else {
        eprintln!("InvalidInput");
        return ExitCode::FAILURE;
    };
    let trial = match Trial::create(experiment_id, trial_id) {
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
    };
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
