//! Native configuration uses the same exclusive operation lease as generation work.
use super::*;
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn repair_known_usage(&self, execution: &str, revision: i64) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
            || !lease.is_current()
        {
            return Err(Error::GateClosed);
        }
        state.clear_stopped_handles();
        self.admission.close();
        drop(state);
        self.store
            .resources()
            .repair_known_execution(execution, revision)
            .await?;
        // Existing overrun quarantine is also free bookkeeping. A peer receipt
        // failure must not undo durable usage or an already settled account.
        self.store.resources().recover_connection_issues().await?;
        Ok(())
    }
    pub async fn configure_world_vigor(
        &self,
        command: &str,
        world: &str,
        revision: i64,
        value: &str,
    ) -> Result<crate::resource_ledger::WorldVigorView, Error> {
        self.configure_world_vigor_target(command, world, revision, value, None)
            .await
    }

    pub(crate) async fn configure_world_vigor_target(
        &self,
        command: &str,
        world: &str,
        revision: i64,
        value: &str,
        context: Option<&OperationContext>,
    ) -> Result<crate::resource_ledger::WorldVigorView, Error> {
        use mederium_domain::resources::recovery::Vigor;
        let vigor = match value {
            "Calm" => Vigor::Calm,
            "Moderate" => Vigor::Moderate,
            "Lively" => Vigor::Lively,
            _ => return Err(Error::InvalidInput),
        };
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        if state.run.active()
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
            || !lease.is_current()
        {
            return Err(Error::GateClosed);
        }
        let authorize = || match context {
            Some(context) if self.context_is_current(context) && lease.is_current() => Ok(()),
            Some(_) => Err(Error::GateClosed),
            None => Ok(()),
        };
        let (receipt, observing) = self
            .store
            .resources()
            .configure_vigor_guarded(
                command,
                world,
                revision,
                vigor,
                context.is_some(),
                authorize,
            )
            .await?;
        if observing {
            state.clear_stopped_handles();
            self.wake.notify_one();
        }
        Ok(receipt)
    }
    /// Budget edits can wake an already requested Dormant world, but cannot
    /// create intent. No live request may overlap this free configuration work.
    async fn observe_budget_idle(
        &self,
        state: &mut DriverState<D>,
        notice: &mut DeferredStop<'_>,
    ) -> Result<ClockReading, Error> {
        self.observe_epoch(state);
        if state.run.active()
            || !matches!(
                state.run.state(),
                RunState::Stopped | RunState::Paused | RunState::Dormant | RunState::Running
            )
        {
            return Err(Error::GateClosed);
        }
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        let reading = self.reading()?;
        if !self
            .observe_observation_clock(state, reading, notice)
            .await?
        {
            return Err(Error::AccountingReviewRequired);
        }
        Ok(reading)
    }
    pub async fn configure_world(
        &self,
        command: &str,
        world: &str,
        revision: i64,
        value: crate::resource_player::PlayerWorldConfiguration,
    ) -> Result<crate::resource_ledger::ConfigurationReceipt, Error> {
        let configuration = value.try_into()?;
        let mut lease = self.lease()?;
        let mut state = self.state.lock().await;
        let reading = self
            .observe_budget_idle(&mut state, &mut lease.stop_notice)
            .await?;
        if !lease.is_current() {
            return Err(Error::GateClosed);
        }
        if self
            .store
            .catalog()
            .await?
            .world
            .is_none_or(|w| w.id != world)
        {
            return Err(Error::InvalidInput);
        }
        let receipt = self
            .store
            .resources()
            .configure(command, world, revision, configuration, reading.utc_ms)
            .await?;
        state.clear_stopped_handles();
        if !state.run.run_intent() {
            self.admission.close();
        }
        self.wake.notify_one();
        Ok(receipt)
    }
    /// Explicit manual renewal only. Old periods and all their Unknown holds
    /// remain durable; a receipt replay cannot create a second period.
    pub async fn renew_world_period(
        &self,
        command: &str,
        world: &str,
        revision: i64,
    ) -> Result<crate::resource_ledger::PeriodRenewalReceipt, Error> {
        let mut lease = self.lease()?;
        let mut state = self.state.lock().await;
        let reading = self
            .observe_budget_idle(&mut state, &mut lease.stop_notice)
            .await?;
        if !lease.is_current() {
            return Err(Error::GateClosed);
        }
        if self
            .store
            .catalog()
            .await?
            .world
            .is_none_or(|w| w.id != world)
        {
            return Err(Error::InvalidInput);
        }
        let receipt = self
            .store
            .resources()
            .renew_manual(
                command,
                world,
                revision,
                state.clock.as_mut().ok_or(Error::Conflict)?,
                reading,
            )
            .await?;
        state.clear_stopped_handles();
        if !state.run.run_intent() {
            self.admission.close();
        }
        self.wake.notify_one();
        Ok(receipt)
    }
    pub async fn save_default_resident_model(
        &self,
        profile_id: Option<&str>,
        revision: i64,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        self.check_context(context, &lease)?;
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        self.store
            .save_default_resident_model(profile_id, revision)
            .await
    }

    pub async fn delete_profile(
        &self,
        id: &str,
        revision: i64,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        self.check_context(context, &lease)?;
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        self.store.delete_profile(id, revision).await?;
        state.clear_stopped_handles();
        Ok(())
    }
    pub async fn save_generation_timeout(
        &self,
        connection: &str,
        revision: i64,
        expected_seconds: u16,
        seconds: u16,
    ) -> Result<(), Error> {
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        self.store
            .resources()
            .set_generation_timeout(connection, revision, expected_seconds, seconds)
            .await
    }

    pub async fn save_token_model(
        &self,
        command: &str,
        value: crate::resource_model::TokenModelSetting,
    ) -> Result<crate::resource_model::TokenModelReceipt, Error> {
        self.save_token_model_with_candidate(command, value, None)
            .await
    }

    pub(crate) async fn save_token_model_with_candidate(
        &self,
        command: &str,
        value: crate::resource_model::TokenModelSetting,
        format_candidate_id: Option<&str>,
    ) -> Result<crate::resource_model::TokenModelReceipt, Error> {
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        let candidate = format_candidate_id
            .map(|id| {
                state
                    .format_candidates
                    .iter()
                    .find(|candidate| candidate.id == id)
                    .ok_or(Error::StaleBudgetSnapshot)
            })
            .transpose()?;
        let receipt = self
            .store
            .save_token_model_with_candidate(command, value, candidate)
            .await?;
        state.clear_stopped_handles();
        self.admission.close();
        Ok(receipt)
    }
    pub async fn enable_native_mode(
        &self,
        command: &str,
        revision: i64,
        inference_enabled: bool,
    ) -> Result<(), Error> {
        let _lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        self.store
            .native_catalog()
            .set_inference_mode(
                command,
                revision,
                crate::inference_mode::InferenceMode::Native,
            )
            .await?;
        state.clear_stopped_handles();
        self.admission.close();
        Ok(())
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn review_clock_confirmation(
        &self,
    ) -> Result<crate::resource_ledger::ResourceClockReview, Error> {
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        let reading = self.reading()?;
        let clock = state.clock.as_mut().ok_or(Error::Conflict)?;
        // A review is specifically how an untrusted clock is repaired. Observe
        // once, retain any review status, and quote that same reading/session.
        self.store.resources().observe_clock(clock, reading).await?;
        self.store
            .resources()
            .prepare_clock_review(clock, reading)
            .await
    }
    pub async fn approve_clock_confirmation(
        &self,
        command: &str,
        review: &str,
    ) -> Result<crate::resource_ledger::ClockApprovalReceipt, Error> {
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        let reading = self.reading()?;
        let receipt = self
            .store
            .resources()
            .approve_clock_review(
                command,
                review,
                state.clock.as_mut().ok_or(Error::Conflict)?,
                reading,
            )
            .await?;
        state.clear_stopped_handles();
        self.cancel();
        Ok(receipt)
    }
    pub async fn review_usage_confirmation(
        &self,
        execution: &str,
        value: crate::resource_player::PlayerUsageEvidence,
    ) -> Result<crate::resource_ledger::UsageReview, Error> {
        let usage = value.normalized()?;
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        let clock = state.clock.as_ref().ok_or(Error::Conflict)?;
        self.store
            .resources()
            .prepare_usage_review(
                execution,
                usage,
                crate::resource_ledger::QuantityEvidenceSource::ProviderStatement,
                clock,
                clock.observed_reading().ok_or(Error::GateClosed)?,
            )
            .await
    }
    pub async fn approve_usage_confirmation(
        &self,
        command: &str,
        review: &str,
    ) -> Result<crate::resource_ledger::UsageApprovalReceipt, Error> {
        let _lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        let clock = state.clock.as_ref().ok_or(Error::Conflict)?;
        let receipt = self
            .store
            .resources()
            .approve_usage_review(
                command,
                review,
                clock,
                clock.observed_reading().ok_or(Error::GateClosed)?,
            )
            .await?;
        state.clear_stopped_handles();
        self.admission.close();
        drop(state);
        // Received facts, each account, quarantine, and care are independent.
        // An issue INSERT failure cannot undo facts or a settled peer account.
        let accounts = self
            .store
            .resources()
            .recover_abandoned_execution(&receipt.execution_id)
            .await;
        let issues = self.store.resources().recover_connection_issues().await;
        let boundary = self.care_boundary().await;
        issues?;
        accounts?;
        boundary?;
        Ok(receipt)
    }
}
