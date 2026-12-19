use super::*;

pub(crate) type StopNotificationSink =
    Box<dyn Fn(ObservationStopNotice) -> Result<(), ()> + Send + Sync>;

#[cfg_attr(
    not(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev")))),
    allow(dead_code)
)]
pub(crate) struct ObservationStopNotice {
    world_name: Option<String>,
    reason: Option<Error>,
}

#[cfg_attr(
    not(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev")))),
    allow(dead_code)
)]
impl ObservationStopNotice {
    #[cfg(all(feature = "app-shell", not(feature = "diagnostic-dev")))]
    pub(crate) const TITLE: &str = "Mederium — 観察が停止しました";

    pub(crate) fn body(&self) -> String {
        let reason = match self.reason {
            Some(Error::ConnectionTimedOut) => "接続先の応答がタイムアウトしました。",
            Some(
                Error::TurnCommunicationFailed
                | Error::ConnectionNetworkUnavailable
                | Error::ConnectionAddressUnresolved
                | Error::ConnectionRouteChanged
                | Error::ConnectionRouteBlocked,
            ) => "接続先との通信を継続できませんでした。",
            Some(Error::TurnResponseInvalid) => "接続先の応答が想定の形式に適合しませんでした。",
            Some(Error::TurnResponseIncomplete) => "接続先の応答が途中で途切れました。",
            Some(
                Error::MemoryOrganizationFailed
                | Error::MemoryConfigurationBlocked
                | Error::MemoryCapacityExceeded
                | Error::MemoryBackgroundExceedsContext
                | Error::MemoryContextStillTooLarge,
            ) => "記憶整理を継続できませんでした。",
            Some(Error::BudgetInsufficient) => "世界のトークン予算が不足しています。",
            Some(Error::AccountingReviewRequired) => "利用量の精算または復旧の確認が必要です。",
            Some(Error::ProviderContextExceeded | Error::ModelContextExceeded) => {
                "接続先の文脈上限を超えました。"
            }
            Some(Error::TurnInterrupted) => "ターンの処理が中断されました。",
            Some(Error::Storage | Error::InvariantViolation | Error::Overflow) => {
                "内部エラーが発生しました。"
            }
            _ => "停止理由は詳細不明です。",
        };
        let prefix = self
            .world_name
            .as_ref()
            .map_or_else(String::new, |name| format!("世界『{name}』："));
        format!("{prefix}{reason}アプリで停止理由を確認してください。")
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    /// Sample while holding the state lock, before applying a Native transition.
    pub(super) fn observing(&self, state: &DriverState<D>) -> bool {
        state.run.may_dispatch() && self.admission.permit().is_current()
    }

    pub(super) async fn persist_observation_transition(
        &self,
        state: &DriverState<D>,
        was_observing: bool,
    ) -> Result<(), Error> {
        let saved = self.persist(state).await;
        let Some(sink) = self.stop_notifications.as_ref().filter(|_| was_observing) else {
            return saved;
        };
        let reason = match state.run.state() {
            RunState::Dormant => Some(Error::BudgetInsufficient),
            RunState::Stopped | RunState::Paused | RunState::Error => state.last_error,
            _ => return saved,
        };
        // A checkpoint write failure does not undo a stop in the live driver.
        // Avoid another storage read on that path and give the OS a safe cause.
        let (world_name, reason): (Option<String>, _) = if saved.is_ok() {
            let name = sqlx::query_scalar(
                "SELECT json_extract(data,'$.name') FROM worlds WHERE singleton=1",
            )
            .fetch_optional(&self.store.resources().pool)
            .await
            .ok()
            .flatten();
            (name, reason)
        } else {
            (None, reason.or(Some(Error::Storage)))
        };
        if !self.closing.load(Ordering::Acquire)
            && state.observed_epoch == self.epoch.load(Ordering::Acquire)
        {
            let world_name = world_name
                .map(|name| name.chars().filter(|c| !c.is_control()).collect::<String>())
                .filter(|name| !name.trim().is_empty());
            let _ = sink(ObservationStopNotice { world_name, reason });
        }
        saved
    }
}
