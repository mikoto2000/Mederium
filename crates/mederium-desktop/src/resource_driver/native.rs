//! Native cycle ordering, shared by automatic and developer-driven ticks.
use super::*;
use crate::{
    memory::resource_runner::{run_resource_memory_jobs, ResourceMemoryBatchOutcome},
    network_observation::{NativeNetworkSource, OsAddressResolver},
    resource_gateway::ResourceGateway,
    resource_turn_runner::run_resource_turn,
    transport::TransportLimits,
};
use std::time::Duration;
pub(super) struct NativeCycle<'a, C> {
    pub store: &'a Arc<Generation2Store>,
    pub time: &'a C,
}
impl<C: Clock + Send + Sync> ResourceCycleBackend for NativeCycle<'_, C> {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let now = || {
            Ok(ClockReading {
                utc_ms: self
                    .time
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)?,
                monotonic_ms: self.time.monotonic_millis(),
            })
        };
        let gateway = ResourceGateway::new(
            self.store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &now,
            TransportLimits {
                connect: Duration::from_secs(10),
                body_idle: Duration::from_secs(30),
                total: Duration::from_secs(120),
                max_body: 1024 * 1024,
            },
        );
        let prep = self
            .store
            .prepare_turn(&uuid::Uuid::new_v4().to_string())
            .await?;
        let mut jobs = Vec::new();
        for context in prep.contexts() {
            let active:Option<String>=sqlx::query_scalar("SELECT id FROM memory_jobs WHERE agent_id=? AND status NOT IN ('Committed','Superseded')")
                .bind(&context.agent_id).fetch_optional(&self.store.resources().pool).await.map_err(storage)?;
            if let Some(job) = active {
                jobs.push(job);
            } else if let Some(job) = self
                .store
                .begin_resource_memory_job(
                    &uuid::Uuid::new_v4().to_string(),
                    &context.agent_id,
                    false,
                )
                .await?
            {
                jobs.push(job.id);
            }
        }
        if !jobs.is_empty() {
            match run_resource_memory_jobs(
                self.store,
                &gateway,
                &jobs,
                admission.clone(),
                &flight,
                clock,
                cancel.clone(),
            )
            .await?
            {
                ResourceMemoryBatchOutcome::Committed
                | ResourceMemoryBatchOutcome::EnergyDelayed { .. } => {}
                ResourceMemoryBatchOutcome::Dormant => return Ok(ResourceTurnOutcome::Dormant),
                ResourceMemoryBatchOutcome::EnergyRequestExceedsCapacity { agent_id } => {
                    return Ok(ResourceTurnOutcome::EnergyRequestExceedsCapacity { agent_id })
                }
                ResourceMemoryBatchOutcome::Blocked(_) => return Err(Error::GateClosed),
            }
        }
        run_resource_turn(
            self.store, &gateway, admission, &flight, clock, random, cancel,
        )
        .await
    }
}
