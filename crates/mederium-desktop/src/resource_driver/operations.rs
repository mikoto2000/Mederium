//! The same exclusive lease also owns explicitly requested stopped work.
use super::*;
use crate::{
    resource_gateway::ResourceGatewayFailure,
    resource_ledger::{ProbeCountScopeReceipt, ResourceResidentView},
    resource_probe::ResourceProbeReview,
};
#[cfg(any(feature = "app-shell", test))]
mod format_check;
mod garden;
mod memory_recovery;
pub(super) mod model_list;
mod registration;
#[cfg(feature = "app-shell")]
mod resident_files;
mod routes;
mod settings;
#[cfg(any(test, all(windows, feature = "app-shell")))]
mod world_set;
pub use registration::{RegistrationReceipt, RegistrationRequest, RegistrationReview};
fn require_stopped<D>(state: &DriverState<D>) -> Result<(), Error> {
    if state.run.active()
        || state.run.run_intent()
        || !matches!(state.run.state(), RunState::Stopped | RunState::Paused)
    {
        Err(Error::GateClosed)
    } else {
        Ok(())
    }
}
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn create_observation_world(
        &self,
        world: crate::catalog::WorldDto,
        place: crate::catalog::PlaceDto,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        self.store
            .create_observation_world(world, place, || self.check_context(context, &lease))
            .await
    }

    pub async fn create_observation_place(
        &self,
        world_id: &str,
        world_revision: i64,
        place: crate::catalog::PlaceDto,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        let authorize = || {
            self.check_context(context, &lease)?;
            if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
                return Err(Error::GateClosed);
            }
            Ok(())
        };
        authorize()?;
        self.store
            .create_observation_place(world_id, world_revision, place, authorize)
            .await
    }

    pub async fn select_observation_scope(
        &self,
        destination: &crate::resident_transfer::DestinationGuard,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if state.run.state() != RunState::Stopped {
            return Err(Error::GateClosed);
        }
        self.check_context(context, &lease)?;
        let selected = self
            .store
            .select_observation_scope(destination, || {
                self.check_context(context, &lease)?;
                self.invalidate_operation_epoch();
                Ok(())
            })
            .await?;
        if let Some(selected) = selected {
            let scope = ObservationScope::parse(&destination.world_id, &destination.place_id)?;
            let (generation, last_error) =
                observation_runtime::read(&self.store, Some(&scope)).await?;
            state.observation_scope = Some(scope);
            state.observation_generation = generation;
            state.run = match selected.lifecycle.as_str() {
                "Stopped" => WorldRun::scheduler(selected.interval_ms)?,
                "Paused" => WorldRun::recovered_scheduler(selected.interval_ms)?,
                _ => return Err(Error::InvariantViolation),
            };
            state.clear_stopped_handles();
            state.observed_epoch = self.epoch.load(Ordering::Acquire);
            state.scope_epoch = state.observed_epoch;
            state.session = None;
            state.last_error = last_error;
            #[cfg(any(
                test,
                all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
            ))]
            {
                state.tray_stop = None;
            }
            state.dormant_budget = None;
            state.observation_stop = None;
            state.observation_world_name = None;
            state.observation_place_name = None;
            state.was_guarded = false;
            self.wake.notify_one();
        }
        Ok(())
    }

    pub async fn correct_definition(
        &self,
        kind: crate::generation2::DefinitionTarget,
        id: &str,
        revision: i64,
        markdown: &str,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        self.check_context(context, &lease)?;
        if state.run.state() != RunState::Stopped {
            return Err(Error::GateClosed);
        }
        self.store
            .correct_definition(kind, id, revision, markdown)
            .await
    }

    pub(crate) async fn delete_garden_target(
        &self,
        target: &crate::generation2::garden_management::GardenDeletionGuard,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        self.check_context(context, &lease)?;
        if state.run.active()
            || state.run.state() != RunState::Stopped
            || state.run.run_intent()
            || !self.context_is_current(context)
        {
            return Err(Error::GateClosed);
        }
        let selected = self
            .store
            .delete_garden_target(target, || {
                self.check_context(context, &lease)?;
                if !self.context_is_current(context) {
                    return Err(Error::GateClosed);
                }
                self.invalidate_operation_epoch();
                Ok(())
            })
            .await?;
        if selected {
            self.clear_deleted_observation(&mut state);
        } else {
            state.clear_stopped_handles();
            state.observed_epoch = self.epoch.load(Ordering::Acquire);
            state.scope_epoch = state.observed_epoch;
        }
        Ok(())
    }

    pub async fn delete_resident_scoped(
        &self,
        operation: uuid::Uuid,
        target: &crate::generation2::ResidentDeletionTarget,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        let stopped = state.run.state() == RunState::Stopped
            && !state.run.run_intent()
            && !state.run.active();
        let mut deletion_epoch = None;
        let result = self
            .store
            .delete_resident(operation, target, context, || {
                let _order = self.observation_order();
                self.check_context(context, &lease)?;
                if !stopped
                    || self.suspended.load(Ordering::Acquire)
                    || self.closing.load(Ordering::Acquire)
                {
                    return Err(Error::GateClosed);
                }
                self.invalidate_operation_epoch();
                deletion_epoch = Some(self.epoch.load(Ordering::Acquire));
                Ok(())
            })
            .await;
        if let Some(epoch) =
            deletion_epoch.filter(|epoch| *epoch == self.epoch.load(Ordering::Acquire))
        {
            state.clear_stopped_handles();
            state.observed_epoch = epoch;
            state.scope_epoch = epoch;
        }
        result
    }

    #[cfg(test)]
    pub(crate) async fn delete_place_scoped(
        &self,
        destination: &crate::resident_transfer::DestinationGuard,
        context: &OperationContext,
    ) -> Result<(), Error> {
        use crate::generation2::garden_management::GardenTarget;
        let detail = self
            .store
            .garden_detail(&GardenTarget {
                world_id: destination.world_id.clone(),
                place_id: Some(destination.place_id.clone()),
            })
            .await?
            .ok_or(Error::Conflict)?;
        if detail.world.revision != destination.world_revision
            || detail.place.as_ref().map(|place| place.revision) != Some(destination.place_revision)
        {
            return Err(Error::Conflict);
        }
        self.delete_garden_target(&detail.deletion, context).await
    }

    #[cfg(test)]
    pub async fn delete_world_scoped(
        &self,
        id: &str,
        revision: i64,
        name: &str,
        context: &OperationContext,
    ) -> Result<(), Error> {
        use crate::generation2::garden_management::GardenTarget;
        let detail = self
            .store
            .garden_detail(&GardenTarget {
                world_id: id.into(),
                place_id: None,
            })
            .await?
            .ok_or(Error::Conflict)?;
        if detail.world.revision != revision || detail.world.name != name {
            return Err(Error::Conflict);
        }
        self.delete_garden_target(&detail.deletion, context).await
    }

    fn clear_deleted_observation(&self, state: &mut DriverState<D>) {
        state.clear_stopped_handles();
        state.observed_epoch = self.epoch.load(Ordering::Acquire);
        state.scope_epoch = state.observed_epoch;
        state.session = None;
        state.last_error = None;
        state.dormant_budget = None;
        state.observation_stop = None;
        state.observation_world_name = None;
        #[cfg(any(
            test,
            all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
        ))]
        {
            state.tray_stop = None;
        }
        state.observation_place_name = None;
        state.observation_scope = None;
        state.observation_generation = 0;
        state.was_guarded = false;
        self.wake.notify_one();
    }

    pub async fn accept_change_scoped(
        &self,
        command: &str,
        change: crate::resource_management::ResourceChange,
        accepted: i64,
        applied: i64,
        scope: Option<WorldWriteScope>,
    ) -> Result<(), Error> {
        use crate::resource_management::ResourceChange;
        if matches!(
            change,
            ResourceChange::Connection(_) | ResourceChange::Profile(_)
        ) {
            return self.accept_change(command, change, accepted, applied).await;
        }
        let scope = scope.ok_or(Error::InvalidInput)?;
        let mut tx = self
            .store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let current: Option<String> = sqlx::query_scalar("SELECT id FROM worlds WHERE singleton=1")
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
        if current != scope.world_id
            || !self.context_is_current(&scope.operation_context)
            || (current.is_none() && matches!(change, ResourceChange::Theme { .. }))
        {
            return Err(Error::Conflict);
        }
        let scope_matches = match &change {
            ResourceChange::Place(place) => current.as_deref() == Some(place.world_id.as_str()),
            ResourceChange::Agent(agent) => current.as_deref() == Some(agent.world_id.as_str()),
            ResourceChange::Member { agent_id, .. } => sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM selected_resident_placements WHERE agent_id=?)",
            )
            .bind(agent_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?,
            ResourceChange::Scene {
                world_id, place_id, ..
            } => sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM selected_observation_place WHERE world_id=? AND id=?)",
            )
            .bind(world_id)
            .bind(place_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?,
            ResourceChange::World(world) if world.revision != 0 => {
                current.as_deref() == Some(world.id.as_str())
            }
            _ => true,
        };
        if !scope_matches {
            return Err(Error::Conflict);
        }
        Generation2Store::accept_resource_change_in(&mut tx, command, change, accepted, applied)
            .await?;
        tx.commit().await.map_err(storage)?;
        self.apply_accepted_change().await
    }

    pub async fn accept_change(
        &self,
        command: &str,
        change: crate::resource_management::ResourceChange,
        accepted: i64,
        applied: i64,
    ) -> Result<(), Error> {
        self.store
            .accept_resource_change(command, change, accepted, applied)
            .await?;
        self.apply_accepted_change().await
    }
    async fn apply_accepted_change(&self) -> Result<(), Error> {
        self.wake.notify_one();
        if let Ok(_lease) = self.lease() {
            self.care_boundary().await?;
        }
        Ok(())
    }
    pub async fn register_samples(&self, draft: crate::catalog::SampleDraft) -> Result<(), Error> {
        self.register_samples_with_context(draft, None).await
    }
    pub async fn register_samples_with_context(
        &self,
        draft: crate::catalog::SampleDraft,
        context: Option<&OperationContext>,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        if let Some(context) = context {
            self.check_context(context, &lease)?;
        }
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.store.register_samples(draft).await
    }
    pub async fn store_credential(
        &self,
        command: &crate::credential_commands::CredentialMutation,
        secret: zeroize::Zeroizing<String>,
        credentials_enabled: bool,
    ) -> Result<crate::credential_commands::CredentialReceipt, Error> {
        let _lease = self.lease()?;
        if !credentials_enabled
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
        {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.cancel();
        state.clear_stopped_handles();
        self.store.store_credential(command, secret).await
    }
    pub async fn remove_credential(
        &self,
        command: &crate::credential_commands::CredentialMutation,
        credentials_enabled: bool,
    ) -> Result<crate::credential_commands::CredentialReceipt, Error> {
        let _lease = self.lease()?;
        if !credentials_enabled
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
        {
            return Err(Error::GateClosed);
        }
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.cancel();
        state.clear_stopped_handles();
        self.store.remove_credential(command).await
    }
    async fn observe_stopped(&self, state: &mut DriverState<D>) -> Result<(), Error> {
        self.observe_epoch(state);
        require_stopped(state)?;
        if self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
            || self.epoch.load(Ordering::Acquire) == u64::MAX
        {
            return Err(Error::GateClosed);
        }
        if self
            .store
            .resources()
            .observe_clock(
                state.clock.as_mut().ok_or(Error::Conflict)?,
                self.reading()?,
            )
            .await?
            != ClockStatus::Trusted
        {
            return Err(Error::AccountingReviewRequired);
        }
        Ok(())
    }
    pub async fn review_connection_probe(
        &self,
        profile: &str,
        max_tokens: i64,
        inference_enabled: bool,
    ) -> Result<ResourceProbeReview, Error> {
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
            .prepare_resource_probe(
                profile,
                max_tokens,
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
        state.probe_review = Some(prepared);
        Ok(view)
    }
    #[cfg(feature = "app-shell")]
    pub(crate) async fn active_probe_review_id(&self) -> Result<Option<String>, Error> {
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        let (Some(prepared), Some(clock)) = (&state.probe_review, &state.clock) else {
            return Ok(None);
        };
        match prepared
            .validate_review(&self.store, clock, self.reading()?)
            .await
        {
            Ok(()) => Ok(Some(prepared.review().budget.review_id.clone())),
            Err(Error::Storage | Error::InvariantViolation) => Err(Error::Storage),
            Err(_) => Ok(None),
        }
    }

    pub async fn approve_connection_probe(
        &self,
        command: &str,
        review: &str,
        inference_enabled: bool,
    ) -> Result<ProbeCountScopeReceipt, Error> {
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
            return if operation == "ApproveProbeCountScope" && request["reviewId"] == review {
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        if state
            .probe_review
            .as_ref()
            .is_none_or(|p| p.review().budget.review_id != review)
        {
            return Err(Error::InvalidInput);
        }
        let prepared = state.probe_review.take().ok_or(Error::InvalidInput)?;
        let (receipt, probe) = prepared
            .approve(
                &self.store,
                command,
                state.clock.as_ref().ok_or(Error::Conflict)?,
                state
                    .clock
                    .as_ref()
                    .ok_or(Error::Conflict)?
                    .observed_reading()
                    .ok_or(Error::GateClosed)?,
            )
            .await?;
        state.approved_probe = probe;
        Ok(receipt)
    }
    pub async fn execute_approved_connection_probe(
        &self,
        review: &str,
        inference_enabled: bool,
    ) -> Result<(), ResourceGatewayFailure> {
        self.execute_probe_with_budget(
            review,
            inference_enabled,
            #[cfg(feature = "experiment-dev")]
            None,
        )
        .await
    }

    pub(crate) async fn execute_probe_with_budget(
        &self,
        review: &str,
        inference_enabled: bool,
        #[cfg(feature = "experiment-dev")] budget: Option<
            crate::experiment::admission::DispatchBudget,
        >,
    ) -> Result<(), ResourceGatewayFailure> {
        let lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed.into());
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if state
            .approved_probe
            .as_ref()
            .is_none_or(|p| p.receipt().review_id != review)
        {
            return Err(Error::InvalidInput.into());
        }
        let session = ResourceNetworkSession::native()?;
        let probe = state.approved_probe.take().ok_or(Error::InvalidInput)?;
        let admission = probe.signal().clone();
        drop(state);
        self.run_stopped_leased(
            native::ProbeWork {
                #[cfg(feature = "experiment-dev")]
                budget,
                probe,
                time: &self.time,
            },
            session,
            admission,
            inference_enabled,
            &lease,
        )
        .await
    }
    pub async fn review_stamina_retry(
        &self,
        agent: &str,
        old_execution: &str,
        inference_enabled: bool,
    ) -> Result<crate::resource_ledger::StaminaRetryScopeReview, Error> {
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
            .prepare_stamina_retry(
                agent,
                old_execution,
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
        state.stamina_retry_review = Some(prepared);
        Ok(view)
    }
    pub async fn approve_stamina_retry(
        &self,
        command: &str,
        review: &str,
        inference_enabled: bool,
    ) -> Result<crate::resource_ledger::StaminaRetryScopeReceipt, Error> {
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
            return if operation == "ApproveStaminaRetryScope" && request["reviewId"] == review {
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        if state
            .stamina_retry_review
            .as_ref()
            .is_none_or(|p| p.review().review_id != review)
        {
            return Err(Error::InvalidInput);
        }
        let prepared = state
            .stamina_retry_review
            .take()
            .ok_or(Error::InvalidInput)?;
        let (receipt, retry) = prepared
            .approve(
                &self.store,
                command,
                state.clock.as_ref().ok_or(Error::Conflict)?,
                state
                    .clock
                    .as_ref()
                    .ok_or(Error::Conflict)?
                    .observed_reading()
                    .ok_or(Error::GateClosed)?,
            )
            .await?;
        state.approved_stamina_retry = retry;
        Ok(receipt)
    }
    pub async fn execute_approved_stamina_retry(
        &self,
        review: &str,
        inference_enabled: bool,
    ) -> Result<(), ResourceGatewayFailure> {
        let lease = self.lease()?;
        if !inference_enabled {
            return Err(Error::GateClosed.into());
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if state
            .approved_stamina_retry
            .as_ref()
            .is_none_or(|p| p.receipt().review_id != review)
        {
            return Err(Error::InvalidInput.into());
        }
        let session = ResourceNetworkSession::native()?;
        let retry = state
            .approved_stamina_retry
            .take()
            .ok_or(Error::InvalidInput)?;
        let admission = retry.draft().signal().clone();
        drop(state);
        self.run_stopped_leased(
            native::StaminaRetryWork {
                retry,
                time: &self.time,
            },
            session,
            admission,
            inference_enabled,
            &lease,
        )
        .await
    }
    /// Explicit assessment command only. Registration/settings/startup do not
    /// call this implicitly; a received successful assessment remains a CAS.
    pub async fn assess_stamina(
        &self,
        agent: &str,
        inference_enabled: bool,
    ) -> Result<ResourceResidentView, ResourceGatewayFailure> {
        let lease = self.lease()?;
        self.assess_stamina_leased(agent, inference_enabled, lease)
            .await
    }
    pub(super) async fn assess_stamina_leased(
        &self,
        agent: &str,
        inference_enabled: bool,
        lease: Lease<'_>,
    ) -> Result<ResourceResidentView, ResourceGatewayFailure> {
        if !inference_enabled {
            return Err(Error::GateClosed.into());
        }
        let session = ResourceNetworkSession::native()?;
        let mut state = self.state.lock().await;
        self.admission.activate();
        let admission = self.admission.permit();
        self.observe_stopped(&mut state).await?;
        if !lease.is_current() || !admission.is_current() {
            return Err(Error::GateClosed.into());
        }
        state.clear_stopped_handles();
        drop(state);
        self.run_stopped_leased(
            native::StaminaWork {
                agent: agent.into(),
                time: &self.time,
            },
            session,
            admission,
            inference_enabled,
            &lease,
        )
        .await
    }
    pub async fn assess_memory_traits_scoped(
        &self,
        agent: &str,
        consent: crate::resource_binding::MemoryTraitConsent,
        inference_enabled: bool,
        context: &crate::resource_driver::OperationContext,
    ) -> Result<(), ResourceGatewayFailure> {
        let lease = self.lease()?;
        self.check_context(context, &lease)?;
        if !inference_enabled {
            return Err(Error::GateClosed.into());
        }
        let session = ResourceNetworkSession::native()?;
        let mut state = self.state.lock().await;
        self.admission.activate();
        let admission = self.admission.permit();
        self.observe_stopped(&mut state).await?;
        if !lease.is_current() || !admission.is_current() {
            return Err(Error::GateClosed.into());
        }
        state.clear_stopped_handles();
        drop(state);
        self.run_stopped_leased(
            native::MemoryTraitWork {
                agent: agent.into(),
                consent,
                time: &self.time,
            },
            session,
            admission,
            inference_enabled,
            &lease,
        )
        .await
    }

    #[cfg(any(
        test,
        feature = "experiment-dev",
        all(windows, feature = "local-evaluation-cli")
    ))]
    pub(super) async fn run_stopped<B: ResourceStoppedBackend>(
        &self,
        backend: B,
        session: ResourceNetworkSession,
        admission: SignalPermit,
        inference_enabled: bool,
    ) -> Result<B::Output, ResourceGatewayFailure> {
        let lease = self.lease()?;
        Box::pin(self.run_stopped_leased(backend, session, admission, inference_enabled, &lease))
            .await
    }
    async fn run_stopped_leased<B: ResourceStoppedBackend>(
        &self,
        backend: B,
        session: ResourceNetworkSession,
        admission: SignalPermit,
        inference_enabled: bool,
        lease: &Lease<'_>,
    ) -> Result<B::Output, ResourceGatewayFailure> {
        if !inference_enabled
            || !admission.is_current()
            || !session.permit.is_current()
            || !lease.is_current()
        {
            return Err(Error::GateClosed.into());
        }
        let mut state = self.state.lock().await;
        self.observe_stopped(&mut state).await?;
        if !admission.is_current() || !lease.is_current() {
            return Err(Error::GateClosed.into());
        }
        self.flight.activate();
        let flight = ResourceFlight {
            signal: lease.permit(self.flight.permit()),
            network: session.permit.clone(),
            observation_scope: None,
            retry_timing: None,
            observation_order: None,
        };
        state.session = Some(session);
        self.persist(&state).await?;
        let mut clock = state.clock.take().ok_or(Error::Conflict)?;
        let (cancel, receive) = watch::channel(false);
        *self.cancellation.lock().unwrap_or_else(|p| p.into_inner()) = Some(cancel);
        drop(state);
        let result =
            Box::pin(backend.execute(&self.store, &mut clock, admission, flight, receive)).await;
        let boundary = self.care_boundary().await;
        let mut state = self.state.lock().await;
        state.clock = Some(clock);
        self.observe_epoch(&mut state);
        self.cancel();
        self.cancellation
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        state.session = None;
        if let Err(error) = &result {
            state.last_error = Some(error.public_error());
        }
        if let Err(error) = boundary {
            state.run.fail();
            state.last_error = Some(error);
            self.persist(&state).await?;
            return Err(error.into());
        }
        self.persist(&state).await?;
        result
    }
}
// This work value is constructed only after the driver's explicit approval map
// has yielded its one owned probe; it cannot be deserialized from IPC.
impl<C: Clock + Send + Sync> ResourceStoppedBackend for native::ProbeWork<'_, C> {
    type Output = ();
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        native::execute_probe_work(
            store,
            self.probe,
            self.time,
            clock,
            flight,
            cancel,
            #[cfg(feature = "experiment-dev")]
            self.budget,
        )
        .await
    }
}
impl<C: Clock + Send + Sync> ResourceStoppedBackend for native::StaminaWork<'_, C> {
    type Output = ResourceResidentView;
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<Self::Output, ResourceGatewayFailure> {
        native::execute_stamina_work(
            store,
            &self.agent,
            self.time,
            clock,
            admission,
            flight,
            cancel,
        )
        .await
    }
}

impl<C: Clock + Send + Sync> ResourceStoppedBackend for native::MemoryTraitWork<'_, C> {
    type Output = ();
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        self.execute_with_native(store, clock, admission, flight, cancel)
            .await
    }
}

impl<C: Clock + Send + Sync> ResourceStoppedBackend for native::StaminaRetryWork<'_, C> {
    type Output = ();
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        native::execute_stamina_retry_work(store, self.retry, self.time, clock, flight, cancel)
            .await
    }
}
