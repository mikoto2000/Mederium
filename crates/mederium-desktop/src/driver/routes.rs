//! User-selected connection IDs only. DNS observation never holds actor locks.
use super::{Driver, Lifecycle};
use crate::{
    catalog::ConnectionDto,
    network_observation::{observe_route, AddressResolver, NetworkSource},
    route_consents::{RouteConsentReceipt, RouteReviewDto},
    route_policy::PlaintextConsent,
    storage::SqliteStore,
};
use mederium_domain::{configuration::ConnectionId, Error};
use std::time::Duration;

impl Driver {
    async fn route_context(
        &self,
        id: &str,
        revision: i64,
    ) -> Result<(SqliteStore, ConnectionDto, u64), Error> {
        ConnectionId::parse(id)?;
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        if !matches!(
            state.scheduler.lifecycle(),
            Lifecycle::Stopped | Lifecycle::Paused
        ) || self.operations.is_busy()
            || state.scheduler.run_intent()
            || state.active.is_some()
        {
            return Err(Error::Conflict);
        }
        let data: String = sqlx::query_scalar("SELECT data FROM connections WHERE id=?")
            .bind(id)
            .fetch_optional(&state.store.pool)
            .await
            .map_err(|_| Error::Storage)?
            .ok_or(Error::InvalidInput)?;
        let connection: ConnectionDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
        if connection.revision != revision {
            return Err(Error::Conflict);
        }
        Ok((
            SqliteStore {
                pool: state.store.pool.clone(),
            },
            connection,
            power.epoch,
        ))
    }
    pub(super) async fn review_connection_route_with<R: AddressResolver, N: NetworkSource>(
        &self,
        id: &str,
        revision: i64,
        interface: Option<u32>,
        resolver: &R,
        network: &N,
    ) -> Result<RouteReviewDto, Error> {
        let (store, connection, epoch) = self.route_context(id, revision).await?;
        let route = observe_route(
            resolver,
            network,
            &connection.url,
            interface,
            Duration::from_secs(10),
        )
        .await
        .map_err(|_| Error::GateClosed)?;
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        let power = *self.power.borrow();
        if power.epoch != epoch || power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        self.route_consents
            .review(&store, id, revision, &route, self.clock.monotonic_millis())
            .await
    }
    pub(super) async fn approve_connection_route_with<R: AddressResolver, N: NetworkSource>(
        &self,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
        resolver: &R,
        network: &N,
    ) -> Result<RouteConsentReceipt, Error> {
        let store = {
            let state = self.state.lock().await;
            SqliteStore {
                pool: state.store.pool.clone(),
            }
        };
        if let Some(receipt) = store.route_consent_replay(command, review, consent).await? {
            return Ok(receipt);
        }
        let (id, revision, frozen) = self.route_consents.pending_context(review).await?;
        let (store, connection, epoch) = self.route_context(&id, revision).await?;
        let route = observe_route(
            resolver,
            network,
            &connection.url,
            frozen.interface(),
            Duration::from_secs(10),
        )
        .await
        .map_err(|_| Error::GateClosed)?;
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        let power = *self.power.borrow();
        if power.epoch != epoch || power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        self.route_consents
            .approve(
                &store,
                command,
                review,
                consent,
                &route,
                self.clock.monotonic_millis(),
            )
            .await
    }
    pub async fn review_connection_route(
        &self,
        id: &str,
        revision: i64,
        interface: Option<u32>,
    ) -> Result<RouteReviewDto, Error> {
        use crate::network_observation::{NativeNetworkSource, OsAddressResolver};
        self.review_connection_route_with(
            id,
            revision,
            interface,
            &OsAddressResolver,
            &NativeNetworkSource,
        )
        .await
    }
    pub async fn approve_connection_route(
        &self,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
    ) -> Result<RouteConsentReceipt, Error> {
        use crate::network_observation::{NativeNetworkSource, OsAddressResolver};
        self.approve_connection_route_with(
            command,
            review,
            consent,
            &OsAddressResolver,
            &NativeNetworkSource,
        )
        .await
    }
}
