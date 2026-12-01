//! Verified HTTP progress facts. Never persist raw headers, bodies or keys.
use crate::{
    connection_holds::HoldReason,
    inference_binding::{DispatchClaim, PreparedInference},
    response_contract::{ParsedResponse, ResultFailure, UsageEvidence},
    storage::SqliteStore,
    transport::{
        HeaderObservationFailure, HeaderObserver, RequestEvidence, TransportError, TransportFailure,
    },
};
use mederium_domain::{budget::Pricing, Error};
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
async fn prior_final_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
    fact: &str,
) -> Result<bool, Error> {
    let prior: Option<String> =
        sqlx::query_scalar("SELECT fact_json FROM native_final_receipts WHERE execution_id=?")
            .bind(execution)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    match prior {
        Some(prior) if prior == fact => Ok(true),
        Some(_) => Err(Error::Conflict),
        None => Ok(false),
    }
}
async fn write_final_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
    fact: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO native_final_receipts VALUES(?,?)")
        .bind(execution)
        .bind(fact)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
async fn zero_unsent_in(tx: &mut Transaction<'_, Sqlite>, execution: &str) -> Result<(), Error> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT transport_status FROM executions WHERE id=?")
            .bind(execution)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    let headers: i64 =
        sqlx::query_scalar("SELECT count(*) FROM native_header_receipts WHERE execution_id=?")
            .bind(execution)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let uncertain:i64=sqlx::query_scalar("SELECT count(*) FROM reservations WHERE execution_id=? AND (state!='Held' OR settlement_revision!=0 OR accounted_total!=0)").bind(execution).fetch_one(&mut **tx).await.map_err(storage)?;
    let bound: i64 =
        sqlx::query_scalar("SELECT count(*) FROM native_execution_bindings WHERE execution_id=?")
            .bind(execution)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if bound != 1
        || headers != 0
        || uncertain != 0
        || !matches!(status.as_deref(), Some("NotSent" | "SendIntentRecorded"))
    {
        return Err(Error::Conflict);
    }
    sqlx::query("UPDATE executions SET transport_status='CancelledBeforeSend',result_status='Missing',usage_status='Complete' WHERE id=?").bind(execution).execute(&mut **tx).await.map_err(storage)?;
    SqliteStore::release_unsent_in(tx, Some(execution)).await?;
    let evidence=serde_json::json!({"source":"NativeNotDispatched","usage":"complete","input":0,"output":0,"money":0,"transportConfirmed":false,"result":"Missing"}).to_string();
    sqlx::query("INSERT INTO inference_evidence VALUES(?,1,?)")
        .bind(execution)
        .bind(evidence)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO execution_money_entries VALUES(?,1,0,0)")
        .bind(execution)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    SqliteStore::record_method_failure_in(tx, execution).await?;
    Ok(())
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
    pub async fn record_native_response(
        &self,
        claim: &DispatchClaim,
        status: u16,
        response: &ParsedResponse,
    ) -> Result<(), Error> {
        crate::profile::measure(
            crate::profile::Operation::BudgetSettle,
            crate::profile::Ids::execution(claim.execution_id()),
            async {
                let mut tx = self
                    .pool
                    .begin_with("BEGIN IMMEDIATE")
                    .await
                    .map_err(storage)?;
                Self::record_native_response_in(&mut tx, claim, status, response).await?;
                tx.commit().await.map_err(storage)
            },
        )
        .await
    }
    pub(crate) async fn record_native_response_in(
        tx: &mut Transaction<'_, Sqlite>,
        claim: &DispatchClaim,
        status: u16,
        response: &ParsedResponse,
    ) -> Result<(), Error> {
        let execution = claim.execution_id();
        let fact = serde_json::json!({"kind":"Response","status":status}).to_string();
        let replayed = prior_final_in(tx, execution, &fact).await?;
        Self::record_native_headers_in(tx, claim, status).await?;
        let pricing = Self::frozen_execution_pricing_in(tx, execution).await?;
        let uncapped:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_execution_bindings WHERE execution_id=? AND json_extract(snapshot_json,'$.money_policy.mode')='Uncapped')").bind(execution).fetch_one(&mut **tx).await.map_err(storage)?;
        let billing_blocked = !uncapped
            && response.unsupported_billing
            && !matches!(pricing, Pricing::VerifiedNoCharge);
        Self::record_inference_evidence_in(tx, execution, 1, response, pricing, true).await?;
        let bound_exceeded = Self::record_count_bound_in(tx, execution, response).await?;
        Self::record_method_evidence_in(tx, execution, response).await?;
        if !replayed {
            if (200..300).contains(&status)
                && response.result.is_ok()
                && !billing_blocked
                && !bound_exceeded
                && !Self::is_input_count_in(tx, execution).await?
            {
                Self::resolve_connection_recovery_in(tx, execution).await?;
            }
            if !(200..300).contains(&status)
                || response.result == Err(ResultFailure::HttpStatus)
                || billing_blocked
                || bound_exceeded
            {
                Self::hold_connection_in(tx, execution, HoldReason::ProviderRejected).await?;
            } else if response.result == Err(ResultFailure::CredentialEcho) {
                Self::hold_connection_in(tx, execution, HoldReason::SecurityRejected).await?;
            }
            write_final_in(tx, execution, &fact).await?;
        }
        Ok(())
    }
    /// The absence of a durable claim proves this active native reservation
    /// never entered HTTP. Interrupted/recovered executions are not eligible.
    pub async fn cancel_bound_before_claim(
        &self,
        prepared: &PreparedInference,
    ) -> Result<(), Error> {
        self.cancel_bound_before_claim_inner(prepared, None).await
    }
    pub async fn record_native_preflight_failure(
        &self,
        prepared: &PreparedInference,
        kind: TransportFailure,
    ) -> Result<(), Error> {
        self.cancel_bound_before_claim_inner(prepared, HoldReason::for_transport(kind))
            .await
    }
    async fn cancel_bound_before_claim_inner(
        &self,
        prepared: &PreparedInference,
        reason: Option<HoldReason>,
    ) -> Result<(), Error> {
        let execution = prepared.execution_id();
        let fact = match &reason {
            None => r#"{"kind":"BeforeClaim","evidence":"NotDispatched"}"#.to_owned(),
            Some(reason) => serde_json::json!({"kind":"BeforeClaim","evidence":"NotDispatched","hold":reason.name()}).to_string(),
        };
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if prior_final_in(&mut tx, execution, &fact).await? {
            tx.commit().await.map_err(storage)?;
            return Ok(());
        }
        let claims: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM native_dispatch_attempts WHERE execution_id=?",
        )
        .bind(execution)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if claims != 0 {
            return Err(Error::Conflict);
        }
        zero_unsent_in(&mut tx, execution).await?;
        if let Some(reason) = reason {
            Self::hold_connection_in(&mut tx, execution, reason).await?;
        }
        write_final_in(&mut tx, execution, &fact).await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn record_native_failure(
        &self,
        claim: &DispatchClaim,
        error: &TransportError,
    ) -> Result<(), Error> {
        let execution = claim.execution_id();
        let (kind, status) = match error.evidence {
            RequestEvidence::NotDispatched => ("NotDispatched", None),
            RequestEvidence::Unknown => ("Unknown", None),
            RequestEvidence::ResponseHeaders { status } => ("ResponseHeaders", Some(status)),
        };
        let fact=serde_json::json!({"kind":"Failure","evidence":kind,"status":status,"code":format!("{:?}",error.kind)}).to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if prior_final_in(&mut tx, execution, &fact).await? {
            tx.commit().await.map_err(storage)?;
            return Ok(());
        }
        let claims: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM native_dispatch_attempts WHERE execution_id=?",
        )
        .bind(execution)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if claims != 1 {
            return Err(Error::Conflict);
        }
        if error.evidence == RequestEvidence::NotDispatched {
            zero_unsent_in(&mut tx, execution).await?;
        } else {
            if let Some(status) = status.filter(|_| error.kind != TransportFailure::PeerMismatch) {
                Self::record_native_headers_in(&mut tx, claim, status).await?;
            }
            let known: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM native_header_receipts WHERE execution_id=?)",
            )
            .bind(execution)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            let pricing = Self::frozen_execution_pricing_in(&mut tx, execution).await?;
            let response = ParsedResponse {
                reported_fee_nano_usd: None,
                result: Err(ResultFailure::Missing),
                usage: UsageEvidence::Missing,
                unsupported_billing: false,
                billing_rejection: Default::default(),
            };
            Self::record_inference_evidence_in(&mut tx, execution, 1, &response, pricing, known)
                .await?;
        }
        Self::record_method_failure_in(&mut tx, execution).await?;
        let reason = HoldReason::for_transport(error.kind);
        if let Some(reason) = reason {
            Self::hold_connection_in(&mut tx, execution, reason).await?;
        }
        write_final_in(&mut tx, execution, &fact).await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn record_native_headers(
        &self,
        claim: &DispatchClaim,
        status: u16,
    ) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::record_native_headers_in(&mut tx, claim, status).await?;
        tx.commit().await.map_err(storage)
    }
    pub(crate) async fn record_native_headers_in(
        tx: &mut Transaction<'_, Sqlite>,
        claim: &DispatchClaim,
        status: u16,
    ) -> Result<(), Error> {
        if !(100..=999).contains(&status) {
            return Err(Error::InvalidInput);
        }
        let execution = claim.execution_id();
        let prior: Option<i64> =
            sqlx::query_scalar("SELECT status FROM native_header_receipts WHERE execution_id=?")
                .bind(execution)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            if prior != i64::from(status) {
                return Err(Error::Conflict);
            }
            return Ok(());
        }
        let transport:Option<String>=sqlx::query_scalar("SELECT e.transport_status FROM executions e JOIN native_dispatch_attempts a ON a.execution_id=e.id WHERE e.id=?").bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
        if !matches!(
            transport.as_deref(),
            Some("SendIntentRecorded" | "Responded" | "Interrupted")
        ) {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO native_header_receipts VALUES(?,?)")
            .bind(execution)
            .bind(i64::from(status))
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        let requests=sqlx::query("SELECT r.account_id,r.settlement_revision,r.accounted_total,r.state FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.execution_id=? AND d.unit='requests'").bind(execution).fetch_all(&mut **tx).await.map_err(storage)?;
        for request in requests {
            let revision: i64 = request.get(1);
            let target: i64 = request.get(2);
            let state: String = request.get(3);
            if revision == 0 {
                Self::settle_in(tx, execution, &request.get::<String, _>(0), 1, 1).await?;
            } else if target != 1 || state != "Settled" {
                return Err(Error::InvariantViolation);
            }
        }
        sqlx::query("UPDATE executions SET transport_status='Responded',usage_status=CASE WHEN usage_status='Complete' THEN usage_status ELSE 'Partial' END WHERE id=?").bind(execution).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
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

    #[tokio::test]
    async fn final_receipt_failure_rolls_back_new_facts_but_keeps_prior_header_progress() {
        use crate::response_contract::parse_chat_response;
        for headers in [false, true] {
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
            if headers {
                store.record_native_headers(&claim, 200).await.unwrap();
            }
            sqlx::raw_sql("CREATE TRIGGER fail_final_receipt BEFORE INSERT ON native_final_receipts BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.pool).await.unwrap();
            let response=parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
            assert!(matches!(
                store.record_native_response(&claim, 200, &response).await,
                Err(Error::Storage)
            ));
            let counts:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM native_final_receipts),(SELECT count(*) FROM inference_evidence),(SELECT count(*) FROM execution_money_entries)").fetch_one(&store.pool).await.unwrap();
            assert_eq!(counts, (0, 0, 0));
            let header_count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM native_header_receipts")
                    .fetch_one(&store.pool)
                    .await
                    .unwrap();
            assert_eq!(header_count, i64::from(headers));
            assert_eq!(
                store.balance(&activity).await.unwrap(),
                if headers { (10, 1, 0) } else { (10, 0, 1) }
            );
            for id in &IDS[1..] {
                assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
            }
            sqlx::raw_sql("DROP TRIGGER fail_final_receipt")
                .execute(&store.pool)
                .await
                .unwrap();
            store
                .record_native_response(&claim, 200, &response)
                .await
                .unwrap();
            assert_eq!(
                store
                    .execution_money_total(&request.execution_id)
                    .await
                    .unwrap(),
                Some(3)
            );
            assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        }
    }
}
