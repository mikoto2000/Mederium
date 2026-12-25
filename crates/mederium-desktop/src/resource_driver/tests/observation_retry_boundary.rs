use super::*;
use crate::{
    resource_fake_wire_tests::{limits, response, FixedNetwork},
    resource_gateway::ResourceGateway,
    resource_ledger::usage_report::UsageQuery,
    resource_turn_runner::TurnRetryPolicy,
    transport::{ModelEndpoint, RawWire, TransportFailure},
};
use std::{sync::Weak, time::Duration};

type Driver = ResourceDriver<Time, Random>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scenario {
    PartialInitial,
    PartialRetry,
    StopBeforePoll,
    WireOwnsOrder,
}

struct RetryWire {
    scenario: Scenario,
    driver: Weak<Driver>,
    sends: AtomicU64,
    before_retry: Notify,
    release_retry: Notify,
}
impl RawWire for RetryWire {
    fn before_send(&self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if self.scenario == Scenario::StopBeforePoll && self.sends.load(Ordering::Acquire) == 1
            {
                self.before_retry.notify_one();
                self.release_retry.notified().await;
            }
        })
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        _: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        assert_eq!(endpoint, ModelEndpoint::Responses);
        let send = self.sends.fetch_add(1, Ordering::AcqRel);
        let text = match send {
            0 => "{}",
            1 => {
                r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"fixture","currentActivity":null,"activityKind":null}"#
            }
            _ => panic!("unexpected wire poll"),
        };
        if send == 1 && self.scenario == Scenario::WireOwnsOrder {
            let driver = self.driver.upgrade().unwrap();
            assert!(
                matches!(
                    driver.observation_order.try_lock(),
                    Err(std::sync::TryLockError::WouldBlock)
                ),
                "the first retry wire poll must own the Stop order"
            );
        }
        let mut body: serde_json::Value =
            serde_json::from_slice(&response(text, 1800, 150)).unwrap();
        let partial = matches!(
            (self.scenario, send),
            (Scenario::PartialInitial, 0) | (Scenario::PartialRetry, 1)
        );
        body["usage"]["input_tokens_details"] = if partial {
            serde_json::json!({"cached_tokens":200,"cache_write_tokens":1024,
                "cache_write_tokens_details":{"ttl_30m_tokens":1024}})
        } else {
            serde_json::json!({"cached_tokens":200,"cache_write_tokens":1024,
                "cache_write_tokens_details":{"ttl_30m_tokens":724,"ttl_12h_tokens":300}})
        };
        Ok((200, serde_json::to_vec(&body).unwrap()))
    }

    fn response_delay(&self) -> Duration {
        if self.scenario == Scenario::WireOwnsOrder && self.sends.load(Ordering::Acquire) == 2 {
            let driver = self.driver.upgrade().unwrap();
            assert!(
                driver.observation_order.try_lock().is_ok(),
                "waiting for the response must release the Stop order"
            );
        }
        Duration::ZERO
    }
}

struct Cycle {
    store: Arc<Generation2Store>,
    wire: Arc<RetryWire>,
}
impl ResourceCycleBackend for Cycle {
    async fn execute(
        &self,
        clock: &mut ResourceClockSession,
        random: &mut (dyn RandomSource + Send),
        admission: SignalPermit,
        flight: ResourceFlight,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut gateway =
            ResourceGateway::new(&self.store, &FixedNetwork, &FixedNetwork, &now, limits());
        gateway.test_wire = Some(self.wire.clone());
        Box::pin(run_cycle_with_gateway(
            &self.store,
            &gateway,
            admission,
            &flight,
            clock,
            random,
            cancel,
            TurnRetryPolicy::Observation,
        ))
        .await
    }
}

