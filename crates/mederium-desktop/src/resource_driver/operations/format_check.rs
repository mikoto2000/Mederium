use super::*;
use crate::{
    network_observation::{NativeNetworkSource, OsAddressResolver},
    resource_gateway::{ResourceGateway, ResourceGatewayFailure},
    resource_probe::{ModelFormatResult, ModelFormatReview, PreparedModelFormatCheck},
};

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn review_model_format(
        &self,
        profile: &str,
        profile_revision: i64,
        connection_revision: i64,
        try_none: bool,
        inference_enabled: bool,
        context: &OperationContext,
    ) -> Result<ModelFormatReview, Error> {
        let lease = self.lease()?;
        self.check_context(context, &lease)?;
        if !inference_enabled {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        self.admission.activate();
        state.clear_stopped_handles();
        let clock = state.clock.as_ref().ok_or(Error::Conflict)?;
        let prepared = self
            .store
            .prepare_model_format_check(
                profile,
                profile_revision,
                connection_revision,
                #[cfg(test)]
                false,
                try_none,
                self.admission.permit(),
                clock,
                clock.observed_reading().ok_or(Error::GateClosed)?,
            )
            .await?;
        let view = prepared.review().clone();
        state.format_review = Some(prepared);
        Ok(view)
    }

    pub(crate) async fn cancel_model_format_review(&self, review: &str) -> Result<(), Error> {
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        if state
            .format_review
            .as_ref()
            .is_some_and(|check| check.review().review_id == review)
        {
            state.format_review = None;
            self.admission.close();
        }
        Ok(())
    }

    pub(crate) async fn execute_model_format(
        &self,
        review: &str,
        command: &str,
        inference_enabled: bool,
        context: &OperationContext,
    ) -> Result<ModelFormatResult, ResourceGatewayFailure> {
        let lease = self.lease()?;
        self.check_context(context, &lease)?;
        if !inference_enabled {
            return Err(Error::GateClosed.into());
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if state
            .format_review
            .as_ref()
            .is_none_or(|check| check.review().review_id != review)
        {
            return Err(Error::InvalidInput.into());
        }
        let session = ResourceNetworkSession::native()?;
        let check = state.format_review.take().ok_or(Error::InvalidInput)?;
        let admission = check.signal().clone();
        drop(state);
        let result = self
            .run_stopped_leased(
                FormatWork {
                    check,
                    time: &self.time,
                    command,
                },
                session,
                admission,
                inference_enabled,
                &lease,
            )
            .await?;
        if let Some(candidate) = &result.candidate {
            let mut state = self.state.lock().await;
            if state.format_candidates.len() == 16 {
                state.format_candidates.pop_front();
            }
            state.format_candidates.push_back(candidate.clone());
        }
        Ok(result)
    }
}

struct FormatWork<'a, C> {
    check: PreparedModelFormatCheck,
    time: &'a C,
    command: &'a str,
}

impl<C: Clock + Send + Sync> ResourceStoppedBackend for FormatWork<'_, C> {
    type Output = ModelFormatResult;
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ModelFormatResult, ResourceGatewayFailure> {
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
        let gateway = ResourceGateway::new_product(
            store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &now,
            native::limits(),
        );
        gateway
            .execute_model_format_check(self.check, self.command, &flight, clock, cancel)
            .await
    }
}
