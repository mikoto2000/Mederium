//! Stopped bookkeeping under the same lease/epoch as all resource operations.
//! No admission activation, network session, count or generation is created.
use super::*;
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn review_overrun(
        &self,
        execution: &str,
        inference_enabled: bool,
    ) -> Result<crate::ResourceOverrunReview, Error> {
        let lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        state.clear_stopped_handles();
        self.admission.close();
        let clock = state.clock.as_ref().ok_or(Error::Conflict)?;
        let reading = clock.observed_reading().ok_or(Error::GateClosed)?;
        let prepared = self
            .store
            .prepare_resource_overrun_review(execution, clock, reading, || {
                lease.is_current()
                    && !self.suspended.load(Ordering::Acquire)
                    && !self.closing.load(Ordering::Acquire)
            })
            .await?;
        let view = prepared.review().clone();
        state.overrun_review = Some(prepared);
        Ok(view)
    }
    pub async fn approve_overrun(
        &self,
        command: &str,
        review: &str,
        inference_enabled: bool,
    ) -> Result<crate::resource_ledger::OverrunApprovalReceipt, Error> {
        let lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if let Some(receipt) = self
            .store
            .resources()
            .overrun_approval_receipt(command, review)
            .await?
        {
            if !lease.is_current()
                || self.suspended.load(Ordering::Acquire)
                || self.closing.load(Ordering::Acquire)
            {
                return Err(Error::GateClosed);
            }
            // Historical metadata only: never reconstruct an approval handle.
            return Ok(receipt);
        }
        if state
            .overrun_review
            .as_ref()
            .is_none_or(|p| p.review().review_id != review)
        {
            return Err(Error::InvalidInput);
        }
        let prepared = state.overrun_review.take().ok_or(Error::InvalidInput)?;
        self.admission.close();
        let clock = state.clock.as_ref().ok_or(Error::Conflict)?;
        self.store
            .approve_resource_overrun_review(
                command,
                &prepared,
                clock,
                clock.observed_reading().ok_or(Error::GateClosed)?,
                || {
                    lease.is_current()
                        && !self.suspended.load(Ordering::Acquire)
                        && !self.closing.load(Ordering::Acquire)
                },
            )
            .await
    }
}
