use super::*;
use crate::{
    generation2::TurnReceipt, resource_gateway::ResourceGatewayFailure as Failure,
    response_contract::ResultFailure, transport::TransportFailure,
};

struct Outcome(Result<ResourceTurnOutcome, Error>);

impl ResourceCycleBackend for Outcome {
    async fn execute(
        &self,
        _: &mut ResourceClockSession,
        _: &mut (dyn RandomSource + Send),
        _: SignalPermit,
        _: ResourceFlight,
        _: watch::Receiver<bool>,
    ) -> Result<ResourceTurnOutcome, Error> {
        match &self.0 {
            Ok(ResourceTurnOutcome::Completed { receipt, failure }) => {
                Ok(ResourceTurnOutcome::Completed {
                    receipt: receipt.clone(),
                    failure: *failure,
                })
            }
            Ok(ResourceTurnOutcome::Dormant) => Ok(ResourceTurnOutcome::Dormant),
            Err(error) => Err(*error),
            _ => unreachable!(),
        }
    }
}

fn completed(outcome: &str, failure: Option<Failure>) -> Outcome {
    Outcome(Ok(ResourceTurnOutcome::Completed {
        receipt: TurnReceipt {
            turn_id: "not-for-the-os".into(),
            number: 1,
            outcome: outcome.into(),
        },
        failure,
    }))
}

async fn recording_driver() -> (
    Arc<ResourceDriver<Time, Random>>,
    Arc<SyncMutex<Vec<ObservationStopNotice>>>,
) {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let notices = Arc::new(SyncMutex::new(Vec::new()));
    let output = Arc::clone(&notices);
    let driver = ResourceDriver::with_stop_notifications(
        Arc::new(store),
        Time(AtomicU64::new(0)),
        Random,
        Some(Box::new(move |notice| {
            output.lock().unwrap().push(notice);
        })),
    )
    .await
    .unwrap();
    (driver, notices)
}

fn network() -> Arc<PermitSignal> {
    let network = Arc::new(PermitSignal::new());
    network.activate();
    network
}

#[tokio::test]
async fn committed_stops_use_fixed_reasons_and_emit_once_per_running_edge() {
    let (driver, notices) = recording_driver().await;
    let network = network();
    for (index, (outcome, expected)) in [
        (
            completed(
                "failed",
                Some(Failure::Transport(TransportFailure::Connect)),
            ),
            "通信",
        ),
        (
            completed(
                "failed",
                Some(Failure::Transport(TransportFailure::TotalTimeout)),
            ),
            "タイムアウト",
        ),
        (
            completed("failed", Some(Failure::Result(ResultFailure::Malformed))),
            "応答",
        ),
        (Outcome(Err(Error::MemoryConfigurationBlocked)), "記憶"),
        (Outcome(Err(Error::AccountingReviewRequired)), "精算"),
        (Outcome(Err(Error::GateClosed)), "詳細不明"),
        (Outcome(Ok(ResourceTurnOutcome::Dormant)), "予算"),
    ]
    .into_iter()
    .enumerate()
    {
        driver.start_fixture(network.permit()).await.unwrap();
        let _ = driver.tick(&outcome).await;
        let status = driver.status().await;
        assert_ne!(status.lifecycle, "Running");
        let persisted: String = sqlx::query_scalar("SELECT lifecycle FROM checkpoint")
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
        assert_eq!(status.lifecycle, persisted);
        for _ in 0..2 {
            let _ = driver.status().await;
            assert!(driver.tick(&outcome).await.unwrap().is_none());
        }
        let got = notices.lock().unwrap();
        assert_eq!(got.len(), index + 1);
        assert!(got[index].body().contains(expected));
        assert!(!got[index].body().contains("not-for-the-os"));
    }
}

#[tokio::test]
async fn initial_waiting_silence_and_manual_controls_do_not_notify() {
    let (driver, notices) = recording_driver().await;
    let network = network();
    assert!(driver
        .tick(&Outcome(Err(Error::GateClosed)))
        .await
        .unwrap()
        .is_none());
    driver.start_fixture(network.permit()).await.unwrap();
    driver
        .tick(&completed("silent", None))
        .await
        .unwrap()
        .unwrap();
    assert!(driver
        .tick(&Outcome(Err(Error::GateClosed)))
        .await
        .unwrap()
        .is_none());
    assert_eq!(driver.status().await.lifecycle, "Running");
    for command in [ResourceControl::Pause, ResourceControl::Stop] {
        driver.control(command, true).await.unwrap();
        assert!(driver
            .tick(&Outcome(Err(Error::Storage)))
            .await
            .unwrap()
            .is_none());
        driver.start_fixture(network.permit()).await.unwrap();
    }
    assert!(driver.request_shutdown());
    assert!(driver
        .tick(&Outcome(Err(Error::GateClosed)))
        .await
        .unwrap()
        .is_none());
    assert!(notices.lock().unwrap().is_empty());
}
