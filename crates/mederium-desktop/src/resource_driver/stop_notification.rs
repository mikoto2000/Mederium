use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObservationStopCause {
    BudgetDormant,
    Halted(Option<Error>),
}

pub(crate) type StopNotificationSink =
    Box<dyn Fn(ObservationStopNotice) -> Result<(), ()> + Send + Sync>;

#[cfg_attr(
    not(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev")))),
    allow(dead_code)
)]
pub(crate) struct ObservationStopNotice {
    world_name: Option<String>,
    place_name: Option<String>,
    #[cfg_attr(
        not(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev")))),
        allow(dead_code)
    )]
    target: Option<ObservationStopTarget>,
    reason: Option<Error>,
}

#[cfg_attr(
    not(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev")))),
    allow(dead_code)
)]
impl ObservationStopNotice {
    #[cfg(all(feature = "app-shell", not(feature = "diagnostic-dev")))]
    pub(crate) const TITLE: &str = "Mederium — 観察が停止しました";

    #[cfg(any(test, all(feature = "app-shell", not(feature = "diagnostic-dev"))))]
    pub(crate) fn target(&self) -> Option<&ObservationStopTarget> {
        self.target.as_ref()
    }

    pub(crate) fn reason_label(reason: Option<Error>) -> &'static str {
        match reason {
            Some(Error::ConnectionTimedOut) => "接続先の応答がタイムアウトしました。",
            Some(
                Error::TurnCommunicationFailed
                | Error::ConnectionNetworkUnavailable
                | Error::ConnectionAddressUnresolved
                | Error::ConnectionRouteChanged
                | Error::ConnectionRouteBlocked,
            ) => "接続先との通信を継続できませんでした。",
            Some(Error::TurnResponseInvalid) => "接続先の応答が想定の形式に適合しませんでした。",
            Some(Error::TurnRetriesExhausted) => "生成の再試行が上限に達しました。",
            Some(Error::TurnRetryEndUnconfirmed) => "前の要求の終了を確認できませんでした。",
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
        }
    }

    pub(crate) fn body(&self) -> String {
        let reason = Self::reason_label(self.reason);
        let prefix = self
            .world_name
            .as_ref()
            .map(|name| name.chars().filter(|c| !c.is_control()).collect::<String>())
            .filter(|name| !name.trim().is_empty())
            .map_or_else(String::new, |name| format!("世界『{name}』："));
        let place = self
            .place_name
            .as_ref()
            .map(|name| name.chars().filter(|c| !c.is_control()).collect::<String>())
            .filter(|name| !name.trim().is_empty())
            .map_or_else(String::new, |name| format!("場『{name}』："));
        format!("{prefix}{place}{reason}アプリで停止理由を確認してください。")
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ObservationStopTarget {
    world_id: String,
    place_id: String,
    run_generation: String,
}

/// An owned notification is delivered only after its operation releases the
/// driver state and, if it has one, its exclusive lease.
pub(super) struct DeferredStop<'a> {
    sink: Option<&'a StopNotificationSink>,
    notice: Option<ObservationStopNotice>,
}

impl Drop for DeferredStop<'_> {
    fn drop(&mut self) {
        if let (Some(sink), Some(notice)) = (self.sink, self.notice.take()) {
            let _ = sink(notice);
        }
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(super) fn defer_stop(&self) -> DeferredStop<'_> {
        DeferredStop {
            sink: self.stop_notifications.as_ref(),
            notice: None,
        }
    }

    pub(super) fn observation_order(&self) -> std::sync::MutexGuard<'_, ()> {
        self.observation_order
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    /// Explicit requests close admission under this same short synchronous fence.
    /// Any clock or ledger result still applies, even if the fence suppresses its notice.
    pub(super) fn transition_observation<T>(
        &self,
        state: &mut DriverState<D>,
        effect: &mut DeferredStop<'_>,
        transition: impl FnOnce(&mut DriverState<D>) -> T,
    ) -> T {
        let _order = self.observation_order();
        let observing = state.run.may_dispatch()
            && self.admission.permit().is_current()
            && state.observed_epoch == self.epoch.load(Ordering::Acquire);
        let result = transition(state);
        if observing {
            let cause = match state.run.state() {
                RunState::Dormant => ObservationStopCause::BudgetDormant,
                RunState::Stopped | RunState::Paused | RunState::Error => {
                    ObservationStopCause::Halted(state.last_error)
                }
                _ => return result,
            };
            #[cfg(any(
                test,
                all(windows, feature = "app-shell", not(feature = "diagnostic-dev"))
            ))]
            if matches!(cause, ObservationStopCause::Halted(_)) {
                state.tray_stop = Some(cause);
            }
            // A speculative budget retry does not re-arm the same cause.
            if state.observation_stop != Some(cause) {
                state.observation_stop = Some(cause);
                if effect.sink.is_some() {
                    let reason = match cause {
                        ObservationStopCause::BudgetDormant => Some(Error::BudgetInsufficient),
                        ObservationStopCause::Halted(reason) => reason,
                    };
                    effect.notice = Some(ObservationStopNotice {
                        world_name: state.observation_world_name.clone(),
                        place_name: state.observation_place_name.clone(),
                        target: state.observation_scope.as_ref().map(|scope| {
                            ObservationStopTarget {
                                world_id: scope.world_id.as_str().into(),
                                place_id: scope.place_id.as_str().into(),
                                run_generation: state.observation_generation.to_string(),
                            }
                        }),
                        reason,
                    });
                }
            }
        }
        result
    }

    pub(super) async fn observe_observation_clock(
        &self,
        state: &mut DriverState<D>,
        reading: ClockReading,
        effect: &mut DeferredStop<'_>,
    ) -> Result<bool, Error> {
        let clock = state.clock.as_mut().ok_or(Error::Conflict)?;
        if self.store.resources().observe_clock(clock, reading).await? == ClockStatus::Trusted {
            return Ok(true);
        }
        self.transition_observation(state, effect, |state| {
            if state.run.run_intent() {
                state.last_error = Some(Error::AccountingReviewRequired);
            }
            state.run.sleep();
            self.cancel();
        });
        self.persist(state).await?;
        Ok(false)
    }
}