async fn fixture(scenario: Scenario) -> (Arc<Driver>, Cycle) {
    let (store, signal, _) = crate::resource_binding::tests::assessed_fixture_with_interface(
        Generation2Store::memory().await.unwrap(),
        Some(7),
    )
    .await;
    let store = Arc::new(store);
    let driver = ResourceDriver::new(store.clone(), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    driver.start_fixture(signal.permit()).await.unwrap();
    let wire = Arc::new(RetryWire {
        scenario,
        driver: Arc::downgrade(&driver),
        sends: AtomicU64::new(0),
        before_retry: Notify::new(),
        release_retry: Notify::new(),
    });
    (driver, Cycle { store, wire })
}

async fn advance_retry_wait(driver: &Driver) {
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Some(TurnTiming::RetryWaiting { remaining_ms, .. }) =
                driver.status().await.turn_timing
            {
                tokio::time::pause();
                tokio::time::advance(Duration::from_millis(remaining_ms + 50)).await;
                tokio::time::resume();
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

fn assert_silent(outcome: Result<Option<ResourceTurnOutcome>, Error>) {
    assert!(
        matches!(outcome, Ok(Some(ResourceTurnOutcome::Completed { ref receipt, failure: None })) if receipt.outcome == "silent"),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn observation_retry_partial_responses_preserve_coverage_in_accounting_and_chart() {
    for scenario in [Scenario::PartialInitial, Scenario::PartialRetry] {
        let (driver, cycle) = fixture(scenario).await;
        let ledger = cycle.store.resources();
        let world = cycle.store.catalog().await.unwrap().world.unwrap();
        let before = ledger.world(&world.id).await.unwrap().unwrap();
        let (outcome, ()) =
            tokio::join!(Box::pin(driver.tick(&cycle)), advance_retry_wait(&driver));
        assert_silent(outcome);
        let (initial, retry): (String, String) = sqlx::query_as(
            "SELECT root_execution_id,execution_id FROM observation_generation_retries",
        )
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
        let (unknown, known) = if scenario == Scenario::PartialInitial {
            (initial, retry)
        } else {
            (retry, initial)
        };
        assert_eq!(ledger.usage_history(&unknown).await.unwrap()[0].total, None);
        assert_eq!(
            ledger.usage_history(&known).await.unwrap()[0].total,
            Some(1950)
        );
        let raw_total: i64 = sqlx::query_scalar(
            "SELECT json_extract(evidence,'$.reported.total') FROM resource_usage_facts WHERE execution_id=?",
        ).bind(&unknown).fetch_one(&ledger.pool).await.unwrap();
        assert_eq!(raw_total, 1950);
        let settled: Vec<(String, i64)> = sqlx::query_as(
            "SELECT execution_id,delta FROM resource_world_settlement_times WHERE execution_id IN (?,?)",
        ).bind(&unknown).bind(&known).fetch_all(&ledger.pool).await.unwrap();
        assert_eq!(settled, vec![(known.clone(), 1950)]);
        let chart = ledger
            .world_usage_chart(&world.id, &before.period_id)
            .await
            .unwrap();
        let total = (before.consumed + 1950).to_string();
        assert_eq!(chart.consumed, total);
        assert_eq!(chart.series.unwrap().points.last().unwrap().consumed, total);
        assert!(chart.pending);
        let query = UsageQuery {
            world_id: world.id,
            from_ms: "0".into(),
            to_ms: "2000".into(),
            connection_id: None,
            model_id: None,
            page: 0,
            page_size: 20,
        };
        let report = ledger.usage_report(&query).await.unwrap();
        let unknown_row = report
            .rows
            .iter()
            .find(|row| row.request_id == unknown)
            .unwrap();
        assert!(unknown_row.total.is_none() && unknown_row.budget_charged.is_none());
        let csv = String::from_utf8(ledger.usage_csv(&query).await.unwrap()).unwrap();
        let csv_total = |id: &str| {
            csv.lines()
                .find(|line| {
                    line.split(',')
                        .next()
                        .is_some_and(|field| field.trim_matches('"') == id)
                })
                .unwrap()
                .split(',')
                .nth(14)
                .unwrap()
                .trim_matches('"')
        };
        assert_eq!(csv_total(&unknown), "");
        assert_eq!(csv_total(&known), "1950");
        driver.control(ResourceControl::Stop, false).await.unwrap();
        assert_eq!(
            cycle
                .store
                .delete_world(&query.world_id, world.revision, || Ok(()))
                .await,
            Err(Error::AccountingReviewRequired),
        );
    }
}

#[tokio::test]
async fn observation_retry_first_wire_poll_owns_stop_order_only_while_polling() {
    let (driver, cycle) = fixture(Scenario::WireOwnsOrder).await;
    let (outcome, ()) = tokio::join!(Box::pin(driver.tick(&cycle)), advance_retry_wait(&driver));
    assert_silent(outcome);
    assert_eq!(cycle.wire.sends.load(Ordering::Acquire), 2);
}

#[tokio::test]
async fn observation_retry_stop_after_claim_before_wire_has_no_additional_send() {
    let (driver, cycle) = fixture(Scenario::StopBeforePoll).await;
    let ledger = cycle.store.resources();
    let stop = async {
        advance_retry_wait(&driver).await;
        tokio::time::timeout(Duration::from_secs(3), cycle.wire.before_retry.notified())
            .await
            .unwrap();
        let retry: String = sqlx::query_scalar(
            "SELECT retry.execution_id FROM observation_generation_retries retry
             JOIN resource_send_intents i USING(execution_id) JOIN resource_dispatch_claims c USING(execution_id)",
        ).fetch_one(&ledger.pool).await.unwrap();
        driver.control(ResourceControl::Stop, false).await.unwrap();
        cycle.wire.release_retry.notify_one();
        retry
    };
    let (outcome, retry) = tokio::join!(Box::pin(driver.tick(&cycle)), stop);
    assert!(
        matches!(outcome.unwrap(), Some(ResourceTurnOutcome::Completed { receipt, .. }) if receipt.outcome == "interrupted")
    );
    assert_eq!(cycle.wire.sends.load(Ordering::Acquire), 1);
    let proof: String = sqlx::query_scalar(
        "SELECT f.evidence FROM resource_transport_failures f JOIN resource_unsent_receipts n USING(execution_id)
         WHERE f.execution_id=?",
    ).bind(&retry).fetch_one(&ledger.pool).await.unwrap();
    assert_eq!(proof, "NotDispatched");
    assert!(ledger.usage_history(&retry).await.unwrap().is_empty());
}
