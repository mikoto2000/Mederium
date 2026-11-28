//! Verified HTTP progress facts. Never persist raw headers, bodies or keys.
use crate::{
    inference_binding::DispatchClaim,
    storage::SqliteStore,
    transport::{HeaderObservationFailure, HeaderObserver},
};
use mederium_domain::Error;
use sqlx::Row;
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

pub struct BoundHeaderObserver<'a> {
    store: &'a SqliteStore,
    claim: &'a DispatchClaim,
}
impl<'a> BoundHeaderObserver<'a> {
    pub fn new(store: &'a SqliteStore, claim: &'a DispatchClaim) -> Self {
        Self { store, claim }
    }
}
impl HeaderObserver for BoundHeaderObserver<'_> {
    async fn received(&self, status: u16) -> Result<(), HeaderObservationFailure> {
        self.store
            .record_native_headers(self.claim, status)
            .await
            .map_err(|_| HeaderObservationFailure)
    }
}
impl SqliteStore {
    pub async fn record_native_headers(
        &self,
        claim: &DispatchClaim,
        status: u16,
    ) -> Result<(), Error> {
        if !(100..=999).contains(&status) {
            return Err(Error::InvalidInput);
        }
        let execution = claim.execution_id();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<i64> =
            sqlx::query_scalar("SELECT status FROM native_header_receipts WHERE execution_id=?")
                .bind(execution)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            if prior != i64::from(status) {
                return Err(Error::Conflict);
            }
            tx.commit().await.map_err(storage)?;
            return Ok(());
        }
        let transport:Option<String>=sqlx::query_scalar("SELECT e.transport_status FROM executions e JOIN native_dispatch_attempts a ON a.execution_id=e.id WHERE e.id=?").bind(execution).fetch_optional(&mut *tx).await.map_err(storage)?;
        if !matches!(
            transport.as_deref(),
            Some("SendIntentRecorded" | "Responded" | "Interrupted")
        ) {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO native_header_receipts VALUES(?,?)")
            .bind(execution)
            .bind(i64::from(status))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let requests=sqlx::query("SELECT r.account_id,r.settlement_revision,r.accounted_total,r.state FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.execution_id=? AND d.unit='requests'").bind(execution).fetch_all(&mut *tx).await.map_err(storage)?;
        for request in requests {
            let revision: i64 = request.get(1);
            let target: i64 = request.get(2);
            let state: String = request.get(3);
            if revision == 0 {
                Self::settle_in(&mut tx, execution, &request.get::<String, _>(0), 1, 1).await?;
            } else if target != 1 || state != "Settled" {
                return Err(Error::InvariantViolation);
            }
        }
        sqlx::query("UPDATE executions SET transport_status='Responded',usage_status=CASE WHEN usage_status='Complete' THEN usage_status ELSE 'Partial' END WHERE id=?").bind(execution).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
mod tests {
    use crate as mederium_desktop;
    include!("../tests/support/inference_fixture.rs");
    #[tokio::test]
    async fn header_fact_and_request_settlement_roll_back_together() {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let request = test_request();
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_send_intent(&request.execution_id)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        let before = freeze(&store).await;
        sqlx::raw_sql("CREATE TRIGGER fail_header_quantity BEFORE INSERT ON usage_entries BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.pool).await.unwrap();
        assert!(matches!(
            store.record_native_headers(&claim, 200).await,
            Err(Error::Storage)
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_header_receipts")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
        assert_eq!(freeze(&store).await, before);
        sqlx::raw_sql("DROP TRIGGER fail_header_quantity")
            .execute(&store.pool)
            .await
            .unwrap();
        store.record_native_headers(&claim, 200).await.unwrap();
        store.recover().await.unwrap();
        let status: String = sqlx::query_scalar("SELECT result_status FROM executions WHERE id=?")
            .bind(&request.execution_id)
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(status, "Missing");
    }

    #[tokio::test]
    async fn loopback_http_persists_request_progress_before_a_pending_body_is_cancelled() {
        use crate::{
            dispatch_permit::DispatchPermit,
            route_policy::AuthMode,
            transport::{
                PinnedTransport, RequestEvidence, TransportError, TransportFailure, TransportLimits,
            },
        };
        use std::time::Duration;
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
            sync::watch,
        };
        struct Allowed;
        impl DispatchPermit for Allowed {
            fn is_current(&self) -> bool {
                true
            }
            fn register_waker(&self, _: &std::task::Waker) {}
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (store, world, profile_id, profile, mut setting, _, activity) = binding_fixture().await;
        let mut connection = store.catalog().await.unwrap().connections.remove(0);
        connection.url = format!("http://localhost:{}/v1", address.port());
        store.save_connection(connection.clone()).await.unwrap();
        connection.revision = 2;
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
        let consent = service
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
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_send_intent(&request.execution_id)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        let transport = PinnedTransport::new(
            prepared.approval(),
            prepared.route(),
            AuthMode::None,
            consent.revision,
            TransportLimits {
                connect: Duration::from_secs(1),
                body_idle: Duration::from_secs(1),
                total: Duration::from_secs(3),
                max_body: 2048,
            },
        )
        .unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut input = [0; 4096];
            let _ = stream.read(&mut input).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nx")
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(500)).await;
        });
        let (cancel_sender, mut cancel) = watch::channel(false);
        let observe = async {
            tokio::time::timeout(Duration::from_secs(2), async {
                while store.balance(&activity).await.unwrap().1 != 1 {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            cancel_sender.send(true).unwrap();
        };
        let observer = super::BoundHeaderObserver::new(&store, &claim);
        let (response, ()) = tokio::join!(
            transport.post_chat_observed(prepared.body(), &mut cancel, &Allowed, &observer),
            observe
        );
        assert!(matches!(
            response,
            Err(TransportError {
                kind: TransportFailure::Cancelled,
                evidence: RequestEvidence::ResponseHeaders { status: 200 }
            })
        ));
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
        }
        server.await.unwrap();
    }
}
