//! Explicit finite probe only; no normal world/energy admission is bypassed.
use super::*;
use crate::resource_probe::{
    ApprovedResourceProbe, FormatAccounting, FormatAttempt, FormatResultReason, FormatTrial,
};
#[cfg(any(feature = "app-shell", test))]
use crate::resource_probe::{ModelFormatCandidate, ModelFormatResult, PreparedModelFormatCheck};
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
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        self.execute_probe_attempt(&draft, flight, clock, cancel, None)
            .await?;
        Ok(())
    }

    async fn execute_probe_attempt<F: DispatchPermit>(
        &self,
        draft: &ApprovedResourceProbe,
        flight: &F,
        clock: &mut ResourceClockSession,
        mut cancel: watch::Receiver<bool>,
        trial: Option<FormatTrial>,
    ) -> Result<Option<FormatAttempt>, ResourceGatewayFailure> {
        use crate::resource_ledger::ProbeBudget;
        if draft.identity().is_format_check() != trial.is_some() {
            return Err(Error::GateClosed.into());
        }
        self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        draft
            .validate_scope(self.store, clock, reading(clock)?)
            .await?;
        let budget =
            if draft.payload().version() == crate::resource_payload::COMPATIBLE_PROBE_VERSION {
                ProbeBudget::ConfiguredContext {
                    context: draft.context_limit(),
                    output: draft.payload().max_output_tokens(),
                }
            } else {
                let count = self
                    .count_fixed(draft, flight, clock, cancel.clone())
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
        let review = match draft.world_id() {
            Some(world) => {
                self.store
                    .resources()
                    .review_probe_budget(
                        world,
                        draft.generation_id(),
                        budget,
                        draft.identity(),
                        clock,
                        reading(clock)?,
                    )
                    .await?
            }
            None => {
                self.store
                    .resources()
                    .review_probe_budget_unowned(
                        draft.generation_id(),
                        budget,
                        draft.identity(),
                        clock,
                        reading(clock)?,
                    )
                    .await?
            }
        };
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
            self.current(draft, flight, &cancel)?;
            draft
                .validate_scope(self.store, clock, reading(clock)?)
                .await?;
            let transport = self
                .transport(draft, flight, draft.payload().endpoint(), self.limits)
                .await?;
            self.refresh(clock).await?;
            self.current(draft, flight, &cancel)?;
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
                draft,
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
        // No production provider currently has an independently verified
        // rejection contract. A Fake-wire contract exercises the full branch.
        #[cfg(not(test))]
        let typed_rejection = false;
        #[cfg(test)]
        let typed_rejection = trial == Some(FormatTrial::Responses)
            && self.test_wire.is_some()
            && response.fixture_responses_unsupported(draft.payload().model_id());
        let parsed = response.into_resource_contract();
        let reported = match parsed.usage {
            ResourceUsage::Normalized(usage) => usage.reported(),
            ResourceUsage::Invalid => None,
        };
        let known = matches!(parsed.usage, ResourceUsage::Normalized(u) if u.total()?.is_some());
        let result = if typed_rejection && parsed.result == Err(ResultFailure::HttpStatus) {
            Err(ResultFailure::Unsupported)
        } else {
            parsed.result
        };
        let valid = result.and_then(|text| {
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
        let explicit = typed_rejection && valid == Err(ResultFailure::Unsupported);
        let settled_within_bound =
            known && settlement.as_ref().is_ok_and(|receipt| !receipt.overrun);
        let issue = if valid == Err(ResultFailure::CredentialEcho) {
            Some(ResourceConnectionIssue::SecurityRejected)
        } else if !(explicit && settled_within_bound && diagnosed.is_ok())
            && (!(200..300).contains(&status) || valid.is_err())
        {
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
        if let Some(trial) = trial {
            diagnosed?;
            let (accounting, total) = match settlement {
                Ok(receipt) if receipt.overrun => {
                    (FormatAccounting::Overrun, Some(receipt.target.to_string()))
                }
                Ok(receipt) if known => {
                    (FormatAccounting::Settled, Some(receipt.target.to_string()))
                }
                Ok(_) | Err(Error::AccountingReviewRequired) => (FormatAccounting::Unknown, None),
                Err(error) => return Err(error.into()),
            };
            let accepted = status == 200 && valid.is_ok();
            let reason = match (valid, status) {
                (Err(ResultFailure::CredentialEcho), _) => FormatResultReason::SecurityRejected,
                (Err(ResultFailure::Unsupported), _) if explicit => {
                    FormatResultReason::FormatUnsupported
                }
                (_, 401 | 403) => FormatResultReason::Authentication,
                (_, 404 | 405) => FormatResultReason::EndpointOrModelUnknown,
                (_, 429) => FormatResultReason::RateLimited,
                (_, 500..=599) => FormatResultReason::ProviderUnavailable,
                (_, 200) if accepted => FormatResultReason::Accepted,
                (_, 200..=299) => FormatResultReason::InvalidResponse,
                _ => FormatResultReason::ProviderRejected,
            };
            return Ok(Some(FormatAttempt {
                trial,
                execution_id: reserved.execution_id().into(),
                http_status: Some(status),
                reason,
                accepted,
                accounting,
                total,
                reported_input: reported
                    .and_then(|usage| usage.input())
                    .map(|n| n.to_string()),
                reported_output: reported
                    .and_then(|usage| usage.output())
                    .map(|n| n.to_string()),
                reasoning_tokens: reported
                    .and_then(|usage| usage.reasoning_output())
                    .map(|n| n.to_string()),
            }));
        }
        let settlement = settlement?;
        if !known || settlement.overrun {
            return Err(Error::AccountingReviewRequired.into());
        }
        #[cfg(feature = "experiment-dev")]
        self.settle_experiment(claim.execution_id(), false).await?;
        diagnosed?;
        valid.map_err(ResourceGatewayFailure::Result)?;
        self.current(draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        self.store
            .resources()
            .finish_connection_probe(
                reserved.execution_id(),
                draft.connection_guard_revision(),
                draft.identity(),
            )
            .await?;
        Ok(None)
    }
}

#[cfg(any(feature = "app-shell", test))]
impl<R: AddressResolver, N: NetworkSource, C: Fn() -> Result<ClockReading, Error>>
    ResourceGateway<'_, R, N, C>
{
    pub(crate) async fn execute_model_format_check<F: DispatchPermit>(
        &self,
        prepared: PreparedModelFormatCheck,
        command: &str,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<ModelFormatResult, ResourceGatewayFailure> {
        let id = prepared.review().review_id.clone();
        let PreparedModelFormatCheck {
            first,
            chat,
            none,
            binding,
            profile_id,
            ..
        } = prepared;
        self.refresh(clock).await?;
        let (_, approved) = first
            .approve(self.store, command, clock, reading(clock)?)
            .await?;
        let first = approved.ok_or(Error::AlreadySent)?;
        let first_result = self
            .format_trial(
                &first,
                FormatTrial::Responses,
                flight,
                clock,
                cancel.clone(),
            )
            .await?;
        let (mut adapter, next) = if first_result.confirmed() {
            (
                Some("OpenAIResponses"),
                none.map(|trial| (trial, FormatTrial::ResponsesNone)),
            )
        } else if first_result.reason == FormatResultReason::FormatUnsupported
            && first_result.accounting == FormatAccounting::Settled
        {
            (
                None,
                chat.map(|trial| (trial, FormatTrial::ChatCompletions)),
            )
        } else {
            (None, None)
        };
        let mut attempts = vec![first_result];
        let mut summary_non_reasoning = false;
        if let Some((next, trial)) = next {
            // Recheck source, clock and both dispatch permits. The second
            // approval is reachable only after the first account is settled.
            self.refresh(clock).await?;
            if self.current(&first, flight, &cancel).is_ok() {
                let approved = next
                    .approve(
                        self.store,
                        &uuid::Uuid::new_v4().to_string(),
                        clock,
                        reading(clock)?,
                    )
                    .await;
                match approved {
                    Ok((_, Some(approved))) => {
                        let result = self
                            .format_trial(&approved, trial, flight, clock, cancel.clone())
                            .await?;
                        if result.confirmed() {
                            match trial {
                                FormatTrial::ChatCompletions => {
                                    adapter = Some("OpenAIChatCompletions")
                                }
                                FormatTrial::ResponsesNone => {
                                    summary_non_reasoning =
                                        result.reasoning_tokens.as_deref() == Some("0");
                                }
                                FormatTrial::Responses => {
                                    return Err(Error::InvariantViolation.into())
                                }
                            }
                        }
                        attempts.push(result);
                    }
                    Ok((_, None)) => return Err(Error::AlreadySent.into()),
                    Err(Error::Storage | Error::InvariantViolation) => {
                        return Err(Error::Storage.into())
                    }
                    Err(_) => {
                        return Ok(ModelFormatResult {
                            attempts,
                            candidate: None,
                            stopped_before_second: true,
                        });
                    }
                }
            } else {
                return Ok(ModelFormatResult {
                    attempts,
                    candidate: None,
                    stopped_before_second: true,
                });
            }
        }
        // The first settled Responses result remains meaningful if just the
        // optional none trial was rejected. Verify the binding without
        // treating a quarantine as permission to send or release it.
        let mut tx = self
            .store
            .resources()
            .pool
            .begin()
            .await
            .map_err(|_| Error::Storage)?;
        let binding_current =
            crate::resource_probe::format_binding_current(&mut tx, &profile_id, &binding).await?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        let candidate = adapter
            .filter(|_| binding_current)
            .map(|adapter| ModelFormatCandidate {
                id,
                adapter,
                summary_non_reasoning,
                profile_id,
                binding,
            });
        Ok(ModelFormatResult {
            attempts,
            candidate,
            stopped_before_second: false,
        })
    }

    async fn format_trial<F: DispatchPermit>(
        &self,
        approved: &ApprovedResourceProbe,
        trial: FormatTrial,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<FormatAttempt, ResourceGatewayFailure> {
        let reason = match self
            .execute_probe_attempt(approved, flight, clock, cancel, Some(trial))
            .await
        {
            Ok(Some(attempt)) => return Ok(attempt),
            Ok(None) => return Err(Error::InvariantViolation.into()),
            Err(ResourceGatewayFailure::Admission(
                Error::Storage | Error::InvariantViolation | Error::Overflow,
            )) => {
                return Err(Error::Storage.into());
            }
            Err(ResourceGatewayFailure::Transport(
                TransportFailure::BodyIdleTimeout | TransportFailure::TotalTimeout,
            )) => FormatResultReason::Timeout,
            Err(ResourceGatewayFailure::Transport(
                TransportFailure::PeerMismatch | TransportFailure::InputCredentialEcho,
            )) => FormatResultReason::SecurityRejected,
            Err(ResourceGatewayFailure::Transport(_)) => FormatResultReason::Interrupted,
            Err(_) => FormatResultReason::ConditionsChanged,
        };
        let persisted: Option<(Option<i64>, Option<String>)> = sqlx::query_as(
            "SELECT h.http_status, u.status FROM resource_executions e
             LEFT JOIN resource_header_facts h ON h.execution_id=e.id
             LEFT JOIN resource_usage_facts u ON u.execution_id=e.id
             WHERE e.id=?",
        )
        .bind(approved.generation_id())
        .fetch_optional(&self.store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
        let (status, usage) = persisted.unwrap_or_default();
        Ok(FormatAttempt {
            trial,
            execution_id: approved.generation_id().into(),
            http_status: status.map(|status| status as u16),
            reason,
            accepted: false,
            accounting: if matches!(usage.as_deref(), Some("Unknown" | "Invalid")) {
                FormatAccounting::Unknown
            } else {
                FormatAccounting::Unavailable
            },
            total: None,
            reported_input: None,
            reported_output: None,
            reasoning_tokens: None,
        })
    }
}
