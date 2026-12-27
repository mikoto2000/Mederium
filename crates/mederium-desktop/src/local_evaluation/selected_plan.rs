//! Freeze the applied definition and the selected connection configuration.
use super::{initial_deadline::InitialDeadline, TrialLimits};
use crate::local_evaluation::definition_limits::{check_body, check_plan};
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
use std::sync::atomic::Ordering;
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

pub(super) struct TrialSetup {
    pub world: WorldDto,
    pub place: PlaceDto,
    pub residents: Vec<AgentDto>,
    pub model: FrozenModel,
    pub tokens: u64,
}

pub(super) struct Frozen {
    pub setup: TrialSetup,
    pub plan: Value,
    pub confirmation: String,
    pub problem: Option<&'static str>,
    pub limits: TrialLimits,
    pub duration: Duration,
}

#[derive(Clone)]
pub(super) struct FrozenModel {
    pub profile: ProfileDto,
    pub connection: ConnectionDto,
    pub token_model: (i64, i64, i64, String),
    pub generation_timeout: u16,
    route: Option<(i64, i64, String, String)>,
    credential: Option<(i64, i64, Option<i64>, String)>,
    pub plan: Value,
    pub confirmation: String,
    pub problem: Option<&'static str>,
    pub local_count: bool,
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

pub(crate) struct RequestBudget {
    pub(super) limits: TrialLimits,
    pub(super) window: InitialDeadline,
    segment: u32,
    stop: Option<watch::Receiver<bool>>,
    origin: Option<RequestOrigin>,
    pub(crate) stamina_interruption: Option<super::accounting::StaminaInterruption>,
    #[cfg(test)]
    mock_retry_clock: bool,
    pub(crate) denied: std::sync::atomic::AtomicBool,
}

enum RequestOrigin {
    Selected(Arc<Generation2Store>, Selection, String),
    Comparison(Arc<Generation2Store>, String, String),
}

impl RequestBudget {
    pub(super) fn new(limits: TrialLimits, window: InitialDeadline) -> Self {
        Self {
            limits,
            window,
            segment: 1,
            stop: None,
            origin: None,
            stamina_interruption: None,
            #[cfg(test)]
            mock_retry_clock: false,
            denied: false.into(),
        }
    }

    pub(super) fn for_segment(mut self, segment: u32) -> Self {
        self.segment = segment;
        self
    }

    pub(super) fn bind(
        mut self,
        origin: Arc<Generation2Store>,
        selection: Selection,
        confirmation: String,
        stop: watch::Receiver<bool>,
    ) -> Self {
        self.origin = Some(RequestOrigin::Selected(origin, selection, confirmation));
        self.stop = Some(stop);
        self
    }

    pub(super) fn bind_comparison(
        mut self,
        origin: Arc<Generation2Store>,
        model: &FrozenModel,
        stop: watch::Receiver<bool>,
    ) -> Self {
        self.origin = Some(RequestOrigin::Comparison(
            origin,
            model.profile.id.clone(),
            model.confirmation.clone(),
        ));
        self.stop = Some(stop);
        self
    }

    pub(crate) async fn authorize(
        &self,
        isolated: &Generation2Store,
        id: &str,
        purpose: crate::resource_ledger::TokenPurpose,
        utc_ms: i64,
    ) -> Result<(), Error> {
        self.revalidate().await?;
        let mut tx = isolated
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let overran: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_effective_usage WHERE total>?)",
        )
        .bind(i64::from(self.limits.context))
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if overran {
            self.denied.store(true, Ordering::Release);
            return Err(Error::BudgetInsufficient);
        }
        super::accounting::require_earlier_claims_resolved_in(&mut tx).await?;
        super::accounting::require_transport_chain_in(&mut tx, id, self.segment).await?;
        self.check_active()?;
        let written =
            super::intake::write(&mut tx, id, purpose, utc_ms, self.limits, self.segment).await;
        if written == Err(Error::BudgetInsufficient) {
            self.denied.store(true, Ordering::Release);
        }
        written?;
        self.check_active()?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn reserve_recovered_stamina(
        &self,
        store: &Generation2Store,
        proof: &super::accounting::StaminaInterruption,
        preparation: crate::resource_ledger::StaminaPreparation,
        clock: &crate::resource_ledger::ResourceClockSession,
        utc_ms: i64,
    ) -> Result<crate::resource_ledger::ReservedResourceRequest, Error> {
        use crate::resource_ledger::TokenPurpose;
        if self.segment <= 1
            || !matches!(self.origin, Some(RequestOrigin::Comparison(..)))
            || self.stamina_interruption.as_ref() != Some(proof)
            || proof.needs_recovery()
            || !proof.matches_window(self.window)
        {
            return Err(Error::GateClosed);
        }
        let _origin = self.origin_dispatch_guard().await?;
        let mut tx = store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        proof.verify_in(&mut tx).await?;
        let usage = super::accounting::usage_in(&mut tx, self.ceiling()).await?;
        if !usage.settled
            || usage.overran
            || u64::try_from(usage.known).map_err(|_| Error::Storage)? >= self.allowance()
        {
            return Err(Error::AccountingReviewRequired);
        }
        super::intake::require_capacity_in(&mut tx, TokenPurpose::Stamina, self.limits, true)
            .await?;
        self.check_active()?;
        let reserved = store
            .resources()
            .reserve_evaluation_stamina_in(&mut tx, preparation, clock, utc_ms)
            .await?;
        self.check_active()?;
        tx.commit().await.map_err(storage)?;
        Ok(reserved)
    }

