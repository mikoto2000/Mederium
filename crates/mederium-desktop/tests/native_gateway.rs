include!("support/inference_fixture.rs");
use mederium_desktop::{
    dispatch_permit::DispatchPermit,
    native_gateway::{GatewayFailure, NativeGateway},
    network_observation::{AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork},
    transport::TransportLimits,
};
use std::{net::SocketAddr, time::Duration};
use tokio::sync::watch;
struct Permit(bool);
struct AtomicPermit(std::sync::Arc<std::sync::atomic::AtomicBool>);
impl DispatchPermit for AtomicPermit {
    fn is_current(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}

#[tokio::test]
async fn pause_after_request_keeps_the_sent_response_and_financial_facts() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (store, world, profile_id, profile, mut setting, _, activity) = binding_fixture().await;
    let mut connection = store.catalog().await.unwrap().connections.remove(0);
    connection.url = format!("http://localhost:{}/v1", address.port());
    store.save_connection(connection.clone()).await.unwrap();
    setting.connection_revision = 2;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    let route = RouteSnapshot::new(&connection.url, &[address], "fixture", Some(1)).unwrap();
    let consents = RouteConsentService::new();
    let review = consents
        .review(&store, &profile.connection_id, 2, &route, 2)
        .await
        .unwrap();
    consents
        .approve(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::BodyOnly,
            &route,
            3,
        )
        .await
        .unwrap();
    let admission = Arc::new(AtomicBool::new(true));
    let paused = admission.clone();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut input = [0; 16384];
        assert!(stream.read(&mut input).await.unwrap() > 0);
        // The actor has requested pause after this request was received.
        paused.store(false, Ordering::SeqCst);
        let body = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"{\"wantsToSpeak\":true,\"speakingDesire\":10,\"reason\":\"fictional bird\"}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#;
        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
                .as_bytes(),
            )
            .await
            .unwrap();
    });
    let request = test_request();
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let resolver = Resolver(address);
    let network = Network("fixture");
    let clock = || Ok(100);
    let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
    let prepared = gateway.prepare(&request, &owner).await.unwrap();
    let (_keepalive, cancel) = watch::channel(false);
    assert_eq!(
        gateway
            .execute_with_flight_permit(
                prepared,
                &AtomicPermit(admission.clone()),
                &Permit(true),
                cancel
            )
            .await,
        Ok(r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"fictional bird"}"#.into())
    );
    assert!(!admission.load(Ordering::SeqCst));
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
    for id in &IDS[1..] {
        assert_eq!(store.balance(id).await.unwrap(), (10, 3, 0));
    }
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        Some(3)
    );
    server.await.unwrap();
}
#[tokio::test]
async fn ordinary_connection_test_requires_quote_approval_and_has_no_recovery_bypass() {
    let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
    let _before = freeze(&store).await;
    let quote = store
        .review_connection_test(&world, &profile_id, 100)
        .await
        .unwrap();
    assert!(quote.view().previous_execution_id.is_none());
    assert!(quote.view().hold_revision.is_none());
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
    let review_id = quote.view().review_id.clone();
    let command_id = uuid::Uuid::new_v4().to_string();
    let approved = store
        .approve_connection_test(&command_id, quote, 100)
        .await
        .unwrap();
    let id = approved.execution_id().to_owned();
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
    assert_eq!(
        store
            .connection_recovery_receipt(&command_id, &review_id)
            .await
            .unwrap()
            .unwrap()
            .execution_id,
        id
    );
    let resolver = Resolver(route.addresses()[0]);
    let network = Network("fixture");
    let clock = || Ok(100);
    let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
    let (_send, cancel) = watch::channel(false);
    assert_eq!(
        gateway
            .execute_recovery(approved, &Permit(false), cancel)
            .await,
        Err(GatewayFailure::Invalidated)
    );
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
    assert_eq!(store.execution_money_total(&id).await.unwrap(), Some(0));
}
impl DispatchPermit for Permit {
    fn is_current(&self) -> bool {
        self.0
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}
#[tokio::test]
async fn explicit_recovery_uses_new_id_and_additional_reservation_without_releasing_old_unknown() {
    use mederium_desktop::transport::{RequestEvidence, TransportError, TransportFailure};
    let (store, world, profile_id, profile, _, route, activity) = binding_fixture().await;
    let before = freeze(&store).await;
    let owner = InferenceOwner::ConnectionTest {
        world_id: world.clone(),
        profile_id: profile_id.clone(),
    };
    let original = test_request();
    let prepared = store
        .prepare_inference(&original, &owner, &route, 100)
        .await
        .unwrap();
    store
        .reserve_prepared_inference(&prepared, 100)
        .await
        .unwrap();
    store
        .record_bound_send_intent(&prepared, 100)
        .await
        .unwrap();
    let claim = store
        .claim_bound_dispatch(&original.execution_id, &route, 100)
        .await
        .unwrap();
    store
        .record_native_failure(
            &claim,
            &TransportError {
                kind: TransportFailure::Connect,
                evidence: RequestEvidence::Unknown,
            },
        )
        .await
        .unwrap();
    let quote = store
        .review_connection_recovery(&world, &profile_id, 100)
        .await
        .unwrap();
    assert_ne!(quote.view().new_execution_id, original.execution_id);
    assert_eq!(
        quote.view().additional_money.as_deref(),
        Some("0.000000003")
    );
    let approved = store
        .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 100)
        .await
        .unwrap();
    let new_id = approved.execution_id().to_owned();
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 2));
    for account in &before[1..] {
        assert_eq!(
            store.balance(&account.account_id).await.unwrap(),
            (10, 0, 6)
        );
    }
    let resolver = Resolver(route.addresses()[0]);
    let network = Network("fixture");
    let clock = || Ok(100);
    let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
    let (_send, cancel) = watch::channel(false);
    assert_eq!(
        gateway
            .execute_recovery(approved, &Permit(false), cancel)
            .await,
        Err(GatewayFailure::Invalidated)
    );
    assert_eq!(store.execution_money_total(&new_id).await.unwrap(), Some(0));
    assert_eq!(
        store
            .execution_money_total(&original.execution_id)
            .await
            .unwrap(),
        None
    );
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
    for account in &before[1..] {
        assert_eq!(
            store.balance(&account.account_id).await.unwrap(),
            (10, 0, 3)
        );
    }
    assert!(
        store
            .connection_hold(&profile.connection_id)
            .await
            .unwrap()
            .unwrap()
            .active
    );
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
        Ok("epoch".into())
    }
    async fn observe(
        &self,
        _: &[SocketAddr],
        _: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        Ok(ObservedNetwork {
            identity: self.0.into(),
            epoch: "epoch".into(),
            interface: Some(1),
            prefixes: vec![],
        })
    }
}
fn limits() -> TransportLimits {
    TransportLimits {
        connect: Duration::from_secs(1),
        body_idle: Duration::from_secs(1),
        total: Duration::from_secs(3),
        max_body: 8192,
    }
}
#[tokio::test]
async fn changed_connection_cannot_reuse_the_old_approval_seed() {
    let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
    let before = freeze(&store).await;
    let mut connection = store.catalog().await.unwrap().connections.remove(0);
    connection.url = "http://localhost:9999/v1".into();
    store.save_connection(connection).await.unwrap();
    let resolver = Resolver(route.addresses()[0]);
    let network = Network("fixture");
    let clock = || Ok(100);
    let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    assert!(matches!(
        gateway.prepare(&test_request(), &owner).await,
        Err(GatewayFailure::Admission(Error::ModelCapabilitiesChanged))
    ));
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
    assert_eq!(freeze(&store).await, before);
}
#[tokio::test]
async fn invalidated_or_changed_network_releases_only_proven_unsent_reservations() {
    for (allowed, network) in [(false, "fixture"), (true, "changed")] {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let before = freeze(&store).await;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let request = test_request();
        let resolver = Resolver(route.addresses()[0]);
        let network = Network(network);
        let clock = || Ok(100);
        let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
        let prepared = gateway.prepare(&request, &owner).await.unwrap();
        let (_send, cancel) = watch::channel(false);
        assert_eq!(
            gateway.execute(prepared, &Permit(allowed), cancel).await,
            Err(if allowed {
                GatewayFailure::Admission(Error::GateClosed)
            } else {
                GatewayFailure::Invalidated
            })
        );
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
        for account in before {
            assert_eq!(
                store.balance(&account.account_id).await.unwrap(),
                (10, 0, 0)
            );
        }
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(0)
        );
    }
}

