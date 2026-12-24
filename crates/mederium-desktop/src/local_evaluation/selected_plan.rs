//! Freeze the applied definition and the selected connection configuration.
use crate::{
    catalog::{AgentDto, ConnectionDto, PlaceDto, ProfileDto, WorldDto},
    generation2::Generation2Store,
    resource_binding::model_preparation_in,
    resource_ledger::ResourceLedger,
};
use mederium_domain::Error;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Selection {
    pub world_id: String,
    pub place_id: String,
    pub resident_id: String,
    pub profile_id: String,
    pub max_turns: u16,
}

pub(super) struct Frozen {
    pub world: WorldDto,
    pub place: PlaceDto,
    pub resident: AgentDto,
    profile: ProfileDto,
    connection: ConnectionDto,
    token_model: (i64, i64, i64, String),
    generation_timeout: u16,
    route: Option<(i64, i64, String, String)>,
    credential: Option<(i64, i64, Option<i64>, String)>,
    pub plan: Value,
    pub confirmation: String,
    pub problem: Option<&'static str>,
    pub requests: u32,
    pub tokens: u64,
    pub duration: Duration,
}

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

fn decode<T: serde::de::DeserializeOwned>(text: String) -> Result<T, Error> {
    serde_json::from_str(&text).map_err(|_| Error::Storage)
}

pub(super) fn value_digest(value: &Value) -> Result<String, Error> {
    fn sort(value: &mut Value) {
        match value {
            Value::Object(entries) => {
                entries.sort_keys();
                entries.values_mut().for_each(sort);
            }
            Value::Array(values) => values.iter_mut().for_each(sort),
            _ => {}
        }
    }
    let mut canonical = value.clone();
    sort(&mut canonical);
    let raw = serde_json::to_vec(&canonical).map_err(|_| Error::Storage)?;
    Ok(format!("{:x}", Sha256::digest(raw)))
}

pub(in crate::local_evaluation) fn limits(
    turns: u16,
    per_request: u32,
) -> Result<(u32, u64), Error> {
    if !(1..=100).contains(&turns) || per_request == 0 {
        return Err(Error::InvalidInput);
    }
    // Assessment, decision correction and memory share one admission cap.
    let requests = u32::from(turns) * 4 + 8;
    Ok((requests, u64::from(requests) * u64::from(per_request)))
}

pub(crate) struct RequestBudget {
    requests: u32,
    per_request: u32,
    used: AtomicU32,
    deadline: Instant,
    stop: Option<watch::Receiver<bool>>,
    origin: Option<(Arc<Generation2Store>, Selection, String)>,
    pub(crate) denied: std::sync::atomic::AtomicBool,
}

impl RequestBudget {
    pub(in crate::local_evaluation) fn new(
        requests: u32,
        tokens: u64,
        per_request: u32,
        duration: Duration,
    ) -> Self {
        let allowed = tokens.checked_div(u64::from(per_request)).unwrap_or(0);
        Self {
            requests: u64::from(requests).min(allowed) as u32,
            per_request,
            used: AtomicU32::new(0),
            deadline: Instant::now() + duration,
            stop: None,
            origin: None,
            denied: false.into(),
        }
    }

    pub(super) fn bind(
        mut self,
        origin: Arc<Generation2Store>,
        selection: Selection,
        confirmation: String,
        stop: watch::Receiver<bool>,
    ) -> Self {
        self.origin = Some((origin, selection, confirmation));
        self.stop = Some(stop);
        self
    }

