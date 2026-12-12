//! Headless fixture composition using the existing Native cycle and stopped work.
use super::*;

mod fixed_summary;
use crate::{
    catalog::{AgentDto, ConnectionDto, ProfileDto},
    experiment::{admission::DispatchBudget, offline},
    inference_mode::InferenceMode,
    network_observation::{observe_route, NativeNetworkSource, OsAddressResolver},
    resource_gateway::ResourceGateway,
    resource_gateway::ResourceGatewayFailure,
    resource_ledger::ResidentAssessmentState,
    resource_management::ResourceChange,
    resource_model::TokenModelSetting,
    resource_player::PlayerWorldConfiguration,
    route_policy::PlaintextConsent,
    transport::TransportLimits,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OfflineSettings {
    pub connection_id: Uuid,
    pub profile_id: Uuid,
    pub model: String,
    pub world_token_limit: i64,
    #[serde(default)]
    pub alternate_models: Vec<OfflineModel>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OfflineModel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<crate::resource_model::PurposeReasoning>,
    pub connection_id: Uuid,
    pub profile_id: Uuid,
    pub model: String,
}

fn id() -> String {
    Uuid::new_v4().to_string()
}

struct CycleWork<'a, C> {
    store: &'a Arc<Generation2Store>,
    clock: &'a C,
    budget: Option<&'a DispatchBudget>,
}

struct Assessment<'a, C> {
    memory: Option<crate::resource_binding::MemoryTraitConsent>,
    agent: &'a str,
    clock: &'a C,
    budget: Option<&'a DispatchBudget>,
}

fn reading(time: &impl Clock) -> Result<ClockReading, Error> {
    Ok(ClockReading {
        utc_ms: time
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?,
        monotonic_ms: time.monotonic_millis(),
    })
}

fn https_gateway<'a, C: Fn() -> Result<ClockReading, Error>>(
    store: &'a Generation2Store,
    clock: &'a C,
    budget: &DispatchBudget,
) -> ResourceGateway<'a, OsAddressResolver, NativeNetworkSource, C> {
    let mut gateway = ResourceGateway::new(
        store,
        &OsAddressResolver,
        &NativeNetworkSource,
        clock,
        TransportLimits {
            connect: Duration::from_secs(10),
            body_idle: Duration::from_secs(30),
            total: Duration::from_secs(120),
            max_body: 1024 * 1024,
        },
    );
    gateway.experiment_budget = Some(budget.clone());
    gateway
}

impl<C: Clock + Send + Sync> ResourceCycleBackend for CycleWork<'_, C> {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let read = || reading(self.clock);
        if let Some(budget) = self.budget.filter(|b| b.permits_sockets()) {
            let gateway = https_gateway(self.store, &read, budget);
            return native::run_cycle_with_gateway(
                self.store, &gateway, admission, &flight, clock, random, cancel,
            )
            .await;
        }
        let mut gateway = offline::gateway(self.store, &read);
        gateway.experiment_budget = self.budget.cloned();
        native::run_cycle_with_gateway(
            self.store, &gateway, admission, &flight, clock, random, cancel,
        )
        .await
    }
}

impl<C: Clock + Send + Sync> ResourceStoppedBackend for Assessment<'_, C> {
    type Output = ();

    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        let read = || reading(self.clock);
        if let Some(budget) = self.budget.filter(|b| b.permits_sockets()) {
            let gateway = https_gateway(store, &read, budget);
            return self
                .with_gateway(store, &gateway, clock, admission, flight, cancel)
                .await;
        }
        let mut gateway = offline::gateway(store, &read);
        gateway.experiment_budget = self.budget.cloned();
        self.with_gateway(store, &gateway, clock, admission, flight, cancel)
            .await
    }
}