#[tokio::test]
async fn loopback_gateway_records_fee_even_when_purpose_output_is_rejected_and_never_resends() {
    use mederium_desktop::response_contract::ResultFailure;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    for valid in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (store, world, profile_id, profile, mut setting, _, activity) = binding_fixture().await;
        let before = freeze(&store).await;
        let mut connection = store.catalog().await.unwrap().connections.remove(0);
        connection.url = format!("http://localhost:{}/v1", address.port());
        store.save_connection(connection.clone()).await.unwrap();
        setting.connection_revision = 2;
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let route = RouteSnapshot::new(&connection.url, &[address], "fixture", Some(1)).unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(&store, &profile.connection_id, 2, &route, 2)
            .await
            .unwrap();
        service
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                3,
            )
            .await
            .unwrap();
        let request = test_request();
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let text = if valid {
            r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"fictional bird"}"#.to_owned()
        } else {
            "x".repeat(4001)
        };
        let body = serde_json::json!({"choices":[{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}).to_string();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut input = vec![0; 16384];
            assert!(stream.read(&mut input).await.unwrap() > 0);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).await.unwrap();
            stream.write_all(body.as_bytes()).await.unwrap();
            stream.shutdown().await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_millis(100), listener.accept())
                    .await
                    .is_err()
            );
        });
        let resolver = Resolver(address);
        let network = Network("fixture");
        let clock = || Ok(100);
        let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
        let prepared = gateway.prepare(&request, &owner).await.unwrap();
        let (_send, cancel) = watch::channel(false);
        let result = gateway
            .execute(prepared, &Permit(true), cancel.clone())
            .await;
        assert_eq!(
            result,
            if valid {
                Ok(r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"fictional bird"}"#.into())
            } else {
                Err(GatewayFailure::Result(ResultFailure::PurposeContract))
            }
        );
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        for account in before.into_iter().skip(1) {
            assert_eq!(
                store.balance(&account.account_id).await.unwrap(),
                (10, 3, 0)
            );
        }
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(3)
        );
        let duplicate = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        assert_eq!(
            gateway.execute(duplicate, &Permit(true), cancel).await,
            Err(GatewayFailure::Admission(Error::Conflict))
        );
        server.await.unwrap();
    }
}

