//! Non-simulation HTTP owns an exclusive lease. Cancellation does not release
//! that lease until its native future finishes preserving accounting facts.
use super::*;
use crate::inference_binding::ApprovedRecovery;
use crate::native_gateway::GatewayFailure;
#[cfg(windows)]
use crate::native_gateway::NativeGateway;
use std::sync::atomic::AtomicBool;

pub(super) struct OperationSlot {
    busy: AtomicBool,
    signal: Arc<PermitSignal>,
}
impl OperationSlot {
    pub(super) fn new() -> Self {
        Self {
            busy: AtomicBool::new(false),
            signal: Arc::new(PermitSignal::new()),
        }
    }
    pub(super) fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }
    pub(super) fn cancel(&self) {
        self.signal.close();
    }
    fn begin(self: &Arc<Self>) -> Result<OperationLease, Error> {
        self.busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::Conflict)?;
        self.signal.activate();
        Ok(OperationLease { slot: self.clone() })
    }
}
struct OperationLease {
    slot: Arc<OperationSlot>,
}
impl Drop for OperationLease {
    fn drop(&mut self) {
        self.slot.signal.close();
        self.slot.busy.store(false, Ordering::Release);
    }
}
pub(super) struct ConnectionOperationPermit {
    driver: Arc<Driver>,
    epoch: u64,
    signal: SignalPermit,
}
impl DispatchPermit for ConnectionOperationPermit {
    fn is_current(&self) -> bool {
        let power = *self.driver.power.borrow();
        self.signal.is_current() && power.epoch == self.epoch && !power.suspended && !power.closing
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.signal.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.signal.clear_waker();
    }
}
pub(super) struct ConnectionOperation {
    _lease: OperationLease,
    pub(super) store: SqliteStore,
    pub(super) permit: ConnectionOperationPermit,
}
impl Driver {
    pub async fn accounting_execution(
        &self,
        execution: &str,
    ) -> Result<Option<crate::reconciliation::AccountingExecutionView>, Error> {
        self.state
            .lock()
            .await
            .store
            .accounting_execution(execution)
            .await
    }
    pub async fn reconcile_execution(
        self: &Arc<Self>,
        command: &str,
        input: &crate::reconciliation::ReconciliationInput,
    ) -> Result<(), Error> {
        let operation = self.begin_connection_operation().await?;
        operation
            .store
            .reconcile_execution(command, input, &operation.permit)
            .await
    }
    pub async fn store_credential(
        self: &Arc<Self>,
        command: &crate::credential_commands::CredentialMutation,
        secret: zeroize::Zeroizing<String>,
    ) -> Result<crate::credential_commands::CredentialReceipt, Error> {
        let operation = self.begin_connection_operation().await?;
        if !operation.permit.is_current() {
            return Err(Error::GateClosed);
        }
        // The durable credential service retains PreparedIndeterminate if an
        // OS effect cannot be confirmed. Cancellation is never proof of undo.
        operation.store.store_credential(command, secret).await
    }
    pub async fn remove_credential(
        self: &Arc<Self>,
        command: &crate::credential_commands::CredentialMutation,
    ) -> Result<crate::credential_commands::CredentialReceipt, Error> {
        let operation = self.begin_connection_operation().await?;
        if !operation.permit.is_current() {
            return Err(Error::GateClosed);
        }
        operation.store.remove_credential(command).await
    }
    pub(super) async fn begin_connection_operation(
        self: &Arc<Self>,
    ) -> Result<ConnectionOperation, Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.boundary(&mut state).await?;
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        if state.active.is_some()
            || state.scheduler.run_intent()
            || !matches!(
                state.scheduler.lifecycle(),
                Lifecycle::Stopped | Lifecycle::Paused
            )
        {
            return Err(Error::Conflict);
        }
        let lease = self.operations.begin()?;
        Ok(ConnectionOperation {
            _lease: lease,
            store: SqliteStore {
                pool: state.store.pool.clone(),
            },
            permit: ConnectionOperationPermit {
                driver: self.clone(),
                epoch: power.epoch,
                signal: self.operations.signal.permit(),
            },
        })
    }
    pub fn cancel_connection_operation(&self) {
        self.operations.cancel();
    }
    /// Native-only capability entry point. No IPC currently exposes HTTP.
    /// The quoted new execution has already been explicitly approved/reserved.
    pub async fn execute_connection_recovery(
        self: &Arc<Self>,
        approved: ApprovedRecovery,
    ) -> Result<String, GatewayFailure> {
        self.execute_connection_recovery_with_review(
            approved,
            super::connection_tests::ReviewNetwork::default(),
        )
        .await
    }
    pub(super) async fn execute_connection_recovery_with_review(
        self: &Arc<Self>,
        approved: ApprovedRecovery,
        network: super::connection_tests::ReviewNetwork,
    ) -> Result<String, GatewayFailure> {
        let result = self
            .execute_connection_recovery_inner(approved, network)
            .await;
        if matches!(
            result,
            Err(GatewayFailure::Admission(
                Error::Storage | Error::InvariantViolation
            )) | Err(GatewayFailure::Transport(
                crate::transport::TransportFailure::ProgressPersistence
            ))
        ) {
            self.fail_closed().await;
        }
        result
    }
    async fn execute_connection_recovery_inner(
        self: &Arc<Self>,
        approved: ApprovedRecovery,
        network: super::connection_tests::ReviewNetwork,
    ) -> Result<String, GatewayFailure> {
        let operation = match self.begin_connection_operation().await {
            Ok(operation) => operation,
            Err(error) => {
                let store = {
                    let state = self.state.lock().await;
                    SqliteStore {
                        pool: state.store.pool.clone(),
                    }
                };
                store
                    .cancel_bound_before_claim(&approved.into_prepared())
                    .await?;
                return Err(error.into());
            }
        };
        if !operation.permit.is_current() || !network.is_current() {
            operation
                .store
                .cancel_bound_before_claim(&approved.into_prepared())
                .await?;
            return Err(GatewayFailure::Invalidated);
        }
        #[cfg(not(windows))]
        {
            operation
                .store
                .cancel_bound_before_claim(&approved.into_prepared())
                .await?;
            Err(Error::GateClosed.into())
        }
        #[cfg(windows)]
        {
            use crate::{
                dispatch_permit::CombinedPermit,
                network_observation::{NativeNetworkSource, OsAddressResolver},
                transport::TransportLimits,
            };
            use std::time::Duration;
            let watch = match crate::network_watch::NetworkWatch::start() {
                Ok(watch) => watch,
                Err(_) => {
                    operation
                        .store
                        .cancel_bound_before_claim(&approved.into_prepared())
                        .await?;
                    return Err(Error::GateClosed.into());
                }
            };
            let permit = CombinedPermit::new(
                CombinedPermit::new(operation.permit, watch.permit()),
                network,
            );
            let clock = || {
                self.clock
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)
            };
            let gateway = NativeGateway::new(
                &operation.store,
                &OsAddressResolver,
                &NativeNetworkSource,
                &clock,
                TransportLimits {
                    connect: Duration::from_secs(10),
                    body_idle: Duration::from_secs(60),
                    total: Duration::from_secs(180),
                    max_body: 2 * 1024 * 1024,
                },
            );
            let (_keepalive, cancel) = watch::channel(false);
            gateway.execute_recovery(approved, &permit, cancel).await
        }
    }
}