    pub(crate) async fn revalidate(&self) -> Result<(), Error> {
        self.check_active()?;
        let mut tx = self
            .origin_store()?
            .resources()
            .pool
            .begin()
            .await
            .map_err(storage)?;
        self.validate_origin_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        self.check_active()
    }

    /// Serialize the last origin read with ordinary SQLite configuration writes
    /// until the first wire poll. The isolated trial holds its own ledger.
    pub(crate) async fn origin_dispatch_guard(
        &self,
    ) -> Result<Transaction<'static, Sqlite>, Error> {
        self.check_active()?;
        let mut tx = self
            .origin_store()?
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        self.validate_origin_in(&mut tx).await?;
        self.check_active()?;
        Ok(tx)
    }

    fn origin_store(&self) -> Result<&Generation2Store, Error> {
        match self.origin.as_ref().ok_or(Error::GateClosed)? {
            RequestOrigin::Selected(store, ..) | RequestOrigin::Comparison(store, ..) => Ok(store),
        }
    }

    async fn validate_origin_in(&self, tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
        let valid = match self.origin.as_ref().ok_or(Error::GateClosed)? {
            RequestOrigin::Selected(_, selection, expected) => {
                let current = Frozen::read_in(tx, selection).await?;
                current.problem.is_none() && current.confirmation == *expected
            }
            RequestOrigin::Comparison(_, profile_id, expected) => {
                let current = FrozenModel::read_in(tx, profile_id).await?;
                current.problem.is_none()
                    && current.local_count
                    && current.confirmation == *expected
            }
        };
        if valid {
            Ok(())
        } else {
            Err(Error::Conflict)
        }
    }

    pub(crate) async fn wait_before_retry(
        &self,
        confirmed: tokio::time::Instant,
        seconds: i64,
        cancel: &watch::Receiver<bool>,
    ) -> Result<i64, Error> {
        self.check_active()?;
        let mut stop = self.stop.clone().ok_or(Error::GateClosed)?;
        if *cancel.borrow() || cancel.has_changed().is_err() {
            return Err(Error::TurnInterrupted);
        }
        let wait = Duration::from_secs(u64::try_from(seconds).map_err(|_| Error::InvalidInput)?);
        let remaining = wait.saturating_sub(confirmed.elapsed());
        if self.remaining()? <= remaining {
            self.denied.store(true, Ordering::Release);
            return Err(Error::BudgetInsufficient);
        }

        #[cfg(test)]
        if self.mock_retry_clock {
            return Ok(seconds * 1000);
        }
        let wake = confirmed + wait;
        tokio::select! {
            biased;
            _ = stop.changed() => return Err(Error::TurnInterrupted),
            wait = crate::resource_turn_runner::wait_until_retry(wake, cancel.clone()) => wait?,
        }
        self.check_active()?;
        if *cancel.borrow() || cancel.has_changed().is_err() {
            return Err(Error::TurnInterrupted);
        }
        i64::try_from(confirmed.elapsed().as_millis()).map_err(|_| Error::Overflow)
    }

    #[cfg(test)]
    pub(super) fn with_mock_retry_clock(mut self, mock: bool) -> Self {
        self.mock_retry_clock = mock;
        self
    }

    fn check_active(&self) -> Result<(), Error> {
        if self
            .stop
            .as_ref()
            .is_none_or(|stop| *stop.borrow() || stop.has_changed().is_err())
        {
            return Err(Error::TurnInterrupted);
        }
        if self.expired() || self.denied.load(Ordering::Acquire) {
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
                deadline: self.window.deadline,
            })
    }

    pub(crate) fn remaining(&self) -> Result<Duration, Error> {
        self.window
            .deadline
            .checked_duration_since(Instant::now())
            .filter(|time| !time.is_zero())
            .ok_or(Error::BudgetInsufficient)
    }

    pub(super) fn expired(&self) -> bool {
        Instant::now() >= self.window.deadline
    }

    pub(super) fn ceiling(&self) -> i64 {
        i64::from(self.limits.context)
    }

    pub(super) fn allowance(&self) -> u64 {
        self.limits.tokens()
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
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        let frozen = Self::read_in(&mut tx, selection).await?;
        tx.commit().await.map_err(storage)?;
        Ok(frozen)
    }

    async fn read_in(
        tx: &mut Transaction<'_, Sqlite>,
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
        let world: WorldDto = definition(
            tx,
            "SELECT data FROM worlds WHERE id=?",
            &selection.world_id,
        )
        .await?;
        let place: PlaceDto = definition(
            tx,
            "SELECT data FROM places WHERE id=?",
            &selection.place_id,
        )
        .await?;
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ResidentDefinition {
            id: String,
            world_id: String,
            revision: i64,
            name: String,
            markdown: String,
        }
        let selected: ResidentDefinition = definition(
            tx,
            "SELECT data FROM agents WHERE id=?",
            &selection.resident_id,
        )
        .await?;
        let resident = AgentDto {
            id: selected.id,
            world_id: selected.world_id,
            revision: selected.revision,
            name: selected.name,
            markdown: selected.markdown,
            model_profile_id: None,
            icon_data_url: None,
        };
        if place.world_id != world.id || resident.world_id != world.id {
            return Err(Error::InvalidInput);
        }
        for markdown in [&world.markdown, &place.markdown, &resident.markdown] {
            check_body(markdown)?;
        }
        let model = FrozenModel::read_in(tx, &selection.profile_id).await?;
        let limits = TrialLimits::single(selection.max_turns, model.profile.context_limit)?;
        let duration = Duration::from_secs(limits.seconds(
            selection.max_turns,
            world.interval_seconds,
            model.generation_timeout,
        ));
        let plan = json!({
            "definitions": {
                "world": {"id": world.id, "revision": world.revision, "name": world.name, "markdown": world.markdown},
                "place": {"id": place.id, "revision": place.revision, "name": place.name, "markdown": place.markdown},
                "resident": {"id": resident.id, "revision": resident.revision, "name": resident.name, "markdown": resident.markdown},
            },
            "model": model.plan,
            "maxTurns": selection.max_turns, "requestLimit": limits.requests(), "tokenLimit": limits.tokens(),
            "retryPolicy": limits.policy(),
            "turnIntervalSeconds": world.interval_seconds, "deadlineSeconds": duration.as_secs(),
            "costCeiling": {"currency": null, "amountMicros": if model.problem.is_none() { Some(0u32) } else { None }},
        });
        check_plan(&plan)?;
        // Only the digest crosses IPC. Credential metadata never enters the artifact.
        let confirmation = value_digest(&json!({
            "plan": plan, "route": model.route,
            "credential": model.credential, "tokenModel": model.token_model, "problem": model.problem,
        }))?;
        Ok(Self {
            problem: model.problem,
            setup: TrialSetup {
                world,
                place,
                residents: vec![resident],
                model,
                tokens: limits.tokens(),
            },
            plan,
            confirmation,
            limits,
            duration,
        })
    }
}

