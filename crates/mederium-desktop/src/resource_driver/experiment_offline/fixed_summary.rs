//! DEV-only native memory work. This backend has no turn-generation entry point.
use super::*;
use crate::{
    experiment::admission::FixedSummary,
    memory::{
        resource_runner::{run_resource_memory_jobs, ResourceMemoryBatchOutcome},
        MemoryJob, MemoryRange,
    },
    resource_binding::bind_payload,
    resource_payload::FrozenResourcePayload,
};

struct FixedWork<'a, C> {
    store: &'a Arc<Generation2Store>,
    clock: &'a C,
    budget: &'a DispatchBudget,
    fixture: FixedSummary,
    agent: &'a str,
}

fn full_ranges(job: &MemoryJob) -> Vec<MemoryRange> {
    job.sources
        .iter()
        .map(|source| MemoryRange {
            source_id: source.id.clone(),
            start: 0,
            end: source.text.len(),
        })
        .collect()
}

impl<C: Clock + Send + Sync> ResourceCycleBackend for FixedWork<'_, C> {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        _random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let job = self
            .store
            .begin_resource_memory_job(&id(), self.agent, false)
            .await?
            .ok_or(Error::GateClosed)?;
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_jobs WHERE status NOT IN ('Committed','Superseded')",
        )
        .fetch_one(&self.store.resources().pool)
        .await
        .map_err(storage)?;
        if active != 1 || job.options().measurement_method != "OpenAIExactInputTokens" {
            return Err(Error::GateClosed);
        }

        // Check the entire job (resident, context, source order, parent and goal)
        // before any planner or candidate meter is granted access to the wire.
        let request = crate::memory::payload::summary_request(
            &job,
            &full_ranges(&job),
            &id(),
            8_000,
            Some(0),
            false,
        )?;
        let profile = self
            .store
            .catalog()
            .await?
            .agents
            .into_iter()
            .find(|a| a.id == self.agent)
            .and_then(|a| a.model_profile_id)
            .ok_or(Error::GateClosed)?;
        let model = self.store.load_token_model(&profile).await?;
        let payload = bind_payload(
            &model,
            FrozenResourcePayload::for_summary(&model.profile().model_id, 8_000, &request.input)?,
        )?;
        if payload.payload_sha256() != self.fixture.generation_sha() {
            return Err(Error::GateClosed);
        }
        let read = || reading(self.clock);
        let mut gateway = ResourceGateway::new(
            self.store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &read,
            TransportLimits {
                connect: Duration::from_secs(10),
                body_idle: Duration::from_secs(30),
                total: Duration::from_secs(500),
                max_body: 1024 * 1024,
            },
        );
        if self
            .store
            .resources()
            .generation_timeout(&model.connection().id, Duration::from_secs(500))
            .await?
            > Duration::from_secs(500)
        {
            return Err(Error::GateClosed);
        }
        gateway.experiment_budget = Some(self.budget.clone());
        if !matches!(
            Box::pin(run_resource_memory_jobs(
                self.store,
                &gateway,
                &[job.id],
                admission,
                &flight,
                clock,
                cancel,
            ))
            .await?,
            ResourceMemoryBatchOutcome::Committed
        ) {
            return Err(Error::GateClosed);
        }
        Ok(ResourceTurnOutcome::Dormant)
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) async fn run_fixed_summary(
        &self,
        budget: &DispatchBudget,
        fixture: FixedSummary,
    ) -> Result<(), Error> {
        let progress = self.experiment_progress().await?;
        if !progress.ready_stopped || progress.last_turn_number != Some(fixture.turn()) {
            return Err(Error::GateClosed);
        }
        let agents: Vec<String> =
            sqlx::query_scalar("SELECT agent_id FROM memberships WHERE present=1")
                .fetch_all(&self.store.resources().pool)
                .await
                .map_err(storage)?;
        let [agent] = agents.as_slice() else {
            return Err(Error::GateClosed);
        };
        self.start_with_session(ResourceNetworkSession::native()?, true)
            .await?;
        let work = FixedWork {
            store: &self.store,
            clock: &self.time,
            budget,
            fixture,
            agent,
        };
        let result = async {
            self.tick_leased(&work, self.lease()?)
                .await?
                .ok_or(Error::GateClosed)
        }
        .await;
        let stopped = self.control(ResourceControl::Stop, false).await;
        stopped?;
        result?;
        let after = self.experiment_progress().await?;
        if after.completed_turns != progress.completed_turns || !after.ready_stopped {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}
