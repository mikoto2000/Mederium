use super::*;
use crate::{
    network_observation::{AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork},
    route_policy::PlaintextConsent,
};
use std::net::SocketAddr;
struct Resolver(AtomicU64);
impl AddressResolver for Resolver {
    async fn resolve(&self, _: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        self.0.fetch_add(1, Ordering::AcqRel);
        Ok(vec![SocketAddr::from(([8, 8, 8, 8], port))])
    }
}
struct Unresolved;
impl AddressResolver for Unresolved {
    async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        Err(ObservationFailure::Resolution)
    }
}
struct ChangedAddress;
impl AddressResolver for ChangedAddress {
    async fn resolve(&self, _: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        Ok(vec![SocketAddr::from(([8, 8, 4, 4], port))])
    }
}
struct Network;
impl NetworkSource for Network {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        Ok("fixture-epoch".into())
    }
    async fn observe(
        &self,
        _: &[SocketAddr],
        _: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        Ok(ObservedNetwork {
            identity: "offline-network".into(),
            epoch: "fixture-epoch".into(),
            interface: Some(1),
            prefixes: vec![],
        })
    }
}
#[tokio::test]
async fn route_approval_loses_its_handle_on_power_change_and_replays_only_a_receipt_after_restart()
{
    let (store, _) = crate::resource_binding::tests::fixture().await;
    let store = Arc::new(store);
    let connection = store.catalog().await.unwrap().connections.remove(0);
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let resolver = Resolver(AtomicU64::new(0));
    assert!(driver
        .review_connection_route_with(&connection.id, 1, None, false, &resolver, &Network)
        .await
        .is_err());
    assert_eq!(resolver.0.load(Ordering::Acquire), 0);
    assert_eq!(
        driver
            .review_connection_route_with(&connection.id, 1, None, true, &Unresolved, &Network)
            .await
            .err(),
        Some(Error::ConnectionAddressUnresolved)
    );
    let old = driver
        .review_connection_route_with(&connection.id, 1, None, true, &resolver, &Network)
        .await
        .unwrap();
    driver.notify_power(true);
    driver.notify_power(false);
    assert!(driver
        .approve_connection_route_with(
            &uuid::Uuid::new_v4().to_string(),
            &old.review_id,
            PlaintextConsent::Denied,
            true,
            &resolver,
            &Network
        )
        .await
        .is_err());
    assert_eq!(
        resolver.0.load(Ordering::Acquire),
        1,
        "power invalidation happens before DNS"
    );
    let review = driver
        .review_connection_route_with(&connection.id, 1, None, true, &resolver, &Network)
        .await
        .unwrap();
    let command = uuid::Uuid::new_v4().to_string();
    assert_eq!(
        driver
            .approve_connection_route_with(
                &command,
                &review.review_id,
                PlaintextConsent::Denied,
                true,
                &ChangedAddress,
                &Network,
            )
            .await
            .err(),
        Some(Error::ConnectionRouteChanged)
    );
    let receipt = driver
        .approve_connection_route_with(
            &command,
            &review.review_id,
            PlaintextConsent::Denied,
            true,
            &resolver,
            &Network,
        )
        .await
        .unwrap();
    assert!(!receipt.replayed);
    assert_eq!(receipt.revision, 1);
    assert_eq!(resolver.0.load(Ordering::Acquire), 3);
    assert!(!driver.status().await.run_intent);
    drop(driver);
    let recovered = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let replay = recovered
        .approve_connection_route_with(
            &command,
            &review.review_id,
            PlaintextConsent::Denied,
            true,
            &resolver,
            &Network,
        )
        .await
        .unwrap();
    assert!(replay.replayed);
    assert_eq!(resolver.0.load(Ordering::Acquire), 3);
    assert!(!recovered.status().await.run_intent);
    drop(recovered);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn stopped_operation_epoch_cannot_be_reactivated_by_a_new_signal() {
    let driver = fixture().await;
    let lease = driver.lease().unwrap();
    driver.flight.activate();
    assert!(lease.permit(driver.flight.permit()).is_current());
    driver.control(ResourceControl::Stop, true).await.unwrap();
    driver.flight.activate();
    assert!(!lease.permit(driver.flight.permit()).is_current());
    assert!(!driver.status().await.run_intent);
}

#[tokio::test]
async fn route_observation_holds_only_the_lease_and_power_cancels_its_future() {
    struct BlockingResolver {
        entered: Arc<tokio::sync::Notify>,
        dropped: Arc<AtomicBool>,
    }
    struct Dropped(Arc<AtomicBool>);
    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    impl AddressResolver for BlockingResolver {
        async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
            let _dropped = Dropped(self.dropped.clone());
            self.entered.notify_one();
            std::future::pending().await
        }
    }
    let (store, _) = crate::resource_binding::tests::fixture().await;
    let driver = ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let connection = driver.store.catalog().await.unwrap().connections.remove(0);
    let entered = Arc::new(tokio::sync::Notify::new());
    let dropped = Arc::new(AtomicBool::new(false));
    let work = {
        let driver = driver.clone();
        let resolver = BlockingResolver {
            entered: entered.clone(),
            dropped: dropped.clone(),
        };
        tokio::spawn(async move {
            driver
                .review_connection_route_with(&connection.id, 1, None, true, &resolver, &Network)
                .await
        })
    };
    entered.notified().await;
    let status = tokio::time::timeout(std::time::Duration::from_secs(1), driver.status())
        .await
        .unwrap();
    assert!(
        status.busy,
        "DNS owns the same lease without retaining the app mutex"
    );
    assert_eq!(
        driver
            .review_connection_probe("unused", 1000, true)
            .await
            .err(),
        Some(Error::Conflict)
    );
    driver.notify_power(true);
    let result = tokio::time::timeout(std::time::Duration::from_secs(1), work)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.err(), Some(Error::GateClosed));
    assert!(dropped.load(Ordering::Acquire));
    assert!(!driver.status().await.busy);
}
