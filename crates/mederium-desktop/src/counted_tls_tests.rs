//! Explicit synthetic TLS integration. This module is never in a product build.
use crate::{
    dispatch_permit::DispatchPermit,
    inference_binding::exact_fixture,
    native_gateway::NativeGateway,
    network_observation::{AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork},
    route_consents::RouteConsentService,
    route_policy::{PlaintextConsent, RouteSnapshot},
    transport::{tls_contract::Certificates, TransportLimits},
};
use std::os::windows::process::CommandExt;
use std::{
    io::{BufRead, BufReader, Read},
    net::SocketAddr,
    process::{Child, Command, Stdio},
    time::Duration,
};
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Fixture;
impl DispatchPermit for Fixture {
    fn is_current(&self) -> bool {
        true
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}
impl AddressResolver for Fixture {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        assert_eq!((host, port), ("api.openai.com", 443));
        Ok(vec!["127.0.0.1:443".parse().unwrap()])
    }
}
impl NetworkSource for Fixture {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        Ok("fixture".into())
    }
    async fn observe(
        &self,
        _: &[SocketAddr],
        interface: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        Ok(ObservedNetwork {
            identity: "fixture".into(),
            epoch: "fixture".into(),
            interface,
            prefixes: vec![],
        })
    }
}
#[tokio::test]
#[ignore = "Explicit loopback:443 TLS + local OpenSSL/Python, no OS trust changes, no real LLM"]
async fn counted_tls_keeps_one_body_and_settles_only_one_generation_fee() {
    let certificates = Certificates::create_for_host("api.openai.com");
    let mut child = Server(
        Command::new("python")
            .arg(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/support/counted_tls_server.py"),
            )
            .arg(&certificates.directory)
            .arg("3")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
            .unwrap(),
    );
    let mut output = BufReader::new(child.0.stdout.take().unwrap());
    let mut ready = String::new();
    output.read_line(&mut ready).unwrap();
    assert_eq!(ready.trim(), "READY");
    use mederium_domain::budget::{
        BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit, RefillKind,
    };
    for (unit, expected_consumed) in [
        (BudgetUnit::Requests, 1),
        (BudgetUnit::Tokens, 40),
        (BudgetUnit::MoneyNanoUsd, 2),
    ] {
        let (store, connection_owner, _, activity) = exact_fixture().await;
        let crate::inference_binding::InferenceOwner::ConnectionTest { profile_id, .. } =
            connection_owner
        else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents[0].clone();
        agent.model_profile_id = Some(profile_id.clone());
        store.save_agent_dto(agent.clone()).await.unwrap();
        // Replace only the empty synthetic fixture account, never a user database.
        sqlx::query("UPDATE budget_account_definitions SET active=0,revision=revision+1 WHERE owner_kind='agent' AND agent_id=? AND active=1").bind(&agent.id).execute(&store.pool).await.unwrap();
        let own_activity = uuid::Uuid::new_v4().to_string();
        store
            .create_budget_account(
                &crate::budget_definitions::BudgetDefinition {
                    id: own_activity.clone(),
                    owner_kind: BudgetOwnerKind::Agent,
                    world_id: Some(agent.world_id.clone()),
                    agent_id: Some(agent.id.clone()),
                    timezone: "UTC".into(),
                    spec: BudgetAccountSpec {
                        scope: BudgetScope::Activity,
                        unit,
                        capacity: 100,
                        refill: RefillKind::Manual,
                    },
                },
                100,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE budget_accounts SET base_capacity=1,grant_total=1,revision=revision+1 WHERE id=?")
            .bind(&activity)
            .execute(&store.pool)
            .await
            .unwrap();
        let mut setting = store
            .model_contract_setting(&profile_id)
            .await
            .unwrap()
            .unwrap();
        setting.spec.pricing = crate::model_contract::PricingDto::Tokens {
            input_per_million: "0.000000002".into(),
            output_per_million: "0.000000008".into(),
            request_fee: "0".into(),
            cache: crate::model_contract::CachePricingDto::NoDiscount,
            rounding: "PerBucketCeilingNanoUsd".into(),
            all_charged_components_known: true,
            evidence: setting.spec.capabilities.clone(),
        };
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let owner = crate::inference_binding::InferenceOwner::Agent {
            agent_id: agent.id,
            turn_id: None,
        };
        let connection = store
            .catalog()
            .await
            .unwrap()
            .connections
            .into_iter()
            .find(|c| c.url == "https://api.openai.com/v1")
            .unwrap();
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let consents = RouteConsentService::new();
        let review = consents
            .review(&store, &connection.id, 2, &route, 2)
            .await
            .unwrap();
        consents
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                3,
            )
            .await
            .unwrap();
        let clock = || Ok(100);
        let mut gateway = NativeGateway::new(
            &store,
            &Fixture,
            &Fixture,
            &clock,
            TransportLimits {
                connect: Duration::from_secs(2),
                body_idle: Duration::from_secs(2),
                total: Duration::from_secs(5),
                max_body: 2048,
            },
        );
        gateway.test_root = Some(certificates.root());
        let request = mederium_engine::gateway::Request {
            execution_id: uuid::Uuid::new_v4().to_string(),
            purpose: mederium_engine::gateway::Purpose::Summary,
            input: "fictional sample only".into(),
            max_output: 16,
        };
        let (_keepalive, cancel) = tokio::sync::watch::channel(false);
        let prepared = gateway
            .prepare_with_count(&request, &owner, &Fixture, &Fixture, cancel.clone())
            .await
            .unwrap_or_else(|error| panic!("{error:?}"));
        let text = gateway
            .execute_with_flight_permit(prepared, &Fixture, &Fixture, cancel)
            .await
            .unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(text, "架空の庭です。");
        assert_eq!(store.balance(&activity).await.unwrap(), (1, 1, 0));
        assert_eq!(
            store.balance(&own_activity).await.unwrap(),
            (100, expected_consumed, 0)
        );
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(2)
        );
        let holds: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM reservations WHERE state IN ('Held','Unknown')",
        )
        .fetch_one(&store.pool)
        .await
        .unwrap();
        assert_eq!(holds, 0);
    }
    assert!(child.0.wait().unwrap().success());
    let mut markers = String::new();
    output.read_to_string(&mut markers).unwrap();
    assert_eq!(markers.matches("REQUEST_OK").count(), 6);
}
