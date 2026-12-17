use super::*;
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationReceipt {
    pub agent_id: String,
    pub replayed: bool,
    pub assessment_state: String,
    pub preparation_required: bool,
}
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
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
            |_| ResourceNetworkSession::native(),
        )
        .await
    }
    pub async fn register_resident_scoped(
        &self,
        command: &str,
        agent: crate::catalog::AgentDto,
        assess_when_ready: bool,
        inference_enabled: bool,
        context: &OperationContext,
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
            |lease| {
                self.check_context(context, lease)?;
                ResourceNetworkSession::native()
            },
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
            |lease| {
                self.check_context(&context, lease)?;
                Ok(session)
            },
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
        network: F,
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
        let id = agent.id.clone();
        let replayed = self
            .store
            .register_resident_once(command, agent, assess_when_ready)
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
                        .run_stopped_leased(backend, session, admission, inference_enabled, lease)
                        .await
                        .is_err();
                }
                Err(Error::Storage | Error::InvariantViolation | Error::Overflow) => {
                    return Err(Error::Storage)
                }
                Err(_) => preparation_required = true,
            }
        }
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
            preparation_required,
        })
    }
}
