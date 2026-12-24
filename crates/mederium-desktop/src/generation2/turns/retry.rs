//! Registration owns the durable one-use link. It accepts only native drafts
//! and verifies the original transport, result and accounting evidence.
use super::*;
use crate::{
    resource_binding::NativeResourceDraft,
    resource_ledger::{NativeRequestFacts, ResourceLedger},
    resource_payload::DecisionCorrection,
    resource_response::OutputLimitBasis,
};

pub(crate) struct TurnRetry {
    pub draft: NativeResourceDraft,
    pub reservation: ReservedResourceRequest,
    pub interrupted: bool,
}

impl Generation2Store {
    pub(crate) async fn register_turn_retry(
        &self,
        turn: &ActiveTurn,
        draft: NativeResourceDraft,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<Option<TurnRetry>, Error> {
        if turn.owner != self.resources.owner_instance()
            || !turn.postpaid
            || draft.turn_retry_id().is_some()
        {
            return Err(Error::GateClosed);
        }
        let original = draft.generation_id().to_owned();
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT s.identity,s.kind,s.correction FROM resource_turn_retry_sources s
             JOIN simulation_turns t ON t.id=s.turn_id AND t.outcome IS NULL
             JOIN observation_turn_origins o ON o.turn_id=t.id AND o.world_id=?2 AND o.place_id=?6
             JOIN place_checkpoints c ON c.place_id=o.place_id AND c.lifecycle='Running'
             JOIN world_token_settings w ON w.world_id=?2 AND w.revision=s.configuration_revision
                AND w.current_period=s.period_id
             WHERE s.execution_id=?1 AND s.turn_id=?3 AND s.agent_id=?4 AND s.role=?5
               AND NOT EXISTS(SELECT 1 FROM resource_turn_retries r WHERE r.original_execution_id=s.execution_id)
               AND NOT EXISTS(SELECT 1 FROM resource_decision_corrections d WHERE d.original_execution_id=s.execution_id)
               AND (s.kind='Response' OR EXISTS(
                 SELECT 1 FROM resource_connection_issues i WHERE i.source_id=s.execution_id
                   AND i.connection_id=json_extract(s.identity,'$.connectionId')
                   AND i.source_kind='Generation' AND i.evidence_revision=0 AND i.reason='Transport'))",
        )
        .bind(&original).bind(turn.scope.world_id.as_str()).bind(&turn.id).bind(draft.agent_id())
        .bind(draft.payload().purpose().value()).bind(turn.scope.place_id.as_str())
        .fetch_optional(&mut *tx).await.map_err(storage)?;
        let Some((identity, kind, correction)) = prior else {
            return Ok(None);
        };
        let previous: NativeRequestFacts =
            serde_json::from_str(&identity).map_err(|_| Error::Storage)?;
        if &previous != draft.identity().facts()
            || (draft.payload().purpose() == TokenPurpose::Utterance
                && turn.machine.pending_speaker() != Some(draft.agent_id()))
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        let correction = match correction.as_deref() {
            None => None,
            Some("ActivityKindOnlyChange") => Some(DecisionCorrection::ActivityKind),
            Some(basis) => Some(DecisionCorrection::OutputLimit(
                OutputLimitBasis::parse(basis).ok_or(Error::InvariantViolation)?,
            )),
        };
        let draft = draft.retry_turn_generation(correction)?;
        if !draft.postpaid_context_fits()? {
            return Err(Error::ModelContextExceeded);
        }
        let budget_revision: i64 =
            sqlx::query_scalar("SELECT revision FROM world_token_settings WHERE world_id=?")
                .bind(turn.scope.world_id.as_str())
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let mut reserved = self
            .resources
            .reserve_turn_in(
                &mut tx,
                turn.scope.world_id.as_str(),
                budget_revision,
                vec![draft.postpaid_turn_request()?],
                session,
                utc,
            )
            .await?;
        let mut reservation = reserved.pop().ok_or(Error::InvariantViolation)?;
        reservation.turn_retry = true;
        sqlx::query("INSERT INTO resource_turn_retries VALUES(?,?,?)")
            .bind(&original)
            .bind(reservation.execution_id())
            .bind(&kind)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        draft.validate_dispatch_source_in(self, &mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(Some(TurnRetry {
            draft,
            reservation,
            interrupted: kind == "Transport",
        }))
    }

    pub(crate) async fn release_turn_retry_issue(
        &self,
        turn: &ActiveTurn,
        draft: &NativeResourceDraft,
        current: impl Fn() -> bool + Send,
    ) -> Result<(), Error> {
        if turn.owner != self.resources.owner_instance() || !current() {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        draft.validate_dispatch_source_in(self, &mut tx).await?;
        ResourceLedger::postpaid_guard_in(&mut tx, turn.scope.world_id.as_str()).await?;
        let written = sqlx::query(
            "INSERT INTO resource_turn_retry_releases
             SELECT l.original_execution_id,l.execution_id FROM resource_turn_retries l
             JOIN generation2_turn_executions x ON x.execution_id=l.original_execution_id
             JOIN resource_communication_facts c ON c.execution_id=l.execution_id AND c.status='Response'
             JOIN resource_result_facts r ON r.execution_id=l.execution_id AND r.status='Valid'
             JOIN resource_effective_usage u ON u.execution_id=l.execution_id
             WHERE l.execution_id=? AND x.turn_id=? AND l.kind='Transport'",
        ).bind(draft.generation_id()).bind(&turn.id).execute(&mut *tx).await.map_err(storage)?;
        if written.rows_affected() != 1 || !current() {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
mod tests;
