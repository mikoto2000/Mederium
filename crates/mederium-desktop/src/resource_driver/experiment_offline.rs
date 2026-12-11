//! Headless fixture composition using the existing Native cycle and stopped work.
use super::*;
use crate::{
    catalog::{AgentDto, ConnectionDto, ProfileDto},
    experiment::offline,
    inference_mode::InferenceMode,
    network_observation::observe_route,
    resource_gateway::ResourceGatewayFailure,
    resource_ledger::{ResidentAssessmentState, ResourceResidentView},
    resource_management::ResourceChange,
    resource_model::TokenModelSetting,
    resource_player::PlayerWorldConfiguration,
    route_policy::PlaintextConsent,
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
}

struct Assessment<'a, C> {
    agent: &'a str,
    clock: &'a C,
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
        let gateway = offline::gateway(self.store, &read);
        native::run_cycle_with_gateway(
            self.store, &gateway, admission, &flight, clock, random, cancel,
        )
        .await
    }
}

impl<C: Clock + Send + Sync> ResourceStoppedBackend for Assessment<'_, C> {
    type Output = ResourceResidentView;

    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceResidentView, ResourceGatewayFailure> {
        let read = || reading(self.clock);
        let gateway = offline::gateway(store, &read);
        native::execute_stamina_with_gateway(
            store, &gateway, self.agent, clock, admission, flight, cancel,
        )
        .await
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
        let catalog = self.store.catalog().await?;
        let world = catalog.world.ok_or(Error::GateClosed)?;
        let profile_id = settings.profile_id.to_string();
        if settings.alternate_models.len() > 8 {
            return Err(Error::InvalidInput);
        }
        self.register_offline_model(OfflineModel {
            connection_id: settings.connection_id,
            profile_id: settings.profile_id,
            model: settings.model,
        })
        .await?;
        for model in settings.alternate_models {
            self.register_offline_model(model).await?;
        }
        self.configure_world(
            &id(),
            &world.id,
            0,
            PlayerWorldConfiguration {
                mode: "Capped".into(),
                limit: Some(settings.world_token_limit.to_string()),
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
        for mut agent in catalog.agents {
            let revision = agent.revision;
            agent.model_profile_id = Some(profile_id.clone());
            self.accept_change(&id(), ResourceChange::Agent(agent), revision, revision)
                .await?;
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

    pub(crate) async fn start_offline(&self, stop: &watch::Receiver<bool>) -> Result<bool, Error> {
        let network = Arc::new(PermitSignal::new());
        network.activate();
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
                        agent: &agent.id,
                        clock: &self.time,
                    },
                    ResourceNetworkSession::fixture(network.permit()),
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
                        agent_id: agent.id,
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
        }
        if *stop.borrow() {
            return Ok(false);
        }
        self.start_with_session(ResourceNetworkSession::fixture(network.permit()), true)
            .await?;
        Ok(true)
    }

    pub(crate) async fn tick_offline(
        &self,
        target: i64,
        stop: &watch::Receiver<bool>,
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
            },
            lease,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{PlaceDto, WorldDto};

    struct FixtureClock(Arc<AtomicU64>);

    impl Clock for FixtureClock {
        fn monotonic_millis(&self) -> u64 {
            self.0.load(Ordering::Acquire)
        }

        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(1 + (self.monotonic_millis() / 1000) as i64)
        }
    }

    struct FixtureRandom;
    impl RandomSource for FixtureRandom {
        fn next_u64(&mut self) -> Result<u64, Error> {
            Ok(17)
        }
    }

    async fn count_requests(store: &Generation2Store) -> (i64, i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM resource_executions),
            (SELECT count(*) FROM memory_jobs), (SELECT count(*) FROM resource_metadata_counts)",
        )
        .fetch_one(&store.resources().pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn reaches_500_and_600_without_starting_an_extra_native_cycle() {
        let store = Arc::new(Generation2Store::memory().await.unwrap());
        let world_id = id();
        let agent_id = id();
        store
            .register_definitions(
                WorldDto {
                    id: world_id.clone(),
                    name: "庭".into(),
                    markdown: "庭".into(),
                    revision: 0,
                    interval_seconds: 1,
                    memory_turns: 20,
                    compression_percent: 20,
                },
                PlaceDto {
                    id: id(),
                    world_id: world_id.clone(),
                    name: "広場".into(),
                    markdown: "静かな庭".into(),
                    revision: 0,
                },
                vec![AgentDto {
                    id: agent_id.clone(),
                    world_id,
                    name: "住人".into(),
                    markdown: "毎日庭を眺める".into(),
                    revision: 0,
                    icon_data_url: None,
                    model_profile_id: None,
                }],
            )
            .await
            .unwrap();

        let time = Arc::new(AtomicU64::new(0));
        let driver = ResourceDriver::new(store.clone(), FixtureClock(time.clone()), FixtureRandom)
            .await
            .unwrap();
        let profile_b = Uuid::new_v4();
        driver
            .configure_offline(OfflineSettings {
                connection_id: Uuid::new_v4(),
                profile_id: Uuid::new_v4(),
                model: "fake-a".into(),
                world_token_limit: 100_000_000,
                alternate_models: vec![OfflineModel {
                    connection_id: Uuid::new_v4(),
                    profile_id: profile_b,
                    model: "fake-b".into(),
                }],
            })
            .await
            .unwrap();
        sqlx::query("CREATE TABLE experiment_switches (operation_id TEXT,fingerprint TEXT,revision INTEGER,result TEXT)")
            .execute(&store.resources().pool).await.unwrap();
        let (_owner, stop) = watch::channel(false);
        for (from, target) in [(0, 500), (500, 600)] {
            assert!(driver.start_offline(&stop).await.unwrap());
            for expected in (from + 1)..=target {
                time.fetch_add(1000, Ordering::AcqRel);
                let result = driver.tick_offline(target, &stop).await.unwrap();
                assert!(
                    matches!(&result, Some(ResourceTurnOutcome::Completed { receipt, failure:None }) if receipt.number == expected && receipt.outcome == "silent"),
                    "turn {expected}: {result:?}"
                );
            }
            let before_denial = count_requests(&store).await;
            time.fetch_add(1000, Ordering::AcqRel);
            assert!(driver.tick_offline(target, &stop).await.unwrap().is_none());
            assert_eq!(count_requests(&store).await, before_denial);
            driver.control(ResourceControl::Pause, false).await.unwrap();
            let progress = driver.experiment_progress().await.unwrap();
            assert_eq!(progress.completed_turns, target);
            assert_eq!(progress.last_turn_number, Some(target));
            assert!(progress.ready_stopped);
            if target == 500 {
                let mut agent = store.catalog().await.unwrap().agents.remove(0);
                let prior_resources = count_requests(&store).await;
                agent.model_profile_id = Some(profile_b.to_string());
                driver
                    .apply_offline_switch(
                        Uuid::new_v4(),
                        "fixture",
                        2,
                        vec![agent],
                        &serde_json::json!({}),
                    )
                    .await
                    .unwrap();
                assert_eq!(count_requests(&store).await, prior_resources);
            }
        }
    }
}
