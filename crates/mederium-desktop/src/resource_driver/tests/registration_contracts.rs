#[cfg(windows)]
mod tls {
    use super::super::*;
    use crate::{
        catalog::AgentDto,
        resource_gateway::{
            tests::{loopback::Loopback, LOCAL_TLS_LOCK},
            tls_fixture::FixedServer,
            ResourceGateway, ResourceGatewayFailure,
        },
        resource_ledger::{ResidentAssessmentState, ResourceResidentView, WorldConfiguration},
        resource_model::TokenModelSetting,
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
        transport::{tls_contract::Certificates, TransportLimits},
    };
    use mederium_domain::resources::world::Cycle;
    struct TlsAssessment {
        agent: String,
        root: reqwest::Certificate,
    }
    impl ResourceStoppedBackend for TlsAssessment {
        type Output = ResourceResidentView;
        async fn execute(
            self,
            store: &Arc<Generation2Store>,
            clock: &mut ResourceClockSession,
            admission: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<Self::Output, ResourceGatewayFailure> {
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            let mut gateway = ResourceGateway::new(
                store,
                &Loopback,
                &Loopback,
                &now,
                TransportLimits {
                    connect: std::time::Duration::from_secs(2),
                    body_idle: std::time::Duration::from_secs(2),
                    total: std::time::Duration::from_secs(5),
                    max_body: 16384,
                },
            );
            gateway.test_root = Some(self.root);
            native::execute_stamina_with_gateway(
                store,
                &gateway,
                &self.agent,
                clock,
                admission,
                flight,
                cancel,
            )
            .await
        }
    }
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_registration_assesses_once_even_when_valid_usage_is_unknown_or_overrun(
    ) {
        let _tls = LOCAL_TLS_LOCK.lock().await;
        let cert = Certificates::create_for_host("api.openai.com");
        let mut server = FixedServer::stamina_product(&cert.directory);
        for case in 0..3 {
            let (store, signal) = crate::resource_binding::tests::fixture().await;
            let catalog = store.catalog().await.unwrap();
            let world = catalog.world.unwrap();
            let connection = &catalog.connections[0];
            let mut profile = catalog.profiles[0].clone();
            profile.max_output = 16;
            store.save_profile(profile.clone()).await.unwrap();
            store
                .save_token_model(
                    &uuid::Uuid::new_v4().to_string(),
                    TokenModelSetting {
                        profile_id: profile.id.clone(),
                        profile_revision: 2,
                        connection_revision: 1,
                        revision: 1,
                        model_name: "Fixed model".into(),
                        adapter: "OpenAIResponses".into(),
                        input_method: "OpenAIExactInputTokens".into(),
                        total_output_confirmed: true,
                        evidence_source: "fixed localhost fixture".into(),
                        reasoning: Default::default(),
                    },
                )
                .await
                .unwrap();
            store
                .resources()
                .configure(
                    &uuid::Uuid::new_v4().to_string(),
                    &world.id,
                    0,
                    WorldConfiguration {
                        policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                        cycle: Cycle::Manual,
                        timezone: "UTC".into(),
                        alert_enabled: true,
                        alert_threshold: 20,
                    },
                    1000,
                )
                .await
                .unwrap();
            sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let route = RouteSnapshot::new(
                &connection.url,
                &["127.0.0.1:443".parse().unwrap()],
                "fixture",
                Some(1),
            )
            .unwrap();
            let routes = RouteConsentService::new();
            let review = routes
                .review(store.native_catalog(), &connection.id, 1, &route, 0)
                .await
                .unwrap();
            routes
                .approve_generation2(
                    &store,
                    &uuid::Uuid::new_v4().to_string(),
                    &review.review_id,
                    PlaintextConsent::Denied,
                    &route,
                    1,
                )
                .await
                .unwrap();
            let store = Arc::new(store);
            let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
                .await
                .unwrap();
            let agent = AgentDto {
                id: uuid::Uuid::new_v4().to_string(),
                world_id: world.id.clone(),
                name: "registered".into(),
                markdown: " ".into(),
                revision: 0,
                model_profile_id: Some(profile.id.clone()),
                icon_data_url: None,
            };
            let command = uuid::Uuid::new_v4().to_string();
            let result = driver
                .register_resident_fixture(
                    &command,
                    agent.clone(),
                    true,
                    true,
                    TlsAssessment {
                        agent: agent.id.clone(),
                        root: cert.root(),
                    },
                    ResourceNetworkSession::fixture(signal.permit()),
                )
                .await
                .unwrap();
            assert_eq!(result.assessment_state, "Assessed");
            assert!(!result.replayed);
            assert_eq!(result.preparation_required, case == 1);
            if case == 1 {
                let unknown:i64=sqlx::query_scalar("SELECT count(*) FROM resource_usage_facts WHERE status='Unknown' AND total IS NULL")
                    .fetch_one(&store.resources().pool).await.unwrap();
                assert_eq!(unknown, 1);
            }
            let resident = store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(resident.state, ResidentAssessmentState::Assessed);
            assert_eq!(resident.energy.unwrap().raw(), 100000);
            assert_eq!(
                resident.energy.unwrap().level().value(),
                3,
                "empty SOUL must receive a real valid level3"
            );
            let replay = driver
                .register_resident(&command, agent.clone(), true, true)
                .await
                .unwrap();
            assert!(replay.replayed);
            assert_eq!(replay.assessment_state, "Assessed");
            for (query, expected) in [
                ("SELECT count(*) FROM resource_metadata_claims", 0),
                ("SELECT count(*) FROM resource_dispatch_claims", 1),
                ("SELECT count(*) FROM stamina_attempts", 1),
            ] {
                let n: i64 = sqlx::query_scalar(query)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
                assert_eq!(n, expected);
            }
            let tokens = store.resources().world(&world.id).await.unwrap().unwrap();
            assert_eq!(
                (tokens.consumed, tokens.held),
                match case {
                    0 => (40, 0),
                    1 => (0, 0), // No settlement until official usage is resolved.
                    _ => (1200, 0),
                }
            );
            assert_eq!(driver.status().await.lifecycle, "Paused");
            assert!(!driver.status().await.run_intent);
            drop(driver);
            Arc::try_unwrap(store).ok().unwrap().close().await;
        }
        server.finish();
    }
}

#[tokio::test]
async fn pending_registration_is_atomic_and_missing_configuration_never_counts_or_runs() {
    use super::*;
    let store = Arc::new(Generation2Store::memory().await.unwrap());
    store
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let mut agent = store.catalog().await.unwrap().agents.remove(0);
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    let command = uuid::Uuid::new_v4().to_string();
    sqlx::raw_sql("CREATE TRIGGER fail_pending BEFORE INSERT ON resource_residents BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&store.resources().pool).await.unwrap();
    assert_eq!(
        driver
            .register_resident(&command, agent.clone(), true, true)
            .await
            .err(),
        Some(Error::Storage)
    );
    assert_eq!(store.catalog().await.unwrap().agents.len(), 3);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_commands WHERE id=?")
            .bind(&command)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    sqlx::raw_sql("DROP TRIGGER fail_pending")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let receipt = driver
        .register_resident(&command, agent, true, true)
        .await
        .unwrap();
    assert_eq!(receipt.assessment_state, "Pending");
    assert!(receipt.preparation_required);
    for query in [
        "SELECT count(*) FROM resource_metadata_claims",
        "SELECT count(*) FROM resource_dispatch_claims",
        "SELECT count(*) FROM stamina_attempts",
    ] {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(query)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
    assert!(!driver.status().await.run_intent);
    assert!(!driver.status().await.busy);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn manual_usage_confirmation_does_not_write_connection_isolation() {
    use super::*;
    let (store, old, _, _) = crate::resource_stamina_retry::tests::failed_fixture().await;
    let store = Arc::new(store);
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    let issues_before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_connection_issues")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let review = driver
        .review_usage_confirmation(
            old.generation_id(),
            crate::resource_player::PlayerUsageEvidence {
                input: "900".into(),
                output: "600".into(),
            },
        )
        .await
        .unwrap();
    let command = uuid::Uuid::new_v4().to_string();
    sqlx::raw_sql("CREATE TRIGGER fail_issue BEFORE INSERT ON resource_connection_issues BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&store.resources().pool).await.unwrap();
    let approved = driver
        .approve_usage_confirmation(&command, &review.review_id)
        .await
        .unwrap();
    assert_eq!(approved.execution_id, old.generation_id());
    let history = store
        .resources()
        .usage_history(old.generation_id())
        .await
        .unwrap();
    assert_eq!(history.last().unwrap().total, Some(1500));
    sqlx::raw_sql("DROP TRIGGER fail_issue")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let receipt = driver
        .approve_usage_confirmation(&command, &review.review_id)
        .await
        .unwrap();
    assert_eq!(receipt.execution_id, old.generation_id());
    assert_eq!(
        store
            .resources()
            .usage_history(old.generation_id())
            .await
            .unwrap()
            .len(),
        2
    );
    let issues_after: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_connection_issues")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(issues_after, issues_before);
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(after, before);
    assert!(!driver.status().await.run_intent);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

async fn registration_preflight_lifecycle_case(power: bool) {
    use super::*;
    use crate::{
        resource_ledger::{ResourceResidentView, WorldConfiguration},
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
    };
    use mederium_domain::resources::world::Cycle;
    type Callback = Arc<SyncMutex<Option<Box<dyn Fn() + Send + Sync>>>>;
    struct EventTime(Callback);
    impl Clock for EventTime {
        fn monotonic_millis(&self) -> u64 {
            0
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            if let Some(event) = self.0.lock().unwrap().take() {
                event();
            }
            Ok(1)
        }
    }
    struct CountBackend(Arc<AtomicU64>);
    impl ResourceStoppedBackend for CountBackend {
        type Output = ResourceResidentView;
        async fn execute(
            self,
            _: &Arc<Generation2Store>,
            _: &mut ResourceClockSession,
            _: SignalPermit,
            _: ResourceFlight,
            _: watch::Receiver<bool>,
        ) -> Result<Self::Output, crate::resource_gateway::ResourceGatewayFailure> {
            self.0.fetch_add(1, Ordering::AcqRel);
            Err(Error::GateClosed.into())
        }
    }
    let (store, network) = crate::resource_binding::tests::fixture().await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let connection = &catalog.connections[0];
    store
        .resources()
        .configure(
            &uuid::Uuid::new_v4().to_string(),
            &world.id,
            0,
            WorldConfiguration {
                policy: Policy::capped(10000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: true,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let route = RouteSnapshot::new(
        &connection.url,
        &["8.8.8.8:443".parse().unwrap()],
        "fixture",
        Some(1),
    )
    .unwrap();
    let routes = RouteConsentService::new();
    let review = routes
        .review(store.native_catalog(), &connection.id, 1, &route, 0)
        .await
        .unwrap();
    routes
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::Denied,
            &route,
            1,
        )
        .await
        .unwrap();
    let store = Arc::new(store);
    let event: Callback = Arc::new(SyncMutex::new(None));
    let driver = ResourceDriver::new(store.clone(), EventTime(event.clone()), Random)
        .await
        .unwrap();
    let weak = Arc::downgrade(&driver);
    *event.lock().unwrap() = Some(Box::new(move || {
        let driver = weak.upgrade().unwrap();
        if power {
            driver.notify_power(true);
            driver.notify_power(false);
        } else {
            driver.admission.close();
        }
    }));
    let mut agent = catalog.agents[0].clone();
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    let entered = Arc::new(AtomicU64::new(0));
    let receipt = driver
        .register_resident_fixture(
            &uuid::Uuid::new_v4().to_string(),
            agent,
            true,
            true,
            CountBackend(entered.clone()),
            ResourceNetworkSession::fixture(network.permit()),
        )
        .await
        .unwrap();
    assert_eq!(receipt.assessment_state, "Pending");
    assert_eq!(
        entered.load(Ordering::Acquire),
        0,
        "resumed power cannot reactivate this preflight's paid work"
    );
    assert!(!driver.status().await.run_intent);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn native_power_change_during_registration_preflight_cannot_reopen_paid_work() {
    registration_preflight_lifecycle_case(true).await;
}
#[tokio::test]
async fn pause_during_registration_preflight_cannot_reopen_paid_admission() {
    registration_preflight_lifecycle_case(false).await;
}

mod compatible_http {
    use super::super::*;
    use crate::transport::{ModelEndpoint, RawWire, TransportFailure};
    use crate::{
        catalog::{AgentDto, PlaceDto},
        network_observation::{
            AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork,
        },
        resource_gateway::{ResourceGateway, ResourceGatewayFailure},
        resource_ledger::{ResidentAssessmentState, ResourceResidentView, WorldConfiguration},
        resource_model::TokenModelSetting,
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
    };
    use mederium_domain::resources::world::Cycle;
    use std::{net::SocketAddr, time::Duration};
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

    fn compatible_gateway<'a, C: Fn() -> Result<ClockReading, Error>>(
        store: &'a Generation2Store,
        now: &'a C,
        wire: &Arc<CompatibleWire>,
    ) -> ResourceGateway<'a, Loopback, Loopback, C> {
        let mut gateway = ResourceGateway::new(store, &Loopback, &Loopback, now, native::limits());
        if cfg!(feature = "experiment-dev") || wire.correction_case.starts_with("timeout-") {
            gateway.test_wire = Some(wire.clone());
        }
        gateway
    }

    mod companion_observation;
    mod model_format;

    struct Loopback;
    impl AddressResolver for Loopback {
        async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
            panic!("literal loopback should not need DNS")
        }
    }
    impl NetworkSource for Loopback {
        async fn epoch(&self) -> Result<String, ObservationFailure> {
            Ok("test-epoch".into())
        }
        async fn observe(
            &self,
            addresses: &[SocketAddr],
            interface: Option<u32>,
        ) -> Result<ObservedNetwork, ObservationFailure> {
            assert!(addresses.iter().all(|address| address.ip().is_loopback()));
            Ok(ObservedNetwork {
                identity: "test-loopback".into(),
                epoch: "test-epoch".into(),
                interface,
                prefixes: Vec::new(),
            })
        }
    }
    struct Assessment(String, Arc<CompatibleWire>);
    impl ResourceStoppedBackend for Assessment {
        type Output = ResourceResidentView;

        async fn execute(
            self,
            store: &Arc<Generation2Store>,
            clock: &mut ResourceClockSession,
            admission: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<Self::Output, ResourceGatewayFailure> {
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            let gateway = compatible_gateway(store, &now, &self.1);
            let outcome = native::execute_stamina_with_gateway(
                store, &gateway, &self.0, clock, admission, flight, cancel,
            )
            .await;
            assert!(
                outcome.is_ok(),
                "assessment failed: {:?}",
                outcome.as_ref().err()
            );
            if outcome.is_ok() {
                crate::resource_binding::tests::set_test_short_capacity(store, &self.0, 12_000)
                    .await;
            }
            outcome
        }
    }

    use crate::resource_turn_runner::TurnRetryPolicy;
    struct CycleBackend<'a>(
        &'a Arc<Generation2Store>,
        &'a Arc<CompatibleWire>,
        TurnRetryPolicy,
    );
    impl ResourceCycleBackend for CycleBackend<'_> {
        async fn execute(
            &self,
            clock: &mut ResourceClockSession,
            random: &mut (dyn mederium_engine::RandomSource + Send),
            admission: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<ResourceTurnOutcome, Error> {
            let reading = clock.observed_reading().ok_or(Error::GateClosed)?;
            let now = || Ok(reading);
            let gateway = compatible_gateway(self.0, &now, self.1);
            native::run_cycle_with_gateway(
                self.0, &gateway, admission, &flight, clock, random, cancel, self.2,
            )
            .await
        }
    }
    struct Lottery;
    impl mederium_engine::RandomSource for Lottery {
        fn next_u64(&mut self) -> Result<u64, Error> {
            Ok(u64::MAX)
        }
    }

    struct CountedLottery(Arc<std::sync::atomic::AtomicUsize>);
    impl mederium_engine::RandomSource for CountedLottery {
        fn next_u64(&mut self) -> Result<u64, Error> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(u64::MAX)
        }
    }

    #[tokio::test]
    async fn approved_unauthenticated_chat_registers_stamina_and_publishes_speech_without_input_count(
    ) {
        Box::pin(exercise_compatible_http("OpenAIChatCompletions", 500)).await;
    }

    #[tokio::test]
    async fn approved_compatible_responses_assesses_stamina_and_publishes_speech_without_input_count(
    ) {
        Box::pin(exercise_compatible_http("OpenAIResponses", 2)).await;
    }

    #[tokio::test]
    async fn compatible_recovery_keeps_unknown_and_retries_stamina_for_both_formats() {
        for adapter in ["OpenAIResponses", "OpenAIChatCompletions"] {
            let fixture = compatible_fixture(adapter, true).await;
            let catalog = fixture.store.catalog().await.unwrap();
            Box::pin(check_recovery(
                &fixture.store,
                &fixture.signal,
                &fixture.wire,
                &catalog.agents[0],
                &catalog.profiles[0].id,
                &catalog.connections[0].id,
            ))
            .await;
            fixture.stop_server.send(()).unwrap();
            assert_eq!(fixture.server.await.unwrap(), 4);
        }
    }

    async fn check_recovery(
        store: &Generation2Store,
        signal: &Arc<PermitSignal>,
        wire: &Arc<CompatibleWire>,
        agent: &AgentDto,
        profile: &str,
        connection: &str,
    ) {
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut clock = store.resources().clock_session().await.unwrap();
        store
            .resources()
            .observe_clock(&mut clock, now().unwrap())
            .await
            .unwrap();
        let gateway = compatible_gateway(store, &now, wire);
        let (_sender, cancel) = watch::channel(false);
        let draft = store
            .prepare_initial_stamina_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        let original = draft.generation_id().to_owned();
        let reserved = store
            .resources()
            .begin_stamina(draft.postpaid_stamina_preparation(1).unwrap(), &clock, 1000)
            .await
            .unwrap();
        assert!(gateway
            .execute_stamina(
                draft,
                &reserved,
                &signal.permit(),
                &mut clock,
                cancel.clone()
            )
            .await
            .is_err());
        assert!(
            store
                .resources()
                .resource_connection_hold(connection)
                .await
                .unwrap()
                .unwrap()
                .active
        );
        assert!(store
            .prepare_stamina_retry(
                &agent.id,
                &original,
                signal.permit(),
                &clock,
                now().unwrap()
            )
            .await
            .is_err());
        assert!(matches!(
            store
                .prepare_resource_probe(profile, 32, signal.permit(), &clock, now().unwrap())
                .await,
            Err(Error::ProbeContextLimitRequired)
        ));
        for success in [false, true] {
            let review = store
                .prepare_resource_probe(profile, 4096, signal.permit(), &clock, now().unwrap())
                .await
                .unwrap();
            assert_eq!(review.review().budget.max_metadata_requests, 0);
            let (_, probe) = review
                .approve(
                    store,
                    &uuid::Uuid::new_v4().to_string(),
                    &clock,
                    now().unwrap(),
                )
                .await
                .unwrap();
            let outcome = gateway
                .execute_probe(probe.unwrap(), &signal.permit(), &mut clock, cancel.clone())
                .await;
            assert_eq!(outcome.is_ok(), success, "{outcome:?}");
            assert_eq!(
                store
                    .resources()
                    .resource_connection_hold(connection)
                    .await
                    .unwrap()
                    .unwrap()
                    .active,
                !success
            );
        }
        let probes: (i64, i64) = sqlx::query_as(
            "SELECT count(DISTINCT e.id), count(c.execution_id) FROM resource_executions e
              LEFT JOIN resource_dispatch_claims c ON c.execution_id=e.id WHERE e.scope='ConnectionTest'",
        ).fetch_one(&store.resources().pool).await.unwrap();
        assert_eq!(probes, (2, 2));
        let retries: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_turn_retries")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(retries, 0);
        let preview = store
            .prepare_stamina_retry(
                &agent.id,
                &original,
                signal.permit(),
                &clock,
                now().unwrap(),
            )
            .await
            .unwrap();
        let (receipt, retry) = preview
            .approve(
                store,
                &uuid::Uuid::new_v4().to_string(),
                &clock,
                now().unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(receipt.execution_id, original);
        gateway
            .execute_stamina_retry(retry.unwrap(), &signal.permit(), &mut clock, cancel)
            .await
            .unwrap();
        assert_eq!(
            store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .state,
            ResidentAssessmentState::Assessed
        );
        assert_eq!(
            store
                .resources()
                .world(&agent.world_id)
                .await
                .unwrap()
                .unwrap()
                .consumed,
            12
        );
        let old_total = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT total FROM resource_effective_usage WHERE execution_id=?",
        )
        .bind(&original)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!(old_total, None);
        let held: i64 = sqlx::query_scalar("SELECT sum(held) FROM resource_probe_holds")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(held, 4096);
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_counts")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
    }

    struct CompatibleWire {
        responses: bool,
        recover: bool,
        correction_case: &'static str,
        retry_signal: std::sync::OnceLock<Arc<PermitSignal>>,
        state: std::sync::Mutex<CompatibleWireState>,
        accepted: AtomicU64,
        responses_written: AtomicU64,
    }

    struct CompatibleWireState {
        script: std::array::IntoIter<&'static str, 4>,
        requests: i64,
        first_decisions: std::collections::BTreeMap<String, (serde_json::Value, String)>,
        retry_wire: Option<Vec<u8>>,
        targeted_requests: usize,
        disable_retry_scenario: bool,
    }

    impl RawWire for CompatibleWire {
        fn before_send(
            &self,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
            Box::pin(async {
                if self.correction_case == "timeout-stop-before-wire"
                    && self.state.lock().unwrap().retry_wire.is_some()
                {
                    self.retry_signal.get().unwrap().invalidate();
                }
            })
        }

        fn respond(
            &self,
            endpoint: ModelEndpoint,
            body: &[u8],
        ) -> Result<(u16, Vec<u8>), TransportFailure> {
            let Self {
                responses,
                recover,
                correction_case,
                state,
                ..
            } = self;
            let (responses, recover, correction_case) = (*responses, *recover, *correction_case);
            assert_eq!(
                endpoint,
                if responses {
                    ModelEndpoint::Responses
                } else {
                    ModelEndpoint::ChatCompletions
                }
            );
            let mut state = state.lock().unwrap();
            let request_bytes = body;
            let CompatibleWireState {
                script,
                requests,
                first_decisions,
                retry_wire,
                targeted_requests,
                disable_retry_scenario,
            } = &mut *state;
            *requests += 1;
            let requests = *requests;
            let body: serde_json::Value = serde_json::from_slice(body).unwrap();
            assert_eq!(body["model"], "mock-local");
            let messages = if responses {
                assert_eq!(body["store"], false);
                assert!(body["max_output_tokens"]
                    .as_u64()
                    .is_some_and(|limit| limit > 0));
                &body["input"]
            } else {
                &body["messages"]
            };
            let content = messages[1]["content"].as_str().unwrap();
            if recover && requests == 1 {
                // Lose the response to the original, already-dispatched assessment.
                return Err(TransportFailure::Connect);
            }
            let is_probe = content == "こんにちは。";
            if recover {
                assert_eq!(is_probe, requests == 2 || requests == 3);
            }
            let input: serde_json::Value = if is_probe {
                assert!(!messages.to_string().contains("own SOUL"));
                serde_json::Value::Null
            } else {
                serde_json::from_str(content).unwrap()
            };
            if matches!(correction_case, "unknown" | "limit-with-unknown")
                && input["name"] == "correction-2"
                && input["currentActivity"].is_string()
            {
                return Err(TransportFailure::Connect);
            }
            let observation_case = *disable_retry_scenario
                || correction_case.starts_with("format-steps-")
                || correction_case.starts_with("format-utterance-steps-")
                || matches!(
                    correction_case,
                    "format-retry"
                        | "format-utterance"
                        | "format-utterance-at-cap"
                        | "format-utterance-over-cap"
                        | "timeout-decision"
                        | "timeout-utterance"
                        | "timeout-repeat"
                        | "format-stop-during-wait"
                        | "format-settings-during-wait"
                        | "format-unknown-usage"
                        | "body-retry"
                        | "closed-before-headers"
                        | "closed-before-headers-utterance"
                        | "incomplete-retry"
                        | "http-429"
                        | "http-503"
                );
            let target = if correction_case.contains("utterance") || correction_case == "body-retry"
            {
                input["ownDecision"].is_object()
            } else {
                input["name"] == "correction-1"
                    && input["currentActivity"].is_string()
                    && input["ownDecision"].is_null()
            };
            let target = target && !*disable_retry_scenario;
            let initial = observation_case && target && retry_wire.is_none();
            if observation_case && target {
                *targeted_requests += 1;
                if let Some(original) = retry_wire.as_ref() {
                    assert_eq!(request_bytes, original.as_slice(), "{correction_case}");
                } else {
                    *retry_wire = Some(request_bytes.to_vec());
                }
                match correction_case {
                    "timeout-repeat" => return Err(TransportFailure::TotalTimeout),
                    "timeout-decision" | "timeout-utterance" if initial => {
                        return Err(TransportFailure::TotalTimeout)
                    }
                    "body-retry" if initial => {
                        return Ok((200, b"fixture incomplete body".to_vec()))
                    }
                    "closed-before-headers" | "closed-before-headers-utterance" if initial => {
                        return Err(TransportFailure::ConnectionInterrupted)
                    }
                    "http-429" if initial => return Ok((429, b"{}".to_vec())),
                    "http-503" if initial => return Ok((503, b"{}".to_vec())),
                    _ => {}
                }
            }
            let format_failures = correction_case
                .rsplit_once("-steps-")
                .map(|(_, count)| count.parse::<usize>().unwrap());
            let invalid_format =
                target && format_failures.is_some_and(|failures| *targeted_requests <= failures);
            let rating_response = input.as_array().map(|candidates| {
                let items: Vec<_> = candidates.iter().map(|candidate| {
                    serde_json::json!({"id": candidate["id"].as_str().unwrap(), "importance": 3})
                }).collect();
                serde_json::json!({"items": items}).to_string()
            });
            let text = if let Some(rating_response) = &rating_response {
                rating_response.as_str()
            } else if !correction_case.is_empty() {
                const VALID: &str = r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"fixture-valid","currentActivity":null,"activityKind":null}"#;
                let valid = if correction_case == "limit-silent" {
                    r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture-valid","currentActivity":null,"activityKind":null}"#
                } else {
                    VALID
                };
                const INVALID: &str = r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"fixture-invalid-unique","currentActivity":"sitting","activityKind":"REST"}"#;
                assert!(!content.contains("fixture-invalid-unique"));
                let system = messages[0]["content"].as_str().unwrap();
                let corrected = system.contains("現在の行動と同じ説明のまま")
                    || system.contains("規定のJSONを完成させてください");
                if let Some(name) = input["name"].as_str().filter(|_| {
                    input["currentActivity"].is_string() && input["ownDecision"].is_null()
                }) {
                    if corrected {
                        let (initial, initial_system): &(serde_json::Value, String) =
                            first_decisions.get(name).unwrap();
                        assert!(system.starts_with(initial_system));
                        let mut sent = body.clone();
                        sent[if responses { "input" } else { "messages" }][0]["content"] =
                            serde_json::json!(initial_system);
                        assert_eq!(&sent, initial);
                    } else if !observation_case {
                        assert!(first_decisions
                            .insert(name.to_owned(), (body.clone(), system.to_owned()))
                            .is_none());
                    }
                }
                if input.get("name").is_none() {
                    r#"{"staminaLevel":3,"reason":"fixture"}"#
                } else if input["ownDecision"].is_object() {
                    if correction_case == "limit-speech-failed"
                        || invalid_format
                        || (initial && correction_case.starts_with("format-utterance"))
                    {
                        ""
                    } else {
                        "Fixture utterance."
                    }
                } else if input["currentActivity"].is_null() {
                    assert!(!corrected);
                    r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":"sitting","activityKind":"NORMAL"}"#
                } else if corrected {
                    assert_eq!(input["currentActivity"], "sitting");
                    if matches!(correction_case, "failed" | "limit-then-activity") {
                        INVALID
                    } else {
                        valid
                    }
                } else if observation_case {
                    if invalid_format
                        || (initial
                            && matches!(
                                correction_case,
                                "format-retry"
                                    | "format-stop-during-wait"
                                    | "format-settings-during-wait"
                                    | "format-unknown-usage"
                            ))
                    {
                        "{}"
                    } else {
                        valid
                    }
                } else if (input["name"] == "correction-1" && correction_case != "all-valid")
                    || (matches!(correction_case, "multiple" | "limit-mixed")
                        && input["name"] == "correction-2")
                {
                    INVALID
                } else if correction_case == "mixed" && input["name"] == "correction-2" {
                    "{}"
                } else {
                    valid
                }
            } else if is_probe {
                "こんにちは。"
            } else {
                script.next().unwrap_or_else(|| {
                if input.get("ownMemorySource").is_some() {
                    "庭で会話した。"
                } else {
                    r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"庭を眺める","currentActivity":null,"activityKind":null}"#
                }
            })
            };
            let mut response = if responses {
                serde_json::json!({
                    "status": "completed",
                    "output": [{"type":"message","role":"assistant","status":"completed",
                        "content":[{"type":"output_text","text":text}]}],
                    "usage": {"input_tokens":9,"output_tokens":3,"total_tokens":12}
                })
            } else {
                serde_json::json!({
                    "choices": [{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],
                    "usage": {"prompt_tokens":9,"completion_tokens":3,"total_tokens":12}
                })
            };
            if responses
                && input["name"] == "correction-1"
                && input["currentActivity"].is_string()
                && input["ownDecision"].is_null()
            {
                let system = messages[0]["content"].as_str().unwrap();
                let corrected = system.contains("現在の行動と同じ説明のまま")
                    || system.contains("規定のJSONを完成させてください");
                let truncate = match correction_case {
                    "limit"
                    | "limit-then-activity"
                    | "limit-mixed"
                    | "limit-unknown"
                    | "limit-with-unknown"
                    | "limit-budget"
                    | "limit-silent"
                    | "limit-speech-failed" => !corrected,
                    "limit-repeat" => true,
                    "activity-then-limit" => corrected,
                    _ => false,
                };
                if truncate {
                    let limit = body["max_output_tokens"].as_i64().unwrap();
                    response = serde_json::json!({
                        "status":"incomplete",
                        "output":[{"type":"reasoning","summary":[{"text":"PRIVATE_REASONING_SENTINEL"}]}],
                        "usage":{"input_tokens":9,"output_tokens":limit,"total_tokens":9+limit,
                            "output_tokens_details":{"reasoning_tokens":limit}}
                    });
                    if correction_case != "limit-unknown" {
                        response["incomplete_details"] =
                            serde_json::json!({"reason":"max_output_tokens"});
                    }
                }
            }
            if initial && correction_case == "incomplete-retry" {
                if responses {
                    response["status"] = serde_json::json!("incomplete");
                    response["incomplete_details"] =
                        serde_json::json!({"reason":"max_output_tokens"});
                } else {
                    response["choices"][0]["finish_reason"] = serde_json::json!("length");
                }
            }
            if (recover && requests == 2) || (initial && correction_case == "format-unknown-usage")
            {
                response.as_object_mut().unwrap().remove("usage");
            }
            Ok((200, response.to_string().into_bytes()))
        }
    }

    struct CompatibleFixture {
        store: Generation2Store,
        signal: Arc<PermitSignal>,
        wire: Arc<CompatibleWire>,
        stop_server: tokio::sync::oneshot::Sender<()>,
        server: tokio::task::JoinHandle<i64>,
    }

    async fn compatible_fixture(adapter: &'static str, recover: bool) -> CompatibleFixture {
        compatible_fixture_with_correction(adapter, recover, "").await
    }

    async fn compatible_fixture_with_correction(
        adapter: &'static str,
        recover: bool,
        correction_case: &'static str,
    ) -> CompatibleFixture {
        compatible_fixture_in(
            Generation2Store::memory().await.unwrap(),
            adapter,
            recover,
            correction_case,
        )
        .await
    }

    async fn compatible_fixture_in(
        store: Generation2Store,
        adapter: &'static str,
        recover: bool,
        correction_case: &'static str,
    ) -> CompatibleFixture {
        let responses = adapter == "OpenAIResponses";
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop_server, mut server_stop) = tokio::sync::oneshot::channel::<()>();
        let script = [
            r#"{"staminaLevel":3,"reason":"fixture"}"#,
            r#"{"wantsToSpeak":true,"speakingDesire":70,"reason":"庭を楽しむ","currentActivity":null,"activityKind":null}"#,
            "庭で話しましょう。",
            r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"庭を眺める","currentActivity":null,"activityKind":null}"#,
        ].into_iter();
        let wire = Arc::new(CompatibleWire {
            responses,
            recover,
            correction_case,
            retry_signal: Default::default(),
            accepted: AtomicU64::new(0),
            responses_written: AtomicU64::new(0),
            state: std::sync::Mutex::new(CompatibleWireState {
                script,
                requests: 0,
                first_decisions: Default::default(),
                retry_wire: None,
                targeted_requests: 0,
                disable_retry_scenario: false,
            }),
        });
        let server_wire = wire.clone();
        let server = tokio::spawn(async move {
            loop {
                let (socket, _) = tokio::select! {
                    accepted = listener.accept() => accepted.unwrap(),
                    _ = &mut server_stop => return server_wire.state.lock().unwrap().requests,
                };
                if cfg!(feature = "experiment-dev") {
                    panic!("DEV raw fixture unexpectedly opened a socket");
                }
                server_wire.accepted.fetch_add(1, Ordering::Relaxed);
                tokio::time::timeout(Duration::from_secs(5), async {
                    let mut socket = BufReader::new(socket);
                    let mut line = String::new();
                    socket.read_line(&mut line).await.unwrap();
                    let path = if responses {
                        "responses"
                    } else {
                        "chat/completions"
                    };
                    assert!(
                        line == format!("POST /v1/{path} HTTP/1.1\r\n"),
                        "unexpected compatible fixture request line"
                    );
                    let mut size = None;
                    loop {
                        line.clear();
                        assert!(socket.read_line(&mut line).await.unwrap() > 0);
                        if line == "\r\n" {
                            break;
                        }
                        let header = line.to_ascii_lowercase();
                        assert!(!header.starts_with("authorization:"));
                        if let Some(value) = header.strip_prefix("content-length:") {
                            size = Some(value.trim().parse::<usize>().unwrap());
                        }
                    }
                    let mut body = vec![0; size.unwrap()];
                    socket.read_exact(&mut body).await.unwrap();
                    let endpoint = if responses { ModelEndpoint::Responses } else { ModelEndpoint::ChatCompletions };
                    let Ok((status, response)) = server_wire.respond(endpoint, &body) else {
                        // The entire POST was read. Send a FIN without HTTP response headers.
                        socket.shutdown().await.unwrap();
                        return;
                    };
                    socket
                        .write_all(
                            format!(
                                "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                response.len() + usize::from(response == b"fixture incomplete body"),
                            ).as_bytes(),
                        )
                        .await
                        .unwrap();
                    socket.write_all(&response).await.unwrap();
                    server_wire.responses_written.fetch_add(1, Ordering::Relaxed);
                }).await.expect("compatible loopback request exceeded its deadline");
            }
        });
        let url = format!("http://{address}/v1");
        let (store, signal) = crate::resource_binding::tests::fixture_with_url(store, &url).await;
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let connection = &catalog.connections[0];
        let mut profile = catalog.profiles[0].clone();
        profile.model_id = "mock-local".into();
        // Keep the long scheduler/postpaid regression independent of the
        // narrow-context pressure contract tested with its own fixture.
        if !recover && correction_case.is_empty() {
            profile.context_limit = 32_768;
        }
        store.save_profile(profile.clone()).await.unwrap();
        store
            .save_token_model(
                &uuid::Uuid::new_v4().to_string(),
                TokenModelSetting {
                    profile_id: profile.id.clone(),
                    profile_revision: 2,
                    connection_revision: 1,
                    revision: 1,
                    model_name: "Local mock".into(),
                    adapter: adapter.into(),
                    input_method: "Unavailable".into(),
                    total_output_confirmed: false,
                    evidence_source: "loopback fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                0,
                WorldConfiguration {
                    policy: Policy::capped(10, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            store
                .prepare_initial_stamina_draft(&catalog.agents[0].id, signal.permit())
                .await,
            Err(Error::RouteApprovalRequired)
        ));
        let route = RouteSnapshot::new(&url, &[address], "test-loopback", Some(1)).unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), &connection.id, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();

        assert!(wire.retry_signal.set(signal.clone()).is_ok());
        CompatibleFixture {
            store,
            signal,
            wire,
            stop_server,
            server,
        }
    }

    #[tokio::test]
    async fn decision_correction_only_resends_affected_residents_in_the_same_turn() {
        exercise_decision_corrections(
            &[
                ("single", 1, true),
                ("multiple", 2, true),
                ("mixed", 0, false),
                ("unknown", 0, false),
                ("budget", 0, false),
                ("failed", 1, false),
                ("limit", 1, true),
                ("limit-repeat", 1, false),
                ("limit-then-activity", 1, false),
                ("activity-then-limit", 1, false),
                ("limit-mixed", 2, true),
                ("limit-unknown", 0, false),
                ("limit-with-unknown", 0, false),
                ("limit-budget", 0, false),
                ("limit-silent", 1, true),
                ("limit-speech-failed", 1, false),
                ("all-valid", 0, true),
            ],
            false,
        )
        .await;
    }

    #[tokio::test]
    async fn normal_observation_retries_invalid_decision_on_a_new_execution() {
        exercise_decision_corrections(
            &[
                ("format-retry", 1, true),
                ("format-utterance", 1, true),
                ("incomplete-retry", 1, true),
                ("format-unknown-usage", 1, true),
                ("single", 1, true),
                ("limit", 1, true),
            ],
            true,
        )
        .await;
    }

    #[tokio::test]
    async fn normal_observation_stops_when_the_previous_request_has_no_terminal_evidence() {
        exercise_decision_corrections(
            &[
                ("timeout-decision", 0, false),
                ("timeout-utterance", 0, false),
            ],
            true,
        )
        .await;
        if !cfg!(feature = "experiment-dev") {
            exercise_decision_corrections(&[("body-retry", 0, false)], true).await;
        }
    }

    #[cfg(not(feature = "experiment-dev"))]
    #[tokio::test]
    async fn normal_observation_stops_when_peer_closes_before_response_headers() {
        exercise_decision_corrections(
            &[
                ("closed-before-headers", 0, false),
                ("closed-before-headers-utterance", 0, false),
            ],
            true,
        )
        .await;
    }

    #[tokio::test]
    async fn normal_observation_accounts_for_failed_utterances_before_retry() {
        exercise_decision_corrections(
            &[
                ("format-utterance-at-cap", 0, false),
                ("format-utterance-over-cap", 1, true),
            ],
            true,
        )
        .await;
    }

    #[tokio::test]
    async fn normal_observation_follows_all_three_slots_and_distinguishes_exhaustion() {
        exercise_decision_corrections(
            &[
                ("format-steps-2", 2, true),
                ("format-steps-3", 3, true),
                ("format-steps-4", 3, false),
                ("format-utterance-steps-2", 2, true),
                ("format-utterance-steps-3", 3, true),
                ("format-utterance-steps-4", 3, false),
                ("http-429", 0, false),
                ("http-503", 0, false),
            ],
            true,
        )
        .await;
    }

    #[tokio::test]
    async fn normal_observation_cancels_a_wait_or_rejects_changed_budget() {
        exercise_decision_corrections(
            &[
                ("format-stop-during-wait", 0, false),
                ("format-settings-during-wait", 0, false),
            ],
            true,
        )
        .await;
    }

    async fn exercise_decision_corrections(cases: &[(&'static str, usize, bool)], normal: bool) {
        for &(case, corrections, valid) in cases {
            let CompatibleFixture {
                store,
                signal,
                wire,
                stop_server,
                server,
            } = compatible_fixture_with_correction(
                if case.starts_with("format-utterance")
                    || matches!(case, "body-retry" | "closed-before-headers-utterance")
                {
                    "OpenAIChatCompletions"
                } else {
                    "OpenAIResponses"
                },
                false,
                case,
            )
            .await;
            let catalog = store.catalog().await.unwrap();
            let world = catalog.world.unwrap();
            let profile = &catalog.profiles[0];
            let store = Arc::new(store);
            let balance = store.resources().world(&world.id).await.unwrap().unwrap();
            store
                .resources()
                .configure(
                    &uuid::Uuid::new_v4().to_string(),
                    &world.id,
                    balance.revision,
                    WorldConfiguration {
                        policy: Policy::capped(
                            match case {
                                "budget" => 108,
                                "limit-budget" => 617,
                                "format-utterance-at-cap" => 120,
                                "format-utterance-over-cap" => 121,
                                _ => 100_000,
                            },
                            Cycle::Manual,
                        )
                        .unwrap(),
                        cycle: Cycle::Manual,
                        timezone: "UTC".into(),
                        alert_enabled: false,
                        alert_threshold: 20,
                    },
                    1000,
                )
                .await
                .unwrap();
            let draws = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let driver = ResourceDriver::new(
                store.clone(),
                Time(AtomicU64::new(0)),
                CountedLottery(draws.clone()),
            )
            .await
            .unwrap();
            let mut residents = Vec::new();
            for index in 0..3 {
                let id = format!("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa0{index}");
                let agent = AgentDto {
                    id: id.clone(),
                    world_id: world.id.clone(),
                    name: format!("correction-{index}"),
                    markdown: " ".into(),
                    revision: 0,
                    model_profile_id: Some(profile.id.clone()),
                    icon_data_url: None,
                };
                let result = driver
                    .register_resident_fixture(
                        &uuid::Uuid::new_v4().to_string(),
                        agent,
                        true,
                        true,
                        Assessment(id.clone(), wire.clone()),
                        ResourceNetworkSession::fixture(signal.permit()),
                    )
                    .await
                    .unwrap();
                assert_eq!(result.assessment_state, "Assessed");
                residents.push(id);
            }
            store
                .save_place(PlaceDto {
                    id: uuid::Uuid::new_v4().to_string(),
                    world_id: world.id.clone(),
                    name: "fixture".into(),
                    markdown: "fixture".into(),
                    revision: 0,
                })
                .await
                .unwrap();
            for id in &residents {
                store
                    .accept_resource_change(
                        &uuid::Uuid::new_v4().to_string(),
                        crate::resource_management::ResourceChange::Member {
                            agent_id: id.clone(),
                            present: true,
                            revision: 1,
                        },
                        1,
                        1,
                    )
                    .await
                    .unwrap();
                store.apply_resource_management_boundary().await.unwrap();
            }
            driver.start_fixture(signal.permit()).await.unwrap();
            let baseline = Box::pin(driver.tick(&CycleBackend(
                &store,
                &wire,
                TurnRetryPolicy::LimitedDecisionCorrections,
            )))
            .await
            .unwrap();
            assert!(
                matches!(baseline, Some(ResourceTurnOutcome::Completed { receipt, failure: None }) if receipt.outcome == "silent"),
                "{case}"
            );
            assert_eq!(draws.load(Ordering::Relaxed), 0);
            driver.time.0.store(180_000, Ordering::Release);
            let backend = CycleBackend(
                &store,
                &wire,
                if normal {
                    TurnRetryPolicy::Observation
                } else {
                    TurnRetryPolicy::LimitedDecisionCorrections
                },
            );
            let mut tick = Box::pin(driver.tick(&backend));
            let mut waited = Vec::new();
            let outcome = if normal {
                let wait_for_retries = async {
                    loop {
                        tokio::time::sleep(Duration::from_millis(5)).await;
                        let Some(TurnTiming::RetryWaiting {
                            attempt,
                            maximum,
                            remaining_ms,
                        }) = driver.status().await.turn_timing
                        else {
                            continue;
                        };
                        if waited.last() == Some(&attempt) {
                            continue;
                        }
                        let delay = crate::resource_turn_runner::RETRY_DELAYS
                            [usize::from(attempt - 1)] as u64;
                        assert_eq!(maximum, 3);
                        assert!(
                            (delay * 1000 - 200..=delay * 1000).contains(&remaining_ms),
                            "{case}"
                        );
                        assert_eq!(usize::from(attempt), waited.len() + 1);
                        waited.push(attempt);
                        if case == "format-stop-during-wait" {
                            driver.control(ResourceControl::Stop, false).await.unwrap();
                            assert!(driver.status().await.turn_timing.is_none());
                            continue;
                        }
                        if case == "format-settings-during-wait" {
                            let budget = store.resources().world(&world.id).await.unwrap().unwrap();
                            store
                                .resources()
                                .configure(
                                    &uuid::Uuid::new_v4().to_string(),
                                    &world.id,
                                    budget.revision,
                                    WorldConfiguration {
                                        policy: Policy::capped(200_000, Cycle::Manual).unwrap(),
                                        cycle: Cycle::Manual,
                                        timezone: "UTC".into(),
                                        alert_enabled: false,
                                        alert_threshold: 20,
                                    },
                                    1000,
                                )
                                .await
                                .unwrap();
                        }
                        let before = wire.state.lock().unwrap().requests;
                        tokio::time::pause();
                        tokio::time::advance(Duration::from_millis(
                            remaining_ms.saturating_sub(200),
                        ))
                        .await;
                        assert_eq!(wire.state.lock().unwrap().requests, before);
                        tokio::time::advance(Duration::from_millis(250)).await;
                        tokio::time::resume();
                    }
                };
                tokio::select! {
                    outcome = &mut tick => outcome.unwrap(),
                    () = wait_for_retries => unreachable!(),
                }
            } else {
                tick.await.unwrap()
            };
            if normal {
                let expected_waits = if matches!(
                    case,
                    "format-stop-during-wait"
                        | "format-settings-during-wait"
                        | "format-utterance-at-cap"
                ) {
                    1
                } else {
                    corrections
                };
                assert_eq!(waited.len(), expected_waits, "{case}");
            }
            if case == "format-utterance-at-cap" {
                assert!(
                    matches!(outcome, Some(ResourceTurnOutcome::Dormant)),
                    "{outcome:?}"
                );
                let total = store
                    .resources()
                    .world(&world.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .consumed;
                assert_eq!(total, 120);
                assert_eq!(draws.load(Ordering::Relaxed), 1);
                let sent: i64 = sqlx::query_scalar("SELECT count(*) FROM observation_generation_retries r JOIN resource_dispatch_claims c ON c.execution_id=r.execution_id")
                    .fetch_one(&store.resources().pool).await.unwrap();
                assert_eq!(sent, 0);
                stop_server.send(()).unwrap();
                assert_eq!(server.await.unwrap(), 10);
                continue;
            }
            let Some(ResourceTurnOutcome::Completed { receipt, failure }) = outcome else {
                panic!("{case}: unexpected outcome {outcome:?}");
            };
            assert_eq!(
                receipt.outcome,
                match (case, valid) {
                    ("limit-silent", _) => "silent",
                    ("format-stop-during-wait", _) => "interrupted",
                    (_, true) => "spoken",
                    _ => "failed",
                },
                "{case}: {failure:?}"
            );
            assert_eq!(failure.is_none(), valid);
            let links: Vec<(String, String, String, String)> = sqlx::query_as(
                "WITH links AS (
                   SELECT turn_id,agent_id,original_execution_id,execution_id FROM resource_decision_corrections
                   UNION ALL SELECT x.turn_id,x.agent_id,r.previous_execution_id,r.execution_id
                     FROM observation_generation_retries r JOIN generation2_turn_executions x ON x.execution_id=r.root_execution_id
                 )
                 SELECT d.agent_id,o.id,n.id,d.turn_id FROM links d
                 JOIN resource_executions o ON o.id=d.original_execution_id
                 JOIN resource_executions n ON n.id=d.execution_id AND n.turn_id=o.turn_id
                 JOIN resource_effective_usage uo ON uo.execution_id=o.id AND (?1 OR uo.total>=12)
                 JOIN resource_effective_usage un ON un.execution_id=n.id AND (?1 OR un.total>=12)
                 ORDER BY d.agent_id",
            )
            .bind(normal)
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
            assert_eq!(links.len(), corrections, "{case}");
            let evidence: Vec<(String, i64, i64, i64)> = sqlx::query_as(
                "SELECT l.basis,l.sent_limit,u.total,json_extract(u.evidence,'$.reported.reasoningOutput')
                 FROM resource_decision_output_limits l
                 JOIN resource_effective_usage u ON u.execution_id=l.execution_id",
            )
            .fetch_all(&store.resources().pool)
            .await
            .unwrap();
            let expected = match case {
                "limit-repeat" => 2,
                "limit" | "limit-then-activity" | "limit-mixed" | "activity-then-limit" => 1,
                "limit-with-unknown" | "limit-budget" | "limit-silent" | "limit-speech-failed" => 1,
                _ => 0,
            };
            assert_eq!(evidence.len(), expected, "{case}");
            for (basis, limit, total, reasoning) in evidence {
                assert_eq!(basis, "Explicit");
                assert_eq!(total, 9 + limit);
                assert_eq!(reasoning, limit);
            }
            for (index, (agent, original, correction, turn)) in links.iter().enumerate() {
                if !case.contains("utterance") && case != "body-retry" {
                    assert_eq!(agent, &residents[if normal { 1 } else { index + 1 }]);
                }
                assert_ne!(original, correction);
                assert_eq!(turn, &receipt.turn_id);
            }
            if normal {
                let unknown_end = case.starts_with("timeout-")
                    || case.starts_with("closed-before-headers")
                    || case == "body-retry";
                if unknown_end {
                    assert!(
                        matches!(
                            failure,
                            Some(ResourceGatewayFailure::Admission(
                                Error::TurnRetryEndUnconfirmed
                            ))
                        ),
                        "{case}: {failure:?}"
                    );
                }
                if case.ends_with("-steps-4") {
                    assert!(
                        matches!(
                            failure,
                            Some(ResourceGatewayFailure::Admission(
                                Error::TurnRetriesExhausted
                            ))
                        ),
                        "{case}: {failure:?}"
                    );
                }
                let facts: Vec<(String, Option<i64>, Option<i64>)> = sqlx::query_as(
                    "SELECT c.status,u.total,a.delta FROM resource_executions e
                     JOIN resource_communication_facts c ON c.execution_id=e.id
                     JOIN resource_effective_usage u ON u.execution_id=e.id
                     LEFT JOIN resource_account_versions a ON a.execution_id=e.id
                       AND a.usage_revision=u.revision AND a.account='World'
                     WHERE e.turn_id=?",
                )
                .bind(&receipt.turn_id)
                .fetch_all(&store.resources().pool)
                .await
                .unwrap();
                assert_eq!(
                    facts
                        .iter()
                        .filter(|fact| fact.1.is_none())
                        .map(|fact| fact.0.as_str())
                        .collect::<Vec<_>>(),
                    if unknown_end {
                        vec!["Interrupted"]
                    } else if case == "format-unknown-usage" {
                        vec!["Response"]
                    } else if case.starts_with("http-") {
                        vec!["Response"]
                    } else {
                        vec![]
                    },
                    "{case}",
                );
                assert!(
                    facts.iter().all(|(_, total, delta)| total == delta),
                    "{case}"
                );
            }
            let iterations: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
            assert_eq!(iterations, 2);
            if case == "format-utterance-over-cap" {
                assert_eq!(
                    store
                        .resources()
                        .world(&world.id)
                        .await
                        .unwrap()
                        .unwrap()
                        .consumed,
                    132
                );
            }
            let count = wire.state.lock().unwrap().requests;
            if normal {
                let utterance = case.contains("utterance") || case == "body-retry";
                let expected = (if valid || utterance { 10 } else { 8 }) + corrections as i64;
                assert_eq!(count, expected, "{case}");
                assert_eq!(
                    draws.load(Ordering::Relaxed),
                    usize::from(valid || utterance),
                    "{case}"
                );
                if case == "format-steps-3" {
                    wire.state.lock().unwrap().disable_retry_scenario = true;
                    driver.time.0.store(360_000, Ordering::Release);
                    let continued = Box::pin(driver.tick(&backend)).await.unwrap();
                    assert!(
                        matches!(continued, Some(ResourceTurnOutcome::Completed { receipt: ref next, failure: None })
                        if next.outcome == "spoken" && next.number == receipt.number + 1),
                        "{continued:?}"
                    );
                    assert_eq!(draws.load(Ordering::Relaxed), 2);
                }
                stop_server.send(()).unwrap();
                server.await.unwrap();
                continue;
            }
            stop_server.send(()).unwrap();
            assert_eq!(server.await.unwrap(), count);
            assert_eq!(
                count,
                (if case == "limit-unknown" { 8 } else { 9 })
                    + corrections as i64
                    + i64::from((valid && case != "limit-silent") || case == "limit-speech-failed"),
                "{case}"
            );
        }
    }

    async fn exercise_compatible_http(adapter: &'static str, turns: i64) {
        let CompatibleFixture {
            store,
            signal,
            wire,
            stop_server,
            server,
        } = compatible_fixture(adapter, false).await;
        let mut catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let profile = catalog.profiles.remove(0);
        let store = Arc::new(store);
        let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Lottery)
            .await
            .unwrap();
        let agent = AgentDto {
            id: uuid::Uuid::new_v4().to_string(),
            world_id: world.id.clone(),
            name: "registered".into(),
            markdown: " ".into(),
            revision: 0,
            model_profile_id: Some(profile.id),
            icon_data_url: None,
        };
        let result = driver
            .register_resident_fixture(
                &uuid::Uuid::new_v4().to_string(),
                agent.clone(),
                true,
                true,
                Assessment(agent.id.clone(), wire.clone()),
                ResourceNetworkSession::fixture(signal.permit()),
            )
            .await
            .unwrap();
        let resident = store
            .resources()
            .resource_resident(&agent.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result.assessment_state, "Assessed");
        assert!(resident.state == ResidentAssessmentState::Assessed);
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (12, 0));
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
        store
            .save_place(PlaceDto {
                id: uuid::Uuid::new_v4().to_string(),
                world_id: world.id.clone(),
                name: "庭".into(),
                markdown: "小さな庭".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .accept_resource_change(
                &uuid::Uuid::new_v4().to_string(),
                crate::resource_management::ResourceChange::Member {
                    agent_id: agent.id.clone(),
                    present: true,
                    revision: 1,
                },
                1,
                1,
            )
            .await
            .unwrap();
        store.apply_resource_management_boundary().await.unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                balance.revision,
                WorldConfiguration {
                    policy: Policy::capped(100_000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        driver.start_fixture(signal.permit()).await.unwrap();
        let outcome = Box::pin(driver.tick(&CycleBackend(
            &store,
            &wire,
            TurnRetryPolicy::LimitedDecisionCorrections,
        )))
        .await
        .unwrap();
        assert!(
            matches!(
                outcome,
                Some(ResourceTurnOutcome::Completed { ref receipt, failure: None }) if receipt.outcome == "spoken"
            ),
            "{outcome:?}"
        );
        let timeline = store.player_snapshot().await.unwrap().timeline;
        assert!(timeline.iter().any(|event| event.speaker_id.as_deref()
            == Some(agent.id.as_str())
            && event.text == "庭で話しましょう。"));
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (36, 0));
        let energy = store
            .resources()
            .resource_resident(&agent.id)
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        let public_line = "庭で話しましょう。";
        let cost = mederium_domain::resources::energy::estimated_speech_tokens(public_line)
            * i64::from(mederium_domain::resources::energy::DEFAULT_BALANCE.units_per_speech_token);
        assert_eq!(energy.raw(), 100000 - cost);
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
        let memory = store
            .begin_resource_memory_job(&uuid::Uuid::new_v4().to_string(), &agent.id, true)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(memory.options().measurement_method, "LocalApproximation");
        let text = &memory.sources[0].text;
        for _ in 0..2 {
            let measured = store
                .prepare_resource_memory_meter(&memory.id, text, signal.permit())
                .await
                .unwrap();
            let crate::memory::MemoryCountPreparation::Cached(value) = measured else {
                panic!("compatible Memory measurement must complete locally");
            };
            assert!(value.tokens() > 0);
        }
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
        driver.time.0.store(180_000, Ordering::Release);
        let outcome = Box::pin(driver.tick(&CycleBackend(
            &store,
            &wire,
            TurnRetryPolicy::LimitedDecisionCorrections,
        )))
        .await
        .unwrap();
        assert!(
            matches!(
                outcome,
                Some(ResourceTurnOutcome::Completed { ref receipt, failure: None }) if receipt.outcome == "silent"
            ),
            "{outcome:?}"
        );
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(&memory.id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(status, "Committed");
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (60, 0));
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
        // More than a day of simulated time, using the same normal scheduler
        // and transport as the first spoken turn.
        for turn in 2..turns {
            driver
                .time
                .0
                .store(turn as u64 * 180_000, Ordering::Release);
            let outcome = Box::pin(driver.tick(&CycleBackend(
                &store,
                &wire,
                TurnRetryPolicy::LimitedDecisionCorrections,
            )))
            .await;
            let failure = match outcome {
                Ok(Some(ResourceTurnOutcome::Completed {
                    receipt,
                    failure: None,
                })) if receipt.outcome == "silent" => {
                    continue;
                }
                Ok(Some(ResourceTurnOutcome::Completed { receipt, failure })) => {
                    format!("completion={} failure={failure:?}", receipt.outcome)
                }
                Ok(Some(ResourceTurnOutcome::Dormant)) => "dormant".into(),
                Ok(Some(ResourceTurnOutcome::NeedsMemory { .. })) => "needs memory".into(),
                Ok(Some(ResourceTurnOutcome::EnergyRequestExceedsCapacity { .. })) => {
                    "energy request exceeds capacity".into()
                }
                Ok(None) => "no turn outcome".into(),
                Err(error) => format!("{error:?}"),
            };
            let latest_execution: Option<(i64, String)> = sqlx::query_as(
                "SELECT rowid, purpose FROM resource_executions ORDER BY rowid DESC LIMIT 1",
            )
            .fetch_optional(&store.resources().pool)
            .await
            .expect("read the compatible fixture execution ordinal and purpose");
            let server_state = if server.is_finished() {
                match server.await {
                    Ok(_) => "finished",
                    Err(error) if error.is_panic() => "panicked",
                    Err(_) => "cancelled",
                }
            } else {
                "running"
            };
            let accepted = wire.accepted.load(Ordering::Relaxed);
            let requests = wire.state.lock().unwrap().requests;
            let responses_written = wire.responses_written.load(Ordering::Relaxed);
            panic!(
                "turn {turn}: {failure}; fixture server={server_state}, accepted={accepted}, requests={requests}, responses_written={responses_written}, latest_execution={latest_execution:?}"
            );
        }
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        let persisted_turns: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(persisted_turns, turns);
        assert_eq!(balance.held, 0);
        assert!(balance.consumed >= (turns + 2) * 12);
        driver.control(ResourceControl::Stop, false).await.unwrap();
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                balance.revision,
                WorldConfiguration {
                    policy: Policy::capped(balance.consumed, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                driver.time.accounting_utc_seconds().unwrap() * 1000,
            )
            .await
            .unwrap();
        let requests_before_exhaustion = wire.state.lock().unwrap().requests;
        driver.start_fixture(signal.permit()).await.unwrap();
        assert_eq!(driver.status().await.lifecycle, "Dormant");
        assert!(Box::pin(driver.tick(&CycleBackend(
            &store,
            &wire,
            TurnRetryPolicy::LimitedDecisionCorrections
        )))
        .await
        .unwrap()
        .is_none());
        assert_eq!(
            wire.state.lock().unwrap().requests,
            requests_before_exhaustion
        );
        assert!(driver.status().await.run_intent);
        let capped = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!(capped.consumed, balance.consumed);
        driver
            .configure_world(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                capped.revision,
                crate::resource_player::PlayerWorldConfiguration {
                    mode: "Capped".into(),
                    limit: Some((balance.consumed + 1).to_string()),
                    cycle: "Manual".into(),
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
            )
            .await
            .unwrap();
        driver
            .time
            .0
            .store(turns as u64 * 180_000, Ordering::Release);
        let mut outcome = Box::pin(driver.tick(&CycleBackend(
            &store,
            &wire,
            TurnRetryPolicy::LimitedDecisionCorrections,
        )))
        .await
        .unwrap();
        let needs_memory_budget = matches!(outcome, Some(ResourceTurnOutcome::Dormant));
        if needs_memory_budget {
            assert!(
                turns > 2,
                "the no-pressure fixture must resume with one token"
            );
            let waiting = store.resources().world(&world.id).await.unwrap().unwrap();
            // The existing postpaid contract admits one request with a positive
            // balance. Only Memory can have consumed it before this turn.
            assert_eq!((waiting.consumed, waiting.held), (balance.consumed + 12, 0));
            let last_purpose: String = sqlx::query_scalar(
                "SELECT purpose FROM resource_executions ORDER BY rowid DESC LIMIT 1",
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
            assert_eq!(last_purpose, "Summary");
            let completed_turns: i64 = sqlx::query_scalar("SELECT count(*) FROM simulation_turns")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
            assert_eq!(completed_turns, turns);
            driver
                .configure_world(
                    &uuid::Uuid::new_v4().to_string(),
                    &world.id,
                    waiting.revision,
                    crate::resource_player::PlayerWorldConfiguration {
                        mode: "Capped".into(),
                        limit: Some((balance.consumed + 20_000).to_string()),
                        cycle: "Manual".into(),
                        timezone: "UTC".into(),
                        alert_enabled: false,
                        alert_threshold: 20,
                    },
                )
                .await
                .unwrap();
            outcome = Box::pin(driver.tick(&CycleBackend(
                &store,
                &wire,
                TurnRetryPolicy::LimitedDecisionCorrections,
            )))
            .await
            .unwrap();
        }
        assert!(
            matches!(
                outcome,
                Some(ResourceTurnOutcome::Completed { ref receipt, failure: None }) if receipt.outcome == "silent"
            ),
            "{outcome:?}"
        );
        let resumed = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!(
            resumed.consumed,
            balance.consumed + if needs_memory_budget { 24 } else { 12 }
        );
        let connection_issues: i64 =
            sqlx::query_scalar("SELECT count(*) FROM resource_connection_issues")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        assert_eq!(connection_issues, 0);
        let counts: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(counts, 0);
        stop_server.send(()).unwrap();
        let requests = server.await.unwrap();
        assert_eq!(resumed.consumed, requests * 12);
        let expected_connections = if cfg!(feature = "experiment-dev") {
            0
        } else {
            u64::try_from(requests).unwrap()
        };
        assert_eq!(wire.accepted.load(Ordering::Relaxed), expected_connections);
        assert_eq!(
            wire.responses_written.load(Ordering::Relaxed),
            expected_connections
        );
    }
}
