//! Reservation and lineage for a retry inside the same isolated active turn.
use super::*;
use crate::{
    local_evaluation::selected::{accounting, intake},
    resource_binding::NativeResourceDraft,
    resource_ledger::NativeRequestFacts,
    resource_payload::DecisionCorrection,
};

impl Generation2Store {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn register_evaluation_turn_retry(
        &self,
        turn: &mut ActiveTurn,
        root: &str,
        mut draft: NativeResourceDraft,
        correction: Option<DecisionCorrection>,
        attempt: u8,
        wait_ms: i64,
        elapsed_ms: i64,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<Option<TurnRetry>, Error> {
        if turn.owner != self.resources.owner_instance()
            || !turn.postpaid
            || (draft.payload().purpose() == TokenPurpose::Utterance
                && turn.machine.pending_speaker() != Some(draft.agent_id()))
        {
            return Err(Error::GateClosed);
        }
        let previous = draft.generation_id().to_owned();
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let Some(reason) = accounting::retryable_attempt_in(&mut tx, &previous).await? else {
            return Ok(None);
        };
        let source: Option<(String, i64, i64)> = sqlx::query_as(
            "SELECT p.identity, w.revision, COALESCE(
                (SELECT a.ordinal FROM selected_evaluation_retries a WHERE a.execution_id=p.id),0)
             FROM generation2_turn_executions x
             JOIN resource_executions original ON original.id=x.execution_id
             JOIN resource_executions p ON p.id=?2 AND p.turn_id=x.turn_id
                 AND p.agent_id=x.agent_id AND p.purpose=x.role AND p.period_id=original.period_id
                 AND p.configuration_revision=original.configuration_revision
             JOIN world_token_settings w ON w.world_id=original.world_id
                 AND w.current_period=original.period_id AND w.revision=original.configuration_revision
             JOIN simulation_turns t ON t.id=x.turn_id AND t.outcome IS NULL
             JOIN observation_turn_origins o ON o.turn_id=t.id AND o.place_id=?4
             JOIN place_checkpoints c ON c.place_id=o.place_id AND c.lifecycle='Running'
             WHERE x.execution_id=?1 AND x.turn_id=?3 AND x.agent_id=?5 AND x.role=?6
                 AND p.id=COALESCE((SELECT a.execution_id FROM selected_evaluation_retries a
                                    WHERE a.root_execution_id=x.execution_id ORDER BY a.ordinal DESC LIMIT 1),x.execution_id)
                 AND NOT EXISTS(SELECT 1 FROM resource_turn_retries n WHERE n.original_execution_id=x.execution_id)
                 AND NOT EXISTS(SELECT 1 FROM observation_generation_retries n WHERE n.root_execution_id=x.execution_id)
                 AND NOT EXISTS(SELECT 1 FROM resource_decision_corrections n WHERE n.original_execution_id=x.execution_id)",
        )
        .bind(root).bind(&previous).bind(&turn.id).bind(turn.scope.place_id.as_str())
        .bind(draft.agent_id()).bind(draft.payload().purpose().value())
        .fetch_optional(&mut *tx).await.map_err(storage)?;
        let Some((identity, budget_revision, prior_ordinal)) = source else {
            return Err(Error::GateClosed);
        };
        let identity: NativeRequestFacts =
            serde_json::from_str(&identity).map_err(|_| Error::Storage)?;
        if &identity != draft.identity().facts() || prior_ordinal + 1 != i64::from(attempt) {
            return Err(Error::StaleBudgetSnapshot);
        }
        draft = draft.retry_turn_generation(correction, true)?;
        if !draft.postpaid_context_fits()? {
            return Err(Error::ModelContextExceeded);
        }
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
        intake::link_retry_in(
            &mut tx,
            reservation.execution_id(),
            &intake::RetryLink {
                root,
                previous: &previous,
                ordinal: attempt,
                wait_ms,
                elapsed_ms,
            },
            &reason,
        )
        .await?;
        draft.validate_dispatch_source_in(self, &mut tx).await?;
        tx.commit().await.map_err(storage)?;
        turn.evaluation_retries = true;
        Ok(Some(TurnRetry {
            draft,
            reservation,
            interrupted: false,
        }))
    }

    pub(super) async fn verify_evaluation_turn_leaves(
        tx: &mut Transaction<'_, Sqlite>,
        turn: &ActiveTurn,
    ) -> Result<(), Error> {
        accounting::require_earlier_claims_resolved_in(tx).await?;
        let missing: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT 1 FROM generation2_turn_executions x
               LEFT JOIN resource_result_facts f ON f.execution_id=COALESCE(
                 (SELECT a.execution_id FROM selected_evaluation_retries a
                  WHERE a.root_execution_id=x.execution_id ORDER BY a.ordinal DESC LIMIT 1),x.execution_id)
               WHERE x.turn_id=? AND f.status IS NOT 'Valid'
             )",
        )
        .bind(&turn.id)
        .fetch_one(&mut **tx).await.map_err(storage)?;
        if missing {
            Err(Error::AccountingReviewRequired)
        } else {
            Ok(())
        }
    }
}
