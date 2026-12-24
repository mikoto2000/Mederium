//! Phase 1a worker over inherited UTF-8 JSON Lines pipes.
pub(crate) mod admission;
#[cfg(test)]
pub(crate) mod admission_contract;
mod approval;
mod artifacts;
mod baseline_capture;
mod capture;
mod fork_contract;
pub(crate) mod https;
#[cfg(test)]
mod integration_contracts;
#[cfg(test)]
pub(crate) mod ir06;
mod isolation;
mod memory_observation;
#[cfg(test)]
mod monitor_contract;
pub(crate) mod offline;
mod research_format;
mod research_seed;
mod research_store;
mod research_worker;
mod source_manifest;
mod storage_binding;
mod storage_root;

use crate::{
    catalog::{normalize_agent, normalize_place, normalize_world, AgentDto, PlaceDto, WorldDto},
    generation2::{Generation2Store, TurnReceipt},
    resource_driver::{OfflineSettings, ResourceControl, ResourceDriver, TurnTiming},
    resource_turn_runner::ResourceTurnOutcome,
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
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    capture_policy: Option<Vec<baseline_capture::Policy>>,
    definitions_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    https_plan: Option<approval::Plan>,
    settings_version: u32,
    approval_ref: Uuid,
    definitions: Definitions,
    fake_settings: Option<OfflineSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    https_settings: Option<https::Settings>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Definitions {
    #[serde(rename = "contractVersion")]
    contract_version: String,
    world: WorldDto,
    place: PlaceDto,
    agents: Vec<AgentDto>,
}

// Keep these scalar ranges and the reservation fold in sync with the Python
// definition validator. Comparison never changes the approved source text.
fn valid_definition_text(value: &str) -> bool {
    let whitespace = |c| {
        matches!(
            c,
            '\t' | '\n' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        )
    };
    if value.trim_matches(whitespace).is_empty()
        || value.chars().any(|c| {
            matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
                && !matches!(c, '\t' | '\n' | '\r')
        })
    {
        return false;
    }
    let folded: String = value
        .chars()
        .map(|c| match c {
            'İ' | 'ı' => 'i',
            'ſ' => 's',
            'K' => 'k',
            _ => c,
        })
        .collect();
    !artifacts::looks_sensitive(&folded)
}

impl Initialize {
    fn approved(self) -> Result<(Definitions, Option<OfflineSettings>), Error> {
        let definitions = self.definitions;
        let canonical = serde_json::to_value(&definitions).map_err(|_| Error::InvalidInput)?;
        let canonical = serde_json::to_vec(&canonical).map_err(|_| Error::InvalidInput)?;
        if self.settings_version != 1
            || self.approval_ref.is_nil()
            || self.definitions_digest != format!("{:x}", Sha256::digest(canonical))
        {
            return Err(Error::InvalidInput);
        }
        Ok((definitions.validated()?, self.fake_settings))
    }
}

impl Definitions {
    fn validated(self) -> Result<Self, Error> {
        let definitions = self;
        if definitions.contract_version != PRODUCT_CONTRACT
            || definitions.world.revision != 0
            || definitions.place.revision != 0
            || definitions.place.world_id != definitions.world.id
            || definitions.agents.is_empty()
            || definitions.agents.len() > 32
        {
            return Err(Error::InvalidInput);
        }
        // Registration permits generated IDs and empty descriptions in the editor.
        // Experiment subjects must already have a frozen identity and approved material.
        for (id, name, body) in std::iter::once((
            &definitions.world.id,
            &definitions.world.name,
            &definitions.world.markdown,
        ))
        .chain(std::iter::once((
            &definitions.place.id,
            &definitions.place.name,
            &definitions.place.markdown,
        )))
        .chain(
            definitions
                .agents
                .iter()
                .map(|a| (&a.id, &a.name, &a.markdown)),
        ) {
            if Uuid::parse_str(id).map_or(true, |uuid| uuid.is_nil() || uuid.to_string() != *id)
                || !valid_definition_text(name)
                || !valid_definition_text(body)
            {
                return Err(Error::InvalidInput);
            }
        }
        let world = normalize_world(definitions.world)?;
        let place = normalize_place(definitions.place)?;
        let mut ids = HashSet::new();
        let mut agents = Vec::new();
        for agent in definitions.agents {
            if agent.icon_data_url.is_some()
                || agent.revision != 0
                || agent.model_profile_id.is_some()
                || agent.world_id != world.id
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
            contract_version: definitions.contract_version,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Advance {
    unit: String,
    target: i64,
    #[serde(default, rename = "observeAt")]
    observe_at: Vec<artifacts::Observe>,
    #[serde(default, rename = "fakeBudget")]
    fake_budget: Option<BudgetRef>,
    #[serde(default, rename = "httpsBudget")]
    https_budget: Option<BudgetRef>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BudgetRef {
    id: Uuid,
    version: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AuthorizeGrant {
    grant: admission::Grant,
    #[serde(default)]
    lease: Option<admission::Lease>,
    definition: Option<approval::DefinitionIdentity>,
    plan_digest: Option<String>,
    approved_digest: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopParams {
    reason: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SwitchPlan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from_budget: Option<BudgetRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to_budget: Option<BudgetRef>,
    agent_ids: Vec<Uuid>,
    profile_id: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ApplySwitch {
    change: SwitchPlan,
    preview_digest: String,
    approval_ref: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Events {
    after_seq: i64,
    limit: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Checkpoint {
    completed_turns: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Restore {
    source_trial_id: Uuid,
    checkpoint_id: Uuid,
    manifest_digest: Option<String>,
    https_plan: Option<approval::Plan>,
}

struct Running {
    id: Uuid,
    target: i64,
    revision: u64,
    draining: bool,
    pause: watch::Sender<bool>,
    task: JoinHandle<Result<Option<TurnReceipt>, Error>>,
}

struct Worker {
    trial: Trial,
    trial_id: Uuid,
    owner_epoch: Uuid,
    started: std::time::Instant,
    revision: u64,
    driver: Option<Arc<Driver>>,
    blocked: bool,
    initialization: Option<InitializationReceipt>,
    running: Option<Running>,
}

fn observation_contract() -> Value {
    json!({"version":memory_observation::VERSION,"compatibleBuild":artifacts::BUILD})
}

impl Worker {
    async fn initialize(
        &mut self,
        mut params: Initialize,
        operation_id: Uuid,
        digest: String,
    ) -> Result<Value, &'static str> {
        if self.blocked {
            return Err("ReadinessBlocked");
        }
        if self.driver.is_some() {
            return Err("IdConflict");
        }
        let policy = params.capture_policy.take();
        let https = params.https_settings.take();
        let plan = params.https_plan.take();
        if self.trial.scope.is_some()
            && (https.is_some() || plan.is_some() || params.fake_settings.is_none())
        {
            return Err("StorageRootOfflineOnly");
        }
        if https.is_some() != plan.is_some()
            || (https.is_some() && params.fake_settings.is_some())
            || plan.as_ref().is_some_and(|p| !p.valid())
        {
            return Err("InvalidInput");
        }
        let frozen = plan.map(|p| {
            approval::Frozen::new(
                self.trial_id,
                params.definitions_digest.clone(),
                params.approval_ref,
                p,
            )
        });
        let (definitions, fake) = params.approved().map_err(|_| "InvalidInput")?;
        let mut result = self.status_value("Paused");
        result["observationContract"] = observation_contract();
        let receipt = InitializationReceipt {
            operation_id,
            digest,
            result,
        };
        match self
            .initialize_store(definitions, fake, https, frozen, policy, &receipt)
            .await
        {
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
        fake: Option<OfflineSettings>,
        https: Option<https::Settings>,
        frozen: Option<approval::Frozen>,
        policy: Option<Vec<baseline_capture::Policy>>,
        receipt: &InitializationReceipt,
    ) -> Result<Arc<Driver>, Error> {
        let store =
            Arc::new(Generation2Store::open_experiment(self.trial.prepare_database()?).await?);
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
        artifacts::schema(&mut tx).await?;
        if let Some(binding) = &self.trial.binding {
            binding.install(&mut tx).await?;
        }
        if let Some(frozen) = frozen {
            frozen.store(&mut tx).await.map_err(|_| Error::Storage)?;
        }
        if let Some(policy) = policy {
            baseline_capture::install(&mut tx, &policy).await?;
        }
        sqlx::query("INSERT INTO experiment_initialization VALUES (1, ?, ?, ?, ?)")
            .bind(receipt.operation_id.to_string())
            .bind(&receipt.digest)
            .bind(receipt.result.to_string())
            .bind(fake.is_none() && https.is_none())
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        let configure = fake.is_some() || https.is_some();
        if let Some(settings) = https {
            if !(1..=9).contains(&settings.models.len()) {
                return Err(Error::InvalidInput);
            }
            for model in &settings.models {
                model.register(&driver).await?;
            }
            driver
                .configure_experiment_world(
                    settings.world_token_limit,
                    settings.models[0].profile_id,
                )
                .await?;
        } else if let Some(settings) = fake {
            driver.configure_offline(settings).await?;
        }
        if configure {
            sqlx::query("UPDATE experiment_initialization SET complete=1 WHERE singleton=1")
                .execute(&store.resources().pool)
                .await
                .map_err(|_| Error::Storage)?;
        }
        if self.trial.binding.is_some() {
            storage_binding::persist(&store.resources().pool).await?;
        }
        Ok(driver)
    }

    async fn reopen(&mut self) -> Result<(), Error> {
        if !self.trial.has_database_directory()? {
            return if self.trial.scope.is_some() {
                Err(Error::GateClosed)
            } else {
                Ok(())
            };
        }
        let path = self.trial.existing_database()?.to_owned();
        let _verified = match &self.trial.binding {
            Some(binding) => Some(
                binding
                    .verify(&path.join("generation-2/mederium.db"))
                    .await?,
            ),
            None => None,
        };
        let store = Arc::new(Generation2Store::open_experiment(&path).await?);
        if self.trial.scope.is_some() {
            require_offline_trial(&store.resources().pool).await?;
        }
        let saved: (String, String, String) = sqlx::query_as(
            "SELECT operation_id,digest,receipt FROM experiment_initialization WHERE singleton=1 AND complete=1",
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
        let journal: (i64, bool) = sqlx::query_as(
            "SELECT coalesce(max(revision),1),
                coalesce(max(json_extract(result,'$.state')='Blocked'),0)
            FROM (
                SELECT revision,result FROM experiment_advances UNION ALL
                SELECT revision,result FROM experiment_controls UNION ALL
                SELECT revision,result FROM experiment_switches UNION ALL
                SELECT revision,NULL FROM experiment_restore
            )",
        )
        .fetch_one(&store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| Error::Storage)?;
        artifacts::observation_schema(&mut tx).await?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        let budgeted: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_fake_grants)")
                .fetch_one(&store.resources().pool)
                .await
                .map_err(|_| Error::Storage)?;
        self.driver = Some(ResourceDriver::new(store, SystemClock::default(), SystemRandom).await?);
        self.revision = u64::try_from(journal.0).map_err(|_| Error::InvariantViolation)?;
        self.blocked = journal.1;
        if budgeted {
            let (path, _pin) = self.trial.admission_path()?;
            admission::Ledger::open(&path)
                .await?
                .observe_owner_loss(self.trial_id, self.owner_epoch)
                .await?;
        }
        self.reconcile_interrupted_advance().await?;
        self.initialization = Some(InitializationReceipt {
            operation_id,
            digest: saved.1,
            result,
        });
        Ok(())
    }

    async fn reconcile_interrupted_advance(&mut self) -> Result<(), Error> {
        let driver = self.driver.as_ref().ok_or(Error::InvariantViolation)?;
        let pool = &driver.store().resources().pool;
        let open_runs: Vec<(String, i64)> = sqlx::query_as(
            "SELECT operation_id,target FROM experiment_advances WHERE result IS NULL LIMIT 2",
        )
        .fetch_all(pool)
        .await
        .map_err(|_| Error::Storage)?;
        if open_runs.is_empty() {
            return Ok(());
        }
        let progress = driver.experiment_progress().await?;
        if self.blocked || open_runs.len() != 1 || !progress.ready_stopped {
            self.blocked = true;
            return Ok(());
        }
        let (id, target) = &open_runs[0];
        let missed: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_observation_schedule WHERE completed_turns<=? AND receipt IS NULL)")
            .bind(progress.completed_turns).fetch_one(pool).await.map_err(|_| Error::Storage)?;
        if missed || progress.completed_turns > *target {
            self.blocked = true;
            return Ok(());
        }
        let mut receipt = self.status().await.map_err(|_| Error::Storage)?;
        receipt["stopReason"] = if progress.completed_turns == *target {
            json!("TargetReached")
        } else {
            json!("ProcessInterrupted")
        };
        let mut tx = pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| Error::Storage)?;
        sqlx::query(
            "UPDATE experiment_advances SET result=? WHERE operation_id=? AND result IS NULL",
        )
        .bind(receipt.to_string())
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
        sqlx::query(
            "UPDATE experiment_controls SET result=? WHERE advance_id=? AND result IS NULL",
        )
        .bind(receipt.to_string())
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
        tx.commit().await.map_err(|_| Error::Storage)
    }

    async fn status(&self) -> Result<Value, &'static str> {
        let state = if self.blocked {
            "Blocked"
        } else if let Some(run) = &self.running {
            if run.draining {
                "Draining"
            } else {
                "Running"
            }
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
            if progress.ready_stopped
                && !self.blocked
                && self.running.is_none()
                && self.revision > 1
            {
                result["state"] = json!("ReadyStopped");
            }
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
        let prior = match self.prior_operation(&request).await {
            Ok(prior) => prior,
            Err(code) => return (rejected(Some(id), self.revision, code), false),
        };
        let result = self.execute(&request).await;
        match result {
            Ok(value) => (
                json!({"operationId": id, "stateRevision": prior.unwrap_or(self.revision),
                    "status": if value["pending"].as_bool() == Some(true) { "accepted" } else { "completed" },
                    "result": value}),
                request.method == "shutdown",
            ),
            Err(code) => (rejected(Some(id), self.revision, code), false),
        }
    }

    async fn prior_operation(&self, request: &Request<'_>) -> Result<Option<u64>, &'static str> {
        self.validate_request(request)?;
        if self
            .initialization
            .as_ref()
            .is_some_and(|receipt| receipt.operation_id == request.operation_id)
        {
            return if request.method == "initialize" {
                Ok(Some(1))
            } else {
                Err("IdConflict")
            };
        }
        let Some(driver) = self.driver.as_ref() else {
            return Ok(None);
        };
        let id = request.operation_id.to_string();
        let saved: Option<(String, i64)> = sqlx::query_as(
            "SELECT 'advance',revision FROM experiment_advances WHERE operation_id=?
             UNION ALL SELECT 'control',revision FROM experiment_controls WHERE operation_id=?
             UNION ALL SELECT 'applyChange',revision FROM experiment_switches WHERE operation_id=?
             UNION ALL SELECT 'checkpoint',revision FROM experiment_checkpoints WHERE operation_id=?
             UNION ALL SELECT 'restore',revision FROM experiment_restore WHERE operation_id=?",
        )
        .bind(&id)
        .bind(&id)
        .bind(&id)
        .bind(&id)
        .bind(&id)
        .fetch_optional(&driver.store().resources().pool)
        .await
        .map_err(|_| "ReadinessBlocked")?;
        let kind = match request.method {
            "resume" => "advance",
            "pause" | "stop" => "control",
            other => other,
        };
        match saved {
            None => Ok(None),
            Some((saved, _)) if saved != kind => Err("IdConflict"),
            Some((_, revision)) => u64::try_from(revision)
                .map(Some)
                .map_err(|_| "ReadinessBlocked"),
        }
    }

    fn validate_request(&self, request: &Request<'_>) -> Result<(), &'static str> {
        if request.protocol_version != VERSION {
            return Err("VersionMismatch");
        }
        if request.trial_id != self.trial_id || request.operation_id.is_nil() {
            return Err("InvalidInput");
        }
        if self.trial.scope.is_some()
            && matches!(
                request.method,
                "httpsConfiguration"
                    | "approveHttpsRoute"
                    | "authorizeHttps"
                    | "connectionTest"
                    | "preflightHttps"
            )
        {
            return Err("StorageRootOfflineOnly");
        }
        if request.method == "initialize" && request.expected_revision.is_none() {
            return Err("InvalidInput");
        }
        Ok(())
    }

    async fn execute(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
        if request.method == "initialize" {
            let wire: Value =
                serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            if wire
                .pointer("/definitions/contractVersion")
                .and_then(Value::as_str)
                != Some(PRODUCT_CONTRACT)
            {
                return Err("UnsupportedProductDefinitionContract");
            }
            let params: Initialize =
                serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            if wire.get("definitions")
                != Some(&serde_json::to_value(&params.definitions).map_err(|_| "InvalidInput")?)
            {
                return Err("InvalidInput");
            }
            if let Some(frozen) = &self.trial.frozen {
                frozen.verify_initialize(&wire)?;
            }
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
        match request.method {
            "advance" | "resume" => return self.advance(request).await,
            "pause" | "stop" => return self.control(request).await,
            "previewChange" => return self.preview_switch(request).await,
            "applyChange" => return self.apply_switch(request).await,
            "registerAllocation" => return self.register_allocation(request).await,
            "registerPricingEvidence" => return self.register_pricing(request).await,
            "httpsConfiguration" | "approveHttpsRoute" => {
                return self.https_configuration(request).await
            }
            "authorizeFake" | "authorizeHttps" => return self.authorize_grant(request).await,
            "connectionTest" => return Box::pin(self.connection_test(request)).await,
            "preflightHttps" => return self.preflight_https(request).await,
            "usageList" | "usageReconcile" | "usageHistory" => {
                if self.running.is_some() {
                    return Err("QuiescenceRequired");
                }
                let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
                let (path, _pin) = self
                    .trial
                    .admission_path()
                    .map_err(|_| "ResourceUnavailable")?;
                let ledger = admission::Ledger::open(&path)
                    .await
                    .map_err(|_| "ResourceUnavailable")?;
                return Box::pin(ledger.usage_operation(
                    driver,
                    self.trial.experiment_id,
                    self.trial_id,
                    request,
                ))
                .await;
            }
            "budgetStatus" => return self.budget_status(request).await,
            "events" | "observe" | "observeCurrent" | "capturePage" | "checkpoint" | "restore" => {
                return self.artifact_operation(request).await
            }
            _ => {}
        }
        self.check_revision(request)?;
        let no_params =
            || serde_json::from_str::<NoParams>(request.params.get()).map_err(|_| "InvalidInput");
        match request.method {
            "hello" => {
                no_params()?;
                let mut response = json!({
                    "protocolVersion": VERSION,
                    "definitionContract": PRODUCT_CONTRACT,
                    "observationContract": observation_contract(),
                    "capabilities": ["hello", "status", "initialize", "advance", "pause", "stop", "resume", "previewChange", "applyChange", "events", "observe", "observeCurrent", "capturePage", "checkpoint", "restore", "httpsConfiguration", "approveHttpsRoute", "authorizeHttps", "connectionTest", "preflightHttps", "authorizeFake", "registerAllocation", "registerPricingEvidence", "budgetStatus", "usageList", "usageReconcile", "usageHistory", "shutdown"],
                    "progressUnits": ["completed_turn"],
                    "ownerEpoch": self.owner_epoch, "realApi": false,
                });
                if let Some(scope) = &self.trial.scope {
                    response["storageRootId"] = json!(scope.id);
                }
                Ok(response)
            }
            "status" => {
                no_params()?;
                self.status().await
            }
            "shutdown" => {
                no_params()?;
                if self.running.is_some() {
                    return Err("Busy");
                }
                self.close().await;
                self.status().await
            }
            _ => Err("UnsupportedCapability"),
        }
    }

    async fn register_pricing(&self, request: &Request<'_>) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        let driver = self.driver.as_ref().ok_or("QuiescenceRequired")?;
        if self.running.is_some()
            || self.blocked
            || !driver
                .experiment_progress()
                .await
                .map_err(|_| "ReadinessBlocked")?
                .ready_stopped
        {
            return Err("QuiescenceRequired");
        }
        let evidence: admission::evidence::PricingEvidence =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        if evidence.terms.experiment != self.trial.experiment_id {
            return Err("InvalidInput");
        }
        let (path, _pin) = self
            .trial
            .admission_path()
            .map_err(|_| "ResourceUnavailable")?;
        let ledger = self.open_registration_ledger(&path).await?;
        ledger
            .register_pricing_evidence(&evidence)
            .await
            .map_err(|_| "PricingEvidenceRejected")?;
        Ok(
            json!({"termsDigest":evidence.approved_terms_sha256,"pricingId":evidence.terms.pricing.id,"version":evidence.terms.pricing.version}),
        )
    }

    async fn open_registration_ledger(
        &self,
        path: &std::path::Path,
    ) -> Result<admission::Ledger, &'static str> {
        if self.trial.scope.is_some() {
            return admission::Ledger::open(path)
                .await
                .map_err(|_| "ResourceUnavailable");
        }
        // The private installation marker survives checkpoint rollback and loss of the database file.
        let marker = path.with_extension("initialized");
        let ledger = if path.try_exists().map_err(|_| "ResourceUnavailable")? {
            admission::Ledger::open(path)
                .await
                .map_err(|_| "ResourceUnavailable")?
        } else {
            let pool = &self
                .driver
                .as_ref()
                .ok_or("ReadinessBlocked")?
                .store()
                .resources()
                .pool;
            let prior: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_fake_grants)")
                    .fetch_one(pool)
                    .await
                    .map_err(|_| "ReadinessBlocked")?;
            if prior {
                return Err("ResourceUnavailable");
            }
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&marker)
                .map_err(|_| "ResourceUnavailable")?;
            file.sync_all().map_err(|_| "ResourceUnavailable")?;
            admission::Ledger::create_empty(path)
                .await
                .map_err(|_| "ResourceUnavailable")?
        };
        // Adopt an existing v1-v4 ledger. An existing marker is never opened for writing.
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(marker)
        {
            Ok(file) => file.sync_all().map_err(|_| "ResourceUnavailable")?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("ResourceUnavailable"),
        }
        Ok(ledger)
    }

    async fn authorize_grant(&self, request: &Request<'_>) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        let driver = self.driver.as_ref().ok_or("QuiescenceRequired")?;
        if self.running.is_some()
            || self.blocked
            || !driver
                .experiment_progress()
                .await
                .map_err(|_| "ReadinessBlocked")?
                .ready_stopped
        {
            return Err("QuiescenceRequired");
        }
        let params: AuthorizeGrant =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let grant = params.grant;
        if let Some(frozen) = &self.trial.frozen {
            let wire: Value =
                serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            if params.lease.is_some() {
                return Err("StorageApprovalMismatch");
            }
            frozen.verify_fake_grant(&wire["grant"], self.trial.experiment_id, self.trial_id)?;
        }
        let https = request.method == "authorizeHttps";
        if grant.experiment != self.trial.experiment_id || grant.trial != self.trial_id {
            return Err("ReadinessBlocked");
        }
        let pool = &driver.store().resources().pool;
        let proof = if https {
            let frozen = approval::Frozen::load(pool, self.trial_id).await?;
            Some(frozen.approve(
                &grant,
                params.definition,
                params.plan_digest.as_deref(),
                params.approved_digest.as_deref(),
                request.params.get(),
            )?)
        } else {
            if params.definition.is_some()
                || params.plan_digest.is_some()
                || params.approved_digest.is_some()
            {
                return Err("InvalidInput");
            }
            None
        };
        if https {
            self.validate_https_grant(&grant).await?;
            if params.lease.as_ref().is_none_or(|lease| {
                lease.experiment != grant.experiment
                    || lease.trial != grant.trial
                    || Some(lease.id) != grant.resource.lease_id()
            }) {
                return Err("ResourceUnavailable");
            }
        } else if grant.route != format!("https://{}.invalid/v1", grant.connection_id.simple())
            || grant.credential_revision.is_some()
            || grant.transport != admission::TransportClass::Fake
        {
            return Err("ReadinessBlocked");
        }
        let (path, _pin) = self
            .trial
            .admission_path()
            .map_err(|_| "ResourceUnavailable")?;
        let ledger = self.open_registration_ledger(&path).await?;
        if let Some(lease) = params.lease {
            if lease.experiment != grant.experiment || lease.trial != grant.trial {
                return Err("ResourceUnavailable");
            }
            if https {
                ledger
                    .match_allocation(&grant, &lease)
                    .await
                    .map_err(|_| "ResourceUnavailable")?;
            } else {
                ledger
                    .record_lease(&lease)
                    .await
                    .map_err(|_| "ResourceUnavailable")?;
            }
        }
        if https {
            ledger
                .preflight(&grant, admission::utc_ms().map_err(|_| "ReadinessBlocked")?)
                .await
                .map_err(|_| "ReadinessBlocked")?;
        }
        if let Some(proof) = proof {
            ledger
                .authorize_https(&grant, &proof, request.operation_id)
                .await
                .map_err(|_| "ApprovalMismatch")?;
        } else {
            ledger
                .authorize(&grant)
                .await
                .map_err(|_| "ReadinessBlocked")?;
        }
        sqlx::query("INSERT INTO experiment_fake_grants VALUES(?,?,?) ON CONFLICT DO NOTHING")
            .bind(grant.id.to_string())
            .bind(grant.version)
            .bind(self.trial_id.to_string())
            .execute(pool)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        Ok(json!({"approvalId":grant.id,"version":grant.version,"realApi":https}))
    }

    async fn budget_status(&self, request: &Request<'_>) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        serde_json::from_str::<NoParams>(request.params.get()).map_err(|_| "InvalidInput")?;
        let (path, _pin) = self
            .trial
            .admission_path()
            .map_err(|_| "ResourceUnavailable")?;
        let ledger = admission::Ledger::open(&path)
            .await
            .map_err(|_| "ResourceUnavailable")?;
        let totals = ledger
            .totals(&self.trial_id)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        Ok(json!({"totals":totals}))
    }

    async fn budget_for(
        &self,
        reference: Option<&BudgetRef>,
        https: bool,
    ) -> Result<Option<admission::DispatchBudget>, &'static str> {
        let pool = &self
            .driver
            .as_ref()
            .ok_or("ReadinessBlocked")?
            .store()
            .resources()
            .pool;
        if self.trial.scope.is_some() && https {
            return Err("StorageRootOfflineOnly");
        }
        let Some(reference) = reference else {
            let required: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_fake_grants) OR EXISTS(SELECT 1 FROM experiment_https_models)")
                    .fetch_one(pool)
                    .await
                    .map_err(|_| "ReadinessBlocked")?;
            return if required {
                Err("ReadinessBlocked")
            } else {
                Ok(None)
            };
        };
        let ready: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM experiment_fake_grants WHERE approval=? AND version=? AND trial=?)",
        ).bind(reference.id.to_string()).bind(reference.version).bind(self.trial_id.to_string())
            .fetch_one(pool).await.map_err(|_| "ReadinessBlocked")?;
        if !ready {
            return Err("ReadinessBlocked");
        }
        let (path, _pin) = self
            .trial
            .admission_path()
            .map_err(|_| "ResourceUnavailable")?;
        let ledger = admission::Ledger::open(&path)
            .await
            .map_err(|_| "ResourceUnavailable")?;
        let grant = ledger
            .load_grant(reference.id, reference.version)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        if grant.experiment != self.trial.experiment_id || grant.trial != self.trial_id {
            return Err("ReadinessBlocked");
        }
        let mut approval_context = None;
        let root = if https {
            let frozen = approval::Frozen::load(pool, self.trial_id).await?;
            let context = frozen.context()?;
            ledger
                .require_https_approval(&grant, &context)
                .await
                .map_err(|_| "ApprovalMismatch")?;
            approval_context = Some(context);
            let model = self.validate_https_grant(&grant).await?;
            ledger
                .preflight(&grant, admission::utc_ms().map_err(|_| "ReadinessBlocked")?)
                .await
                .map_err(|_| "ReadinessBlocked")?;
            model.ca().map_err(|_| "InvalidInput")?
        } else {
            if grant.transport != admission::TransportClass::Fake
                || grant.credential_revision.is_some()
                || grant.route != format!("https://{}.invalid/v1", grant.connection_id.simple())
            {
                return Err("ReadinessBlocked");
            }
            None
        };
        let mut budget = admission::DispatchBudget::new(ledger, grant);
        budget.tls_root = root;
        budget.approval_context = approval_context;
        budget.owner = Some(self.owner_epoch);
        Ok(Some(budget))
    }

    async fn advance(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
        let mut params: Advance =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        if params.unit != "completed_turn"
            || params.target < 0
            || request.expected_revision.is_none()
        {
            return Err("InvalidInput");
        }
        let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
        let pool = &driver.store().resources().pool;
        params
            .observe_at
            .sort_by_key(|observe| observe.completed_turns);
        if params.observe_at.len() > 128
            || params
                .observe_at
                .windows(2)
                .any(|pair| pair[0].completed_turns == pair[1].completed_turns)
            || params.observe_at.iter().any(|observe| {
                observe.validate().is_err() || observe.completed_turns > params.target
            })
        {
            return Err("InvalidInput");
        }
        let fingerprint = format!(
            "{}:{}:{}",
            request.method,
            request.expected_revision.unwrap(),
            params.target
        );
        let fingerprint = if params.observe_at.is_empty() {
            fingerprint
        } else {
            format!(
                "{fingerprint}:{:x}",
                Sha256::digest(serde_json::to_vec(&params.observe_at).map_err(|_| "InvalidInput")?)
            )
        };
        if params.fake_budget.is_some() && params.https_budget.is_some() {
            return Err("InvalidInput");
        }
        if let Some(frozen) = &self.trial.frozen {
            let fake = params.fake_budget.as_ref();
            if params.https_budget.is_some()
                || !frozen.permits_budget(
                    params.target,
                    fake.map(|budget| budget.id),
                    fake.map(|budget| budget.version),
                )
            {
                return Err("StorageApprovalMismatch");
            }
        }
        let reference = params.https_budget.as_ref().or(params.fake_budget.as_ref());
        let fingerprint = if params.https_budget.is_some() {
            format!("{fingerprint}:https")
        } else {
            fingerprint
        };
        let fingerprint = match reference {
            Some(reference) => format!("{fingerprint}:{}:{}", reference.id, reference.version),
            None => fingerprint,
        };
        let old: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT fingerprint,result FROM experiment_advances WHERE operation_id=?",
        )
        .bind(request.operation_id.to_string())
        .fetch_optional(pool)
        .await
        .map_err(|_| "ReadinessBlocked")?;
        if let Some((recorded, result)) = old {
            if recorded != fingerprint {
                return Err("IdConflict");
            }
            return match result {
                Some(result) => serde_json::from_str(&result).map_err(|_| "ReadinessBlocked"),
                None if !self.blocked => Ok(json!({"pending":true,"target":params.target})),
                None => Err("ReadinessBlocked"),
            };
        }
        self.check_revision(request)?;
        if self.running.is_some() {
            return Err("Busy");
        }
        if request.method == "resume" {
            let resumable: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM experiment_controls x
                    JOIN experiment_advances a ON a.operation_id=x.advance_id
                    WHERE x.revision=(SELECT max(revision) FROM experiment_controls)
                    AND x.method='pause' AND x.result IS NOT NULL AND a.target=?
                    AND a.revision=(SELECT max(revision) FROM experiment_advances)
                ) OR EXISTS (
                    SELECT 1 FROM experiment_advances a
                    WHERE a.revision=(SELECT max(revision) FROM experiment_advances)
                    AND a.target=? AND json_extract(a.result,'$.stopReason')='ProcessInterrupted'
                    AND NOT EXISTS(SELECT 1 FROM experiment_controls x WHERE x.advance_id=a.operation_id AND x.method='stop')
                )",
            ).bind(params.target).bind(params.target)
            .fetch_one(pool)
            .await
            .map_err(|_| "ReadinessBlocked")?;
            if !resumable {
                return Err("ReadinessBlocked");
            }
        }
        let status = driver
            .experiment_progress()
            .await
            .map_err(|_| "ReadinessBlocked")?;
        if self.blocked || !status.ready_stopped {
            return Err("ReadinessBlocked");
        }
        if params.target < status.completed_turns {
            return Err("InvalidInput");
        }
        let catalog = driver
            .store()
            .catalog()
            .await
            .map_err(|_| "ReadinessBlocked")?;
        if params.target > status.completed_turns
            && (catalog.agents.is_empty()
                || catalog
                    .agents
                    .iter()
                    .any(|agent| agent.model_profile_id.is_none()))
        {
            return Err("ReadinessBlocked");
        }
        let revision = self
            .revision
            .checked_add(1)
            .and_then(|value| i64::try_from(value).ok())
            .ok_or("ReadinessBlocked")?;
        if params
            .observe_at
            .iter()
            .any(|observe| observe.completed_turns <= status.completed_turns)
        {
            return Err("InvalidInput");
        }
        let budget = self
            .budget_for(reference, params.https_budget.is_some())
            .await?;
        if let Some(budget) = budget.as_ref().filter(|budget| budget.permits_sockets()) {
            let frozen = approval::Frozen::load(pool, self.trial_id).await?;
            if !frozen.accepts_advance(budget.phase(), status.completed_turns, params.target) {
                return Err("ApprovalMismatch");
            }
        }
        let (root, pin) = self
            .trial
            .artifact_root("observations", true)
            .map_err(artifact_error)?;
        let mut tx = pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| "ReadinessBlocked")?;
        let registered: i64 =
            sqlx::query_scalar("SELECT count(*) FROM experiment_observation_schedule")
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| "ReadinessBlocked")?;
        if registered + params.observe_at.len() as i64 > 128 {
            return Err("InvalidInput");
        }
        for observe in &params.observe_at {
            let encoded = serde_json::to_string(observe).map_err(|_| "InvalidInput")?;
            let inserted = sqlx::query(
                "INSERT OR IGNORE INTO experiment_observation_schedule VALUES(?,?,NULL)",
            )
            .bind(observe.completed_turns)
            .bind(encoded)
            .execute(&mut *tx)
            .await
            .map_err(|_| "ReadinessBlocked")?
            .rows_affected();
            if inserted != 1 {
                return Err("IdConflict");
            }
        }
        sqlx::query("INSERT INTO experiment_advances VALUES (?,?,?, ?,NULL)")
            .bind(request.operation_id.to_string())
            .bind(&fingerprint)
            .bind(revision)
            .bind(params.target)
            .execute(&mut *tx)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        tx.commit().await.map_err(|_| "ReadinessBlocked")?;
        self.revision = revision as u64;
        let (pause, receive) = watch::channel(false);
        let driver = driver.clone();
        self.running = Some(Running {
            id: request.operation_id,
            target: params.target,
            revision: self.revision,
            draining: false,
            pause,
            task: tokio::spawn(run_to_target(
                driver,
                params.target,
                receive,
                root,
                pin,
                self.session(),
                budget,
            )),
        });
        Ok(json!({"pending":true,"target":params.target}))
    }

    async fn control(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
        let params: StopParams =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let expected = request.expected_revision.ok_or("InvalidInput")?;
        if params.reason.trim().is_empty() || params.reason.len() > 120 {
            return Err("InvalidInput");
        }
        let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
        let pool = &driver.store().resources().pool;
        let fingerprint = format!(
            "{:x}",
            Sha256::digest(format!("{}:{expected}:{}", request.method, params.reason).as_bytes(),)
        );
        let old: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT fingerprint,result FROM experiment_controls WHERE operation_id=?",
        )
        .bind(request.operation_id.to_string())
        .fetch_optional(pool)
        .await
        .map_err(|_| "ReadinessBlocked")?;
        if let Some((saved, receipt)) = old {
            if saved != fingerprint {
                return Err("IdConflict");
            }
            return receipt.map_or_else(
                || Ok(json!({"pending":true})),
                |receipt| serde_json::from_str(&receipt).map_err(|_| "ReadinessBlocked"),
            );
        }
        self.check_revision(request)?;
        if self.blocked {
            return Err("ReadinessBlocked");
        }
        let revision = self
            .revision
            .checked_add(1)
            .and_then(|value| i64::try_from(value).ok())
            .ok_or("ReadinessBlocked")?;
        let advance_id = self.running.as_ref().map(|run| run.id.to_string());
        let immediate = if advance_id.is_none() {
            Some(self.status().await?)
        } else {
            None
        };
        sqlx::query("INSERT INTO experiment_controls VALUES (?,?,?,?,?,?)")
            .bind(request.operation_id.to_string())
            .bind(request.method)
            .bind(fingerprint)
            .bind(revision)
            .bind(advance_id)
            .bind(immediate.as_ref().map(Value::to_string))
            .execute(pool)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        self.revision = revision as u64;
        if let Some(run) = self.running.as_mut() {
            run.draining = true;
            run.pause.send_replace(true);
            Ok(json!({"pending":true,"target":run.target}))
        } else {
            immediate.ok_or("ReadinessBlocked")
        }
    }

    async fn preview_switch(&self, request: &Request<'_>) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        let mut change = serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let (preview, _) = self.switch_projection(&mut change).await?;
        Ok(preview)
    }

    async fn switch_projection(
        &self,
        change: &mut SwitchPlan,
    ) -> Result<(Value, Vec<AgentDto>), &'static str> {
        if self.running.is_some() || self.blocked {
            return Err("QuiescenceRequired");
        }
        let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
        if !driver
            .experiment_progress()
            .await
            .map_err(|_| "ReadinessBlocked")?
            .ready_stopped
        {
            return Err("QuiescenceRequired");
        }
        change.agent_ids.sort_unstable();
        if change.agent_ids.is_empty()
            || change.agent_ids.len() > 32
            || change.agent_ids.windows(2).any(|pair| pair[0] == pair[1])
        {
            return Err("InvalidInput");
        }
        let next_id = change.profile_id.to_string();
        let model = driver
            .store()
            .load_token_model(&next_id)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        let https: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_https_models)")
                .fetch_one(&driver.store().resources().pool)
                .await
                .map_err(|_| "ReadinessBlocked")?;
        let budgets = if https || change.from_budget.is_some() || change.to_budget.is_some() {
            let from = change.from_budget.as_ref().ok_or("ApprovalRequired")?;
            let to = change.to_budget.as_ref().ok_or("ApprovalRequired")?;
            let (path, _pin) = self
                .trial
                .admission_path()
                .map_err(|_| "ResourceUnavailable")?;
            let ledger = admission::Ledger::open(&path)
                .await
                .map_err(|_| "ResourceUnavailable")?;
            let old = ledger
                .load_grant(from.id, from.version)
                .await
                .map_err(|_| "ApprovalRequired")?;
            let new = ledger
                .load_grant(to.id, to.version)
                .await
                .map_err(|_| "ApprovalRequired")?;
            self.budget_for(Some(to), https).await?;
            let historical = old.trial != self.trial_id;
            if historical {
                // Read-only binding to the source checkpoint. The child still requires its own
                // destination grant, resource allocation and (for HTTPS) vault entry.
                let inherited:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_restore r JOIN experiment_fake_grants g
                    ON g.trial=r.source_trial_id WHERE json_extract(r.receipt,'$.trialId')=? AND r.source_trial_id=? AND g.approval=? AND g.version=?)")
                    .bind(self.trial_id.to_string()).bind(old.trial.to_string()).bind(old.id.to_string()).bind(old.version)
                    .fetch_one(&driver.store().resources().pool).await.map_err(|_|"ReadinessBlocked")?;
                if !inherited {
                    return Err("ApprovalMismatch");
                }
            }
            if https {
                if historical {
                    let (model, _) = self.inspect_https_binding(&old).await?;
                    if model.auth_mode == "bearer" {
                        let version:Option<i64>=sqlx::query_scalar("SELECT revision FROM experiment_checkpoint_credential_versions WHERE connection=? AND config_revision=?")
                            .bind(old.connection_id.to_string()).bind(old.connection_revision).fetch_optional(&driver.store().resources().pool).await.map_err(|_|"RevisionMismatch")?;
                        if version.is_none() || version != old.credential_revision {
                            return Err("RevisionMismatch");
                        }
                    }
                } else {
                    self.validate_https_grant(&old).await?;
                }
            } else {
                if old.transport != admission::TransportClass::Fake
                    || new.resource.lease_id().is_none()
                {
                    return Err("ApprovalMismatch");
                }
                ledger
                    .preflight(&new, admission::utc_ms().map_err(|_| "ReadinessBlocked")?)
                    .await
                    .map_err(|_| "ResourceUnavailable")?;
            }
            if old.experiment != self.trial.experiment_id
                || new.profile_id != change.profile_id
                || old.phase.checked_add(1) != Some(new.phase)
            {
                return Err("ApprovalMismatch");
            }
            Some((old, new))
        } else {
            None
        };
        if !https && model.connection().auth_mode != "none" {
            return Err("ReadinessBlocked");
        }
        let mut route_check = driver
            .store()
            .resources()
            .pool
            .begin()
            .await
            .map_err(|_| "ReadinessBlocked")?;
        crate::storage::SqliteStore::approved_route_in(
            &mut route_check,
            &model.connection().id,
            model.connection().revision,
        )
        .await
        .map_err(|_| "ReadinessBlocked")?;
        crate::resource_ledger::ResourceLedger::connection_ready_in(
            &mut route_check,
            &model.connection().id,
        )
        .await
        .map_err(|_| "ReadinessBlocked")?;
        route_check.commit().await.map_err(|_| "ReadinessBlocked")?;
        let catalog = driver
            .store()
            .catalog()
            .await
            .map_err(|_| "ReadinessBlocked")?;
        let mut updates = Vec::new();
        let mut diffs = Vec::new();
        for id in &change.agent_ids {
            let mut agent = catalog
                .agents
                .iter()
                .find(|agent| agent.id == id.to_string())
                .cloned()
                .ok_or("InvalidInput")?;
            if let Some((old, _)) = &budgets {
                if agent.model_profile_id.as_deref() != Some(&old.profile_id.to_string()) {
                    return Err("ApprovalMismatch");
                }
            }
            diffs.push(
                json!({"agentId": id, "oldProfileId": agent.model_profile_id,
                "agentRevision": agent.revision, "newProfileId": next_id}),
            );
            agent.model_profile_id = Some(next_id.clone());
            updates.push(agent);
        }
        let mut diff = json!({
            "stateRevision":self.revision, "changes":diffs, "connectionId": model.connection().id,
            "connectionRevision":model.connection().revision, "profileRevision": model.profile().revision,
            "modelContractRevision": model.contract().revision(), "realApi":false
        });
        if let Some((old, new)) = budgets {
            let binding = |g: &admission::Grant| {
                json!({"id":g.id,"version":g.version,"phase":g.phase,"profileId":g.profile_id,
                "configurationDigest":g.configuration_sha256,"connectionId":g.connection_id,"routeRevision":g.route_revision,
                "credentialRevision":g.credential_revision,"profileRevision":g.profile_revision,"contractRevision":g.contract_revision,
                "connectionRevision":g.connection_revision,"lease":g.resource.lease_id()})
            };
            diff["fromBudget"] = binding(&old);
            diff["toBudget"] = binding(&new);
            diff["realApi"] = json!(https);
        }
        let data = serde_json::to_vec(&diff).map_err(|_| "InvalidInput")?;
        Ok((
            json!({"diff":diff,"previewDigest":format!("{:x}", Sha256::digest(data))}),
            updates,
        ))
    }

    async fn apply_switch(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
        let mut params: ApplySwitch =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let expected = request.expected_revision.ok_or("InvalidInput")?;
        if params.approval_ref.is_nil() || params.preview_digest.len() != 64 {
            return Err("InvalidInput");
        }
        if let Some(reference) = &params.change.to_budget {
            if params.approval_ref != reference.id {
                return Err("ApprovalMismatch");
            }
        }
        params.change.agent_ids.sort_unstable();
        let canonical = json!({
            "revision":expected,"change":params.change,"previewDigest":params.preview_digest,
            "approvalRef":params.approval_ref
        });
        let fingerprint = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&canonical).map_err(|_| "InvalidInput")?,)
        );
        let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
        let old: Option<(String, String)> = sqlx::query_as(
            "SELECT fingerprint,result FROM experiment_switches WHERE operation_id=?",
        )
        .bind(request.operation_id.to_string())
        .fetch_optional(&driver.store().resources().pool)
        .await
        .map_err(|_| "ReadinessBlocked")?;
        if let Some((saved, receipt)) = old {
            if saved != fingerprint {
                return Err("IdConflict");
            }
            return serde_json::from_str(&receipt).map_err(|_| "ReadinessBlocked");
        }
        self.check_revision(request)?;
        let (preview, updates) = self.switch_projection(&mut params.change).await?;
        if preview["previewDigest"] != params.preview_digest {
            return Err("StaleRevision");
        }
        let revision = self
            .revision
            .checked_add(1)
            .and_then(|value| i64::try_from(value).ok())
            .ok_or("ReadinessBlocked")?;
        let value = json!({"state":"ReadyStopped","runIntent":false,"change":preview["diff"]});
        driver
            .apply_offline_switch(
                request.operation_id,
                &fingerprint,
                revision,
                updates,
                &value,
            )
            .await
            .map_err(|_| "ReadinessBlocked")?;
        self.revision = revision as u64;
        Ok(value)
    }

    fn session(&self) -> artifacts::Session {
        artifacts::Session {
            experiment_id: self.trial.experiment_id,
            trial_id: self.trial_id,
            session_id: self.owner_epoch,
            started: self.started,
        }
    }

    async fn artifact_operation(&mut self, request: &Request<'_>) -> Result<Value, &'static str> {
        if request.method == "restore" {
            let params = serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            return self.restore_checkpoint(params, request).await;
        }
        if !matches!(request.method, "checkpoint" | "observeCurrent") {
            self.check_revision(request)?;
        }
        let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
        let store = driver.store();
        match request.method {
            "events" => {
                let params: Events =
                    serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
                artifacts::events(
                    &store.resources().pool,
                    self.session(),
                    params.after_seq,
                    params.limit,
                )
                .await
                .map_err(artifact_error)
            }
            "observe" => {
                let params =
                    serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
                artifacts::observation(&self.trial, store, self.session(), params)
                    .await
                    .map_err(artifact_error)
            }
            "observeCurrent" => {
                let expected = request.expected_revision.ok_or("InvalidInput")?;
                let params =
                    serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
                let ready = self.running.is_none()
                    && !self.blocked
                    && driver
                        .experiment_progress()
                        .await
                        .map_err(|_| "ReadinessBlocked")?
                        .ready_stopped;
                artifacts::observe_current(
                    &self.trial,
                    store,
                    self.session(),
                    params,
                    request.operation_id,
                    expected,
                    self.revision,
                    ready,
                )
                .await
            }
            "capturePage" => {
                let params: capture::Capture =
                    serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
                if params.baseline_boundary.is_some() && self.running.is_some() {
                    return Err("QuiescenceRequired");
                }
                capture::page(&self.trial, store, request.operation_id, params)
                    .await
                    .map_err(|error| {
                        if error == Error::Conflict {
                            "IdConflict"
                        } else {
                            artifact_error(error)
                        }
                    })
            }
            "checkpoint" => {
                if request.expected_revision.is_none() {
                    return Err("InvalidInput");
                }
                let params: Checkpoint =
                    serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
                let old: Option<(i64, i64, String)> = sqlx::query_as(
                    "SELECT revision,completed_turns,receipt FROM experiment_checkpoints WHERE operation_id=?",
                ).bind(request.operation_id.to_string()).fetch_optional(&store.resources().pool)
                    .await.map_err(|_| "ArtifactIncomplete")?;
                let revision = request.expected_revision.unwrap();
                if let Some((recorded_revision, turns, ref receipt)) = old {
                    if u64::try_from(recorded_revision).ok() != Some(revision)
                        || turns != params.completed_turns
                    {
                        return Err("IdConflict");
                    }
                    let published = artifacts::reconcile_checkpoint(
                        &self.trial,
                        self.session(),
                        request.operation_id,
                        revision,
                        turns,
                    )
                    .await
                    .map_err(artifact_error)?;
                    if let Some(published) = published {
                        if receipt != "null" {
                            let saved: Value =
                                serde_json::from_str(receipt).map_err(|_| "ArtifactIncomplete")?;
                            return if saved == published {
                                Ok(saved)
                            } else {
                                Err("ArtifactIncomplete")
                            };
                        }
                        return finish_checkpoint(
                            &store.resources().pool,
                            request.operation_id,
                            published,
                        )
                        .await;
                    }
                    if receipt != "null" {
                        return Err("ArtifactIncomplete");
                    }
                }
                self.check_revision(request)?;
                let progress = driver
                    .experiment_progress()
                    .await
                    .map_err(|_| "ReadinessBlocked")?;
                if self.running.is_some() || self.blocked || !progress.ready_stopped {
                    return Err("QuiescenceRequired");
                }
                if params.completed_turns != progress.completed_turns {
                    return Err("StaleRevision");
                }
                if old.is_none() {
                    sqlx::query("INSERT INTO experiment_checkpoints VALUES (?,?,?,'null')")
                        .bind(request.operation_id.to_string())
                        .bind(revision as i64)
                        .bind(params.completed_turns)
                        .execute(&store.resources().pool)
                        .await
                        .map_err(|_| "ArtifactIncomplete")?;
                }
                let receipt = artifacts::checkpoint(
                    &self.trial,
                    store,
                    self.session(),
                    self.revision,
                    progress.completed_turns,
                    progress.last_turn_number,
                    request.operation_id,
                )
                .await
                .map_err(artifact_error)?;
                finish_checkpoint(&store.resources().pool, request.operation_id, receipt).await
            }
            _ => Err("UnsupportedCapability"),
        }
    }

    async fn restore_checkpoint(
        &mut self,
        params: Restore,
        request: &Request<'_>,
    ) -> Result<Value, &'static str> {
        if request.expected_revision != Some(0)
            || params.source_trial_id == self.trial_id
            || params.source_trial_id.is_nil()
            || params.checkpoint_id.is_nil()
            || (self.trial.scope.is_some() && params.https_plan.is_some())
        {
            return Err("InvalidInput");
        }
        let scoped = match (&self.trial.scope, &self.trial.frozen) {
            (Some(scope), Some(frozen)) => Some(frozen.fork(scope, &params)?),
            (None, None) => None,
            _ => return Err("ForkLineageMismatch"),
        };
        let fingerprint = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(
                    &json!({"source":params.source_trial_id,"artifact":params.checkpoint_id,
                "digest":params.manifest_digest,"revision":request.expected_revision,"httpsPlan":params.https_plan})
                )
                .map_err(|_| "InvalidInput")?
            )
        );
        if let Some(driver) = self.driver.as_ref() {
            let old: Option<(String, String)> = sqlx::query_as(
                "SELECT fingerprint,receipt FROM experiment_restore WHERE operation_id=?",
            )
            .bind(request.operation_id.to_string())
            .fetch_optional(&driver.store().resources().pool)
            .await
            .map_err(|_| "ArtifactIncomplete")?;
            if let Some((saved, receipt)) = old {
                if saved != fingerprint {
                    return Err("IdConflict");
                }
                return serde_json::from_str(&receipt).map_err(|_| "ArtifactIncomplete");
            }
        }
        if self.driver.is_some() || self.running.is_some() || self.blocked {
            return Err("QuiescenceRequired");
        }
        let source = artifacts::restore_source(
            self.trial.experiment_id,
            params.source_trial_id,
            params.checkpoint_id,
            params.manifest_digest.as_deref(),
            scoped,
        )
        .await
        .map_err(|_| "IncompatibleSnapshot")?;
        // Once a restore starts writing, any subsequent failure seals the
        // destination until reviewed. A source error leaves the trial empty.
        self.blocked = true;
        let root = self
            .trial
            .prepare_database()
            .map_err(|_| "ArtifactIncomplete")?;
        artifacts::copy_to_new(source, root).map_err(|_| "ArtifactIncomplete")?;
        let store = Generation2Store::open_experiment(root)
            .await
            .map_err(|_| "ArtifactIncomplete")?;
        let pool = &store.resources().pool;
        let mut tx = pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| "ArtifactIncomplete")?;
        artifacts::observation_schema(&mut tx)
            .await
            .map_err(|_| "ArtifactIncomplete")?;
        let https: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM experiment_https_models)")
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| "ArtifactIncomplete")?;
        match (https, params.https_plan) {
            (true, Some(plan)) => {
                approval::Frozen::inherit(&mut tx, params.source_trial_id, self.trial_id, plan)
                    .await?
            }
            (false, None) => (),
            _ => return Err("ApprovalMismatch"),
        }
        // Capture approval is scoped to the source trial; the fork starts with no schedule.
        sqlx::query("DELETE FROM experiment_observation_schedule")
            .execute(&mut *tx)
            .await
            .map_err(|_| "ArtifactIncomplete")?;
        let old: i64 = sqlx::query_scalar(
            "SELECT coalesce(max(revision),1) FROM (
                SELECT revision FROM experiment_advances UNION ALL
                SELECT revision FROM experiment_controls UNION ALL
                SELECT revision FROM experiment_switches UNION ALL
                SELECT revision FROM experiment_restore
            )",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "ArtifactIncomplete")?;
        let next = old.checked_add(1).ok_or("ArtifactIncomplete")?;
        sqlx::query(
            "UPDATE experiment_initialization SET receipt=json_set(receipt, '$.trialId', ?, '$.ownerEpoch', ?)
             WHERE singleton=1 AND complete=1",
        ).bind(self.trial_id.to_string()).bind(self.owner_epoch.to_string())
            .execute(&mut *tx).await.map_err(|_| "ArtifactIncomplete")?;
        let (completed, last): (i64, Option<i64>) = sqlx::query_as(
            "SELECT count(CASE WHEN outcome IN ('spoken','silent') THEN 1 END), max(number) FROM simulation_turns",
        ).fetch_one(&mut *tx).await.map_err(|_| "ArtifactIncomplete")?;
        let mut restored = self.status_value("Paused");
        restored["observationContract"] = observation_contract();
        restored["completedTurns"] = json!(completed);
        restored["lastTurnNumber"] = json!(last);
        restored["readyStopped"] = json!(true);
        sqlx::query("INSERT INTO experiment_restore VALUES(?,?,?,?,?,?)")
            .bind(request.operation_id.to_string())
            .bind(params.source_trial_id.to_string())
            .bind(params.checkpoint_id.to_string())
            .bind(next)
            .bind(fingerprint)
            .bind(restored.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|_| "ArtifactIncomplete")?;
        if let Some(binding) = &self.trial.binding {
            binding
                .bind_fork(&mut tx)
                .await
                .map_err(|_| "ArtifactIncomplete")?;
        }
        tx.commit().await.map_err(|_| "ArtifactIncomplete")?;
        if self.trial.binding.is_some() {
            storage_binding::persist(pool)
                .await
                .map_err(|_| "ArtifactIncomplete")?;
        }
        store.close().await;
        self.reopen().await.map_err(|_| "ArtifactIncomplete")?;
        let ready = self
            .driver
            .as_ref()
            .ok_or("ArtifactIncomplete")?
            .experiment_progress()
            .await
            .map_err(|_| "ArtifactIncomplete")?
            .ready_stopped;
        if self.blocked || !ready {
            self.blocked = true;
            return Err("ArtifactIncomplete");
        }
        Ok(restored)
    }

    async fn finish_run(
        &mut self,
        outcome: Result<Option<TurnReceipt>, Error>,
        interrupted: bool,
    ) -> Value {
        let running = self.running.take().expect("selected active experiment");
        let driver = self.driver.as_ref().expect("driver owns active experiment");
        let ready = driver
            .experiment_progress()
            .await
            .is_ok_and(|progress| progress.ready_stopped);
        self.blocked = outcome.is_err() || !ready;
        let mut result = self
            .status()
            .await
            .unwrap_or_else(|_| self.status_value("Blocked"));
        match outcome {
            Ok(None) => {
                result["stopReason"] = if result["completedTurns"] == running.target {
                    json!("TargetReached")
                } else if interrupted && !running.draining && ready {
                    json!("ProcessInterrupted")
                } else {
                    json!("StopRequested")
                };
            }
            Ok(Some(turn)) => {
                result["anomalyClass"] = json!(if ready { "continuable" } else { "blocking" });
                result["anomalyId"] = json!(turn.turn_id);
                result["stopReason"] = json!("TurnFailed");
            }
            Err(error) => {
                result["anomalyClass"] = json!("blocking");
                result["stopReason"] = json!(format!("{error:?}"));
            }
        }
        let persisted = async {
            let mut tx = driver
                .store()
                .resources()
                .pool
                .begin_with("BEGIN IMMEDIATE")
                .await?;
            sqlx::query(
                "UPDATE experiment_advances SET result=? WHERE operation_id=? AND result IS NULL",
            )
            .bind(result.to_string())
            .bind(running.id.to_string())
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE experiment_controls SET result=? WHERE advance_id=? AND result IS NULL",
            )
            .bind(result.to_string())
            .bind(running.id.to_string())
            .execute(&mut *tx)
            .await?;
            tx.commit().await
        }
        .await;
        if persisted.is_err() {
            self.blocked = true;
            return rejected(Some(running.id), self.revision, "ReadinessBlocked");
        }
        json!({"operationId":running.id,"stateRevision":running.revision,"status":"completed","result":result})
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