impl TrialSetup {
    pub(super) async fn install(&self, store: &Generation2Store) -> Result<(), Error> {
        self.model.install(store).await?;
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
        for resident in &self.residents {
            store
                .save_agent(AgentDto {
                    revision: 0,
                    model_profile_id: Some(self.model.profile.id.clone()),
                    icon_data_url: None,
                    ..resident.clone()
                })
                .await?;
        }
        Ok(())
    }
}

impl FrozenModel {
    pub(super) async fn read(store: &Generation2Store, profile_id: &str) -> Result<Self, Error> {
        mederium_domain::configuration::ModelProfileId::parse(profile_id)?;
        let mut tx = store.resources().pool.begin().await.map_err(storage)?;
        let model = Self::read_in(&mut tx, profile_id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(model)
    }

    async fn read_in(tx: &mut Transaction<'_, Sqlite>, profile_id: &str) -> Result<Self, Error> {
        let model = crate::resource_model::load_in(tx, profile_id).await?;
        let profile = model.profile().clone();
        let connection = model.connection().clone();
        let mode: String = sqlx::query_scalar("SELECT mode FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        let preparation = model_preparation_in(tx, &profile.id, mode == "Native").await?;
        let token_model: (i64, i64, i64, String) = sqlx::query_as(
            "SELECT revision,profile_revision,connection_revision,data FROM resource_token_model_versions
             WHERE profile_id=? ORDER BY revision DESC LIMIT 1")
            .bind(&profile.id).fetch_one(&mut **tx).await.map_err(storage)?;
        let route: Option<(i64, i64, String, String)> = sqlx::query_as(
            "SELECT revision,config_revision,route_json,plaintext FROM connection_route_approvals
             WHERE connection_id=? ORDER BY revision DESC LIMIT 1",
        )
        .bind(&connection.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let credential: Option<(i64, i64, Option<i64>, String)> = sqlx::query_as(
            "SELECT config_revision,revision,generation,state FROM credential_states WHERE connection_id=?")
            .bind(&connection.id).fetch_optional(&mut **tx).await.map_err(storage)?;
        let generation_timeout: Option<u16> = sqlx::query_scalar(
            "SELECT seconds FROM resource_generation_timeouts WHERE connection_id=?",
        )
        .bind(&connection.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let generation_timeout = generation_timeout
            .unwrap_or(crate::resource_ledger::DEFAULT_GENERATION_TIMEOUT_SECONDS);
        let token_setting: crate::resource_model::TokenModelSetting =
            decode(token_model.3.clone())?;
        let self_managed_route = if preparation == "Ready" {
            use crate::route_policy::AddressClass;
            let approved = crate::storage::SqliteStore::approved_route_in(
                tx,
                &connection.id,
                connection.revision,
            )
            .await?;
            matches!(approved.class(), AddressClass::Loopback | AddressClass::Lan)
        } else {
            false
        };

        // The address class limits eligibility. The operator separately confirms
        // that this specific, approved destination is self-managed and non-metered.
        let problem = if preparation != "Ready" {
            Some(preparation)
        } else if !self_managed_route {
            Some("EvaluationPriceEvidenceRequired")
        } else {
            None
        };

        let plan = json!({
            "id": profile.id, "revision": profile.revision, "name": profile.model_id,
            "connectionId": connection.id, "connectionRevision": connection.revision,
            "contractRevision": token_model.0, "destination": connection.url,
            "contextLimit": profile.context_limit, "maxOutput": profile.max_output,
            "adapter": token_setting.adapter, "generationTimeoutSeconds": generation_timeout,
        });
        let confirmation = value_digest(&json!({
            "profile": profile, "connection": connection, "route": route,
            "credential": credential, "tokenModel": token_model, "problem": problem,
            "generationTimeoutSeconds": generation_timeout,
        }))?;
        Ok(Self {
            profile,
            connection,
            token_model,
            generation_timeout,
            route,
            credential,
            plan,
            confirmation,
            problem,
            local_count: token_setting.input_method == "Unavailable",
        })
    }

    async fn install(&self, store: &Generation2Store) -> Result<(), Error> {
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
        Ok(())
    }
}

#[cfg(test)]
#[tokio::test(start_paused = true)]
async fn retry_waits_are_cancellable_and_cannot_reach_the_deadline() {
    let (send_stop, stop) = watch::channel(false);
    let (_send_cancel, cancel) = watch::channel(false);
    let mut budget = RequestBudget::new(
        TrialLimits::single(1, 4096).unwrap(),
        InitialDeadline::now(Duration::from_secs(200)).unwrap(),
    );
    budget.stop = Some(stop);
    for seconds in super::intake::RETRY_DELAYS {
        let elapsed = budget
            .wait_before_retry(tokio::time::Instant::now(), seconds, &cancel)
            .await
            .unwrap();
        assert_eq!(elapsed, seconds * 1000);
    }
    let started = tokio::time::Instant::now();
    let waiting = budget.wait_before_retry(started, 10, &cancel);
    tokio::pin!(waiting);
    tokio::select! {
        biased;
        result = &mut waiting => panic!("retry should still be waiting: {result:?}"),
        _ = tokio::time::advance(Duration::from_secs(9)) => {}
    }
    send_stop.send(true).unwrap();
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(waiting.await, Err(Error::TurnInterrupted));

    let (_keep, stop) = watch::channel(false);
    let mut finite = RequestBudget::new(
        TrialLimits::single(1, 4096).unwrap(),
        InitialDeadline::now(Duration::from_secs(10)).unwrap(),
    );
    finite.stop = Some(stop);
    assert_eq!(
        finite
            .wait_before_retry(tokio::time::Instant::now(), 10, &cancel)
            .await,
        Err(Error::BudgetInsufficient)
    );
}
