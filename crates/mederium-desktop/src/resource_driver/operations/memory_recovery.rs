//! Actor-owned Memory approval handles; renderer IDs cannot reconstruct them.
use super::*;
use crate::memory::{
    MemoryRecoveryChoice, MemoryRunOutcome, ResourceMemoryRecoveryReceipt,
    ResourceMemoryRecoveryReview,
};
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn review_memory_recovery(
        &self,
        job: &str,
        choice: MemoryRecoveryChoice,
        inference_enabled: bool,
    ) -> Result<ResourceMemoryRecoveryReview, Error> {
        let _lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        self.admission.activate();
        state.clear_stopped_handles();
        let prepared = self
            .store
            .prepare_resource_memory_recovery(
                job,
                choice,
                self.admission.permit(),
                state.clock.as_ref().ok_or(Error::Conflict)?,
                state
                    .clock
                    .as_ref()
                    .ok_or(Error::Conflict)?
                    .observed_reading()
                    .ok_or(Error::GateClosed)?,
            )
            .await?;
        let view = prepared.review().clone();
        state.memory_recovery_review = Some(prepared);
        Ok(view)
    }
    pub async fn approve_memory_recovery(
        &self,
        command: &str,
        review: &str,
        inference_enabled: bool,
    ) -> Result<ResourceMemoryRecoveryReceipt, Error> {
        let _lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&self.store.resources().pool)
        .await
        .map_err(storage)?
        {
            let request: serde_json::Value =
                serde_json::from_str(&request).map_err(|_| Error::Storage)?;
            return if operation == "ApproveMemoryRecovery" && request["reviewId"] == review {
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        if state
            .memory_recovery_review
            .as_ref()
            .is_none_or(|p| p.review().review_id != review)
        {
            return Err(Error::InvalidInput);
        }
        let prepared = state
            .memory_recovery_review
            .take()
            .ok_or(Error::InvalidInput)?;
        let approved = self
            .store
            .approve_resource_memory_recovery(
                command,
                &prepared,
                state.clock.as_ref().ok_or(Error::Conflict)?,
                state
                    .clock
                    .as_ref()
                    .ok_or(Error::Conflict)?
                    .observed_reading()
                    .ok_or(Error::GateClosed)?,
            )
            .await?;
        let receipt = approved.receipt.clone();
        state.approved_memory_recovery = Some(approved);
        Ok(receipt)
    }
    pub async fn execute_approved_memory_recovery(
        &self,
        review: &str,
        inference_enabled: bool,
    ) -> Result<MemoryRunOutcome, ResourceGatewayFailure> {
        let lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed.into());
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if state
            .approved_memory_recovery
            .as_ref()
            .is_none_or(|p| p.receipt.review_id != review)
        {
            return Err(Error::InvalidInput.into());
        }
        let session = ResourceNetworkSession::native()?;
        let approved = state
            .approved_memory_recovery
            .take()
            .ok_or(Error::InvalidInput)?;
        let grant = approved.grant.ok_or(Error::AlreadySent)?;
        let admission = grant.signal().clone();
        drop(state);
        self.run_stopped_leased(
            native::MemoryRecoveryWork {
                grant,
                time: &self.time,
            },
            session,
            admission,
            inference_enabled,
            &lease,
        )
        .await
    }
}
impl<C: Clock + Send + Sync> ResourceStoppedBackend for native::MemoryRecoveryWork<'_, C> {
    type Output = MemoryRunOutcome;
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<Self::Output, ResourceGatewayFailure> {
        native::execute_memory_recovery_work(store, self.grant, self.time, clock, flight, cancel)
            .await
    }
}
