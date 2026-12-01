#[cfg(windows)]
mod tls {
    use super::super::*;
    use crate::{
        memory::{MemoryRecoveryChoice, MemoryRunOutcome, ResourceMemoryRecoveryGrant},
        resource_gateway::{
            tests::{loopback::Loopback, LOCAL_TLS_LOCK},
            tls_fixture::FixedServer,
            ResourceGateway, ResourceGatewayFailure,
        },
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
        transport::{tls_contract::Certificates, TransportLimits},
    };
    struct MemoryTlsWork {
        grant: ResourceMemoryRecoveryGrant,
        root: reqwest::Certificate,
        entered: Arc<tokio::sync::Notify>,
        release: Arc<tokio::sync::Notify>,
    }
    impl ResourceStoppedBackend for MemoryTlsWork {
        type Output = MemoryRunOutcome;
        async fn execute(
            self,
            store: &Arc<Generation2Store>,
            clock: &mut ResourceClockSession,
            _: SignalPermit,
            flight: ResourceFlight,
            cancel: watch::Receiver<bool>,
        ) -> Result<Self::Output, ResourceGatewayFailure> {
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            let active = self.grant.activate(store, clock, now()?).await?;
            self.entered.notify_one();
            self.release.notified().await;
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
            crate::memory::resource_runner::run_resource_memory_recovery(
                store, &gateway, active, &flight, clock, cancel,
            )
            .await
            .map_err(ResourceGatewayFailure::Admission)
        }
    }
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_memory_recovery_holds_the_driver_lease_and_applies_care_after_known_costs(
    ) {
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let (store, signal, clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let connection = store.catalog().await.unwrap().connections.remove(0);
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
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
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
            &store, &agents[0], &world, &clock,
        )
        .await;
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await;
        let driver = ResourceDriver::new(store, Time(AtomicU64::new(0)), Random)
            .await
            .unwrap();
        let review = driver
            .review_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                true,
            )
            .await
            .unwrap();
        driver
            .approve_memory_recovery(&uuid::Uuid::new_v4().to_string(), &review.review_id, true)
            .await
            .unwrap();
        let grant = driver
            .state
            .lock()
            .await
            .approved_memory_recovery
            .take()
            .unwrap()
            .grant
            .unwrap();
        let admission = grant.signal().clone();
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let network = Arc::new(PermitSignal::new());
        network.activate();
        let mut server = FixedServer::memory_recovery_cycle(&certificates.directory);
        let task = {
            let driver = driver.clone();
            let entered = entered.clone();
            let release = release.clone();
            let root = certificates.root();
            let session = ResourceNetworkSession::fixture(network.permit());
            tokio::spawn(async move {
                driver
                    .run_stopped(
                        MemoryTlsWork {
                            grant,
                            root,
                            entered,
                            release,
                        },
                        session,
                        admission,
                        true,
                    )
                    .await
            })
        };
        entered.notified().await;
        assert!(driver.status().await.busy);
        assert!(driver.state.lock().await.clock.is_none());
        assert!(matches!(
            driver
                .review_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 2 },
                    true
                )
                .await,
            Err(Error::Conflict)
        ));
        let care = uuid::Uuid::new_v4().to_string();
        assert_eq!(driver.care(&care, &world).await.unwrap().eligible, 2);
        let energy = driver
            .store
            .resources()
            .resource_resident(&agents[0])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        assert_eq!((energy.raw(), energy.held()), (100000, 549));
        assert_eq!(
            driver
                .store
                .resources()
                .pending_care_commands(&world)
                .await
                .unwrap()
                .len(),
            1
        );
        release.notify_one();
        assert!(matches!(
            task.await.unwrap().unwrap(),
            MemoryRunOutcome::Committed
        ));
        assert_eq!(
            driver
                .store
                .native_catalog()
                .memory_head(&agents[0])
                .await
                .unwrap()
                .revision,
            1
        );
        let energy = driver
            .store
            .resources()
            .resource_resident(&agents[0])
            .await
            .unwrap()
            .unwrap()
            .energy
            .unwrap();
        assert_eq!((energy.raw(), energy.held()), (100000, 549));
        assert!(driver
            .store
            .resources()
            .pending_care_commands(&world)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            driver
                .store
                .resources()
                .world(&world)
                .await
                .unwrap()
                .unwrap()
                .held,
            549
        );
        assert!(driver.state.lock().await.clock.is_some());
        assert!(driver.state.lock().await.session.is_none());
        let status = driver.status().await;
        assert!(!status.busy && !status.run_intent);
        assert_eq!(status.lifecycle, "Paused");
        driver.care(&care, &world).await.unwrap();
        assert_eq!(
            driver
                .store
                .resources()
                .resource_resident(&agents[0])
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .raw(),
            100000
        );
        server.finish();
    }
}
