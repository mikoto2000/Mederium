//! Narrow, read-only status for the Windows observation tray.
use super::*;
use crate::{resource_ledger::ResourceLedger, resource_player::administration};
use sqlx::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayStatus {
    NoWorld,
    Waiting,
    Processing,
    Pausing,
    Stopping,
    Paused,
    Stopped,
    Dormant,
    Halted(Option<Error>),
    Recovery,
    Closing,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TrayPause {
    driver: uuid::Uuid,
    scope: ObservationScope,
    epoch: u64,
    generation: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    epoch: u64,
    generation: u64,
    lifecycle: RunState,
    active: bool,
    pause_available: bool,
    halted: Option<ObservationStopCause>,
    closing: bool,
}

pub(crate) struct TrayProjection {
    stamp: Stamp,
    observed_scope: Option<ObservationScope>,
    pub(crate) place_name: Option<String>,
    pub(crate) world_name: Option<String>,
    pub(crate) turn: Option<i64>,
    pub(crate) status: TrayStatus,
    pub(crate) pause: Option<TrayPause>,
}

impl Stamp {
    fn status(self, has_world: bool, recovery: bool) -> TrayStatus {
        if self.closing {
            return TrayStatus::Closing;
        }
        if !has_world {
            return TrayStatus::NoWorld;
        }
        match self.lifecycle {
            RunState::Running if self.active => TrayStatus::Processing,
            RunState::Running => TrayStatus::Waiting,
            RunState::Dormant => TrayStatus::Dormant,
            RunState::Pausing => TrayStatus::Pausing,
            RunState::Stopping => TrayStatus::Stopping,
            RunState::Paused | RunState::Stopped | RunState::Error if recovery => {
                TrayStatus::Recovery
            }
            RunState::Paused | RunState::Stopped | RunState::Error => match self.halted {
                Some(ObservationStopCause::Halted(reason)) => TrayStatus::Halted(reason),
                _ if self.lifecycle == RunState::Error => TrayStatus::Halted(None),
                _ if self.lifecycle == RunState::Paused => TrayStatus::Paused,
                _ => TrayStatus::Stopped,
            },
        }
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    // Call with the state and observation-order fence held. Unlike status(), a
    // tray read leaves even the in-memory lifecycle and review handles alone.
    fn tray_stamp(&self, state: &DriverState<D>) -> Stamp {
        let epoch = self.epoch.load(Ordering::Acquire);
        let observed = epoch == state.observed_epoch && !self.suspended.load(Ordering::Acquire);
        let lifecycle = if observed || state.run.state() == RunState::Error {
            state.run.state()
        } else {
            RunState::Paused
        };
        Stamp {
            epoch,
            generation: self.admission.generation(),
            lifecycle,
            active: state.run.active(),
            pause_available: observed
                && state.run.run_intent()
                && matches!(lifecycle, RunState::Running | RunState::Dormant)
                && self.admission.permit().is_current(),
            halted: state.tray_stop,
            closing: self.closing.load(Ordering::Acquire),
        }
    }

    pub(crate) fn shutdown_started(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }

    pub(crate) async fn tray_projection(&self) -> Result<TrayProjection, Error> {
        let (stamp, observed_scope) = {
            let state = self.state.lock().await;
            let _order = self.observation_order();
            (self.tray_stamp(&state), state.observation_scope.clone())
        };
        let mut world_name = None;
        let mut place_name = None;
        let mut turn = None;
        let mut recovery = false;
        let mut selected_scope = None;
        if !stamp.closing {
            let mut tx = self.store.resources().pool.begin().await.map_err(storage)?;
            let selected = sqlx::query(
                "SELECT w.id AS world_id,w.data->>'name' AS world_name,
                        p.id AS place_id,p.data->>'name' AS place_name,
                        (SELECT max(position) FROM observation_turn_positions WHERE place_id=p.id) AS last_turn
                 FROM worlds w LEFT JOIN selected_observation_place p ON p.world_id=w.id
                 WHERE w.singleton=1",
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if let Some(selected) = selected {
                let world_id: String = selected.get("world_id");
                world_name = Some(selected.get("world_name"));
                place_name = selected.get("place_name");
                turn = selected.get("last_turn");
                selected_scope = selected
                    .get::<Option<String>, _>("place_id")
                    .map(|place_id| ObservationScope::parse(&world_id, &place_id))
                    .transpose()?;
                if matches!(
                    stamp.lifecycle,
                    RunState::Paused | RunState::Stopped | RunState::Error
                ) {
                    recovery =
                        recovery_needed_in(&mut tx, &world_id, selected_scope.as_ref()).await?;
                }
            }
            tx.commit().await.map_err(storage)?;
        }
        let state = self.state.lock().await;
        let _order = self.observation_order();
        if self.tray_stamp(&state) != stamp || state.observation_scope != observed_scope {
            return Err(Error::Conflict);
        }
        let pause = if stamp.pause_available {
            let scope = selected_scope
                .filter(|scope| observed_scope.as_ref() == Some(scope))
                .ok_or(Error::Conflict)?;
            Some(TrayPause {
                driver: self.operation_session,
                scope,
                epoch: stamp.epoch,
                generation: stamp.generation,
            })
        } else {
            None
        };
        Ok(TrayProjection {
            stamp,
            observed_scope,
            status: stamp.status(world_name.is_some(), recovery),
            world_name,
            place_name,
            turn,
            pause,
        })
    }

    pub(crate) fn tray_projection_current(&self, projection: &TrayProjection) -> bool {
        let Ok(state) = self.state.try_lock() else {
            return false;
        };
        let _order = self.observation_order();
        self.tray_stamp(&state) == projection.stamp
            && state.observation_scope == projection.observed_scope
    }

    pub(crate) async fn pause_from_tray(&self, ticket: &TrayPause) -> Result<bool, Error> {
        let mut state = self.state.lock().await;
        {
            let _order = self.observation_order();
            let stamp = self.tray_stamp(&state);
            if ticket.driver != self.operation_session
                || state.observation_scope.as_ref() != Some(&ticket.scope)
                || ticket.epoch != stamp.epoch
                || ticket.generation != stamp.generation
                || stamp.closing
                || !stamp.pause_available
            {
                return Ok(false);
            }
            self.apply_manual_control(&mut state, ResourceControl::Pause);
        }
        self.finish_control(&mut state, ResourceControl::Pause)
            .await?;
        Ok(true)
    }
}

async fn recovery_needed_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    world: &str,
    scope: Option<&ObservationScope>,
) -> Result<bool, Error> {
    let clock_review: bool = sqlx::query_scalar(
        "SELECT COALESCE(review<>'unobserved',0) FROM resource_clock WHERE singleton=1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if clock_review
        || ResourceLedger::postpaid_settlement_execution_in(tx, world)
            .await?
            .is_some()
    {
        return Ok(true);
    }
    let Some(scope) = scope else { return Ok(false) };
    if administration::memory_review_needed_in(tx, scope).await? {
        return Ok(true);
    }
    // The observation's latest interrupted turn may still have a dispatch
    // claim with no known usage. Use the same claim/evidence test as the
    // utilization screen. An unrelated evaluation is outside this projection.
    sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT 1 FROM simulation_turns t
           JOIN (
               SELECT turn_id,execution_id FROM generation2_turn_executions
               UNION ALL SELECT turn_id,execution_id FROM resource_decision_corrections
               UNION ALL SELECT original.turn_id,retry.execution_id FROM resource_turn_retries retry
                   JOIN generation2_turn_executions original ON original.execution_id=retry.original_execution_id
               UNION ALL SELECT original.turn_id,retry.execution_id FROM observation_generation_retries retry
                   JOIN generation2_turn_executions original ON original.execution_id=retry.root_execution_id
           ) x ON x.turn_id=t.id
           JOIN resource_executions e ON e.id=x.execution_id
           JOIN resource_dispatch_claims d ON d.execution_id=e.id
           LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
           WHERE t.id=(SELECT turn_id FROM observation_turn_positions
                       WHERE place_id=? ORDER BY position DESC LIMIT 1)
             AND t.outcome IN ('failed','interrupted')
             AND e.world_id=? AND e.scope='World' AND u.total IS NULL
             AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
         )",
    )
    .bind(scope.place_id.as_str())
    .bind(world)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}
