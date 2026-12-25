//! Wait on changes or the bounded clock heartbeat, never a fast idle DB poll.
use super::*;
use std::time::Duration;
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub async fn query_usage(
        &self,
        query: &crate::resource_ledger::usage_report::UsageQuery,
    ) -> Result<crate::resource_ledger::usage_report::UsageReport, Error> {
        self.store.resources().usage_report(query).await
    }
    pub async fn world_usage_chart(
        &self,
        query: &crate::resource_ledger::world_usage_chart::WorldUsageChartQuery,
    ) -> Result<crate::resource_ledger::world_usage_chart::WorldUsageChart, Error> {
        self.store
            .resources()
            .world_usage_chart(&query.world_id, &query.period_id)
            .await
    }

    pub async fn export_usage(
        &self,
        query: &crate::resource_ledger::usage_report::UsageQuery,
    ) -> Result<Vec<u8>, Error> {
        self.store.resources().usage_csv(query).await
    }
    /// Acknowledgement changes only the free notification receipt, even while busy.
    pub async fn dismiss_budget_alert(
        &self,
        world: &str,
        period: &str,
        revision: i64,
    ) -> Result<(), Error> {
        self.store
            .resources()
            .dismiss_budget_alert(world, period, revision)
            .await
    }
    pub fn request_shutdown(&self) -> bool {
        let _order = self.observation_order();
        if self.closing.swap(true, Ordering::AcqRel) {
            return false;
        }
        self.suspended.store(true, Ordering::Release);
        self.companion_signal.close();
        self.companion_flight.close();
        self.invalidate_operation_epoch();
        self.wake.notify_one();
        true
    }
    pub async fn wait_idle(&self) {
        loop {
            let idle = self.idle.notified();
            tokio::pin!(idle);
            idle.as_mut().enable();
            if !self.busy.load(Ordering::Acquire) {
                return;
            }
            idle.await;
        }
    }
    pub async fn run_background(self: Arc<Self>, enabled: impl Fn() -> bool + Send + Sync) {
        self.run_background_using(
            &native::NativeCycle {
                store: &self.store,
                time: &self.time,
            },
            enabled,
        )
        .await;
    }
    pub(crate) async fn run_background_using<B: ResourceCycleBackend>(
        &self,
        backend: &B,
        enabled: impl Fn() -> bool + Send + Sync,
    ) {
        while !self.closing.load(Ordering::Acquire) {
            let wake = self.wake.notified();
            tokio::pin!(wake);
            wake.as_mut().enable();
            if !enabled() && self.status().await.run_intent {
                // Losing the native owner gate removes intent. Regaining it
                // requires a new explicit Start, never an automatic resume.
                let _ = self.stop_or_pause(ResourceControl::Pause, true).await;
            }
            if matches!(self.tick(backend).await, Err(Error::Conflict)) {
                self.wait_idle().await;
                continue;
            }
            if self.closing.load(Ordering::Acquire) {
                break;
            }
            // Notification bookkeeping must never fail or pause a paid cycle.
            // It reads no clock and retries only a missing free receipt.
            let _ = self.store.resources().refresh_budget_alerts().await;
            let delay = {
                let state = self.state.lock().await;
                if state.run.may_dispatch() && !state.run.active() {
                    state
                        .run
                        .next_due()
                        .saturating_sub(state.run.last_observed_millis())
                        .min(15_000)
                } else {
                    15_000
                }
            };
            let _ = crate::profile::measure(crate::profile::Operation::TurnWait, crate::profile::Ids::default(), async {
                tokio::select! { _ = wake => {}, _ = tokio::time::sleep(Duration::from_millis(delay)) => {} }
                Ok::<_, Error>(())
            }).await;
        }
    }
}
