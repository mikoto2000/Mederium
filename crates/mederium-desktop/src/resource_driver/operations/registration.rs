use super::*;
use crate::{
    catalog::AgentDto, resource_binding::RegistrationTarget, response_contract::ResultFailure,
};
use sha2::{Digest, Sha256};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationReceipt {
    pub agent_id: String,
    pub replayed: bool,
    pub assessment_state: String,
    pub preparation_required: bool,
    pub stamina: RegistrationEvaluation,
    pub memory_traits: RegistrationEvaluation,
}
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) async fn preview_unaffiliated_resident(
        &self,
        name: &str,
        context: &OperationContext,
    ) -> Result<bool, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        let mut tx = self.store.resources().pool.begin().await.map_err(storage)?;
        crate::generation2::resident_membership::require_quiet(&mut tx).await?;
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM agents a WHERE a.data->>'name'=?
                AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id))",
        )
        .bind(name)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)
    }

    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) async fn accept_unaffiliated_resident(
        &self,
        operation: uuid::Uuid,
        intake: crate::resident_transfer::ResidentIntake<'_>,
        copy: crate::resident_transfer::PackageCopy,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::AcceptanceReceipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        let mut tx = self
            .store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let receipt = crate::generation2::resident_transfer::accept_unaffiliated_in(
            &mut tx,
            operation,
            intake,
            copy,
            || self.check_context(context, &lease),
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }

    pub async fn save_managed_resident(
        &self,
        operation: uuid::Uuid,
        definition: crate::generation2::ResidentDefinitionChange,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        self.store
            .save_managed_resident(operation, definition, || {
                self.check_context(context, &lease)
            })
            .await
    }

    pub async fn change_resident_membership(
        &self,
        operation: uuid::Uuid,
        id: &str,
        revision: i64,
        change: &crate::generation2::MembershipChange,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        self.store
            .change_resident_membership(operation, id, revision, change, || {
                self.check_context(context, &lease)
            })
            .await?;
        state.clear_stopped_handles();
        Ok(())
    }

    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) async fn capture_resident_with_initial(
        &self,
        guard: &crate::resident_transfer::SourceGuard,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::initial_memory::Captured, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.store
            .capture_remembered_with_initial(guard, || self.check_context(context, &lease))
            .await
    }

    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) async fn accept_resident_with_initial(
        &self,
        operation: uuid::Uuid,
        package: &crate::resident_transfer::initial_memory::Package,
        destination: &crate::resident_transfer::DestinationGuard,
        copy: crate::resident_transfer::PackageCopy,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::AcceptanceReceipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        self.store
            .accept_resident_with_initial(operation, package, destination, copy, || {
                self.check_context(context, &lease)
            })
            .await
    }

    pub async fn transfer_local_resident(
        &self,
        operation_id: uuid::Uuid,
        source: &crate::resident_transfer::SourceGuard,
        destination: &crate::resident_transfer::DestinationGuard,
        kind: crate::resident_transfer::LocalTransferKind,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::LocalTransferReceipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        self.store
            .transfer_local_resident(operation_id, source, destination, kind, || {
                self.check_context(context, &lease)
            })
            .await
    }

    pub async fn capture_remembered(
        &self,
        guard: &crate::resident_transfer::SourceGuard,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::CapturedRemembered, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        let captured = self.store.capture_remembered(guard).await?;
        self.check_context(context, &lease)?;
        Ok(captured)
    }

    /// A file import creates an independent resident using the existing stopped-write gate.
    pub async fn accept_remembered_package(
        &self,
        operation_id: uuid::Uuid,
        package: &crate::resident_transfer::RememberedPackage,
        destination: &crate::resident_transfer::DestinationGuard,
        copy: crate::resident_transfer::PackageCopy,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::AcceptanceReceipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        self.store
            .accept_remembered_package(operation_id, package, destination, copy, || {
                require_stopped(&state)?;
                self.check_context(context, &lease)
            })
            .await
    }

    /// Native file imports use local confirmation and never acquire a network session.
    pub async fn accept_definition_package(
        &self,
        operation_id: uuid::Uuid,
        package: &crate::resident_transfer::DefinitionPackage,
        destination: &crate::resident_transfer::DestinationGuard,
        copy: crate::resident_transfer::PackageCopy,
        context: &OperationContext,
    ) -> Result<crate::resident_transfer::AcceptanceReceipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        self.store
            .accept_definition_package(operation_id, package, destination, copy, || {
                require_stopped(&state)?;
                self.check_context(context, &lease)
            })
            .await
    }

    /// Consent applies only to this new registration. A receipt can be replayed,
    /// but a paid Stamina capability cannot be reconstituted from the command.
    pub async fn register_resident(
        &self,
        command: &str,
        agent: crate::catalog::AgentDto,
        assess_when_ready: bool,
        inference_enabled: bool,
    ) -> Result<RegistrationReceipt, Error> {
        let backend = native::StaminaWork {
            agent: agent.id.clone(),
            time: &self.time,
        };
        self.register_resident_using(
            command,
            agent,
            assess_when_ready,
            inference_enabled,
            backend,
            (None, |_| ResourceNetworkSession::native()),
        )
        .await
    }
    #[cfg(test)]
    pub(crate) async fn register_resident_fixture<
        B: ResourceStoppedBackend<Output = ResourceResidentView>,
    >(
        &self,
        command: &str,
        agent: crate::catalog::AgentDto,
        assess_when_ready: bool,
        inference_enabled: bool,
        backend: B,
        session: ResourceNetworkSession,
    ) -> Result<RegistrationReceipt, Error> {
        let context = self.operation_context();
        self.register_resident_using(
            command,
            agent,
            assess_when_ready,
            inference_enabled,
            backend,
            (Some(&context), |lease| {
                self.check_context(&context, lease)?;
                Ok(session)
            }),
        )
        .await
    }
    async fn register_resident_using<B, F>(
        &self,
        command: &str,
        agent: crate::catalog::AgentDto,
        assess_when_ready: bool,
        inference_enabled: bool,
        backend: B,
        (context, network): (Option<&OperationContext>, F),
    ) -> Result<RegistrationReceipt, Error>
    where
        B: ResourceStoppedBackend<Output = ResourceResidentView>,
        F: FnOnce(&Lease<'_>) -> Result<ResourceNetworkSession, Error>,
    {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if self.closing.load(Ordering::Acquire) || self.suspended.load(Ordering::Acquire) {
            return Err(Error::GateClosed);
        }
        if let Some(context) = context {
            self.check_registration_scope(context, &lease, state.scope_epoch)?;
        }
        let id = agent.id.clone();
        let replayed = self
            .store
            .register_resident_once(command, agent, assess_when_ready, false)
            .await?;
        let requested = !replayed && assess_when_ready && inference_enabled;
        let mut preparation_required = false;
        if requested {
            // This native preflight constructs no count, reservation, execution
            // or HTTP. Missing configuration leaves the durable resident Pending.
            self.admission.activate();
            let admission = self.admission.permit();
            let ready = async {
                self.observe_stopped(&mut state).await?;
                if !lease.is_current() || !admission.is_current() {
                    return Err(Error::GateClosed);
                }
                state.clear_stopped_handles();
                let draft = self
                    .store
                    .prepare_initial_stamina_draft(&id, admission.clone())
                    .await?;
                if !draft.postpaid_context_fits()? {
                    return Err(Error::ModelContextExceeded);
                }
                network(&lease)
            }
            .await;
            if let Err(error @ (Error::ModelContextExceeded | Error::RequestBodyTooLarge)) = &ready
            {
                state.last_error = Some(*error);
            }
            drop(state);
            match ready {
                Ok(session) => {
                    // Uses the same native gateway, count/R/one claim, result and
                    // independent account settlement as explicit Stamina work.
                    // A valid received Unknown can already be Assessed: inspect
                    // persisted state, never retry based on a transport error.
                    preparation_required = self
                        .run_stopped_leased(backend, session, admission, inference_enabled, &lease)
                        .await
                        .is_err();
                }
                Err(Error::Storage | Error::InvariantViolation | Error::Overflow) => {
                    return Err(Error::Storage)
                }
                Err(_) => preparation_required = true,
            }
        }
        let stamina = if !assess_when_ready {
            RegistrationEvaluation::NotSelected
        } else if !requested || preparation_required {
            RegistrationEvaluation::NotSent
        } else {
            RegistrationEvaluation::CheckResult
        };
        let mut receipt = self
            .registration_receipt(id, replayed, stamina, RegistrationEvaluation::NotSelected)
            .await?;
        receipt.preparation_required = preparation_required;
        Ok(receipt)
    }

    async fn registration_receipt(
        &self,
        id: String,
        replayed: bool,
        stamina: RegistrationEvaluation,
        memory_traits: RegistrationEvaluation,
    ) -> Result<RegistrationReceipt, Error> {
        let resident = self
            .store
            .resources()
            .resource_resident(&id)
            .await?
            .ok_or(Error::InvariantViolation)?;
        let assessment_state = match resident.state {
            crate::resource_ledger::ResidentAssessmentState::Pending => "Pending",
            crate::resource_ledger::ResidentAssessmentState::Evaluating => "Evaluating",
            crate::resource_ledger::ResidentAssessmentState::Assessed => "Assessed",
        }
        .into();
        Ok(RegistrationReceipt {
            agent_id: id,
            replayed,
            assessment_state,
            preparation_required: matches!(
                stamina,
                RegistrationEvaluation::NotSent | RegistrationEvaluation::ReviewAccounting
            ),
            stamina,
            memory_traits,
        })
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistrationRequest {
    pub command_id: String,
    pub value: AgentDto,
    pub assess_when_ready: bool,
    #[serde(default)]
    pub assess_memory_traits: bool,
    pub confirmation: Option<String>,
    pub operation_context: OperationContext,
}

#[derive(Clone, Copy, serde::Serialize)]
pub enum RegistrationEvaluation {
    NotSelected,
    NotSent,
    CheckResult,
    ReviewAccounting,
}
impl RegistrationEvaluation {
    fn pending(selected: bool) -> Self {
        if selected {
            Self::NotSent
        } else {
            Self::NotSelected
        }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationReview {
    recipient: Option<RegistrationRecipient>,
    confirmation: Option<String>,
}

#[derive(serde::Serialize)]
struct RegistrationRecipient {
    connection: String,
    url: String,
    model: String,
}

impl RegistrationRequest {
    fn new_agent(&self) -> Result<AgentDto, Error> {
        if self.value.revision != 0 || uuid::Uuid::parse_str(&self.command_id).is_err() {
            return Err(Error::InvalidInput);
        }
        crate::catalog::normalize_agent(self.value.clone())
    }

    fn selected(&self) -> bool {
        self.assess_when_ready || self.assess_memory_traits
    }

    fn confirmation(
        &self,
        owner: uuid::Uuid,
        agent: &AgentDto,
        target: &RegistrationTarget,
        pause_epoch: u64,
    ) -> Result<String, Error> {
        let input = serde_json::to_vec(&(
            "resident-registration-v1",
            owner.as_bytes(),
            &self.operation_context,
            &self.command_id,
            agent,
            self.assess_when_ready,
            self.assess_memory_traits,
            &target.fingerprint,
            target.budget_revision,
            pause_epoch,
            crate::memory_trait_contract::VERSION,
            mederium_domain::memory::MEMORY_CAPACITY_TABLE_VERSION,
        ))
        .map_err(|_| Error::Storage)?;
        Ok(format!("{:x}", Sha256::digest(input)))
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn review_resident_registration(
        &self,
        request: &RegistrationRequest,
        inference_enabled: bool,
    ) -> Result<RegistrationReview, Error> {
        let lease = self.lease()?;
        self.check_context(&request.operation_context, &lease)?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        let pause_epoch = self.registration_pause_epoch.load(Ordering::Acquire);
        let mut agent = request.new_agent()?;
        agent.revision = 1;
        let ledger = self.store.resources();
        let mut tx = ledger.pool.begin().await.map_err(storage)?;
        let recipient = sqlx::query_as::<_, (String, String, String)>(
            "SELECT json_extract(c.data,'$.name') AS connection,
                    json_extract(c.data,'$.url') AS url,
                    json_extract(p.data,'$.modelId') AS model
             FROM model_profiles p JOIN connections c ON c.id=p.connection_id
             WHERE p.id=?",
        )
        .bind(&agent.model_profile_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .map(|(connection, url, model)| RegistrationRecipient {
            connection,
            url,
            model,
        });
        let confirmation = if recipient.is_some() && request.selected() && inference_enabled {
            match RegistrationTarget::load(&mut tx, agent.clone()).await {
                Ok(target) => Some(request.confirmation(
                    ledger.owner_instance(),
                    &agent,
                    &target,
                    pause_epoch,
                )?),
                Err(Error::Storage) => return Err(Error::Storage),
                Err(_) => None,
            }
        } else {
            None
        };
        tx.commit().await.map_err(storage)?;
        self.check_context(&request.operation_context, &lease)?;
        Ok(RegistrationReview {
            recipient,
            confirmation,
        })
    }

    pub async fn register_resident_scoped(
        &self,
        request: RegistrationRequest,
        inference_enabled: bool,
    ) -> Result<RegistrationReceipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(&request.operation_context, &lease)?;
        if !self.context_is_current(&request.operation_context) {
            return Err(Error::GateClosed);
        }
        let pause_epoch = self.registration_pause_epoch.load(Ordering::Acquire);
        let mut agent = request.new_agent()?;
        let id = agent.id.clone();
        let replayed = self
            .store
            .register_resident_once(
                &request.command_id,
                agent.clone(),
                request.assess_when_ready,
                request.assess_memory_traits,
            )
            .await?;
        drop(state);

        let mut stamina = RegistrationEvaluation::pending(request.assess_when_ready);
        let mut memory = RegistrationEvaluation::pending(request.assess_memory_traits);
        // Only the initial commit can use the approval. Dropping this call
        // drops the remainder of the sequence, even after a durable send.
        if !replayed && request.selected() && inference_enabled && request.confirmation.is_some() {
            agent.revision = 1;
            let ledger = self.store.resources();
            let mut tx = ledger.pool.begin().await.map_err(storage)?;
            let target = RegistrationTarget::load(&mut tx, agent.clone()).await;
            tx.commit().await.map_err(storage)?;
            if let Ok(target) = target {
                let current =
                    request.confirmation(ledger.owner_instance(), &agent, &target, pause_epoch)?;
                if request.confirmation.as_deref() == Some(current.as_str()) {
                    let mut proceed = true;
                    if request.assess_when_ready {
                        (stamina, proceed) = self
                            .registration_evaluation(&id, false, &target, &lease, pause_epoch)
                            .await;
                    }
                    if proceed && request.assess_memory_traits {
                        (memory, _) = self
                            .registration_evaluation(&id, true, &target, &lease, pause_epoch)
                            .await;
                    }
                }
            }
        }
        self.registration_receipt(id, replayed, stamina, memory)
            .await
    }

    async fn registration_evaluation(
        &self,
        agent: &str,
        memory: bool,
        target: &RegistrationTarget,
        lease: &Lease<'_>,
        pause_epoch: u64,
    ) -> (RegistrationEvaluation, bool) {
        use RegistrationEvaluation::*;
        let ready = async {
            let mut state = self.state.lock().await;
            self.observe_stopped(&mut state).await?;
            if !lease.is_current() || (memory && state.run.state() != RunState::Stopped) {
                return Err(Error::GateClosed);
            }
            // Stopped work closes its own signals on completion. A new permit
            // is usable only with the same still-current original lease.
            let admission = {
                let _order = self.observation_order();
                if !lease.is_current()
                    || pause_epoch == u64::MAX
                    || self.registration_pause_epoch.load(Ordering::Acquire) != pause_epoch
                {
                    return Err(Error::GateClosed);
                }
                self.admission.activate();
                self.admission.permit()
            };
            state.clear_stopped_handles();
            drop(state);
            let draft = if memory {
                self.store
                    .prepare_memory_trait_draft(agent, admission.clone())
                    .await?
            } else {
                self.store
                    .prepare_initial_stamina_draft(agent, admission.clone())
                    .await?
            }
            .bind_registration(target)?;
            draft.validate_source(&self.store).await?;
            if !draft.postpaid_context_fits()? {
                return Err(Error::ModelContextExceeded);
            }
            let consent = if memory {
                Some(draft.initial_memory_trait_consent(&self.store).await?)
            } else {
                None
            };
            Ok((draft, consent, admission, ResourceNetworkSession::native()?))
        }
        .await;
        let (draft, memory_consent, admission, session) = match ready {
            Ok(ready) => ready,
            Err(error) => {
                self.admission.close();
                return match error {
                    Error::ModelContextExceeded | Error::RequestBodyTooLarge => (NotSent, true),
                    Error::AccountingReviewRequired => (ReviewAccounting, false),
                    _ => (NotSent, false),
                };
            }
        };
        let execution = draft.generation_id().to_owned();
        let result = self
            .run_stopped_leased(
                native::RegistrationEvaluationWork {
                    draft,
                    memory_consent,
                    time: &self.time,
                },
                session,
                admission,
                true,
                lease,
            )
            .await;
        self.admission.close();
        let accounting: Result<Option<bool>, _> = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_effective_usage u
               WHERE u.execution_id=c.execution_id AND u.total IS NOT NULL
                 AND NOT EXISTS(SELECT 1 FROM resource_required_accounts a
                   WHERE a.execution_id=u.execution_id AND NOT EXISTS(
                     SELECT 1 FROM resource_account_versions v
                     WHERE v.execution_id=a.execution_id AND v.account=a.account AND v.usage_revision=u.revision)))
             FROM resource_dispatch_claims c WHERE c.execution_id=?",
        )
        .bind(&execution)
        .fetch_optional(&self.store.resources().pool)
        .await;
        match accounting {
            Ok(Some(true)) => (
                CheckResult,
                lease.is_current()
                    && matches!(
                        result,
                        Ok(())
                            | Err(ResourceGatewayFailure::Result(
                                ResultFailure::PurposeContract
                                    | ResultFailure::MemoryTraitContract(_)
                                    | ResultFailure::Missing
                                    | ResultFailure::Malformed
                                    | ResultFailure::Truncated
                                    | ResultFailure::OutputTokenLimitReached(_)
                                    | ResultFailure::Refused
                                    | ResultFailure::Empty
                                    | ResultFailure::Unsupported
                            )),
                    ),
            ),
            Ok(None)
                if result
                    != Err(ResourceGatewayFailure::Admission(
                        Error::AccountingReviewRequired,
                    )) =>
            {
                (NotSent, false)
            }
            _ => (ReviewAccounting, false),
        }
    }
}