async fn run_to_target(
    driver: Arc<Driver>,
    target: i64,
    mut stop: watch::Receiver<bool>,
    observations: std::path::PathBuf,
    _pin: std::fs::File,
    session: artifacts::Session,
    budget: Option<admission::DispatchBudget>,
) -> Result<Option<TurnReceipt>, Error> {
    let initial = driver.experiment_progress().await?;
    if initial.completed_turns >= target || *stop.borrow() {
        return Ok(None);
    }
    let result = async {
        if !driver.start_experiment(&stop, budget.as_ref()).await? { return Ok(None); }
        while !*stop.borrow() {
            let progress = driver.experiment_progress().await?;
            if progress.completed_turns >= target {
                return Ok(None);
            }
            match driver.tick_experiment(target, &stop, budget.as_ref()).await? {
                Some(ResourceTurnOutcome::Completed { receipt, failure: None })
                    if matches!(receipt.outcome.as_str(), "spoken" | "silent") => {
                        let completed = driver.experiment_progress().await?.completed_turns;
                        artifacts::capture_scheduled_at(&observations, driver.store(), session, completed).await?;
                    }
                Some(ResourceTurnOutcome::Completed { receipt, .. }) if receipt.outcome == "failed" => {
                    return Ok(Some(receipt));
                }
                Some(_) => return Err(Error::GateClosed),
                None => {
                    if *stop.borrow() { return Ok(None); }
                    let status = driver.status().await;
                    if let Some(TurnTiming::Waiting { remaining_ms }) = status.turn_timing {
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_millis(remaining_ms.max(1))) => {},
                            _ = stop.changed() => {},
                        }
                    } else {
                        return Err(Error::GateClosed);
                    }
                }
            }
        }
        Ok(None)
    }.await;
    let paused = driver.control(ResourceControl::Pause, false).await;
    if let Some(budget) = budget.as_ref() {
        budget.finish_owner().await?;
    }
    match result {
        Ok(result) => paused.map(|()| result),
        Err(error) => Err(error),
    }
}

