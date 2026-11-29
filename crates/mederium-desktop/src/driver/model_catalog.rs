//! One explicit, bounded GET; no inference, prices, histories or retry.
use super::*;
use crate::{
    credential_commands::DispatchCredentialRef,
    model_catalog::DiscoveredModel,
    network_observation::{observe_route, AddressResolver, NetworkSource},
    route_policy::AuthMode,
    transport::{ModelEndpoint, PinnedTransport, TransportLimits},
};
use std::time::Duration;
impl Driver {
    pub async fn list_connection_models(
        self: &Arc<Self>,
        id: &str,
        revision: i64,
    ) -> Result<Vec<DiscoveredModel>, Error> {
        #[cfg(windows)]
        {
            let watch =
                crate::network_watch::NetworkWatch::start().map_err(|_| Error::GateClosed)?;
            self.list_connection_models_with(
                id,
                revision,
                &crate::network_observation::OsAddressResolver,
                &crate::network_observation::NativeNetworkSource,
                watch.permit(),
            )
            .await
        }
        #[cfg(not(windows))]
        {
            let _ = (id, revision);
            Err(Error::GateClosed)
        }
    }
    pub(super) async fn list_connection_models_with<
        R: AddressResolver,
        N: NetworkSource,
        P: DispatchPermit,
    >(
        self: &Arc<Self>,
        id: &str,
        revision: i64,
        resolver: &R,
        network: &N,
        network_permit: P,
    ) -> Result<Vec<DiscoveredModel>, Error> {
        mederium_domain::configuration::ConnectionId::parse(id)?;
        let operation = self.begin_connection_operation().await?;
        let connection = operation
            .store
            .catalog()
            .await?
            .connections
            .into_iter()
            .find(|c| c.id == id && c.revision == revision)
            .ok_or(Error::Conflict)?;
        let mut tx = operation.store.pool.begin().await.map_err(storage)?;
        let saved = SqliteStore::approved_route_in(&mut tx, id, revision).await?;
        let consent: i64 = sqlx::query_scalar(
            "SELECT max(revision) FROM connection_route_approvals WHERE connection_id=?",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        let permit = crate::dispatch_permit::CombinedPermit::new(operation.permit, network_permit);
        let route = crate::dispatch_permit::guard(
            &permit,
            observe_route(
                resolver,
                network,
                &connection.url,
                saved.interface(),
                Duration::from_secs(10),
            ),
        )
        .await
        .map_err(|_| Error::GateClosed)?
        .map_err(|_| Error::GateClosed)?;
        let approval = operation
            .store
            .connection_route_approval(id, revision, consent, &route)
            .await?;
        let limits = TransportLimits {
            connect: Duration::from_secs(10),
            body_idle: Duration::from_secs(5),
            total: Duration::from_secs(20),
            max_body: 2 * 1024 * 1024,
        };
        let transport = match connection.auth_mode.as_str() {
            "none" => PinnedTransport::new_at_endpoint(
                &approval,
                &route,
                AuthMode::None,
                consent,
                limits,
                ModelEndpoint::Models,
            ),
            "bearer" => {
                let credential = operation.store.credential_state(id).await?;
                PinnedTransport::authenticated_at_endpoint(
                    &operation.store,
                    &approval,
                    &route,
                    &DispatchCredentialRef {
                        connection_id: id.into(),
                        connection_revision: revision,
                        credential_revision: credential.revision,
                        consent_revision: consent,
                    },
                    limits,
                    ModelEndpoint::Models,
                )
                .await
            }
            _ => return Err(Error::GateClosed),
        }
        .map_err(|_| Error::GateClosed)?;
        let (_keepalive, mut cancel) = watch::channel(false);
        let models = transport
            .get_models(&mut cancel, &permit)
            .await
            .map_err(|_| Error::GateClosed)?
            .into_models()?;
        if !permit.is_current() {
            return Err(Error::GateClosed);
        }
        Ok(models)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network_observation::{ObservationFailure, ObservedNetwork};
    use std::net::SocketAddr;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    struct FixtureClock;
    impl mederium_engine::Clock for FixtureClock {
        fn monotonic_millis(&self) -> u64 {
            0
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(0)
        }
    }
    struct UnusedRandom;
    impl mederium_engine::RandomSource for UnusedRandom {
        fn next_u64(&mut self) -> Result<u64, Error> {
            panic!("model metadata must not draw simulation randomness")
        }
    }
    struct Resolver(SocketAddr);
    impl AddressResolver for Resolver {
        async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
            Ok(vec![self.0])
        }
    }
    struct Network(&'static str);
    impl NetworkSource for Network {
        async fn epoch(&self) -> Result<String, ObservationFailure> {
            Ok(self.0.into())
        }
        async fn observe(
            &self,
            _: &[SocketAddr],
            _: Option<u32>,
        ) -> Result<ObservedNetwork, ObservationFailure> {
            Ok(ObservedNetwork {
                identity: self.0.into(),
                epoch: self.0.into(),
                interface: Some(1),
                prefixes: vec![],
            })
        }
    }
    struct Current;
    impl DispatchPermit for Current {
        fn is_current(&self) -> bool {
            true
        }
        fn register_waker(&self, _: &std::task::Waker) {}
    }
    #[tokio::test]
    async fn metadata_requires_current_consent_and_releases_its_operation_without_inference() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let store = SqliteStore::memory().await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(crate::catalog::ConnectionDto {
                id: id.clone(),
                name: "fixture".into(),
                url: format!("http://fixture.invalid:{}/v1", address.port()),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let driver = Arc::new(
            Driver::new(store, Box::new(FixtureClock), Box::new(UnusedRandom))
                .await
                .unwrap(),
        );
        let resolver = Resolver(address);
        let network = Network("fixture-network");
        assert!(driver
            .list_connection_models_with(&id, 1, &resolver, &network, Current)
            .await
            .is_err());
        assert!(!driver.operations.is_busy());
        assert!(driver
            .list_connection_models_with(&id, 2, &resolver, &network, Current)
            .await
            .is_err());
        let review = driver
            .review_connection_route_with(&id, 1, None, &resolver, &network)
            .await
            .unwrap();
        driver
            .approve_connection_route_with(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                crate::route_policy::PlaintextConsent::BodyOnly,
                &resolver,
                &network,
            )
            .await
            .unwrap();
        assert!(driver
            .list_connection_models_with(&id, 1, &resolver, &Network("changed"), Current)
            .await
            .is_err());
        assert!(!driver.operations.is_busy());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut block = [0; 1024];
            while !request.windows(4).any(|p| p == b"\r\n\r\n") {
                let n = socket.read(&mut block).await.unwrap();
                assert!(n > 0);
                request.extend_from_slice(&block[..n]);
            }
            let request = String::from_utf8(request).unwrap();
            assert!(request.starts_with("GET /v1/models HTTP/1.1\r\n"));
            assert!(!request.to_lowercase().contains("authorization:"));
            let body = r#"{"data":[{"id":"local-model","max_model_len":8192}]}"#;
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let models = driver
            .list_connection_models_with(&id, 1, &resolver, &network, Current)
            .await
            .unwrap();
        assert_eq!(models[0].id, "local-model");
        server.await.unwrap();
        assert!(!driver.operations.is_busy());
        let snapshot = driver.snapshot().await.unwrap();
        assert!(!snapshot.run_intent);
        assert_eq!(snapshot.turn_number, 0);
        assert!(snapshot.accounting_executions.is_empty());
    }
}
