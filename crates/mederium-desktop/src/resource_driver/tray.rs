//! Narrow, read-only status for the Windows observation tray.
use super::*;
use crate::{resource_ledger::ResourceLedger, resource_player::administration};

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
    world: String,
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
        let stamp = {
            let state = self.state.lock().await;
            let _order = self.observation_order();
            self.tray_stamp(&state)
        };
        let mut world_name = None;
        let mut turn = None;
        let mut recovery = false;
        let mut world_id = None;
        if !stamp.closing {
            let mut tx = self.store.resources().pool.begin().await.map_err(storage)?;
            // The single active world's turns are purged atomically on deletion.
            let world: Option<(String, String, Option<i64>)> = sqlx::query_as(
                "SELECT id,data->>'name',(SELECT max(number) FROM simulation_turns)
                 FROM worlds WHERE singleton=1",
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if let Some((id, name, number)) = world {
                if matches!(
                    stamp.lifecycle,
                    RunState::Paused | RunState::Stopped | RunState::Error
                ) {
                    recovery = recovery_needed_in(&mut tx, &id, number).await?;
                }
                world_id = Some(id);
                world_name = Some(name);
                turn = number;
            }
            tx.commit().await.map_err(storage)?;
        }
        let state = self.state.lock().await;
        let _order = self.observation_order();
        if self.tray_stamp(&state) != stamp {
            return Err(Error::Conflict);
        }
        let pause = if stamp.pause_available {
            let world = world_id
                .as_ref()
                .filter(|id| state.tray_world_id.as_ref() == Some(*id))
                .ok_or(Error::Conflict)?;
            Some(TrayPause {
                driver: self.operation_session,
                world: world.clone(),
                epoch: stamp.epoch,
                generation: stamp.generation,
            })
        } else {
            None
        };
        Ok(TrayProjection {
            stamp,
            status: stamp.status(world_id.is_some(), recovery),
            world_name,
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
    }

    pub(crate) async fn pause_from_tray(&self, ticket: &TrayPause) -> Result<bool, Error> {
        let mut state = self.state.lock().await;
        {
            let _order = self.observation_order();
            let stamp = self.tray_stamp(&state);
            if ticket.driver != self.operation_session
                || state.tray_world_id.as_ref() != Some(&ticket.world)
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
    turn: Option<i64>,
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
        || administration::memory_review_needed_in(tx, world).await?
    {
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
           ) x ON x.turn_id=t.id
           JOIN resource_executions e ON e.id=x.execution_id
           JOIN resource_dispatch_claims d ON d.execution_id=e.id
           LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
           WHERE t.number=? AND t.outcome IN ('failed','interrupted')
             AND e.world_id=? AND e.scope='World' AND u.total IS NULL
             AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
         )",
    )
    .bind(turn)
    .bind(world)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}