async fn finish_checkpoint(
    pool: &sqlx::SqlitePool,
    id: Uuid,
    receipt: Value,
) -> Result<Value, &'static str> {
    let changed = sqlx::query(
        "UPDATE experiment_checkpoints SET receipt=? WHERE operation_id=? AND receipt='null'",
    )
    .bind(receipt.to_string())
    .bind(id.to_string())
    .execute(pool)
    .await
    .map_err(|_| "ArtifactIncomplete")?
    .rows_affected();
    if changed != 1 {
        return Err("ArtifactIncomplete");
    }
    Ok(receipt)
}

fn artifact_error(error: Error) -> &'static str {
    match error {
        Error::InvalidInput => "InvalidInput",
        Error::Conflict => "ArtifactIncomplete",
        _ => "ArtifactIncomplete",
    }
}

fn rejected(operation_id: Option<Uuid>, revision: u64, code: &str) -> Value {
    json!({"operationId": operation_id, "stateRevision": revision,
           "status": "rejected", "error": {"code": code}})
}

async fn serve(worker: &mut Worker, mut output: impl Write) -> io::Result<()> {
    let (send, mut receive) = mpsc::channel::<io::Result<Vec<u8>>>(1);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            let mut limited = (&mut input).take((MAX_LINE + 1) as u64);
            match limited.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {
                    let close = line.len() > MAX_LINE || !line.ends_with(b"\n");
                    if send.blocking_send(Ok(line)).is_err() || close {
                        break;
                    }
                }
                Err(error) => {
                    let _ = send.blocking_send(Err(error));
                    break;
                }
            }
        }
    });
    loop {
        let active = worker.running.is_some();
        let (response, shutdown) = tokio::select! {
            result = async { (&mut worker.running.as_mut().unwrap().task).await }, if active => {
                (worker.finish_run(result.unwrap_or(Err(Error::InvariantViolation)), false).await, false)
            }
            row = receive.recv() => {
                let Some(row) = row else { return Ok(()); };
                let line = row?;
                if line.len() > MAX_LINE || !line.ends_with(b"\n") {
                    (rejected(None, worker.revision, "InvalidInput"), true)
                } else {
                    match serde_json::from_slice::<Request<'_>>(&line) {
                        Ok(request) => worker.handle(request).await,
                        Err(_) => (rejected(None, worker.revision, "InvalidInput"), false),
                    }
                }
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

// Independent external writer. The G2 owner can be sending an already admitted request.
async fn allocation_control(
    experiment: Uuid,
    trial: Uuid,
    scope: Option<&storage_root::BoundPlan>,
) -> Result<Value, Error> {
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_LINE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.len() > MAX_LINE {
        return Err(Error::InvalidInput);
    }
    let request: Request = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidInput)?;
    if request.trial_id != trial
        || request.protocol_version != VERSION
        || request.operation_id.is_nil()
        || request.expected_revision.is_some()
    {
        return Err(Error::InvalidInput);
    }
    let (path, _pins) = Trial::existing_admission(experiment, trial, scope).await?;
    let ledger = admission::Ledger::open(&path).await?;
    match request.method {
        "allocationStop" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Stop {
                lease: Uuid,
                reason: String,
            }
            let p: Stop =
                serde_json::from_str(request.params.get()).map_err(|_| Error::InvalidInput)?;
            ledger
                .monitor_stop(experiment, trial, p.lease, &p.reason)
                .await
                .map_err(Into::into)
        }
        "allocationStatus" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Status {
                lease: Uuid,
            }
            let p: Status =
                serde_json::from_str(request.params.get()).map_err(|_| Error::InvalidInput)?;
            ledger
                .lease_status(experiment, trial, p.lease)
                .await
                .map_err(Into::into)
        }
        "allocationUpdate" => {
            let event: admission::lifecycle::Event =
                serde_json::from_str(request.params.get()).map_err(|_| Error::InvalidInput)?;
            if event.terms.trial != trial || event.terms.experiment != experiment {
                return Err(Error::InvalidInput);
            }
            ledger
                .transition(request.operation_id, event)
                .await
                .map_err(Into::into)
        }
        _ => Err(Error::InvalidInput),
    }
}

