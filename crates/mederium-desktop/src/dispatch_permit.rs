//! One-shot dispatch fence, invalidated synchronously by native lifecycle events.
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    task::{Poll, Waker},
};

pub trait DispatchPermit: Send + Sync {
    fn observation_scope(&self) -> Option<&mederium_domain::configuration::ObservationScope> {
        None
    }

    fn is_current(&self) -> bool;
    fn register_waker(&self, waker: &Waker);
    fn clear_waker(&self) {}

    fn set_observation_retry_wait(&self, _wait: Option<(u8, tokio::time::Instant)>) {}

    fn observation_start_order(&self) -> Option<&Mutex<()>> {
        None
    }
}
impl<P: DispatchPermit> DispatchPermit for &P {
    fn observation_scope(&self) -> Option<&mederium_domain::configuration::ObservationScope> {
        (**self).observation_scope()
    }
    fn is_current(&self) -> bool {
        (**self).is_current()
    }
    fn register_waker(&self, waker: &Waker) {
        (**self).register_waker(waker);
    }
    fn clear_waker(&self) {
        (**self).clear_waker();
    }
    fn set_observation_retry_wait(&self, wait: Option<(u8, tokio::time::Instant)>) {
        (**self).set_observation_retry_wait(wait);
    }
    fn observation_start_order(&self) -> Option<&Mutex<()>> {
        (**self).observation_start_order()
    }
}
/// Both immutable generations must remain valid. Each source can wake a pending
/// HTTP future independently; registration cleanup covers both sources.
pub struct CombinedPermit<A, B> {
    first: A,
    second: B,
}
impl<A: DispatchPermit, B: DispatchPermit> CombinedPermit<A, B> {
    pub fn new(first: A, second: B) -> Self {
        Self { first, second }
    }
}
impl<A: DispatchPermit, B: DispatchPermit> DispatchPermit for CombinedPermit<A, B> {
    fn is_current(&self) -> bool {
        self.first.is_current() && self.second.is_current()
    }
    fn register_waker(&self, waker: &Waker) {
        self.first.register_waker(waker);
        self.second.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.first.clear_waker();
        self.second.clear_waker();
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalidated;
#[derive(Clone)]
pub struct SignalPermit {
    source: Arc<PermitSignal>,
    epoch: u64,
}
pub(crate) struct PermitSignal {
    active: AtomicBool,
    epoch: AtomicU64,
    // The current product actor owns only one in-flight dispatch per world.
    waker: Mutex<Option<Waker>>,
}
impl PermitSignal {
    pub(crate) fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            epoch: AtomicU64::new(0),
            waker: Mutex::new(None),
        }
    }
    pub(crate) fn activate(&self) {
        self.invalidate();
        self.active.store(true, Ordering::Release);
    }
    pub(crate) fn invalidate(&self) {
        let _ = self
            .epoch
            .try_update(Ordering::AcqRel, Ordering::Acquire, |epoch| {
                Some(epoch.saturating_add(1))
            });
        self.wake();
    }
    pub(crate) fn close(&self) {
        self.active.store(false, Ordering::Release);
        self.wake();
    }
    fn wake(&self) {
        let waker = self
            .waker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
    #[cfg(any(
        test,
        all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
    ))]
    pub(crate) fn generation(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    pub(crate) fn permit(self: &Arc<Self>) -> SignalPermit {
        SignalPermit {
            source: self.clone(),
            epoch: self.epoch.load(Ordering::Acquire),
        }
    }
}
impl DispatchPermit for SignalPermit {
    fn is_current(&self) -> bool {
        self.epoch != u64::MAX
            && self.source.active.load(Ordering::Acquire)
            && self.source.epoch.load(Ordering::Acquire) == self.epoch
    }
    fn register_waker(&self, waker: &Waker) {
        let mut current = self
            .source
            .waker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // An invalidation may already have completed its wake/cleanup before
        // this old guard registers. Never retain a task from a stale epoch.
        // Holding this lock makes a concurrent invalidation clean up any
        // registration that wins the race immediately before it.
        if !self.is_current() {
            return;
        }
        if current
            .as_ref()
            .is_none_or(|current| !current.will_wake(waker))
        {
            *current = Some(waker.clone());
        }
    }
    fn clear_waker(&self) {
        let mut current = self
            .source
            .waker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.source.epoch.load(Ordering::Acquire) == self.epoch {
            current.take();
        }
    }
}
struct Registration<'a, P: DispatchPermit>(&'a P);
impl<P: DispatchPermit> Drop for Registration<'_, P> {
    fn drop(&mut self) {
        self.0.clear_waker();
    }
}
pub async fn guard<P: DispatchPermit, F: Future>(
    permit: &P,
    future: F,
) -> Result<F::Output, Invalidated> {
    let _registration = Registration(permit);
    let mut future = std::pin::pin!(future);
    std::future::poll_fn(|context| {
        // Register first, then check: an invalidation between these operations
        // cannot be lost even when the underlying socket future never wakes.
        permit.register_waker(context.waker());
        if !permit.is_current() {
            Poll::Ready(Err(Invalidated))
        } else {
            future.as_mut().poll(context).map(Ok)
        }
    })
    .await
}