    pub(crate) async fn authorize(&self, isolated: &Generation2Store) -> Result<(), Error> {
        let overran: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_effective_usage WHERE total>?)",
        )
        .bind(i64::from(self.per_request))
        .fetch_one(&isolated.resources().pool)
        .await
        .map_err(storage)?;
        if overran {
            self.denied.store(true, Ordering::Release);
            return Err(Error::BudgetInsufficient);
        }
        if let Some((store, selection, expected)) = &self.origin {
            let current = Frozen::read(store, selection).await?;
            if current.problem.is_some() || current.confirmation != *expected {
                return Err(Error::Conflict);
            }
        }
        self.reserve()
    }

    pub(in crate::local_evaluation) fn reserve(&self) -> Result<(), Error> {
        // Hold the stop channel read guard through the reservation, so a
        // completed Stop cannot be followed by a newly admitted request.
        let stop = self.stop.as_ref().map(watch::Receiver::borrow);
        if stop.as_ref().is_some_and(|requested| **requested) {
            return Err(Error::TurnInterrupted);
        }
        if Instant::now() >= self.deadline
            || self
                .used
                .try_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                    (used < self.requests).then(|| used + 1)
                })
                .is_err()
        {
            self.denied.store(true, Ordering::Release);
            return Err(Error::BudgetInsufficient);
        }
        Ok(())
    }

    pub(crate) fn dispatch_window(&self) -> Option<crate::transport::DispatchWindow> {
        self.stop
            .as_ref()
            .map(|stop| crate::transport::DispatchWindow {
                stop: stop.clone(),
                deadline: self.deadline,
            })
    }

    pub(super) fn used(&self) -> u32 {
        self.used.load(Ordering::Acquire)
    }

    pub(crate) fn remaining(&self) -> Result<Duration, Error> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|time| !time.is_zero())
            .ok_or(Error::BudgetInsufficient)
    }

    pub(super) fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    pub(super) fn ceiling(&self) -> i64 {
        i64::from(self.per_request)
    }

    pub(super) fn allowance(&self) -> u64 {
        u64::from(self.requests) * u64::from(self.per_request)
    }
}

async fn definition<T: serde::de::DeserializeOwned>(
    tx: &mut Transaction<'_, Sqlite>,
    statement: &'static str,
    id: &str,
) -> Result<T, Error> {
    let raw: String = sqlx::query_scalar(statement)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::InvalidInput)?;
    decode(raw)
}