const PRODUCT_CONTRACT: &str = "mederium-resident-memory-v2";

fn supports_storage_root() -> bool {
    cfg!(all(target_arch = "x86_64", target_env = "msvc"))
        && env!("MEDERIUM_EXPERIMENT_FEATURES") == "experiment-dev"
}

pub async fn run() -> ExitCode {
    run_args(std::env::args_os().skip(1)).await
}

async fn run_args(mut args: impl ExactSizeIterator<Item = std::ffi::OsString>) -> ExitCode {
    let contract = args.next();
    if contract.as_deref() == Some(std::ffi::OsStr::new("--definition-contract")) && args.len() == 0
    {
        println!("{PRODUCT_CONTRACT}");
        return ExitCode::SUCCESS;
    }
    if contract.as_deref() == Some(std::ffi::OsStr::new("--storage-root-contract"))
        && args.len() == 0
        && supports_storage_root()
    {
        println!(
            "{}",
            json!({
                "version": 3, "target": "x86_64-pc-windows-msvc", "features": ["experiment-dev"],
                "definitionContract": PRODUCT_CONTRACT, "compatibleBuild": artifacts::BUILD,
                "productVersion": env!("CARGO_PKG_VERSION"), "schema": crate::resource_ledger::SCHEMAS.len(),
            })
        );
        return ExitCode::SUCCESS;
    }
    if contract.as_deref() == Some(std::ffi::OsStr::new("--prepare-storage-root")) {
        if supports_storage_root() {
            if let (Some(path), 0) = (args.next(), args.len()) {
                if storage_root::prepare(std::path::Path::new(&path))
                    .await
                    .is_ok()
                {
                    return ExitCode::SUCCESS;
                }
            }
        }
        eprintln!("StorageRootUnavailable");
        return ExitCode::FAILURE;
    }
    let research = contract.as_deref() == Some(std::ffi::OsStr::new(research_seed::SCHEMA));
    if !research && contract.as_deref() != Some(std::ffi::OsStr::new(PRODUCT_CONTRACT)) {
        eprintln!("UnsupportedProductDefinitionContract");
        return ExitCode::FAILURE;
    }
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
    if research {
        return research_worker::run(experiment_id, trial_id, args);
    }
    let mut action = args.next();
    let scope = if action.as_deref() == Some(std::ffi::OsStr::new("--storage-root")) {
        if !supports_storage_root() {
            eprintln!("StorageRootUnavailable");
            return ExitCode::FAILURE;
        }
        let scope = match (args.next(), args.next(), args.next()) {
            (Some(path), Some(journal), Some(digest)) => {
                match (journal.to_str(), digest.to_str()) {
                    (Some(journal), Some(digest)) => storage_root::BoundPlan::open(
                        std::path::Path::new(&path),
                        journal,
                        digest,
                        experiment_id,
                        trial_id,
                    )
                    .await
                    .ok(),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some(scope) = scope else {
            eprintln!("StorageRootMismatch");
            return ExitCode::FAILURE;
        };
        action = args.next();
        Some(scope)
    } else {
        None
    };
    let mut credential = None;
    let reopen = match action {
        None => false,
        Some(flag) if flag == "--allocation-control" && args.next().is_none() => {
            return match allocation_control(experiment_id, trial_id, scope.as_ref()).await {
                Ok(value) if serde_json::to_writer(stdout.lock(), &value).is_ok() => {
                    ExitCode::SUCCESS
                }
                _ => {
                    eprintln!("ResourceUnavailable");
                    ExitCode::FAILURE
                }
            };
        }
        Some(flag)
            if scope.is_none() && (flag == "--credential-set" || flag == "--credential-revoke") =>
        {
            let profile = args.next().and_then(uuid_arg);
            let operation = args.next().and_then(uuid_arg);
            let revision = args
                .next()
                .and_then(|s| s.to_str()?.parse::<i64>().ok())
                .filter(|r| *r >= 0);
            let (Some(profile), Some(operation), Some(revision), None) =
                (profile, operation, revision, args.next())
            else {
                eprintln!("InvalidInput");
                return ExitCode::FAILURE;
            };
            credential = Some((flag == "--credential-set", profile, operation, revision));
            true
        }
        Some(flag) if flag == "--reopen" && args.next().is_none() => true,
        _ => {
            eprintln!("InvalidInput");
            return ExitCode::FAILURE;
        }
    };
    let claim = match &scope {
        Some(plan) => plan.claim(experiment_id, trial_id, reopen),
        None => Trial::claim(experiment_id, trial_id, reopen),
    };
    let trial = match claim {
        Ok(trial) => trial,
        Err(error) => {
            eprintln!(
                "{}",
                if error == Error::Conflict {
                    "IdConflict"
                } else if scope.is_some() {
                    "StorageTrialUnavailable"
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
        started: std::time::Instant::now(),
        revision: 0,
        driver: None,
        blocked: false,
        initialization: None,
        running: None,
    };
    if reopen && worker.reopen().await.is_err() {
        eprintln!(
            "{}",
            if scope.is_some() {
                "StorageTrialUnavailable"
            } else {
                "ReadinessBlocked"
            }
        );
        return ExitCode::FAILURE;
    }
    if scope.is_none()
        && crate::credentials::bind_experiment_trial(experiment_id, trial_id).is_err()
    {
        return ExitCode::FAILURE;
    }
    if let Some((set, profile, operation, revision)) = credential {
        let result = worker
            .mutate_https_credential(set, profile, operation, revision)
            .await;
        worker.close().await;
        return match result {
            Ok(receipt) if serde_json::to_writer(stdout.lock(), &receipt).is_ok() => {
                ExitCode::SUCCESS
            }
            _ => {
                eprintln!("CredentialUnavailable");
                ExitCode::FAILURE
            }
        };
    }
    let profile = if crate::profile::enabled_from_environment() {
        match worker.trial.artifact_root("diagnostics", true) {
            Ok((directory, _pin)) => {
                let session = directory.join(worker.owner_epoch.to_string());
                match isolation::artifact_directory(&session, true) {
                    Ok(pin) if scope.is_some() => crate::profile::ProfileRun::start(&session, true)
                        .ok()
                        .map(|run| (run, pin)),
                    Ok(pin) => Some((crate::profile::ProfileRun::from_environment(&session), pin)),
                    Err(_) => {
                        eprintln!("MederiumProfileUnavailable");
                        None
                    }
                }
            }
            Err(_) => {
                eprintln!("MederiumProfileUnavailable");
                None
            }
        }
    } else {
        None
    };
    if scope.is_some() && crate::profile::enabled_from_environment() && profile.is_none() {
        worker.close().await;
        eprintln!("StorageRootUnavailable");
        return ExitCode::FAILURE;
    }
    let result = serve(&mut worker, stdout.lock()).await;
    if let Some(running) = worker.running.as_mut() {
        running.pause.send_replace(true);
        let result = (&mut running.task)
            .await
            .unwrap_or(Err(Error::InvariantViolation));
        worker.finish_run(result, true).await;
    }
    worker.close().await;
    if let Some((profile, _pin)) = profile {
        profile.finish();
    }
    if result.is_err() {
        eprintln!("TransportClosed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn require_offline_trial(pool: &sqlx::SqlitePool) -> Result<(), Error> {
    let offline = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM experiment_https_models)
            AND NOT EXISTS(SELECT 1 FROM connections WHERE json_extract(data,'$.authMode') IS NOT 'none')
            AND NOT EXISTS(SELECT 1 FROM credential_states)
            AND NOT EXISTS(SELECT 1 FROM credential_operations)",
    )
    .fetch_one(pool)
    .await
    .map_err(|_| Error::Storage)?;
    if offline {
        Ok(())
    } else {
        Err(Error::GateClosed)
    }
}

#[cfg(test)]
pub(crate) async fn fresh_test_store() -> (impl Sized, Generation2Store) {
    let mut trial = Trial::create(Uuid::new_v4(), Uuid::new_v4()).unwrap();
    let store = Generation2Store::open_experiment(trial.prepare_database().unwrap())
        .await
        .unwrap();
    (trial, store)
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    fn worker(trial: Trial, trial_id: Uuid) -> Worker {
        Worker {
            trial,
            trial_id,
            owner_epoch: Uuid::new_v4(),
            started: std::time::Instant::now(),
            revision: 0,
            driver: None,
            blocked: false,
            initialization: None,
            running: None,
        }
    }

    async fn initialize(worker: &mut Worker, model: &str) {
        let world = Uuid::new_v4().to_string();
        let definitions = Definitions {
            contract_version: PRODUCT_CONTRACT.to_owned(),
            world: WorldDto {
                id: world.clone(),
                name: "庭".into(),
                markdown: "静かな庭".into(),
                revision: 0,
                interval_seconds: 1,
            },
            place: PlaceDto {
                id: Uuid::new_v4().to_string(),
                world_id: world.clone(),
                name: "広場".into(),
                markdown: "広場".into(),
                revision: 0,
            },
            agents: vec![AgentDto {
                id: Uuid::new_v4().to_string(),
                world_id: world,
                name: "住人".into(),
                markdown: "庭を眺める".into(),
                revision: 0,
                icon_data_url: None,
                model_profile_id: None,
            }],
        };
        let digest = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&serde_json::to_value(&definitions).unwrap()).unwrap()
            )
        );
        worker
            .initialize(
                Initialize {
                    capture_policy: None,
                    definitions,
                    definitions_digest: digest,
                    https_plan: None,
                    settings_version: 1,
                    approval_ref: Uuid::new_v4(),
                    https_settings: None,
                    fake_settings: Some(OfflineSettings {
                        connection_id: Uuid::new_v4(),
                        profile_id: Uuid::new_v4(),
                        model: model.into(),
                        world_token_limit: 100_000,
                        alternate_models: Vec::new(),
                    }),
                },
                Uuid::new_v4(),
                "a".repeat(64),
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn missing_or_corrupt_external_ledger_cannot_be_reinitialized() {
        let trial_id = Uuid::new_v4();
        let mut instance = worker(Trial::create(Uuid::new_v4(), trial_id).unwrap(), trial_id);
        initialize(&mut instance, "offline-ledger-recovery").await;
        // Simulate loss only in this test's private directory, never in shared admission storage.
        let (root, _pin) = instance.trial.artifact_root("ledger-test", true).unwrap();
        let path = root.join("budget.sqlite");
        let ledger = instance.open_registration_ledger(&path).await.unwrap();
        ledger.close().await;
        std::fs::rename(&path, root.join("saved.sqlite")).unwrap();
        assert_eq!(
            instance.open_registration_ledger(&path).await.err(),
            Some("ResourceUnavailable")
        );
        assert!(!path.exists());
        let corrupt = b"synthetic non-database";
        std::fs::write(&path, corrupt).unwrap();
        assert_eq!(
            instance.open_registration_ledger(&path).await.err(),
            Some("ResourceUnavailable")
        );
        assert_eq!(std::fs::read(&path).unwrap(), corrupt);
    }

    async fn accepted_run(worker: &mut Worker) -> (String, Result<Option<TurnReceipt>, Error>) {
        let operation = Uuid::new_v4();
        let request = json!({
            "protocolVersion":1, "trialId":worker.trial_id, "operationId":operation,
            "method":"advance", "expectedRevision":worker.revision, "params":{"unit":"completed_turn","target":1}
        }).to_string();
        let request: Request<'_> = serde_json::from_str(&request).unwrap();
        assert_eq!(worker.handle(request).await.0["status"], "accepted");
        let result = (&mut worker.running.as_mut().unwrap().task).await.unwrap();
        (operation.to_string(), result)
    }

    #[tokio::test]
    async fn final_commit_without_a_completion_receipt_is_reconciled() {
        let experiment = Uuid::new_v4();
        let trial_id = Uuid::new_v4();
        let mut original = worker(Trial::create(experiment, trial_id).unwrap(), trial_id);
        initialize(&mut original, "offline-recovery").await;
        let (operation_id, outcome) = accepted_run(&mut original).await;
        assert!(matches!(outcome, Ok(None)));
        assert_eq!(original.status().await.unwrap()["completedTurns"], 1);
        // Reproduce loss of the process before the receipt writer runs.
        let running = original.running.take().unwrap();
        drop(running);
        let driver = original.driver.take().unwrap();
        Arc::try_unwrap(driver)
            .ok()
            .unwrap()
            .store()
            .resources()
            .close()
            .await;
        drop(original);

        let mut reopened = worker(Trial::claim(experiment, trial_id, true).unwrap(), trial_id);
        reopened.reopen().await.unwrap();
        let status = reopened.status().await.unwrap();
        assert_eq!(status["completedTurns"], 1);
        assert_eq!(status["runIntent"], false);
        let stored: String =
            sqlx::query_scalar("SELECT result FROM experiment_advances WHERE operation_id=?")
                .bind(operation_id)
                .fetch_one(&reopened.driver.as_ref().unwrap().store().resources().pool)
                .await
                .unwrap();
        let receipt: Value = serde_json::from_str(&stored).unwrap();
        assert_eq!(receipt["stopReason"], "TargetReached");
    }

    #[tokio::test]
    async fn stopped_failure_distinguishes_known_usage_from_unknown_usage() {
        for (model, classification) in [
            ("offline-known-failure", "continuable"),
            ("offline-unknown-failure", "blocking"),
        ] {
            let trial_id = Uuid::new_v4();
            let mut worker = worker(Trial::create(Uuid::new_v4(), trial_id).unwrap(), trial_id);
            initialize(&mut worker, model).await;
            let (_, outcome) = accepted_run(&mut worker).await;
            let report = worker.finish_run(outcome, false).await;
            assert_eq!(report["result"]["completedTurns"], 0, "{report}");
            assert_eq!(report["result"]["anomalyClass"], classification, "{report}");
        }
    }

    #[tokio::test]
    async fn approved_public_capture_is_private_and_keeps_event_payloads_body_free() {
        let trial_id = Uuid::new_v4();
        let mut worker = worker(Trial::create(Uuid::new_v4(), trial_id).unwrap(), trial_id);
        initialize(&mut worker, "offline-public-fixture").await;
        let (_, outcome) = accepted_run(&mut worker).await;
        let report = worker.finish_run(outcome, false).await;
        assert_eq!(report["result"]["completedTurns"], 1, "{report}");
        let store = worker.driver.as_ref().unwrap().store();
        let session = worker.session();
        let before = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        let defaults = artifacts::observation(
            &worker.trial,
            store,
            session,
            artifacts::Observe {
                completed_turns: 1,
                public_transcript: false,
                memory_diffs: false,
                approval_ref: None,
            },
        )
        .await
        .unwrap();
        let (root, _pin) = worker.trial.artifact_root("observations", false).unwrap();
        let path = root.join(format!("{}.json", defaults["artifactId"].as_str().unwrap()));
        let metadata: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(metadata["publicTranscript"].is_null());
        let denied = artifacts::observation(
            &worker.trial,
            store,
            session,
            artifacts::Observe {
                completed_turns: 1,
                public_transcript: true,
                memory_diffs: false,
                approval_ref: None,
            },
        )
        .await;
        assert_eq!(denied, Err(Error::InvalidInput));
        let approved = artifacts::observation(
            &worker.trial,
            store,
            session,
            artifacts::Observe {
                completed_turns: 1,
                public_transcript: true,
                memory_diffs: false,
                approval_ref: Some(Uuid::new_v4()),
            },
        )
        .await
        .unwrap();
        let path = root.join(format!("{}.json", approved["artifactId"].as_str().unwrap()));
        let private: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(private["publicTranscript"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["text"]
                .as_str()
                .is_some_and(|text| text.contains("庭の風が心地いいね"))));
        let exported = artifacts::events(&store.resources().pool, session, 0, 128)
            .await
            .unwrap();
        assert!(!exported.to_string().contains("庭の風が心地いいね"));
        let after = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(before, after);
    }
}
