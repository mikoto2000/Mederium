//! Serial, explicitly approved recovery of one finite Memory job. This never
//! changes world lifecycle or run intent and cannot fund a normal cohort prefix.
use super::*;
use crate::memory::{ActiveResourceMemoryRecovery, MemoryAttempt, MemoryRunOutcome};
use crate::storage::SqliteStore;
use sqlx::Row;
struct RecoveryBackend<'a, N, F> {
    store: &'a Generation2Store,
    active: &'a ActiveResourceMemoryRecovery,
    network: &'a mut N,
    flight: &'a F,
    cancel: watch::Receiver<bool>,
}
fn infrastructure(error: MemoryWorkError) -> Error {
    match error {
        MemoryWorkError::Infrastructure(error) => error,
        _ => Error::GateClosed,
    }
}
impl<N: MemoryNetwork, F: DispatchPermit> RecoveryBackend<'_, N, F> {
    fn reading(&self) -> Result<ClockReading, Error> {
        self.network
            .clock()
            .observed_reading()
            .ok_or(Error::GateClosed)
    }
    async fn metric(
        &mut self,
        prepared: MemoryCountPreparation,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        if !self.is_current() {
            return Err(Error::GateClosed.into());
        }
        match prepared {
            MemoryCountPreparation::Cached(value) => Ok(value),
            MemoryCountPreparation::Ready(draft) => {
                let counted = self.network.count(&draft).await?;
                self.store
                    .complete_resource_memory_count(draft, counted)
                    .await
                    .map_err(preparation)
            }
        }
    }
    async fn raw_measure(
        &mut self,
        job: &MemoryJob,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        let prepared = self
            .active
            .prepare_meter(self.store, &job.id, text)
            .await
            .map_err(preparation)?;
        self.metric(prepared).await
    }
    async fn refresh(&mut self) -> Result<(), Error> {
        if !self.is_current() {
            return Err(Error::GateClosed);
        }
        self.network.refresh().await.map_err(infrastructure)
    }
}
impl<N: MemoryNetwork, F: DispatchPermit> MemoryBackend for RecoveryBackend<'_, N, F> {
    fn is_current(&self) -> bool {
        self.active.is_current()
            && self.flight.is_current()
            && !*self.cancel.borrow()
            && self.cancel.has_changed().is_ok()
    }
    async fn measure(
        &mut self,
        job: &MemoryJob,
        text: &str,
    ) -> Result<MemoryMeasured, MemoryWorkError> {
        let baseline = self.raw_measure(job, "").await?;
        self.raw_measure(job, text)
            .await?
            .without_frame(baseline)
            .map_err(Into::into)
    }
    async fn fits(&mut self, job: &MemoryJob, request: &Request) -> Result<bool, MemoryWorkError> {
        let prepared = self
            .active
            .prepare_fit(self.store, &job.id, request)
            .await
            .map_err(preparation)?;
        let measured = self.metric(prepared).await?;
        let total = u128::from(measured.tokens()) + u128::from(request.max_output);
        if total > u128::from(job.options().context_limit) {
            return Ok(false);
        }
        let energy = self
            .store
            .resources()
            .resource_resident(&job.agent_id)
            .await?
            .and_then(|r| r.energy)
            .ok_or(Error::GateClosed)?;
        Ok(!matches!(
            energy.admission(i64::try_from(total).map_err(|_| Error::Overflow)?)?,
            mederium_domain::resources::energy::EnergyAdmission::ExceedsCapacity
        ))
    }
    async fn generate(
        &mut self,
        job: &MemoryJob,
        request: &Request,
    ) -> Result<String, MemoryWorkError> {
        self.refresh().await?;
        let draft = self
            .active
            .prepare_summary_draft(self.store, &job.id, &request.execution_id)
            .await
            .map_err(preparation)?;
        let counted = self.network.count(&draft).await?;
        self.refresh().await?;
        let attempt = self
            .active
            .reserve_summary(
                self.store,
                draft,
                counted,
                self.network.clock(),
                self.reading()?,
            )
            .await
            .map_err(preparation)?;
        self.network.generate(&attempt).await
    }
    async fn begin_attempt(
        &mut self,
        _store: &SqliteStore,
        step: &str,
        execution: &str,
    ) -> Result<MemoryAttempt, Error> {
        self.refresh().await?;
        self.active
            .start_attempt(
                self.store,
                step,
                execution,
                self.network.clock(),
                self.reading()?,
            )
            .await
    }
    async fn resume_unsent(
        &mut self,
        _store: &SqliteStore,
        step: &str,
    ) -> Result<Option<MemoryAttempt>, Error> {
        self.refresh().await?;
        let permit = self
            .active
            .workflow(self.store, self.network.clock(), self.reading()?);
        self.store
            .native_catalog()
            .resume_unsent_memory_attempt_with_workflow(step, Some(&permit))
            .await
    }
    async fn accept_result(
        &mut self,
        _store: &SqliteStore,
        lease: &MemoryAttempt,
        text: &str,
        before: MemoryMeasured,
        after: MemoryMeasured,
    ) -> Result<(), Error> {
        self.refresh().await?;
        let permit = self
            .active
            .workflow(self.store, self.network.clock(), self.reading()?);
        self.store
            .native_catalog()
            .accept_memory_result_with_workflow(
                lease,
                text,
                before,
                after,
                || self.is_current(),
                Some(&permit),
            )
            .await
    }
    async fn commit_empty(&mut self, _store: &SqliteStore, job: &MemoryJob) -> Result<(), Error> {
        self.refresh().await?;
        let permit = self
            .active
            .workflow(self.store, self.network.clock(), self.reading()?);
        self.store
            .native_catalog()
            .commit_empty_memory_job_with_workflow(
                &job.id,
                job.generation,
                || self.is_current(),
                Some(&permit),
            )
            .await
    }
    async fn commit_head(
        &mut self,
        _store: &SqliteStore,
        job: &MemoryJob,
        step: &str,
    ) -> Result<(), Error> {
        self.refresh().await?;
        let permit = self
            .active
            .workflow(self.store, self.network.clock(), self.reading()?);
        self.store
            .native_catalog()
            .commit_memory_head_checked_with_workflow(
                &job.id,
                job.generation,
                step,
                || self.is_current(),
                Some(&permit),
            )
            .await
    }
}
pub(super) async fn run_recovery_with_network<N: MemoryNetwork, F: DispatchPermit>(
    store: &Generation2Store,
    network: &mut N,
    active: ActiveResourceMemoryRecovery,
    flight: &F,
    cancel: watch::Receiver<bool>,
) -> Result<MemoryRunOutcome, Error> {
    let job = active.job_id(store).await?;
    let result = {
        let mut backend = RecoveryBackend {
            store,
            network,
            active: &active,
            flight,
            cancel,
        };
        crate::memory::run_memory_job(store.native_catalog(), &mut backend, &job).await
    };
    // The serial network future has returned. Finish independent account work
    // and cancel only proven-unclaimed reservations; keep all Unknown holds.
    let executions=sqlx::query("SELECT execution_id FROM resource_memory_recovery_executions WHERE review_id=? ORDER BY execution_id").bind(active.review_id()).fetch_all(&store.resources().pool).await.map_err(|_|Error::Storage)?;
    let mut cleanup = Ok(());
    for row in executions {
        if let Err(error) = store
            .resources()
            .recover_abandoned_execution(&row.get::<String, _>(0))
            .await
        {
            cleanup = Err(error)
        }
    }
    let finished = active.finish(store).await;
    cleanup?;
    finished?;
    result
}
pub async fn run_resource_memory_recovery<
    R: AddressResolver,
    N: NetworkSource,
    C: Fn() -> Result<ClockReading, Error>,
    F: DispatchPermit,
>(
    store: &Generation2Store,
    gateway: &ResourceGateway<'_, R, N, C>,
    active: ActiveResourceMemoryRecovery,
    flight: &F,
    clock: &mut ResourceClockSession,
    cancel: watch::Receiver<bool>,
) -> Result<MemoryRunOutcome, Error> {
    let mut network = NativeNetwork {
        gateway,
        flight,
        clock,
        cancel: cancel.clone(),
    };
    run_recovery_with_network(store, &mut network, active, flight, cancel).await
}