#[tokio::test]
async fn cancellation_after_request_without_headers_preserves_all_unknown_holds() {
    use mederium_desktop::transport::TransportFailure;
    use tokio::{io::AsyncReadExt, net::TcpListener};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (store, world, profile_id, profile, mut setting, _, activity) = binding_fixture().await;
    let before = freeze(&store).await;
    let mut connection = store.catalog().await.unwrap().connections.remove(0);
    connection.url = format!("http://localhost:{}/v1", address.port());
    store.save_connection(connection.clone()).await.unwrap();
    setting.connection_revision = 2;
    store
        .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
        .await
        .unwrap();
    let route = RouteSnapshot::new(&connection.url, &[address], "fixture", Some(1)).unwrap();
    let service = RouteConsentService::new();
    let review = service
        .review(&store, &profile.connection_id, 2, &route, 2)
        .await
        .unwrap();
    service
        .approve(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::BodyOnly,
            &route,
            3,
        )
        .await
        .unwrap();
    let request = test_request();
    let owner = InferenceOwner::ConnectionTest {
        world_id: world,
        profile_id,
    };
    let prepared = store
        .prepare_inference(&request, &owner, &route, 100)
        .await
        .unwrap();
    let (send, cancel) = watch::channel(false);
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut input = [0; 16384];
        assert!(stream.read(&mut input).await.unwrap() > 0);
        send.send(true).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    });
    let resolver = Resolver(address);
    let network = Network("fixture");
    let clock = || Ok(100);
    let gateway = NativeGateway::new(&store, &resolver, &network, &clock, limits());
    assert_eq!(
        gateway.execute(prepared, &Permit(true), cancel).await,
        Err(GatewayFailure::Transport(TransportFailure::Cancelled))
    );
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
    for account in before.into_iter().skip(1) {
        assert_eq!(
            store.balance(&account.account_id).await.unwrap(),
            (10, 0, 3)
        );
    }
    assert_eq!(
        store
            .execution_money_total(&request.execution_id)
            .await
            .unwrap(),
        None
    );
    store.recover().await.unwrap();
    assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
    server.await.unwrap();
}
