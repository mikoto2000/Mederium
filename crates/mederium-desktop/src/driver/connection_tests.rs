//! Short-lived native review handles. IPC never supplies a body, price or route.
use super::*;
use crate::inference_binding::{ConnectionTestQuote, ConnectionTestReview};
use crate::native_gateway::GatewayFailure;
use mederium_domain::configuration::{ConnectionId, ModelProfileId, WorldId};
use std::collections::BTreeMap;
pub(super) struct PendingConnectionReview {
    quote: ConnectionTestQuote,
    epoch: u64,
    issued_ms: u64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestReceipt {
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
            },
        );
        Ok(view)
    }
    pub async fn approve_connection_test(
        self: &Arc<Self>,
        command_id: &str,
        review_id: &str,
    ) -> Result<ConnectionTestReceipt, Error> {
        ConnectionId::parse(command_id)?;
        ConnectionId::parse(review_id)?;
        let approved = {
            let mut state = self.state.lock().await;
            self.observe_power(&mut state).await?;
            if let Some(receipt) = state
                .store
                .connection_recovery_receipt(command_id, review_id)
                .await?
            {
                return Ok(ConnectionTestReceipt {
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
            state
                .store
                .approve_connection_test(command_id, pending.quote, now)
                .await?
        };
        let id = approved.execution_id().to_owned();
        // The exclusive operation's actor lock is released during DNS/HTTP.
        match self.execute_connection_recovery(approved).await {
            Ok(text) => Ok(ConnectionTestReceipt {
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
        item.epoch == epoch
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
            let body = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#;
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
        assert_eq!(receipt.response.as_deref(), Some("fixture"));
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
