use super::*;
use crate::{
    catalog::ConnectionDto,
    model_catalog::DiscoveredModel,
    network_observation::{AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork},
    resource_driver::operations::model_list::{execute_model_list_with, ModelListRequest},
    route_policy::PlaintextConsent,
};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
struct Resolver(SocketAddr);
impl AddressResolver for Resolver {
    async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        Ok(vec![self.0])
    }
}
struct Network;
impl NetworkSource for Network {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        Ok("fixture".into())
    }
    async fn observe(
        &self,
        _: &[SocketAddr],
        _: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        Ok(ObservedNetwork {
            identity: "fixture".into(),
            epoch: "fixture".into(),
            interface: Some(1),
            prefixes: vec![],
        })
    }
}
struct ModelsWork {
    request: ModelListRequest,
    address: SocketAddr,
}
impl ResourceStoppedBackend for ModelsWork {
    type Output = Vec<DiscoveredModel>;
    async fn execute(
        self,
        store: &Arc<Generation2Store>,
        clock: &mut ResourceClockSession,
        _: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<Self::Output, crate::resource_gateway::ResourceGatewayFailure> {
        execute_model_list_with(
            store,
            self.request,
            &Resolver(self.address),
            &Network,
            clock,
            &flight,
            cancel,
        )
        .await
        .map_err(Into::into)
    }
}
// The GET success contract applies to the normal product. The failure
// contract below runs in both builds and checks DEV's durable Unsent outcome.
#[cfg(not(feature = "experiment-dev"))]
#[tokio::test]
async fn g2_model_metadata_uses_one_get_without_llm_or_automatic_contracts_and_never_resends_an_id()
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    let id = uuid::Uuid::new_v4().to_string();
    store
        .save_connection(ConnectionDto {
            id: id.clone(),
            name: "metadata fixture".into(),
            url: format!("http://fixture.invalid:{}/v1", address.port()),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    assert_eq!(
        driver
            .list_connection_models(&uuid::Uuid::new_v4().to_string(), &id, 1, false)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    let review = driver
        .review_connection_route_with(&id, 1, None, true, &Resolver(address), &Network)
        .await
        .unwrap();
    driver
        .approve_connection_route_with(
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::BodyOnly,
            true,
            &Resolver(address),
            &Network,
        )
        .await
        .unwrap();
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let server = {
        let entered = entered.clone();
        let release = release.clone();
        crate::transport::spawn_socket_fixture(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = vec![];
            while !bytes.windows(4).any(|b| b == b"\r\n\r\n") {
                let mut block = [0; 1024];
                let n = socket.read(&mut block).await.unwrap();
                assert!(n > 0 && bytes.len() + n <= 4096);
                bytes.extend_from_slice(&block[..n]);
            }
            let request = String::from_utf8(bytes).unwrap();
            assert!(request.starts_with("GET /v1/models HTTP/1.1\r\n"));
            assert!(!request.to_lowercase().contains("authorization:"));
            entered.notify_one();
            release.notified().await;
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
        })
    };
    let command = uuid::Uuid::new_v4().to_string();
    let mut work = {
        let driver = driver.clone();
        let command = command.clone();
        let id = id.clone();
        tokio::spawn(async move {
            driver.admission.activate();
            let admission = driver.admission.permit();
            let network = Arc::new(PermitSignal::new());
            network.activate();
            driver
                .run_stopped(
                    ModelsWork {
                        request: ModelListRequest::new(&command, &id, 1).unwrap(),
                        address,
                    },
                    ResourceNetworkSession::fixture(network.permit()),
                    admission,
                    true,
                )
                .await
        })
    };
    tokio::select! {
        entered = tokio::time::timeout(Duration::from_secs(5), entered.notified()) => {
            entered.expect("model-list fixture did not receive the GET");
        }
        result = &mut work => panic!("model discovery returned before the fixture received the GET: {result:?}"),
    }
    assert!(driver.status().await.busy);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_model_list_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        1,
        "no transaction spans GET"
    );
    release.notify_one();
    let models = work.await.unwrap().unwrap();
    server.await.unwrap();
    assert_eq!(models[0].id, "local-model");
    assert_eq!(models[0].context_limit, Some(8192));
    driver.admission.activate();
    let network = Arc::new(PermitSignal::new());
    network.activate();
    let replay = driver
        .run_stopped(
            ModelsWork {
                request: ModelListRequest::new(&command, &id, 1).unwrap(),
                address,
            },
            ResourceNetworkSession::fixture(network.permit()),
            driver.admission.permit(),
            true,
        )
        .await;
    assert_eq!(
        replay.err(),
        Some(crate::resource_gateway::ResourceGatewayFailure::Admission(
            Error::AlreadySent
        ))
    );
    for query in [
        "SELECT count(*) FROM resource_executions",
        "SELECT count(*) FROM resource_metadata_counts",
        "SELECT count(*) FROM resource_token_model_versions",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    let outcome:(String,Option<i64>,Option<i64>)=sqlx::query_as("SELECT status,http_status,model_count FROM resource_model_list_outcomes WHERE request_id=?").bind(&command).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(outcome, ("Completed".into(), Some(200), Some(1)));
    assert!(!driver.status().await.run_intent);
    assert!(!driver.status().await.busy);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn model_discovery_failure_preserves_one_claim_and_never_becomes_a_free_resend() {
    use crate::resource_gateway::ResourceGatewayFailure::Admission;

    for case in 0..4 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let store = Arc::new(Generation2Store::memory().await.unwrap());
        let id = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(ConnectionDto {
                id: id.clone(),
                name: "frozen metadata name".into(),
                url: format!("http://fixture.invalid:{}/v1", address.port()),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        let network = Arc::new(PermitSignal::new());
        network.activate();
        driver.admission.activate();
        let missing = driver
            .run_stopped(
                ModelsWork {
                    request: ModelListRequest::new(&uuid::Uuid::new_v4().to_string(), &id, 1)
                        .unwrap(),
                    address,
                },
                ResourceNetworkSession::fixture(network.permit()),
                driver.admission.permit(),
                true,
            )
            .await;
        assert_eq!(missing.err(), Some(Admission(Error::RouteApprovalRequired)));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_model_list_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let review = driver
            .review_connection_route_with(&id, 1, None, true, &Resolver(address), &Network)
            .await
            .unwrap();
        driver
            .approve_connection_route_with(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                true,
                &Resolver(address),
                &Network,
            )
            .await
            .unwrap();
        // Persisted approval can only seed a fresh route observation.
        driver.admission.activate();
        let changed_address = SocketAddr::from(([127, 0, 0, 2], address.port()));
        let changed = driver
            .run_stopped(
                ModelsWork {
                    request: ModelListRequest::new(&uuid::Uuid::new_v4().to_string(), &id, 1)
                        .unwrap(),
                    address: changed_address,
                },
                ResourceNetworkSession::fixture(network.permit()),
                driver.admission.permit(),
                true,
            )
            .await;
        assert_eq!(changed.err(), Some(Admission(Error::RouteApprovalRequired)));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_model_list_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        if case == 2 {
            sqlx::raw_sql("CREATE TRIGGER fail_model_outcome BEFORE INSERT ON resource_model_list_outcomes BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&store.resources().pool).await.unwrap();
        }
        let server = crate::transport::spawn_socket_fixture(async move {
            if cfg!(feature = "experiment-dev") {
                assert!(
                    tokio::time::timeout(Duration::from_secs(1), listener.accept())
                        .await
                        .is_err(),
                    "unreserved model metadata request reached the fixture"
                );
                return;
            }
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = vec![];
            while !bytes.windows(4).any(|b| b == b"\r\n\r\n") {
                let mut block = [0; 1024];
                let n = socket.read(&mut block).await.unwrap();
                assert!(n > 0 && bytes.len() + n <= 4096);
                bytes.extend_from_slice(&block[..n]);
            }
            if case == 0 {
                return;
            } // No response headers: conservatively possible HTTP.
            let body = if case == 1 {
                r#"{"data":[{"id":"bad\nmodel"}]}"#
            } else {
                r#"{"data":[{"id":"received-model"}]}"#
            };
            let status = if case == 3 {
                "401 Unauthorized"
            } else {
                "200 OK"
            };
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let command = uuid::Uuid::new_v4().to_string();
        driver.admission.activate();
        let result = driver
            .run_stopped(
                ModelsWork {
                    request: ModelListRequest::new(&command, &id, 1).unwrap(),
                    address,
                },
                ResourceNetworkSession::fixture(network.permit()),
                driver.admission.permit(),
                true,
            )
            .await;
        let expected = match (cfg!(feature = "experiment-dev"), case) {
            (_, 2) => Error::Storage,
            (true, _) => Error::GateClosed,
            (false, 0) => Error::ModelListCommunicationFailed,
            (false, 1) => Error::ModelListResponseInvalid,
            (false, _) => Error::ModelListAuthenticationRejected,
        };
        assert_eq!(result.as_ref().err(), Some(&Admission(expected)));
        server.await.unwrap_or_else(|error| {
            panic!("model-list case {case}: fixture failed after discovery returned {result:?}: {error}")
        });
        let outcome: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT status,http_status FROM resource_model_list_outcomes WHERE request_id=?",
        )
        .bind(&command)
        .fetch_optional(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!(
            outcome,
            match (cfg!(feature = "experiment-dev"), case) {
                (true, 0 | 1 | 3) => Some(("Unsent".into(), None)),
                (false, 0) => Some(("Unknown".into(), None)),
                (false, 1) => Some(("Failed".into(), Some(200))),
                (false, 3) => Some(("Failed".into(), Some(401))),
                _ => None,
            }
        );
        driver.admission.activate();
        let replay = driver
            .run_stopped(
                ModelsWork {
                    request: ModelListRequest::new(&command, &id, 1).unwrap(),
                    address,
                },
                ResourceNetworkSession::fixture(network.permit()),
                driver.admission.permit(),
                true,
            )
            .await;
        assert_eq!(
            replay.err(),
            Some(crate::resource_gateway::ResourceGatewayFailure::Admission(
                Error::AlreadySent
            ))
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_model_list_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        assert!(sqlx::query(
            "UPDATE resource_model_list_claims SET connection_name='changed' WHERE id=?"
        )
        .bind(&command)
        .execute(&store.resources().pool)
        .await
        .is_err());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert!(!driver.status().await.busy);
        assert!(!driver.status().await.run_intent);
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
}