pub(crate) struct StartedFlight<'a, A, F> {
    admission: &'a A,
    flight: &'a F,
    started: AtomicBool,
}
impl<A: DispatchPermit, F: DispatchPermit> DispatchPermit for StartedFlight<'_, A, F> {
    fn is_current(&self) -> bool {
        if !self.flight.is_current() {
            return false;
        }
        if !self.started.load(Ordering::Acquire) {
            if !self.admission.is_current() {
                return false;
            }
            self.started.store(true, Ordering::Release);
        }
        true
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.flight.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.flight.clear_waker();
    }
}
impl<'a, A, F> StartedFlight<'a, A, F> {
    pub(crate) fn new(admission: &'a A, flight: &'a F) -> Self {
        Self {
            admission,
            flight,
            started: AtomicBool::new(false),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn either_composed_source_invalidates_and_wakes_dispatch() {
        for change_first in [true, false] {
            let first = Arc::new(PermitSignal::new());
            let second = Arc::new(PermitSignal::new());
            first.activate();
            second.activate();
            let permit = CombinedPermit::new(first.permit(), second.permit());
            let changed = if change_first {
                first.clone()
            } else {
                second.clone()
            };
            let task = tokio::spawn(async move {
                tokio::task::yield_now().await;
                changed.invalidate();
            });
            assert_eq!(
                tokio::time::timeout(
                    std::time::Duration::from_secs(1),
                    guard(&permit, std::future::pending::<()>())
                )
                .await,
                Ok(Err(Invalidated))
            );
            task.await.unwrap();
            first.activate();
            second.activate();
            assert!(!permit.is_current());
            assert!(first.waker.lock().unwrap().is_none());
            assert!(second.waker.lock().unwrap().is_none());
        }
    }
    use std::sync::atomic::{AtomicBool, Ordering};
    #[test]
    fn prior_permits_stay_invalid_after_changes_close_and_new_tokens() {
        let source = Arc::new(PermitSignal::new());
        source.activate();
        let old = source.permit();
        assert!(old.is_current());
        source.invalidate();
        assert!(!old.is_current());
        let fresh = source.permit();
        assert!(fresh.is_current());
        source.close();
        assert!(!fresh.is_current());
        source.activate();
        assert!(!fresh.is_current());
        assert!(source.permit().is_current());
    }
    #[tokio::test]
    async fn invalid_permit_never_polls_the_dispatch_future() {
        let source = Arc::new(PermitSignal::new());
        source.activate();
        let permit = source.permit();
        source.invalidate();
        let polled = AtomicBool::new(false);
        let result = guard(&permit, async { polled.store(true, Ordering::SeqCst) }).await;
        assert_eq!(result, Err(Invalidated));
        assert!(!polled.load(Ordering::SeqCst));
    }
    #[tokio::test]
    async fn invalidation_wakes_an_otherwise_pending_dispatch() {
        let source = Arc::new(PermitSignal::new());
        source.activate();
        let permit = source.permit();
        let update = source.clone();
        let changed = tokio::spawn(async move {
            tokio::task::yield_now().await;
            update.invalidate();
        });
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            guard(&permit, std::future::pending::<()>()),
        )
        .await;
        assert_eq!(result, Ok(Err(Invalidated)));
        changed.await.unwrap();
    }
    #[test]
    fn epoch_saturation_never_revalidates_any_permit() {
        let source = Arc::new(PermitSignal::new());
        source.activate();
        source.epoch.store(u64::MAX - 1, Ordering::Release);
        let permit = source.permit();
        assert!(permit.is_current());
        source.invalidate();
        assert!(!permit.is_current());
        assert!(!source.permit().is_current());
    }

    #[tokio::test]
    async fn completed_or_dropped_dispatches_release_the_registered_waker() {
        let source = Arc::new(PermitSignal::new());
        source.activate();
        let permit = source.permit();
        assert_eq!(guard(&permit, async {}).await, Ok(()));
        assert!(source.waker.lock().unwrap().is_none());
        let _ = tokio::time::timeout(
            std::time::Duration::from_millis(5),
            guard(&permit, std::future::pending::<()>()),
        )
        .await;
        assert!(source.waker.lock().unwrap().is_none());
    }

    #[test]
    fn an_already_stale_guard_does_not_keep_its_calling_task_alive() {
        struct Task(AtomicBool);
        impl std::task::Wake for Task {
            fn wake(self: Arc<Self>) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        let source = Arc::new(PermitSignal::new());
        source.activate();
        let permit = source.permit();
        source.invalidate();
        let task = Arc::new(Task(AtomicBool::new(false)));
        let weak = Arc::downgrade(&task);
        let waker = std::task::Waker::from(task.clone());
        let mut context = std::task::Context::from_waker(&waker);
        let mut dispatch = Box::pin(guard(&permit, std::future::pending::<()>()));
        assert_eq!(
            dispatch.as_mut().poll(&mut context),
            Poll::Ready(Err(Invalidated))
        );
        assert!(!task.0.load(Ordering::Relaxed));
        drop(dispatch);
        drop(waker);
        drop(task);
        assert!(
            weak.upgrade().is_none(),
            "stale registration retained the task"
        );
    }
}
