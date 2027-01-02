//! Start-linked initial evaluation (IMP-127 / #382).
//!
//! An explicit observation start freezes the residents of the applied place that
//! still need their initial stamina or memory-trait assessment. Only that frozen
//! set is evaluated, each kind at most once, in order (stamina before memory
//! traits), through the existing single-assessment contracts. Nothing here runs on
//! registration, import, placement, settings changes or restarts.
use super::*;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoEvaluationKind {
    Stamina,
    MemoryTraits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEvaluationItem {
    pub agent_id: String,
    pub name: String,
    pub kind: AutoEvaluationKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoEvaluationState {
    Prepared,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEvaluationProgress {
    pub state: AutoEvaluationState,
    pub items: Vec<AutoEvaluationItem>,
    pub completed: usize,
    pub current: Option<usize>,
    pub reason: Option<String>,
}

/// The frozen scope of one explicit start. The driver only advances it while the
/// start lease is held, and only the item that was displayed as current is run.
pub(super) struct StartPreparation {
    items: Vec<AutoEvaluationItem>,
    next: usize,
}

impl StartPreparation {
    pub(super) fn new(items: Vec<AutoEvaluationItem>) -> Self {
        Self { items, next: 0 }
    }
    pub(super) fn current(&self) -> Option<&AutoEvaluationItem> {
        self.items.get(self.next)
    }
    pub(super) fn advance(&mut self) {
        if self.next < self.items.len() {
            self.next += 1;
        }
    }
    pub(super) fn is_done(&self) -> bool {
        self.next >= self.items.len()
    }
    pub(super) fn progress(
        &self,
        state: AutoEvaluationState,
        reason: Option<String>,
    ) -> AutoEvaluationProgress {
        AutoEvaluationProgress {
            state,
            items: self.items.clone(),
            completed: self.next,
            current: if self.next < self.items.len() {
                Some(self.next)
            } else {
                None
            },
            reason,
        }
    }
}

/// True when the item's kind has a terminal, acceptable native result.
/// Stamina: the resident is Assessed. Memory traits: a trait row exists (a
/// settled failed assessment is provisional capacity and is not re-sent).
pub(super) async fn evaluated(
    store: &Generation2Store,
    item: &AutoEvaluationItem,
) -> Result<bool, Error> {
    match item.kind {
        AutoEvaluationKind::Stamina => {
            let state: Option<String> =
                sqlx::query_scalar("SELECT state FROM resource_residents WHERE agent_id=?")
                    .bind(&item.agent_id)
                    .fetch_optional(&store.resources().pool)
                    .await
                    .map_err(storage)?;
            Ok(state.as_deref() == Some("Assessed"))
        }
        AutoEvaluationKind::MemoryTraits => {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM resident_memory_traits WHERE agent_id=?)",
            )
            .bind(&item.agent_id)
            .fetch_one(&store.resources().pool)
            .await
            .map_err(storage)?;
            Ok(exists)
        }
    }
}
/// Residents of the applied place that need an initial assessment. Human_id is
/// the resident name used only for display.
pub(super) async fn pending_items(
    store: &Generation2Store,
    scope: &ObservationScope,
) -> Result<Vec<AutoEvaluationItem>, Error> {
    let mode: String = sqlx::query_scalar("SELECT mode FROM inference_mode WHERE singleton=1")
        .fetch_one(&store.resources().pool)
        .await
        .map_err(storage)?;
    let rows: Vec<(String, String, String, Option<String>, i64)> = sqlx::query_as(
        "SELECT a.id,a.data->>'name',COALESCE(r.state,'Pending'),
                (SELECT t.agent_id FROM resident_memory_traits t WHERE t.agent_id=a.id),
                COALESCE(s.stamina_level,-1)
         FROM agents a
         JOIN memberships m ON m.agent_id=a.id AND m.present=1
         JOIN resident_placements l ON l.agent_id=a.id AND l.place_id=?
         LEFT JOIN resource_residents r ON r.agent_id=a.id
         LEFT JOIN resident_assessments s ON s.agent_id=a.id
         WHERE a.world_id=? ORDER BY a.data->>'name', a.id",
    )
    .bind(scope.place_id.as_str())
    .bind(scope.world_id.as_str())
    .fetch_all(&store.resources().pool)
    .await
    .map_err(storage)?;
    let mut items = Vec::new();
    for (agent_id, name, state, traits_agent, _stamina_level) in rows {
        let stamina_assessed = state == "Assessed";
        if !stamina_assessed {
            items.push(AutoEvaluationItem {
                agent_id: agent_id.clone(),
                name: name.clone(),
                kind: AutoEvaluationKind::Stamina,
            });
        }
        if mode == "Native" && traits_agent.is_none() {
            items.push(AutoEvaluationItem {
                agent_id,
                name,
                kind: AutoEvaluationKind::MemoryTraits,
            });
        }
    }
    Ok(items)
}

/// Memory-trait consent for the next send. The revision is read from the same
/// native snapshot that is displayed; no judgment uses it before it is claimed.
pub(super) async fn memory_consent(
    store: &Generation2Store,
    item: &AutoEvaluationItem,
) -> Result<crate::resource_binding::MemoryTraitConsent, Error> {
    let mut tx = store.resources().pool.begin().await.map_err(storage)?;
    let revision =
        crate::resource_binding::memory_trait_display_revision_in(&mut tx, &item.agent_id).await?;
    tx.commit().await.map_err(storage)?;
    Ok(crate::resource_binding::MemoryTraitConsent {
        assessment_revision: revision,
        prior_unknown_execution_id: None,
    })
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    /// Advance the frozen start preparation by at most one evaluation for this
    /// tick. The next item is only run while the start lease is held and the
    /// captured network signal is still current. Failures leave the remaining
    /// items unsent and pause observation for an explicit restart.
    pub(super) async fn advance_auto_evaluation(&self, lease: &Lease<'_>) -> Result<(), Error> {
        if !lease.is_current() {
            return Err(Error::GateClosed);
        }
        let (item, mut clock) = {
            let mut state = self.state.lock().await;
            let item = match &state.auto_evaluation {
                Some(prep) => prep.current().cloned(),
                None => return Ok(()),
            };
            let clock = state.clock.take().ok_or(Error::Conflict)?;
            (item, clock)
        };
        let Some(item) = item else {
            let mut state = self.state.lock().await;
            state.clock = Some(clock);
            return Ok(());
        };
        let outcome = async {
            let session = ResourceNetworkSession::native()?;
            if !session.permit.is_current() {
                return Err(Error::GateClosed);
            }
            self.flight.activate();
            let flight = ResourceFlight {
                signal: lease.permit(self.flight.permit()),
                network: session.permit.clone(),
                observation_scope: None,
                retry_timing: None,
                observation_order: None,
            };
            let admission = self.admission.permit();
            let (cancel, receive) = watch::channel(false);
            *self.cancellation.lock().unwrap_or_else(|p| p.into_inner()) = Some(cancel);
            let time = &self.time;
            let result = match item.kind {
                AutoEvaluationKind::Stamina => {
                    crate::resource_driver::native::execute_stamina_work(
                        &self.store,
                        &item.agent_id,
                        time,
                        &mut clock,
                        admission,
                        flight,
                        receive,
                    )
                    .await
                    .map(|_| ())
                }
                AutoEvaluationKind::MemoryTraits => {
                    let consent = memory_consent(&self.store, &item).await?;
                    crate::resource_driver::native::MemoryTraitWork {
                        agent: item.agent_id.clone(),
                        consent,
                        time,
                    }
                    .execute_start_preparation(&self.store, &mut clock, admission, flight, receive)
                    .await
                }
            };
            result.map_err(|failure| failure.public_error())
        }
        .await;
        self.cancellation
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        self.cancel();
        {
            let mut state = self.state.lock().await;
            state.clock = Some(clock);
            state.session = None;
        }
        outcome
    }
    /// Read-only summary of what an explicit start would still prepare.
    pub async fn pending_auto_evaluation(&self) -> Result<Vec<AutoEvaluationItem>, Error> {
        let catalog = self.store.catalog().await?;
        let Some(scope) = observation_runtime::catalog_scope(&catalog)? else {
            return Ok(Vec::new());
        };
        pending_items(&self.store, &scope).await
    }
}
