//! Explicit finite probe only; no normal world/energy admission is bypassed.
use super::*;
use crate::resource_probe::ApprovedResourceProbe;
fn reading(clock: &ResourceClockSession) -> Result<ClockReading, Error> {
    clock.observed_reading().ok_or(Error::GateClosed)
}
impl<R: AddressResolver, N: NetworkSource, C: Fn() -> Result<ClockReading, Error>>
    ResourceGateway<'_, R, N, C>
{
    pub(super) async fn count_fixed<S: NativeFixedCountSource, F: DispatchPermit>(
        &self,
        draft: &S,
        flight: &F,
        clock: &mut ResourceClockSession,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<CountedResourceInput, ResourceGatewayFailure> {
        self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        draft
            .validate_count_scope(self.store, clock, reading(clock)?)
            .await?;
        let reserved = self
            .store
            .resources()
            .prepare_bound_metadata_count(
                draft.world_id(),
                &uuid::Uuid::new_v4().to_string(),
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                clock,
                reading(clock)?.utc_ms,
            )
            .await?;
        draft
            .link_count(self.store, &reserved, clock, reading(clock)?)
            .await?;
        let transport = match self
            .transport(
                draft,
                flight,
                ModelEndpoint::ResponseInputTokens,
                self.limits,
            )
            .await
        {
            Ok(transport) => transport,
            Err(error) => {
                if let ResourceGatewayFailure::Transport(kind) = error {
                    if let Some(issue) = ResourceConnectionIssue::for_transport(kind) {
                        self.store
                            .resources()
                            .quarantine_metadata(&reserved, issue)
                            .await?;
                    }
                }
                return Err(error);
            }
        };
        self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        draft
            .validate_count_scope(self.store, clock, reading(clock)?)
            .await?;
        #[cfg(feature = "experiment-dev")]
        let transport = self.guard_experiment(
            transport,
            draft,
            draft.payload(),
            reserved.count_id(),
            ModelEndpoint::ResponseInputTokens,
        )?;
        let claim = self
            .store
            .resources()
            .claim_metadata_count(&reserved, draft.identity(), clock, reading(clock)?.utc_ms)
            .await?;
        let observer = CountHeaders {
            ledger: self.store.resources(),
            claim: &claim,
        };
        let permit = StartedFlight::new(draft.signal(), flight);
        let response = match self
            .wait_http(
                transport.post_chat_observed(
                    draft.payload().count_body(),
                    &mut cancel,
                    &permit,
                    &observer,
                ),
                clock,
            )
            .await
        {
            Ok(response) => response,
            Err(error) => {
                let recorded = self
                    .store
                    .resources()
                    .record_metadata_transport_failure(&claim, &error)
                    .await;
                let quarantine =
                    if let Some(issue) = ResourceConnectionIssue::for_transport(error.kind) {
                        self.store
                            .resources()
                            .quarantine_metadata(&reserved, issue)
                            .await
                    } else {
                        Ok(())
                    };
                recorded?;
                quarantine?;
                return Err(ResourceGatewayFailure::Transport(error.kind));
            }
        };
        let evidence = match response.into_input_count() {
            Ok(evidence) => evidence,
            Err(failure) => {
                let recorded = self.store.resources().fail_metadata_count(&claim).await;
                let quarantine = self
                    .store
                    .resources()
                    .quarantine_metadata(
                        &reserved,
                        if failure == ResultFailure::CredentialEcho {
                            ResourceConnectionIssue::SecurityRejected
                        } else {
                            ResourceConnectionIssue::ProviderRejected
                        },
                    )
                    .await;
                recorded?;
                quarantine?;
                return Err(ResourceGatewayFailure::Result(failure));
            }
        };
        let count = self
            .store
            .resources()
            .complete_metadata_count(&claim, &evidence)
            .await?;
        #[cfg(feature = "experiment-dev")]
        self.settle_experiment(claim.count_id(), true).await?;
        self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        draft
            .validate_count_scope(self.store, clock, reading(clock)?)
            .await?;
        Ok(count)
    }
    /// Send the fixed public prompt once. Official counted models reserve from
    /// their measured input. Compatible models reserve their configured context
    /// and require actual usage before releasing the connection quarantine.
    pub async fn execute_probe<F: DispatchPermit>(
        &self,
        draft: ApprovedResourceProbe,
        flight: &F,
        clock: &mut ResourceClockSession,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        use crate::resource_ledger::ProbeBudget;
        self.refresh(clock).await?;
        self.current(&draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        draft
            .validate_scope(self.store, clock, reading(clock)?)
            .await?;
        let budget =
            if draft.payload().version() == crate::resource_payload::COMPATIBLE_PROBE_VERSION {
                ProbeBudget::ConfiguredContext {
                    context: draft.token_contract().context_limit(),
                    output: draft.payload().max_output_tokens(),
                }
            } else {
                let count = self
                    .count_fixed(&draft, flight, clock, cancel.clone())
                    .await?;
                ProbeBudget::Counted(
                    self.store
                        .resources()
                        .probe_generation_bound(
                            draft.count_scope(),
                            &count,
                            draft.payload(),
                            draft.token_contract(),
                            draft.identity(),
                            clock,
                            reading(clock)?,
                        )
                        .await?,
                )
            };
        let review = self
            .store
            .resources()
            .review_probe_budget(
                draft.world_id(),
                draft.generation_id(),
                budget,
                draft.identity(),
                clock,
                reading(clock)?,
            )
            .await?;
        let approved = self
            .store
            .resources()
            .approve_token_probe(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                draft.identity(),
                clock,
                reading(clock)?,
            )
            .await?;
        let reserved = approved.request.ok_or(Error::AlreadySent)?;
        let prepare = async {
            self.current(&draft, flight, &cancel)?;
            draft
                .validate_scope(self.store, clock, reading(clock)?)
                .await?;
            let transport = self
                .transport(&draft, flight, draft.payload().endpoint(), self.limits)
                .await?;
            self.refresh(clock).await?;
            self.current(&draft, flight, &cancel)?;
            draft
                .validate_scope(self.store, clock, reading(clock)?)
                .await?;
            self.store
                .resources()
                .link_probe_generation(
                    draft.count_scope(),
                    &reserved,
                    draft.identity(),
                    clock,
                    reading(clock)?,
                )
                .await?;
            #[cfg(feature = "experiment-dev")]
            let transport = self.guard_experiment(
                transport,
                &draft,
                draft.payload(),
                reserved.execution_id(),
                draft.payload().endpoint(),
            )?;
            let claim = self
                .store
                .resources()
                .claim_token_probe(&reserved, draft.identity(), clock, reading(clock)?)
                .await?;
            Ok::<_, ResourceGatewayFailure>((transport, claim))
        }
        .await;
        let (transport, claim) = match prepare {
            Ok(value) => value,
            Err(error) => {
                let quarantine = if let ResourceGatewayFailure::Transport(kind) = error {
                    if let Some(issue) = ResourceConnectionIssue::for_transport(kind) {
                        self.store
                            .resources()
                            .quarantine_probe(&reserved, issue)
                            .await
                    } else {
                        Ok(())
                    }
                } else {
                    Ok(())
                };
                let cancelled = self
                    .store
                    .resources()
                    .cancel_unclaimed(reserved.execution_id())
                    .await;
                quarantine?;
                match cancelled {
                    Ok(()) | Err(Error::AccountingReviewRequired) => {}
                    Err(e) => return Err(e.into()),
                }
                return Err(error);
            }
        };
        let observer = GenerationHeaders {
            ledger: self.store.resources(),
            claim: &claim,
        };
        let permit = StartedFlight::new(draft.signal(), flight);
        let response = match self
            .wait_http(
                transport.post_chat_observed(
                    draft.payload().generation_body(),
                    &mut cancel,
                    &permit,
                    &observer,
                ),
                clock,
            )
            .await
        {
            Ok(response) => response,
            Err(error) => {
                let recorded = self
                    .store
                    .resources()
                    .record_transport_failure(&claim, &error)
                    .await;
                let quarantine =
                    if let Some(issue) = ResourceConnectionIssue::for_transport(error.kind) {
                        self.store
                            .resources()
                            .quarantine_probe(&reserved, issue)
                            .await
                    } else {
                        Ok(())
                    };
                recorded?;
                quarantine?;
                return Err(ResourceGatewayFailure::Transport(error.kind));
            }
        };
        let status = response.status;
        let parsed = response.into_resource_contract();
        let known = matches!(parsed.usage, ResourceUsage::Normalized(u) if u.total()?.is_some());
        let valid = parsed.result.and_then(|text| {
            mederium_domain::turn::validated_utterance(&text)
                .map(|_| ())
                .map_err(|_| ResultFailure::PurposeContract)
        });
        let recorded = self
            .store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: if valid.is_ok() {
                        ResultFact::Valid
                    } else {
                        ResultFact::Invalid
                    },
                    usage: parsed.usage,
                },
            )
            .await;
        let diagnosed = match (&recorded, &valid) {
            (Ok(()), Err(failure)) => {
                self.store
                    .resources()
                    .record_result_failure(&claim, *failure)
                    .await
            }
            _ => Ok(()),
        };
        let settlement = self
            .store
            .resources()
            .settle_token_probe(reserved.execution_id())
            .await;
        let issue = if valid == Err(ResultFailure::CredentialEcho) {
            Some(ResourceConnectionIssue::SecurityRejected)
        } else if !(200..300).contains(&status) || valid.is_err() {
            Some(ResourceConnectionIssue::ProviderRejected)
        } else {
            None
        };
        let quarantine = if let Some(issue) = issue {
            self.store
                .resources()
                .quarantine_probe(&reserved, issue)
                .await
        } else {
            Ok(())
        };
        recorded?;
        quarantine?;
        let settlement = settlement?;
        if !known || settlement.overrun {
            return Err(Error::AccountingReviewRequired.into());
        }
        #[cfg(feature = "experiment-dev")]
        self.settle_experiment(claim.execution_id(), false).await?;
        diagnosed?;
        valid.map_err(ResourceGatewayFailure::Result)?;
        self.current(&draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        self.store
            .resources()
            .finish_connection_probe(
                reserved.execution_id(),
                draft.connection_guard_revision(),
                draft.identity(),
            )
            .await?;
        Ok(())
    }
}
