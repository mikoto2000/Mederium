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

#[cfg(test)]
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
        let correction = decode_correction(correction.as_deref())?;
        let draft = draft.retry_turn_generation(correction, false)?;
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

#[derive(PartialEq, Eq)]
pub(crate) enum ObservationRetryEvidence {
    Eligible,
    Unconfirmed,
    Ineligible,
}

impl Generation2Store {
    pub(crate) async fn observation_retry_evidence(
        &self,
        turn: &ActiveTurn,
        execution: &str,
    ) -> Result<ObservationRetryEvidence, Error> {
        let mut tx = self.resources.pool.begin().await.map_err(storage)?;
        let (eligible, unconfirmed): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM observation_retry_evidence WHERE execution_id=?1),
                    EXISTS(SELECT 1 FROM resource_communication_facts c
                      JOIN resource_transport_failures f USING(execution_id)
                      WHERE c.execution_id=?1 AND c.status='Interrupted'
                        AND f.evidence IN ('Unknown','ResponseHeaders')
                        AND f.reason IN ('Connect','ConnectionInterrupted','TotalTimeout','BodyIdleTimeout','BodyRead'))",
        ).bind(execution).fetch_one(&mut *tx).await.map_err(storage)?;
        if eligible {
            ResourceLedger::postpaid_guard_in(&mut tx, turn.scope.world_id.as_str()).await?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(if eligible {
            ObservationRetryEvidence::Eligible
        } else if unconfirmed {
            ObservationRetryEvidence::Unconfirmed
        } else {
            ObservationRetryEvidence::Ineligible
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn register_observation_retry(
        &self,
        turn: &ActiveTurn,
        root: &str,
        draft: NativeResourceDraft,
        ordinal: u8,
        session: &ResourceClockSession,
        utc: i64,
        current: impl Fn() -> bool + Send,
    ) -> Result<TurnRetry, Error> {
        if turn.owner != self.resources.owner_instance()
            || !turn.postpaid
            || turn.evaluation_retries
            || !current()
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
        let source: Option<(String, String, Option<String>, i64)> = sqlx::query_as(
            "SELECT p.identity, f.kind, f.correction, w.revision
             FROM generation2_turn_executions x
             JOIN resource_executions original ON original.id=x.execution_id
             JOIN resource_executions p ON p.id=?2
             JOIN observation_retry_evidence f ON f.execution_id=p.id
             JOIN world_token_settings w ON w.world_id=original.world_id
               AND w.current_period=original.period_id AND w.revision=original.configuration_revision
             JOIN simulation_turns t ON t.id=x.turn_id AND t.outcome IS NULL
             JOIN observation_turn_origins o ON o.turn_id=t.id AND o.world_id=w.world_id AND o.place_id=?4
             JOIN place_checkpoints c ON c.place_id=o.place_id AND c.lifecycle='Running'
             WHERE x.execution_id=?1 AND x.turn_id=?3 AND x.agent_id=?5 AND x.role=?6
               AND p.id=COALESCE((SELECT r.execution_id FROM observation_generation_retries r
                    WHERE r.root_execution_id=x.execution_id ORDER BY r.ordinal DESC LIMIT 1),x.execution_id)
               AND ?7=COALESCE((SELECT r.ordinal+1 FROM observation_generation_retries r
                    WHERE r.execution_id=p.id),1)",
        ).bind(root).bind(&previous).bind(&turn.id).bind(turn.scope.place_id.as_str())
         .bind(draft.agent_id()).bind(draft.payload().purpose().value()).bind(ordinal)
         .fetch_optional(&mut *tx).await.map_err(storage)?;
        let (identity, kind, correction, revision) = source.ok_or(Error::StaleBudgetSnapshot)?;
        let facts: NativeRequestFacts =
            serde_json::from_str(&identity).map_err(|_| Error::Storage)?;
        if &facts != draft.identity().facts() {
            return Err(Error::StaleBudgetSnapshot);
        }
        let correction = if draft.payload().purpose() == TokenPurpose::Decision
            && draft.payload().version() == crate::resource_decision_contract::DECISION_VERSION
        {
            decode_correction(correction.as_deref())?
        } else {
            None
        };
        let draft = draft.retry_turn_generation(correction, false)?;
        if !draft.postpaid_context_fits()? {
            return Err(Error::ModelContextExceeded);
        }
        let mut reserved = self
            .resources
            .reserve_turn_in(
                &mut tx,
                turn.scope.world_id.as_str(),
                revision,
                vec![draft.postpaid_turn_request()?],
                session,
                utc,
            )
            .await?;
        let mut reservation = reserved.pop().ok_or(Error::InvariantViolation)?;
        reservation.turn_retry = true;
        sqlx::query("INSERT INTO observation_generation_retries VALUES(?,?,?,?,?)")
            .bind(reservation.execution_id())
            .bind(root)
            .bind(&previous)
            .bind(ordinal)
            .bind(&kind)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        draft.validate_dispatch_source_in(self, &mut tx).await?;
        if !current() {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        Ok(TurnRetry {
            draft,
            reservation,
            interrupted: kind == "NotDispatched",
        })
    }

    pub(crate) async fn release_observation_retry_issues(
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
        sqlx::query(
            "INSERT INTO observation_retry_issue_releases
             SELECT r.previous_execution_id, leaf.execution_id
             FROM observation_generation_retries leaf
             JOIN observation_generation_retries r ON r.root_execution_id=leaf.root_execution_id
                 AND r.ordinal<=leaf.ordinal AND r.kind='NotDispatched'
             JOIN resource_retry_unsent_evidence f ON f.execution_id=r.previous_execution_id
             JOIN resource_executions prior ON prior.id=r.previous_execution_id
             JOIN resource_connection_issues i ON i.source_id=prior.id AND i.source_kind='Generation'
                 AND i.connection_id=json_extract(prior.identity,'$.connectionId')
                 AND i.evidence_revision=0 AND i.reason='Transport'
             JOIN generation2_turn_executions x ON x.execution_id=leaf.root_execution_id
             JOIN resource_communication_facts c ON c.execution_id=leaf.execution_id AND c.status='Response'
             JOIN resource_result_facts result ON result.execution_id=leaf.execution_id AND result.status='Valid'
             JOIN resource_effective_usage u ON u.execution_id=leaf.execution_id
             WHERE leaf.execution_id=? AND x.turn_id=?",
        ).bind(draft.generation_id()).bind(&turn.id).execute(&mut *tx).await.map_err(storage)?;
        if !current() {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)
    }
}

fn decode_correction(correction: Option<&str>) -> Result<Option<DecisionCorrection>, Error> {
    Ok(match correction {
        None => None,
        Some("ActivityKindOnlyChange") => Some(DecisionCorrection::ActivityKind),
        Some(basis) => Some(DecisionCorrection::OutputLimit(
            OutputLimitBasis::parse(basis).ok_or(Error::InvariantViolation)?,
        )),
    })
}

#[cfg(test)]
mod tests;
