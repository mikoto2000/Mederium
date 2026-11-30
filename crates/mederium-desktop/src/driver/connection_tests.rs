//! Short-lived native review handles. IPC never supplies a body, price or route.
use super::*;
use crate::inference_binding::{ConnectionTestQuote, ConnectionTestReview};
use crate::native_gateway::GatewayFailure;
use mederium_domain::configuration::{ConnectionId, ModelProfileId, WorldId};
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct ReviewNetwork {
    lifecycle: Option<LifecycleStamp>,
    #[cfg(windows)]
    watch: Option<crate::network_watch::NetworkWatch>,
}
impl DispatchPermit for ReviewNetwork {
    fn is_current(&self) -> bool {
        if self
            .lifecycle
            .as_ref()
            .is_some_and(|stamp| !stamp.is_current())
        {
            return false;
        }
        #[cfg(windows)]
        if let Some(watch) = &self.watch {
            return watch.permit().is_current();
        }
        true
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        #[cfg(windows)]
        if let Some(watch) = &self.watch {
            watch.permit().register_waker(waker);
        }
        #[cfg(not(windows))]
        let _ = waker;
    }
    fn clear_waker(&self) {
        #[cfg(windows)]
        if let Some(watch) = &self.watch {
            watch.permit().clear_waker();
        }
    }
}
pub(super) struct PendingConnectionReview {
    quote: ConnectionTestQuote,
    epoch: u64,
    issued_ms: u64,
    network: ReviewNetwork,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestReceipt {
    pub methods: Option<crate::connection_methods::ConnectionMethodView>,
    pub fee_source: Option<String>,
    pub execution_id: String,
    pub replayed: bool,
    pub result: String,
    pub response: Option<String>,
    pub code: Option<String>,
}
impl Driver {
    pub async fn review_connection_test(
        &self,
        world_id: &str,
        profile_id: &str,
    ) -> Result<ConnectionTestReview, Error> {
        WorldId::parse(world_id)?;
        ModelProfileId::parse(profile_id)?;
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.boundary(&mut state).await?;
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        if self.operations.is_busy() || state.active.is_some() || state.scheduler.run_intent() {
            return Err(Error::Conflict);
        }
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        let quote = state
            .store
            .review_connection_test(world_id, profile_id, now)
            .await?;
        let fresh = *self.power.borrow();
        if fresh.epoch != power.epoch || fresh.suspended || fresh.closing {
            return Err(Error::GateClosed);
        }
        let view = quote.view().clone();
        let mono = self.clock.monotonic_millis();
        let mut pending = self.connection_test_reviews.lock().await;
        prune(&mut pending, mono, power.epoch);
        pending.retain(|_, item| item.quote.view().profile_id != profile_id);
        if pending.len() >= 32 {
            return Err(Error::GateClosed);
        }
        pending.insert(
            view.review_id.clone(),
            PendingConnectionReview {
                quote,
                epoch: power.epoch,
                issued_ms: mono,
                network: ReviewNetwork {
                    lifecycle: Some(self.lifecycle_stamp()),
                    ..Default::default()
                },
            },
        );
        Ok(view)
    }
    /// The command ID is the planned generation ID, so a repeated count
    /// request cannot silently start a second HTTP attempt.
    pub async fn review_counted_connection_test(
        self: &Arc<Self>,
        command_id: &str,
        world_id: &str,
        profile_id: &str,
    ) -> Result<ConnectionTestReview, Error> {
        let result = self
            .review_counted_connection_test_inner(command_id, world_id, profile_id)
            .await;
        if matches!(result, Err(Error::Storage | Error::InvariantViolation)) {
            self.fail_closed().await;
        }
        result
    }
    async fn review_counted_connection_test_inner(
        self: &Arc<Self>,
        command_id: &str,
        world_id: &str,
        profile_id: &str,
    ) -> Result<ConnectionTestReview, Error> {
        ConnectionId::parse(command_id)?;
        WorldId::parse(world_id)?;
        ModelProfileId::parse(profile_id)?;
        let operation = self.begin_connection_operation().await?;
        #[cfg(not(windows))]
        {
            let _ = operation;
            Err(Error::GateClosed)
        }
        #[cfg(windows)]
        {
            use crate::{
                dispatch_permit::CombinedPermit,
                native_gateway::NativeGateway,
                network_observation::{NativeNetworkSource, OsAddressResolver},
                transport::TransportLimits,
            };
            use std::time::Duration;
            let network = ReviewNetwork {
                lifecycle: Some(self.lifecycle_stamp()),
                watch: Some(
                    crate::network_watch::NetworkWatch::start().map_err(|_| Error::GateClosed)?,
                ),
            };
            let permit = CombinedPermit::new(operation.permit, network);
            let now = || {
                self.clock
                    .accounting_utc_seconds()?
                    .checked_mul(1000)
                    .ok_or(Error::Overflow)
            };
            let count = operation
                .store
                .prepare_connection_test_count(command_id, world_id, profile_id, now()?)
                .await?;
            let gateway = NativeGateway::new(
                &operation.store,
                &OsAddressResolver,
                &NativeNetworkSource,
                &now,
                TransportLimits {
                    connect: Duration::from_secs(10),
                    body_idle: Duration::from_secs(30),
                    total: Duration::from_secs(60),
                    max_body: 16 * 1024,
                },
            );
            let (_keepalive, cancel) = watch::channel(false);
            let draft = gateway
                .count_input(count, &permit, &permit, cancel)
                .await
                .map_err(|failure| match failure {
                    GatewayFailure::Admission(error) => error,
                    GatewayFailure::Transport(
                        crate::transport::TransportFailure::ProgressPersistence,
                    ) => Error::Storage,
                    _ => Error::GateClosed,
                })?;
            let prepared = operation
                .store
                .prepare_counted_inference(draft, now()?)
                .await?;
            let quote = operation
                .store
                .review_counted_connection_test(prepared, now()?)
                .await?;
            if !permit.is_current() {
                return Err(Error::GateClosed);
            }
            let state = self.state.lock().await;
            let power = *self.power.borrow();
            if power.suspended
                || power.closing
                || state.active.is_some()
                || state.scheduler.run_intent()
                || !permit.is_current()
            {
                return Err(Error::GateClosed);
            }
            let view = quote.view().clone();
            let mono = self.clock.monotonic_millis();
            let mut pending = self.connection_test_reviews.lock().await;
            prune(&mut pending, mono, power.epoch);
            pending.retain(|_, item| item.quote.view().profile_id != profile_id);
            if pending.len() >= 32 {
                return Err(Error::GateClosed);
            }
            let network = permit.into_second();
            pending.insert(
                view.review_id.clone(),
                PendingConnectionReview {
                    quote,
                    epoch: power.epoch,
                    issued_ms: mono,
                    network,
                },
            );
            Ok(view)
        }
    }
    pub async fn approve_connection_test(
        self: &Arc<Self>,
        command_id: &str,
        review_id: &str,
    ) -> Result<ConnectionTestReceipt, Error> {
        ConnectionId::parse(command_id)?;
        ConnectionId::parse(review_id)?;
        let (approved, network) = {
            let mut state = self.state.lock().await;
            self.observe_power(&mut state).await?;
            if let Some(receipt) = state
                .store
                .connection_recovery_receipt(command_id, review_id)
                .await?
            {
                return Ok(ConnectionTestReceipt {
                    methods: None,
                    fee_source: None,
                    execution_id: receipt.execution_id,
                    replayed: true,
                    result: "Recorded".into(),
                    response: None,
                    code: None,
                });
            }
            self.boundary(&mut state).await?;
            let power = *self.power.borrow();
            if power.suspended || power.closing {
                return Err(Error::GateClosed);
            }
            if self.operations.is_busy() || state.active.is_some() || state.scheduler.run_intent() {
                return Err(Error::Conflict);
            }
            let mut pending = self.connection_test_reviews.lock().await;
            prune(&mut pending, self.clock.monotonic_millis(), power.epoch);
            let pending = pending.remove(review_id).ok_or(Error::GateClosed)?;
            let now = self
                .clock
                .accounting_utc_seconds()?
                .checked_mul(1000)
                .ok_or(Error::Overflow)?;
            (
                state
                    .store
                    .approve_connection_test(command_id, pending.quote, now)
                    .await?,
                pending.network,
            )
        };
        let id = approved.execution_id().to_owned();
        // The exclusive operation's actor lock is released during DNS/HTTP.
        let outcome = self
            .execute_connection_recovery_with_review(approved, network)
            .await;
        let (methods, fee_source) = {
            let state = self.state.lock().await;
            let method=sqlx::query("SELECT profile_id,requests,tokens,reason FROM connection_method_evidence WHERE execution_id=?").bind(&id).fetch_optional(&state.store.pool).await.map_err(storage)?.map(|r|crate::connection_methods::ConnectionMethodView{profile_id:r.get(0),requests:r.get(1),tokens:r.get(2),reason:r.get(3)});
            let source: Option<String> = sqlx::query_scalar(
                "SELECT source FROM fee_facts WHERE execution_id=? ORDER BY revision DESC LIMIT 1",
            )
            .bind(&id)
            .fetch_optional(&state.store.pool)
            .await
            .map_err(storage)?;
            (method, source)
        };
        match outcome {
            Ok(text) => Ok(ConnectionTestReceipt {
                methods,
                fee_source,
                execution_id: id,
                replayed: false,
                result: "Valid".into(),
                response: Some(text),
                code: None,
            }),
            Err(GatewayFailure::Admission(Error::Storage | Error::InvariantViolation)) => {
                Err(Error::Storage)
            }
            Err(error) => Ok(ConnectionTestReceipt {
                methods,
                fee_source,
                execution_id: id,
                replayed: false,
                result: "Failed".into(),
                response: None,
                code: Some(format!("{error:?}")),
            }),
        }
    }
}
fn prune(pending: &mut BTreeMap<String, PendingConnectionReview>, now: u64, epoch: u64) {
    pending.retain(|_, item| {
        item.network.is_current()
            && item.epoch == epoch
            && now
                .checked_sub(item.issued_ms)
                .is_some_and(|age| age < 120_000)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate as mederium_desktop;
    include!("../../tests/support/inference_fixture.rs");
    struct TestClock(Arc<AtomicU64>);
    impl mederium_engine::Clock for TestClock {
        fn monotonic_millis(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(1 + self.monotonic_millis() as i64 / 1000)
        }
    }
    struct TestRandom;
    impl mederium_engine::RandomSource for TestRandom {
        fn next_u64(&mut self) -> Result<u64, Error> {
            Ok(0)
        }
    }
    async fn driver_fixture() -> (Arc<Driver>, String, String, String, Arc<AtomicU64>) {
        let (store, world, profile, _, mut setting, _, activity) = binding_fixture().await;
        assert_eq!(freeze(&store).await.len(), 5);
        setting.spec.capabilities.expires_at_ms = 1_000_000;
        setting.spec.estimation.evidence.expires_at_ms = 1_000_000;
        if let PricingDto::FixedRequest { evidence, .. } = &mut setting.spec.pricing {
            evidence.expires_at_ms = 1_000_000;
        }
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let time = Arc::new(AtomicU64::new(0));
        let driver = Arc::new(
            Driver::new(
                store,
                Box::new(TestClock(time.clone())),
                Box::new(TestRandom),
            )
            .await
            .unwrap(),
        );
        (driver, world, profile, activity, time)
    }
    #[tokio::test]
    async fn counted_review_storage_failure_closes_the_driver_before_another_operation() {
        let (driver, world, profile, _, _) = driver_fixture().await;
        driver.state.lock().await.store.pool.close().await;
        assert!(matches!(
            driver
                .review_counted_connection_test(&uuid::Uuid::new_v4().to_string(), &world, &profile)
                .await,
            Err(Error::Storage)
        ));
        assert_eq!(
            driver.state.lock().await.scheduler.lifecycle(),
            Lifecycle::Error
        );
    }
    #[tokio::test]
    async fn lifecycle_stamp_does_not_keep_a_driver_or_its_datastore_alive() {
        let (driver, _, _, _, _) = driver_fixture().await;
        let weak = Arc::downgrade(&driver);
        let stamp = driver.lifecycle_stamp();
        assert!(stamp.is_current());
        drop(driver);
        assert!(weak.upgrade().is_none());
        assert!(!stamp.is_current());
    }
    #[tokio::test]
    async fn a_new_operation_cannot_revive_an_approved_pre_sleep_quote() {
        let (driver, world, profile, activity, _) = driver_fixture().await;
        let view = driver
            .review_connection_test(&world, &profile)
            .await
            .unwrap();
        let pending = driver
            .connection_test_reviews
            .lock()
            .await
            .remove(&view.review_id)
            .unwrap();
        let approved = driver
            .state
            .lock()
            .await
            .store
            .approve_connection_test(&uuid::Uuid::new_v4().to_string(), pending.quote, 1000)
            .await
            .unwrap();
        driver.notify_power(PowerEvent::Suspend);
        driver.notify_power(PowerEvent::Resume);
        assert!(!pending.network.is_current());
        let result = driver
            .execute_connection_recovery_with_review(approved, pending.network)
            .await;
        assert_eq!(result, Err(GatewayFailure::Invalidated));
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .balance(&activity)
                .await
                .unwrap(),
            (10, 0, 0)
        );
    }
    #[tokio::test]
    async fn counted_review_cannot_enter_during_another_operation() {
        let (driver, world, profile, activity, _) = driver_fixture().await;
        let _operation = driver.begin_connection_operation().await.unwrap();
        assert!(matches!(
            driver
                .review_counted_connection_test(&uuid::Uuid::new_v4().to_string(), &world, &profile)
                .await,
            Err(Error::Conflict)
        ));
        assert_eq!(
            driver
                .state
                .lock()
                .await
                .store
                .balance(&activity)
                .await
                .unwrap(),
            (10, 0, 0)
        );
    }
    #[tokio::test]
    async fn replaced_expired_and_pre_sleep_handles_never_create_a_reservation() {
        let (driver, world, profile, activity, time) = driver_fixture().await;
        let caller_request = test_request();
        let caller_prepared = driver
            .state
            .lock()
            .await
            .store
            .prepare_approved_inference(
                &caller_request,
                &InferenceOwner::ConnectionTest {
                    world_id: world.clone(),
                    profile_id: profile.clone(),
                },
                1000,
            )
            .await
            .unwrap();
        let first = driver
            .review_connection_test(&world, &profile)
            .await
            .unwrap();
        assert_ne!(first.new_execution_id, caller_prepared.execution_id());
        let second = driver
            .review_connection_test(&world, &profile)
            .await
            .unwrap();
        assert!(matches!(
            driver
                .approve_connection_test(&uuid::Uuid::new_v4().to_string(), &first.review_id)
                .await,
            Err(Error::GateClosed)
        ));
        driver.notify_power(PowerEvent::Suspend);
        driver.notify_power(PowerEvent::Resume);
        assert!(matches!(
            driver
                .approve_connection_test(&uuid::Uuid::new_v4().to_string(), &second.review_id)
                .await,
            Err(Error::GateClosed)
        ));
        let third = driver
            .review_connection_test(&world, &profile)
            .await
            .unwrap();
        time.store(121_000, Ordering::SeqCst);
        assert!(matches!(
            driver
                .approve_connection_test(&uuid::Uuid::new_v4().to_string(), &third.review_id)
                .await,
            Err(Error::GateClosed)
        ));
        let state = driver.state.lock().await;
        assert_eq!(state.store.balance(&activity).await.unwrap(), (10, 0, 0));
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM native_connection_test_approvals")
                .fetch_one(&state.store.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
    }
    #[tokio::test]
    async fn approved_command_replay_returns_metadata_without_a_second_dispatch_capability() {
        let (driver, world, profile, activity, _) = driver_fixture().await;
        let review = driver
            .review_connection_test(&world, &profile)
            .await
            .unwrap();
        let pending = driver
            .connection_test_reviews
            .lock()
            .await
            .remove(&review.review_id)
            .unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        let approved = driver
            .state
            .lock()
            .await
            .store
            .approve_connection_test(&command, pending.quote, 1000)
            .await
            .unwrap();
        let id = approved.execution_id().to_owned();
        drop(approved);
        let replay = driver
            .approve_connection_test(&command, &review.review_id)
            .await
            .unwrap();
        assert!(replay.replayed);
        assert_eq!(replay.execution_id, id);
        assert!(replay.response.is_none());
        let state = driver.state.lock().await;
        assert_eq!(state.store.balance(&activity).await.unwrap(), (10, 0, 1));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_dispatch_attempts")
            .fetch_one(&state.store.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Windows read-only route/notifications plus localhost HTTP; no external LLM"]
    async fn windows_native_connection_review_executes_once_and_replay_is_metadata() {
        use crate::network_observation::{observe_route, NativeNetworkSource, OsAddressResolver};
        use crate::route_consents::RouteConsentService;
        use crate::route_policy::PlaintextConsent;
        use std::time::Duration;
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (driver, world, profile, activity, _) = driver_fixture().await;
        let store = {
            let state = driver.state.lock().await;
            SqliteStore {
                pool: state.store.pool.clone(),
            }
        };
        let mut connection = store.catalog().await.unwrap().connections.remove(0);
        connection.url = format!("http://127.0.0.1:{}/v1", address.port());
        store.save_connection(connection.clone()).await.unwrap();
        let mut setting = store
            .model_contract_setting(&profile)
            .await
            .unwrap()
            .unwrap();
        setting.connection_revision = 2;
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 1000)
            .await
            .unwrap();
        let route = observe_route(
            &OsAddressResolver,
            &NativeNetworkSource,
            &connection.url,
            None,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        let consents = RouteConsentService::new();
        let review = consents
            .review(&store, &connection.id, 2, &route, 0)
            .await
            .unwrap();
        consents
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut input = [0; 16384];
            assert!(stream.read(&mut input).await.unwrap() > 0);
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
            stream.shutdown().await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_millis(150), listener.accept())
                    .await
                    .is_err()
            );
        });
        let review = driver
            .review_connection_test(&world, &profile)
            .await
            .unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        let receipt = driver
            .approve_connection_test(&command, &review.review_id)
            .await
            .unwrap();
        assert_eq!(receipt.result, "Valid");
        let methods = receipt.methods.as_ref().unwrap();
        assert!(
            methods.requests,
            "a valid connection-test response must enable requests"
        );
        assert!(
            !methods.tokens,
            "a compatible endpoint has no proven token bound"
        );
        assert_eq!(methods.reason, "TokenBoundUnproven");
        let persisted = store.connection_methods().await.unwrap();
        assert!(persisted
            .iter()
            .any(|m| m.profile_id == profile && m.requests && !m.tokens));
        assert_eq!(
            receipt.response.as_deref(),
            Some(r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"fictional bird"}"#)
        );
        let replay = driver
            .approve_connection_test(&command, &review.review_id)
            .await
            .unwrap();
        assert!(replay.replayed);
        assert!(replay.response.is_none());
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 3, 0));
        }
        assert_eq!(
            store
                .execution_money_total(&receipt.execution_id)
                .await
                .unwrap(),
            Some(3)
        );
        assert!(!driver.operations.is_busy());
        server.await.unwrap();
    }
}
