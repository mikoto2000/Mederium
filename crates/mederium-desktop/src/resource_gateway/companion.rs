//! Single approved companion request through the registered provider route.

use super::*;
use crate::{
    dispatch_permit::SignalPermit,
    observation_companion::{account, generation::Prepared, Entry},
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    task::Waker,
};

// A user stop fences the first wire poll. An already started exchange can
// finish within its admitted deadline, so known usage can still be settled.
struct CompanionDispatch<'a, F> {
    admission: &'a SignalPermit,
    flight: &'a F,
    started: AtomicBool,
}

impl<F: DispatchPermit> DispatchPermit for CompanionDispatch<'_, F> {
    fn is_current(&self) -> bool {
        self.flight.is_current()
            && (self.started.load(Ordering::Acquire) || self.admission.is_current())
    }

    fn register_waker(&self, waker: &Waker) {
        self.admission.register_waker(waker);
        self.flight.register_waker(waker);
    }

    fn clear_waker(&self) {
        self.admission.clear_waker();
        self.flight.clear_waker();
    }
}

struct CompanionHeaders<'a> {
    ledger: &'a ResourceLedger,
    id: &'a str,
}

impl HeaderObserver for CompanionHeaders<'_> {
    async fn received(&self, status: u16) -> Result<(), HeaderObservationFailure> {
        let updated = sqlx::query(
            "UPDATE companion_executions SET http_status=? WHERE id=? AND communication='Claimed' AND http_status IS NULL",
        )
        .bind(i64::from(status))
        .bind(self.id)
        .execute(&self.ledger.pool)
        .await
        .map_err(|_| HeaderObservationFailure)?;
        if updated.rows_affected() != 1 {
            return Err(HeaderObservationFailure);
        }
        Ok(())
    }
}

impl<R: AddressResolver, N: NetworkSource, C: Fn() -> Result<ClockReading, Error>>
    ResourceGateway<'_, R, N, C>
{
    pub(crate) async fn execute_companion<F: DispatchPermit>(
        &self,
        draft: &Prepared,
        flight: &F,
        start_order: &Mutex<()>,
        clock: &mut ResourceClockSession,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<Entry, ResourceGatewayFailure> {
        self.current(draft, flight, &cancel)?;
        let now = self.refresh(clock).await?;
        if now >= draft.review.expires_ms {
            return Err(ResourceGatewayFailure::CompanionReviewExpired);
        }
        let timeout = self
            .store
            .resources()
            .generation_timeout(
                &draft.identity().facts().connection_id,
                self.default_generation_timeout,
            )
            .await?;
        let ledger = self.store.resources();
        let transport = match self
            .transport(
                draft,
                flight,
                draft.endpoint,
                TransportLimits {
                    total: timeout,
                    ..self.limits
                },
            )
            .await
        {
            Ok(transport) => transport,
            Err(failure) => {
                if let ResourceGatewayFailure::Transport(kind) = failure {
                    if let Some(issue) = ResourceConnectionIssue::for_transport(kind) {
                        // Credential/transport setup failed before claim. Record
                        // shared connection evidence without creating usage.
                        let mut tx = ledger
                            .pool
                            .begin_with("BEGIN IMMEDIATE")
                            .await
                            .map_err(|_| Error::Storage)?;
                        ResourceLedger::quarantine_companion_preflight_in(
                            &mut tx,
                            &draft.entry.operation_id,
                            draft.identity(),
                            issue,
                        )
                        .await?;
                        tx.commit().await.map_err(|_| Error::Storage)?;
                    }
                }
                return Err(failure);
            }
        };
        let now = self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        let mut tx = ledger
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| Error::Storage)?;
        draft.validate_in(&mut tx, now).await?;
        ledger.check_companion_clock_in(&mut tx, clock, now).await?;
        self.current(draft, flight, &cancel)?;
        let id = &draft.entry.operation_id;
        let coverage = draft.coverage();
        account::admit(
            &mut tx,
            account::ClaimRecord {
                id,
                target: &draft.entry.target,
                period: &draft.period,
                purpose: draft.review.purpose,
                model: draft.identity().facts(),
                upper: draft.review.maximum_tokens,
                now,
                coverage: &coverage,
            },
        )
        .await?;
        tx.commit().await.map_err(|_| Error::Storage)?;
        let observer = CompanionHeaders { ledger, id };
        let permit = CompanionDispatch {
            admission: draft.signal(),
            flight,
            started: AtomicBool::new(false),
        };
        let authorize_start = || {
            let order = start_order
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            if !permit.is_current() {
                return Err(TransportFailure::DispatchInvalidated);
            }
            permit.started.store(true, Ordering::Release);
            Ok(order)
        };
        let result = self
            .wait_http(
                transport.post_chat_with_start_check(
                    draft.payload.generation_body(),
                    &mut cancel,
                    &permit,
                    &observer,
                    &authorize_start,
                    async { Ok(()) },
                ),
                clock,
            )
            .await;
        let response = match result {
            Ok(response) => response,
            Err(error) => {
                if error.evidence == RequestEvidence::NotDispatched {
                    account::record(
                        ledger,
                        id,
                        "NotDispatched",
                        "Unavailable",
                        Some(0),
                        ResourceConnectionIssue::for_transport(error.kind),
                    )
                    .await?;
                    account::settle(ledger, id).await?;
                } else {
                    let issue = ResourceConnectionIssue::for_transport(error.kind)
                        .unwrap_or(ResourceConnectionIssue::RecoveredUnknown);
                    account::record(ledger, id, "Interrupted", "Unavailable", None, Some(issue))
                        .await?;
                }
                return Err(ResourceGatewayFailure::Transport(error.kind));
            }
        };
        let status = response.status;
        let parsed = response.into_resource_contract();
        let usage = match parsed.usage {
            ResourceUsage::Normalized(usage) => usage.total().unwrap_or(None),
            ResourceUsage::Invalid => None,
        };
        let issue = if parsed.result == Err(ResultFailure::CredentialEcho) {
            Some(ResourceConnectionIssue::SecurityRejected)
        } else if !(200..300).contains(&status) {
            Some(ResourceConnectionIssue::ProviderRejected)
        } else {
            None
        };
        let answer = parsed
            .result
            .map_err(ResourceGatewayFailure::Result)
            .and_then(|text| {
                draft
                    .decode_answer(&text)
                    .map_err(|_| ResourceGatewayFailure::Result(ResultFailure::PurposeContract))
            });
        account::record(
            ledger,
            id,
            "Response",
            if answer.is_ok() { "Valid" } else { "Invalid" },
            usage,
            issue,
        )
        .await?;
        if account::settle(ledger, id).await? {
            return Err(Error::AccountingReviewRequired.into());
        }
        let answer = answer?;
        self.current(draft, flight, &cancel)?;
        // Saving the already metered result can fail independently. There is
        // no second wire attempt and the previously committed usage survives.
        Ok(draft.save(self.store, answer, (self.now)()?.utc_ms).await?)
    }
}