impl Frozen {
    pub(super) async fn read(
        store: &Generation2Store,
        selection: &Selection,
    ) -> Result<Self, Error> {
        for id in [
            &selection.world_id,
            &selection.place_id,
            &selection.resident_id,
            &selection.profile_id,
        ] {
            if !Uuid::parse_str(id)
                .is_ok_and(|parsed| !parsed.is_nil() && parsed.to_string() == *id)
            {
                return Err(Error::InvalidInput);
            }
        }
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        let world: WorldDto = definition(
            &mut tx,
            "SELECT data FROM worlds WHERE id=?",
            &selection.world_id,
        )
        .await?;
        let place: PlaceDto = definition(
            &mut tx,
            "SELECT data FROM places WHERE id=?",
            &selection.place_id,
        )
        .await?;
        let resident: AgentDto = definition(
            &mut tx,
            "SELECT data FROM agents WHERE id=?",
            &selection.resident_id,
        )
        .await?;
        if place.world_id != world.id || resident.world_id != world.id {
            return Err(Error::InvalidInput);
        }
        let model = crate::resource_model::load_in(&mut tx, &selection.profile_id).await?;
        let profile = model.profile().clone();
        let connection = model.connection().clone();
        let mode: String = sqlx::query_scalar("SELECT mode FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let preparation = model_preparation_in(&mut tx, &profile.id, mode == "Native").await?;
        let token_model: (i64, i64, i64, String) = sqlx::query_as(
            "SELECT revision,profile_revision,connection_revision,data FROM resource_token_model_versions
             WHERE profile_id=? ORDER BY revision DESC LIMIT 1")
            .bind(&profile.id).fetch_one(&mut *tx).await.map_err(storage)?;
        let route: Option<(i64, i64, String, String)> = sqlx::query_as(
            "SELECT revision,config_revision,route_json,plaintext FROM connection_route_approvals
             WHERE connection_id=? ORDER BY revision DESC LIMIT 1",
        )
        .bind(&connection.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let credential: Option<(i64, i64, Option<i64>, String)> = sqlx::query_as(
            "SELECT config_revision,revision,generation,state FROM credential_states WHERE connection_id=?")
            .bind(&connection.id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let generation_timeout: Option<u16> = sqlx::query_scalar(
            "SELECT seconds FROM resource_generation_timeouts WHERE connection_id=?",
        )
        .bind(&connection.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let generation_timeout = generation_timeout
            .unwrap_or(crate::resource_ledger::DEFAULT_GENERATION_TIMEOUT_SECONDS);
        let token_setting: crate::resource_model::TokenModelSetting =
            decode(token_model.3.clone())?;
        let self_managed_route = if preparation == "Ready" {
            use crate::route_policy::AddressClass;
            let approved = crate::storage::SqliteStore::approved_route_in(
                &mut tx,
                &connection.id,
                connection.revision,
            )
            .await?;
            matches!(approved.class(), AddressClass::Loopback | AddressClass::Lan)
        } else {
            false
        };
        tx.commit().await.map_err(storage)?;

        // The address class limits eligibility. The operator separately confirms
        // that this specific, approved destination is self-managed and non-metered.
        let problem = if preparation != "Ready" {
            Some(preparation)
        } else if !self_managed_route {
            Some("EvaluationPriceEvidenceRequired")
        } else {
            None
        };
        let (requests, tokens) = limits(selection.max_turns, profile.context_limit)?;
        // Allow an interval even before the first tick, one timeout for every
        // permitted request (including assessments), and two minutes of local work.
        let duration = Duration::from_secs(
            u64::from(selection.max_turns) * u64::from(world.interval_seconds)
                + u64::from(requests) * u64::from(generation_timeout)
                + 120,
        );
        let plan = json!({
            "definitions": {
                "world": {"id": world.id, "revision": world.revision, "name": world.name, "markdown": world.markdown},
                "place": {"id": place.id, "revision": place.revision, "name": place.name, "markdown": place.markdown},
                "resident": {"id": resident.id, "revision": resident.revision, "name": resident.name, "markdown": resident.markdown},
            },
            "model": {
                "id": profile.id, "revision": profile.revision, "name": profile.model_id,
                "connectionId": connection.id, "connectionRevision": connection.revision,
                "contractRevision": token_model.0, "destination": connection.url,
                "contextLimit": profile.context_limit, "maxOutput": profile.max_output,
                "adapter": token_setting.adapter, "generationTimeoutSeconds": generation_timeout,
            },
            "maxTurns": selection.max_turns, "requestLimit": requests, "tokenLimit": tokens,
            "turnIntervalSeconds": world.interval_seconds, "deadlineSeconds": duration.as_secs(),
            "costCeiling": {"currency": null, "amountMicros": if self_managed_route { Some(0u32) } else { None }},
        });
        if serde_json::to_vec(&plan).map_err(|_| Error::Storage)?.len() > 120 * 1024 {
            return Err(Error::InvalidInput);
        }
        // Only the digest crosses IPC. Credential metadata never enters the artifact.
        let confirmation = value_digest(&json!({
            "plan": plan, "route": route,
            "credential": credential, "tokenModel": token_model, "problem": problem,
        }))?;
        Ok(Self {
            world,
            place,
            resident,
            profile,
            connection,
            token_model,
            generation_timeout,
            route,
            credential,
            plan,
            confirmation,
            problem,
            requests,
            tokens,
            duration,
        })
    }

    pub(super) async fn install(&self, store: &Generation2Store) -> Result<(), Error> {
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        sqlx::query("INSERT INTO connections VALUES(?,?,?)")
            .bind(&self.connection.id)
            .bind(self.connection.revision)
            .bind(serde_json::to_string(&self.connection).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO model_profiles VALUES(?,?,?,?)")
            .bind(&self.profile.id)
            .bind(self.profile.revision)
            .bind(&self.connection.id)
            .bind(serde_json::to_string(&self.profile).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_token_model_versions VALUES(?,?,?,?,?)")
            .bind(&self.profile.id)
            .bind(self.token_model.0)
            .bind(self.token_model.1)
            .bind(self.token_model.2)
            .bind(&self.token_model.3)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let (revision, config, route, plaintext) =
            self.route.as_ref().ok_or(Error::RouteApprovalRequired)?;
        sqlx::query("INSERT INTO connection_route_approvals VALUES(?,?,?,?,?)")
            .bind(&self.connection.id)
            .bind(revision)
            .bind(config)
            .bind(route)
            .bind(plaintext)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        if let Some((config, revision, generation, state)) = &self.credential {
            sqlx::query("INSERT INTO credential_states VALUES(?,?,?,?,?)")
                .bind(&self.connection.id)
                .bind(config)
                .bind(revision)
                .bind(generation)
                .bind(state)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("INSERT INTO resource_generation_timeouts VALUES(?,?)")
            .bind(&self.connection.id)
            .bind(self.generation_timeout)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        ResourceLedger::connection_ready_in(&mut tx, &self.connection.id).await?;
        tx.commit().await.map_err(storage)?;
        store
            .save_world(WorldDto {
                revision: 0,
                ..self.world.clone()
            })
            .await?;
        store
            .save_place(PlaceDto {
                revision: 0,
                ..self.place.clone()
            })
            .await?;
        store
            .save_agent(AgentDto {
                revision: 0,
                model_profile_id: Some(self.profile.id.clone()),
                icon_data_url: None,
                ..self.resident.clone()
            })
            .await?;
        Ok(())
    }
}