impl<C> Assessment<'_, C> {
    async fn with_gateway<R, N, F>(
        &self,
        store: &Arc<Generation2Store>,
        gateway: &ResourceGateway<'_, R, N, F>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure>
    where
        R: crate::network_observation::AddressResolver,
        N: crate::network_observation::NetworkSource,
        F: Fn() -> Result<ClockReading, Error>,
    {
        if let Some(consent) = &self.memory {
            native::execute_memory_traits_with_gateway(
                store, gateway, self.agent, consent, clock, admission, flight, cancel,
            )
            .await
        } else {
            native::execute_stamina_with_gateway(
                store, gateway, self.agent, clock, admission, flight, cancel,
            )
            .await
            .map(|_| ())
        }
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) async fn configure_offline(&self, settings: OfflineSettings) -> Result<(), Error> {
        if !self.experiment_progress().await?.ready_stopped
            || settings.connection_id.is_nil()
            || settings.profile_id.is_nil()
            || !(1..=100_000_000).contains(&settings.world_token_limit)
        {
            return Err(Error::GateClosed);
        }
        if settings.alternate_models.len() > 8 {
            return Err(Error::InvalidInput);
        }
        self.register_offline_model(OfflineModel {
            reasoning: None,
            connection_id: settings.connection_id,
            profile_id: settings.profile_id,
            model: settings.model,
        })
        .await?;
        for model in settings.alternate_models {
            self.register_offline_model(model).await?;
        }
        self.configure_experiment_world(settings.world_token_limit, settings.profile_id)
            .await
    }

    pub(crate) async fn configure_experiment_world(
        &self,
        limit: i64,
        profile: Uuid,
    ) -> Result<(), Error> {
        if !(1..=100_000_000).contains(&limit) {
            return Err(Error::InvalidInput);
        }
        let catalog = self.store.catalog().await?;
        let world = catalog.world.ok_or(Error::GateClosed)?;
        self.configure_world(
            &id(),
            &world.id,
            0,
            PlayerWorldConfiguration {
                mode: "Capped".into(),
                limit: Some(limit.to_string()),
                cycle: "Manual".into(),
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
        )
        .await?;
        self.store
            .native_catalog()
            .set_inference_mode(&id(), 0, InferenceMode::Native)
            .await?;
        self.assign_experiment_model(profile).await
    }

    pub(crate) async fn assign_experiment_model(&self, profile: Uuid) -> Result<(), Error> {
        let profile_id = profile.to_string();
        for mut agent in self.store.catalog().await?.agents {
            let revision = agent.revision;
            agent.model_profile_id = Some(profile_id.clone());
            self.accept_change(&id(), ResourceChange::Agent(agent), revision, revision)
                .await?;
        }
        Ok(())
    }

    pub(crate) async fn prepare_fixed_fixture_resident(&self, limit: i64) -> Result<(), Error> {
        self.configure_offline(OfflineSettings {
            connection_id: Uuid::new_v4(),
            profile_id: Uuid::new_v4(),
            model: "e3-synthetic-resident-fixture".into(),
            world_token_limit: limit,
            alternate_models: Vec::new(),
        })
        .await?;
        let (_, stop) = watch::channel(false);
        if !Box::pin(self.start_experiment(&stop, None)).await? {
            return Err(Error::GateClosed);
        }
        self.control(ResourceControl::Stop, false).await?;
        if !self.experiment_progress().await?.ready_stopped {
            return Err(Error::GateClosed);
        }
        Ok(())
    }

    async fn register_offline_model(&self, model: OfflineModel) -> Result<(), Error> {
        if model.connection_id.is_nil() || model.profile_id.is_nil() {
            return Err(Error::InvalidInput);
        }
        let connection_id = model.connection_id.to_string();
        let profile_id = model.profile_id.to_string();
        let url = format!("https://{}.invalid/v1", model.connection_id.simple());
        self.store
            .save_connection(ConnectionDto {
                id: connection_id.clone(),
                name: connection_id.clone(),
                url: url.clone(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await?;
        self.store
            .save_profile(ProfileDto {
                id: profile_id.clone(),
                connection_id: connection_id.clone(),
                model_id: model.model,
                context_limit: 32768,
                max_output: 512,
                count_towards_world_budget: true,
                verification: "Manual".into(),
                source: "offline experiment fixture".into(),
                confirmed_at: String::new(),
                revision: 0,
            })
            .await?;
        self.store
            .save_token_model(
                &id(),
                TokenModelSetting {
                    profile_id: profile_id.clone(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: profile_id.clone(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "Unavailable".into(),
                    total_output_confirmed: false,
                    evidence_source: "offline experiment fixture".into(),
                    reasoning: model.reasoning.unwrap_or_default(),
                },
            )
            .await?;
        let route = observe_route(
            &offline::OfflineNetwork,
            &offline::OfflineNetwork,
            &url,
            None,
            Duration::from_secs(1),
        )
        .await
        .map_err(|_| Error::GateClosed)?;
        let review = self
            .route_consents
            .review(self.store.native_catalog(), &connection_id, 1, &route, 0)
            .await?;
        self.route_consents
            .approve_generation2(
                &self.store,
                &id(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await?;
        Ok(())
    }

    pub(crate) async fn apply_offline_switch(
        &self,
        operation_id: Uuid,
        fingerprint: &str,
        revision: i64,
        agents: Vec<AgentDto>,
        result: &serde_json::Value,
    ) -> Result<(), Error> {
        let _lease = self.lease()?;
        let state = self.state.lock().await;
        if state.run.active()
            || state.run.run_intent()
            || self.admission.permit().is_current()
            || !matches!(state.run.state(), RunState::Paused | RunState::Stopped)
        {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let mut commands = Vec::new();
        for agent in agents {
            let command = id();
            let observed = agent.revision;
            Generation2Store::accept_resource_change_in(
                &mut tx,
                &command,
                ResourceChange::Agent(agent),
                observed,
                observed,
            )
            .await?;
            commands.push(command);
        }
        Generation2Store::apply_resource_management_boundary_in(&mut tx).await?;
        for command in commands {
            let applied: bool =
                sqlx::query_scalar("SELECT status='Applied' FROM pending_commands WHERE id=?")
                    .bind(command)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            if !applied {
                return Err(Error::Conflict);
            }
        }
        sqlx::query("INSERT INTO experiment_switches VALUES (?,?,?,?)")
            .bind(operation_id.to_string())
            .bind(fingerprint)
            .bind(revision)
            .bind(result.to_string())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }

    #[cfg(test)]
    pub(crate) async fn start_offline(&self, stop: &watch::Receiver<bool>) -> Result<bool, Error> {
        self.start_experiment(stop, None).await
    }

    pub(crate) async fn start_experiment(
        &self,
        stop: &watch::Receiver<bool>,
        budget: Option<&DispatchBudget>,
    ) -> Result<bool, Error> {
        let network = Arc::new(PermitSignal::new());
        network.activate();
        let session = || {
            if budget.is_some_and(DispatchBudget::permits_sockets) {
                ResourceNetworkSession::native()
            } else {
                Ok(ResourceNetworkSession::fixture(network.permit()))
            }
        };
        let catalog = self.store.catalog().await?;
        for agent in catalog.agents {
            if *stop.borrow() {
                return Ok(false);
            }
            let resident = self
                .store
                .resources()
                .resource_resident(&agent.id)
                .await?
                .ok_or(Error::GateClosed)?;
            if resident.state == ResidentAssessmentState::Pending {
                self.run_stopped(
                    Assessment {
                        memory: None,
                        agent: &agent.id,
                        clock: &self.time,
                        budget,
                    },
                    session()?,
                    network.permit(),
                    true,
                )
                .await
                .map_err(|failure| match failure {
                    ResourceGatewayFailure::Admission(code) => code,
                    _ => Error::GateClosed,
                })?;
                self.accept_change(
                    &id(),
                    ResourceChange::Member {
                        agent_id: agent.id.clone(),
                        present: true,
                        revision: 1,
                    },
                    1,
                    1,
                )
                .await?;
            } else if resident.state != ResidentAssessmentState::Assessed {
                return Err(Error::GateClosed);
            }
            if *stop.borrow() {
                return Ok(false);
            }
            let snapshot = self.store.player_snapshot().await?;
            let traits = snapshot
                .residents
                .iter()
                .find(|r| r.id == agent.id)
                .ok_or(Error::GateClosed)?;
            match traits.memory_assessment_state {
                "Assessed" => (),
                "Pending" if traits.memory_unknown_execution_id.is_none() => {
                    let consent = crate::resource_binding::MemoryTraitConsent {
                        assessment_revision: traits
                            .memory_assessment_revision
                            .clone()
                            .ok_or(Error::GateClosed)?,
                        prior_unknown_execution_id: None,
                    };
                    self.run_stopped(
                        Assessment {
                            memory: Some(consent),
                            agent: &agent.id,
                            clock: &self.time,
                            budget,
                        },
                        session()?,
                        network.permit(),
                        true,
                    )
                    .await
                    .map_err(|failure| match failure {
                        ResourceGatewayFailure::Admission(code) => code,
                        _ => Error::GateClosed,
                    })?;
                }
                _ => return Err(Error::GateClosed),
            }
        }
        if *stop.borrow() {
            return Ok(false);
        }
        self.start_with_session(session()?, true).await?;
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) async fn tick_offline(
        &self,
        target: i64,
        stop: &watch::Receiver<bool>,
    ) -> Result<Option<ResourceTurnOutcome>, Error> {
        self.tick_experiment(target, stop, None).await
    }

    pub(crate) async fn tick_experiment(
        &self,
        target: i64,
        stop: &watch::Receiver<bool>,
        budget: Option<&DispatchBudget>,
    ) -> Result<Option<ResourceTurnOutcome>, Error> {
        let lease = self.lease()?;
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')",
        )
        .fetch_one(&self.store.resources().pool)
        .await
        .map_err(storage)?;
        if count >= target || *stop.borrow() {
            return Ok(None);
        }
        self.tick_leased(
            &CycleWork {
                store: &self.store,
                clock: &self.time,
                budget,
            },
            lease,
        )
        .await
    }
}
