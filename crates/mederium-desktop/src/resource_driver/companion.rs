use super::*;
use crate::{
    dispatch_permit::CombinedPermit,
    network_observation::{NativeNetworkSource, OsAddressResolver},
    observation_companion::{
        generation::{CompanionFailure, CompanionGuidance, Prepared},
        Entry, Request, Review, Target,
    },
    resource_gateway::ResourceGateway,
};

#[derive(Default)]
pub(super) struct CompanionWork {
    review: Option<Prepared>,
    active: Option<String>,
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) async fn review_companion(
        &self,
        target: Target,
        request: Request,
        profile: &str,
        enabled: bool,
    ) -> Result<Review, CompanionFailure> {
        let mut work = self.companion_work.lock().await;
        if !enabled
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
        {
            return Err(Error::SendingDisabled.into());
        }
        if work.active.is_some() {
            return Err(CompanionFailure::with_guidance(
                Error::Conflict,
                CompanionGuidance::Busy,
            ));
        }
        {
            let _order = self.observation_order();
            if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
                return Err(Error::GateClosed.into());
            }
            self.companion_signal.activate();
            self.companion_flight.activate();
        }
        work.review = None;
        let review = self
            .store
            .prepare_companion(
                target,
                request,
                profile,
                uuid::Uuid::new_v4(),
                self.reading()?.utc_ms,
                self.companion_signal.permit(),
            )
            .await?;
        let view = review.review.clone();
        work.review = Some(review);
        Ok(view)
    }

    pub async fn run_companion(&self, review: &str, enabled: bool) -> Result<Entry, Error> {
        self.run_companion_with_guidance(review, enabled)
            .await
            .map_err(|failure| failure.code)
    }

    pub(crate) async fn run_companion_with_guidance(
        &self,
        review: &str,
        enabled: bool,
    ) -> Result<Entry, CompanionFailure> {
        if !enabled
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
        {
            return Err(Error::SendingDisabled.into());
        }
        if let Some(result) = self.store.companion_receipt(review).await? {
            return Ok(result);
        }
        let _lease = self.lease()?;
        if self
            .companion_work
            .lock()
            .await
            .review
            .as_ref()
            .is_none_or(|draft| draft.review.id != review)
        {
            return Err(Error::GateClosed.into());
        }
        let session = ResourceNetworkSession::native()?;
        let now = || self.reading();
        let gateway = ResourceGateway::new_product(
            &self.store,
            &OsAddressResolver,
            &NativeNetworkSource,
            &now,
            native::limits(),
        );
        self.run_companion_leased(review, session, &gateway).await
    }

    /// One-action send for a pre-approved companion: prepares the frozen
    /// review and runs it without a separate per-send confirmation. The frozen
    /// review is still bound to the exact target, model, period and expiry as
    /// the explicit path, and sends are refused while the approval is not
    /// active on the current profile/model/connection revisions.
    pub(crate) async fn send_companion(
        &self,
        target: Target,
        request: Request,
        profile: &str,
        enabled: bool,
    ) -> Result<Entry, CompanionFailure> {
        if !self.store.companion_approval_active().await? {
            return Err(Error::ApprovalRequired.into());
        }
        let review = self
            .review_companion(target, request, profile, enabled)
            .await?;
        self.run_companion_with_guidance(&review.id, enabled).await
    }

    pub async fn approve_companion(
        &self,
        expected_profile_revision: i64,
        model_profile_id: &str,
        enabled: bool,
    ) -> Result<crate::observation_companion::ApprovalView, Error> {
        if !enabled
            || self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
        {
            return Err(Error::SendingDisabled);
        }
        self.store
            .approve_companion(
                expected_profile_revision,
                model_profile_id,
                self.reading()?.utc_ms,
            )
            .await
    }

    pub async fn revoke_companion_approval(&self) -> Result<(), Error> {
        self.store.revoke_companion_approval().await
    }

    #[cfg(test)]
    pub(crate) async fn run_companion_fixture<R, N, Now>(
        &self,
        review: &str,
        network: SignalPermit,
        gateway: &ResourceGateway<'_, R, N, Now>,
    ) -> Result<Entry, Error>
    where
        R: crate::network_observation::AddressResolver,
        N: crate::network_observation::NetworkSource,
        Now: Fn() -> Result<ClockReading, Error>,
    {
        let _lease = self.lease()?;
        self.run_companion_leased(review, ResourceNetworkSession::fixture(network), gateway)
            .await
            .map_err(|failure| failure.code)
    }

    async fn run_companion_leased<R, N, Now>(
        &self,
        review: &str,
        session: ResourceNetworkSession,
        gateway: &ResourceGateway<'_, R, N, Now>,
    ) -> Result<Entry, CompanionFailure>
    where
        R: crate::network_observation::AddressResolver,
        N: crate::network_observation::NetworkSource,
        Now: Fn() -> Result<ClockReading, Error>,
    {
        let (draft, mut clock) = {
            let mut work = self.companion_work.lock().await;
            if work
                .review
                .as_ref()
                .is_none_or(|draft| draft.review.id != review)
            {
                return Err(Error::GateClosed.into());
            }
            let mut state = self.state.lock().await;
            let clock = state.clock.take().ok_or(Error::Conflict)?;
            let draft = work.review.take().ok_or(Error::GateClosed)?;
            work.active = Some(review.into());
            (draft, clock)
        };
        let flight = CombinedPermit::new(self.companion_flight.permit(), session.permit.clone());
        let (_keep_sender, receive) = watch::channel(false);
        let result = gateway
            .execute_companion(
                &draft,
                &flight,
                &self.observation_order,
                &mut clock,
                receive,
            )
            .await
            .map_err(Into::into);
        self.state.lock().await.clock = Some(clock);
        self.companion_work.lock().await.active = None;
        self.wake.notify_one();
        result
    }

    pub async fn cancel_companion(&self, review: &str) -> Result<(), Error> {
        let mut work = self.companion_work.lock().await;
        if work
            .review
            .as_ref()
            .is_some_and(|draft| draft.review.id == review)
        {
            work.review = None;
        } else if work.active.as_deref() != Some(review) {
            return Ok(());
        }
        {
            let _order = self.observation_order();
            self.companion_signal.close();
        }
        sqlx::query("INSERT OR IGNORE INTO companion_cancelled VALUES(?)")
            .bind(review)
            .execute(&self.store.resources().pool)
            .await
            .map_err(storage)?;
        Ok(())
    }

    pub async fn set_companion_period(
        &self,
        world: &str,
        expected: Option<&str>,
        tokens: i64,
    ) -> Result<crate::observation_companion::BudgetView, Error> {
        self.store
            .new_companion_period(
                world,
                expected,
                tokens,
                uuid::Uuid::new_v4(),
                self.reading()?.utc_ms,
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{SystemClock, SystemRandom};

    #[tokio::test]
    async fn companion_rejects_the_busy_shared_lease_before_opening_a_network_session() {
        let store = Arc::new(Generation2Store::memory().await.unwrap());
        let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
        let _world_lease = driver.lease().unwrap();
        let result = driver
            .run_companion(&uuid::Uuid::new_v4().to_string(), true)
            .await;
        assert_eq!(result.err(), Some(Error::Conflict));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0,
        );
    }

    #[tokio::test]
    async fn one_action_send_requires_an_active_standing_approval() {
        let store = Arc::new(Generation2Store::memory().await.unwrap());
        let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
        let result = driver
            .send_companion(
                Target {
                    world_id: uuid::Uuid::new_v4().to_string(),
                    place_id: None,
                },
                Request::Diary {
                    from: None,
                    through: None,
                },
                &uuid::Uuid::new_v4().to_string(),
                true,
            )
            .await;
        assert_eq!(
            result.err().map(|failure| failure.code),
            Some(Error::ApprovalRequired)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0,
        );
    }
}
