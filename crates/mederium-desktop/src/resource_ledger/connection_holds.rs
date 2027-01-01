//! Connection quarantine is append-only evidence, separate from token holds.
//! Successful approved probes release only the observed connection issue set.
use super::*;
use crate::transport::TransportFailure;
use sqlx::{Sqlite, Transaction};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceConnectionIssue {
    Transport,
    ProviderRejected,
    RecoveredUnknown,
    CredentialUnavailable,
    SecurityRejected,
}
impl ResourceConnectionIssue {
    fn value(self) -> &'static str {
        match self {
            Self::Transport => "Transport",
            Self::ProviderRejected => "ProviderRejected",
            Self::RecoveredUnknown => "RecoveredUnknown",
            Self::CredentialUnavailable => "CredentialUnavailable",
            Self::SecurityRejected => "SecurityRejected",
        }
    }
    pub(crate) fn for_transport(kind: TransportFailure) -> Option<Self> {
        match kind {
            TransportFailure::Cancelled
            | TransportFailure::DispatchInvalidated
            | TransportFailure::ProgressPersistence => None,
            TransportFailure::CredentialUnavailable => Some(Self::CredentialUnavailable),
            TransportFailure::PeerMismatch | TransportFailure::InputCredentialEcho => {
                Some(Self::SecurityRejected)
            }
            _ => Some(Self::Transport),
        }
    }
}
pub struct ResourceConnectionHold {
    pub revision: i64,
    pub active: bool,
    pub reason: String,
}
async fn state_in(
    tx: &mut Transaction<'_, Sqlite>,
    connection: &str,
) -> Result<(i64, i64, i64, Option<String>), Error> {
    let row=sqlx::query("SELECT (SELECT count(*) FROM resource_connection_issues WHERE connection_id=?) AS issues,(SELECT count(*) FROM resource_connection_releases WHERE connection_id=?) AS releases,(SELECT COALESCE(max(sequence),0) FROM resource_connection_issues WHERE connection_id=?) AS last_issue,(SELECT COALESCE(max(through_sequence),0) FROM resource_connection_releases WHERE connection_id=?) AS through_sequence,(SELECT reason FROM resource_connection_issues WHERE connection_id=? ORDER BY sequence DESC LIMIT 1) AS reason").bind(connection).bind(connection).bind(connection).bind(connection).bind(connection).fetch_one(&mut **tx).await.map_err(storage)?;
    let revision = row
        .get::<i64, _>("issues")
        .checked_add(row.get("releases"))
        .ok_or(Error::Overflow)?;
    Ok((
        revision,
        row.get("last_issue"),
        row.get("through_sequence"),
        row.get("reason"),
    ))
}
async fn quarantine_in(
    tx: &mut Transaction<'_, Sqlite>,
    source: &str,
    kind: &str,
    connection: &str,
    issue: ResourceConnectionIssue,
) -> Result<(), Error> {
    let prior: Option<(String, String, String)> = sqlx::query_as(
        "SELECT source_kind,connection_id,reason FROM resource_connection_issues WHERE source_id=? AND reason=? AND evidence_revision=0",
    )
    .bind(source)
    .bind(issue.value())
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some(prior) = prior {
        return if prior == (kind.into(), connection.into(), issue.value().into()) {
            Ok(())
        } else {
            Err(Error::Conflict)
        };
    }
    sqlx::query("INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason,evidence_revision) VALUES(?,?,?,?,0)").bind(source).bind(kind).bind(connection).bind(issue.value()).execute(&mut **tx).await.map_err(storage)?;
    Ok(())
}
// Connection issues are derived from durable communication facts.
macro_rules! generation_issues {
    ($tail:literal) => { concat!(r#"
        WITH observations AS (
          SELECT e.id,json_extract(e.identity,'$.connectionId') AS connection_id,
            h.http_status,
            (e.scope='ConnectionTest' AND json_extract(e.identity,'$.formatCheckPolicy')='model-format-check-v1'
              AND r.failure='Unsupported' AND c_facts.status='Response'
              AND EXISTS(SELECT 1 FROM resource_usage_facts u
                JOIN resource_account_receipts a ON a.execution_id=u.execution_id
                WHERE u.execution_id=e.id AND u.status='Known'
                  AND a.account='ConnectionTest' AND a.overrun=0)) AS settled_format_rejection,
            (COALESCE(t.reason IN ('PeerMismatch','InputCredentialEcho'),0)
              OR COALESCE(r.failure='CredentialEcho',0)) AS unsafe_communication,
            t.reason AS transport_reason,c_facts.status AS communication,
            (c_facts.status IS NOT NULL OR t.reason IS NOT NULL) AS terminal
          FROM resource_executions e JOIN connections c ON c.id=json_extract(e.identity,'$.connectionId')
          LEFT JOIN resource_header_facts h ON h.execution_id=e.id
          LEFT JOIN resource_transport_failures t ON t.execution_id=e.id
          LEFT JOIN resource_result_failures r ON r.execution_id=e.id
          LEFT JOIN resource_communication_facts c_facts ON c_facts.execution_id=e.id
          WHERE EXISTS(SELECT 1 FROM resource_dispatch_claims d WHERE d.execution_id=e.id)
            AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
        ), pending AS (
          SELECT *, CASE WHEN unsafe_communication THEN 'SecurityRejected'
                      WHEN transport_reason='CredentialUnavailable' THEN 'CredentialUnavailable'
                      WHEN transport_reason NOT IN ('Cancelled','DispatchInvalidated','ProgressPersistence') THEN 'Transport'
                      WHEN http_status NOT BETWEEN 200 AND 299 AND NOT COALESCE(settled_format_rejection,0) THEN 'ProviderRejected'
                      WHEN communication='Interrupted' THEN 'RecoveredUnknown'
                      WHEN NOT terminal THEN 'RecoveredUnknown'
                      END AS reason
          FROM observations
        )
        "#, $tail) };
}
// A failed quarantine write must not turn already durable terminal evidence
// into a ready connection. Active HTTP without terminal facts is excluded.
async fn unmaterialized_terminal_issue_in(
    tx: &mut Transaction<'_, Sqlite>,
    connection: &str,
) -> Result<bool, Error> {
    let unfinished_companion: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM companion_executions WHERE connection_id=? AND communication='Claimed')",
    ).bind(connection).fetch_one(&mut **tx).await.map_err(storage)?;
    if unfinished_companion {
        return Ok(true);
    }
    sqlx::query_scalar(generation_issues!("SELECT EXISTS(SELECT 1 FROM pending p WHERE p.connection_id=? AND p.terminal AND p.reason IS NOT NULL AND NOT EXISTS(SELECT 1 FROM resource_connection_issues i WHERE i.source_id=p.id AND i.reason=p.reason AND i.evidence_revision=0)) OR EXISTS(SELECT 1 FROM resource_metadata_counts m JOIN resource_metadata_completions f ON f.count_id=m.id WHERE json_extract(m.identity,'$.connectionId')=? AND f.status='Failed' AND NOT EXISTS(SELECT 1 FROM resource_connection_issues i WHERE i.source_id=m.id))"))
        .bind(connection).bind(connection).fetch_one(&mut **tx).await.map_err(storage)
}
async fn pending_issues_in(
    tx: &mut Transaction<'_, Sqlite>,
    connection: &str,
    through: i64,
    retry: Option<&str>,
) -> Result<(i64, Option<String>), Error> {
    sqlx::query_as(
        "WITH issues AS (
           SELECT i.sequence, i.reason,
             i.source_kind='Generation' AND i.reason='Transport' AND i.evidence_revision=0 AND (
               EXISTS(SELECT 1 FROM resource_turn_retry_releases f WHERE f.original_execution_id=i.source_id)
               OR EXISTS(SELECT 1 FROM observation_retry_issue_releases f WHERE f.previous_execution_id=i.source_id)
               OR (i.sequence>?2 AND EXISTS(
                 SELECT 1 FROM observation_generation_retries leaf
                 JOIN observation_generation_retries r ON r.root_execution_id=leaf.root_execution_id AND r.ordinal<=leaf.ordinal
                 JOIN resource_retry_unsent_evidence f ON f.execution_id=r.previous_execution_id
                 JOIN generation2_turn_executions x ON x.execution_id=leaf.root_execution_id
                 JOIN simulation_turns t ON t.id=x.turn_id AND t.outcome IS NULL
                 JOIN observation_turn_origins o ON o.turn_id=t.id
                 JOIN place_checkpoints c ON c.place_id=o.place_id AND c.lifecycle='Running'
                 JOIN resource_executions e ON e.id=r.previous_execution_id
                 WHERE leaf.execution_id=?3 AND r.previous_execution_id=i.source_id AND r.kind='NotDispatched'
                   AND json_extract(e.identity,'$.connectionId')=i.connection_id
                   AND NOT EXISTS(SELECT 1 FROM observation_generation_retries n WHERE n.previous_execution_id=leaf.execution_id)
               ))
               OR (i.sequence>?2 AND EXISTS(
                 SELECT 1 FROM resource_turn_retries r
                 JOIN resource_turn_retry_sources s ON s.execution_id=r.original_execution_id AND s.kind=r.kind
                 JOIN simulation_turns t ON t.id=s.turn_id AND t.outcome IS NULL
                 JOIN checkpoint c ON c.singleton=1 AND c.lifecycle='Running'
                 WHERE r.execution_id=?3 AND r.original_execution_id=i.source_id AND r.kind='Transport'
                   AND json_extract(s.identity,'$.connectionId')=i.connection_id
               ))
             ) AS excepted
           FROM resource_connection_issues i WHERE i.connection_id=?1
         )
         SELECT (SELECT count(*) FROM issues WHERE excepted),
                (SELECT reason FROM issues WHERE NOT excepted AND sequence>?2 ORDER BY sequence DESC LIMIT 1)",
    )
    .bind(connection)
    .bind(through)
    .bind(retry)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}

impl ResourceLedger {
    /// Records a shared connection issue found before claiming companion usage.
    pub(crate) async fn quarantine_companion_preflight_in(
        tx: &mut Transaction<'_, Sqlite>,
        operation: &str,
        identity: &RequestIdentity,
        issue: ResourceConnectionIssue,
    ) -> Result<(), Error> {
        uuid(operation)?;
        quarantine_in(
            tx,
            operation,
            "Generation",
            &identity.facts().connection_id,
            issue,
        )
        .await
    }

    /// Called only after old work is stopped/joined. Missing terminal facts are
    /// quarantined conservatively, without releasing any quantity/account hold.
    pub(crate) async fn quarantine_companion_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        issue: ResourceConnectionIssue,
    ) -> Result<(), Error> {
        let connection: String =
            sqlx::query_scalar("SELECT connection_id FROM companion_executions WHERE id=?")
                .bind(id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        quarantine_in(tx, id, "Generation", &connection, issue).await
    }

    pub(crate) async fn recover_connection_issues(&self) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let generated=sqlx::query(generation_issues!("SELECT p.id,p.connection_id,p.reason FROM pending p WHERE p.reason IS NOT NULL AND NOT EXISTS(SELECT 1 FROM resource_connection_issues i WHERE i.source_id=p.id AND i.reason=p.reason AND i.evidence_revision=0)"))
            .fetch_all(&mut *tx).await.map_err(storage)?;
        for row in generated {
            let issue = match row.get::<String, _>("reason").as_str() {
                "SecurityRejected" => ResourceConnectionIssue::SecurityRejected,
                "ProviderRejected" => ResourceConnectionIssue::ProviderRejected,
                "Transport" => ResourceConnectionIssue::Transport,
                "CredentialUnavailable" => ResourceConnectionIssue::CredentialUnavailable,
                "RecoveredUnknown" => ResourceConnectionIssue::RecoveredUnknown,
                _ => return Err(Error::Storage),
            };
            quarantine_in(
                &mut tx,
                &row.get::<String, _>("id"),
                "Generation",
                &row.get::<String, _>("connection_id"),
                issue,
            )
            .await?;
        }
        let metadata=sqlx::query("SELECT m.id,json_extract(m.identity,'$.connectionId') AS connection_id,h.status FROM resource_metadata_counts m JOIN connections c ON c.id=json_extract(m.identity,'$.connectionId') JOIN resource_metadata_claims d ON d.count_id=m.id JOIN resource_metadata_completions f ON f.count_id=m.id LEFT JOIN resource_metadata_headers h ON h.count_id=m.id WHERE f.status='Failed' AND NOT EXISTS(SELECT 1 FROM resource_connection_issues i WHERE i.source_id=m.id)").fetch_all(&mut *tx).await.map_err(storage)?;
        for row in metadata {
            let issue = if row
                .get::<Option<i64>, _>("status")
                .is_some_and(|s| !(200..300).contains(&s))
            {
                ResourceConnectionIssue::ProviderRejected
            } else {
                ResourceConnectionIssue::RecoveredUnknown
            };
            quarantine_in(
                &mut tx,
                &row.get::<String, _>("id"),
                "Metadata",
                &row.get::<String, _>("connection_id"),
                issue,
            )
            .await?;
        }
        tx.commit().await.map_err(storage)
    }
    /// A probe observes the full quarantine history, including issues
    /// subsequently resolved by a linked turn retry.
    pub(crate) async fn connection_guard_in(
        tx: &mut Transaction<'_, Sqlite>,
        connection: &str,
    ) -> Result<(i64, bool), Error> {
        let (revision, _, through, _) = state_in(tx, connection).await?;
        let (_, active) = pending_issues_in(tx, connection, through, None).await?;
        Ok((revision, active.is_some()))
    }

    pub(crate) async fn connection_ready_in(
        tx: &mut Transaction<'_, Sqlite>,
        connection: &str,
    ) -> Result<i64, Error> {
        Self::connection_ready_for_turn_in(tx, connection, None).await
    }

    pub(crate) async fn connection_ready_for_turn_in(
        tx: &mut Transaction<'_, Sqlite>,
        connection: &str,
        retry: Option<&str>,
    ) -> Result<i64, Error> {
        let (revision, _, through, _) = state_in(tx, connection).await?;
        let (resolved, active) = pending_issues_in(tx, connection, through, retry).await?;
        if active.is_some() || unmaterialized_terminal_issue_in(tx, connection).await? {
            return Err(Error::GateClosed);
        }
        // A source-specific repair restores the frozen source revision.
        // Probe releases and all unrelated issues still invalidate it.
        revision
            .checked_sub(resolved)
            .ok_or(Error::InvariantViolation)
    }

    /// Read display evidence in the transaction that rejected preparation.
    /// Unlike the public history view, this never falls back to a released reason.
    pub(crate) async fn active_connection_hold_reason_in(
        tx: &mut Transaction<'_, Sqlite>,
        connection: &str,
    ) -> Result<Option<String>, Error> {
        let (_, _, through, _) = state_in(tx, connection).await?;
        let (_, active) = pending_issues_in(tx, connection, through, None).await?;
        Ok(active)
    }

    pub async fn resource_connection_hold(
        &self,
        connection: &str,
    ) -> Result<Option<ResourceConnectionHold>, Error> {
        uuid(connection)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let (revision, _, through, historical) = state_in(&mut tx, connection).await?;
        let (_, active) = pending_issues_in(&mut tx, connection, through, None).await?;
        tx.commit().await.map_err(storage)?;
        Ok((revision > 0).then(|| ResourceConnectionHold {
            revision,
            active: active.is_some(),
            reason: active
                .or(historical)
                .unwrap_or_else(|| "VerifiedProbe".into()),
        }))
    }

    pub async fn quarantine_metadata(
        &self,
        reserved: &ReservedMetadataCount,
        issue: ResourceConnectionIssue,
    ) -> Result<(), Error> {
        reserved.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let connection:String=sqlx::query_scalar("SELECT json_extract(identity,'$.connectionId') FROM resource_metadata_counts WHERE id=?").bind(reserved.count_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        quarantine_in(&mut tx, reserved.count_id(), "Metadata", &connection, issue).await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn quarantine_generation(
        &self,
        reserved: &ReservedResourceRequest,
        issue: ResourceConnectionIssue,
    ) -> Result<(), Error> {
        reserved.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let connection: String = sqlx::query_scalar(
            "SELECT json_extract(identity,'$.connectionId') FROM resource_executions WHERE id=?",
        )
        .bind(reserved.execution_id())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        quarantine_in(
            &mut tx,
            reserved.execution_id(),
            "Generation",
            &connection,
            issue,
        )
        .await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn quarantine_probe(
        &self,
        reserved: &ReservedTokenProbe,
        issue: ResourceConnectionIssue,
    ) -> Result<(), Error> {
        reserved.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let connection:String=sqlx::query_scalar("SELECT json_extract(identity,'$.connectionId') FROM resource_executions WHERE id=? AND scope='ConnectionTest'").bind(reserved.execution_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        quarantine_in(
            &mut tx,
            reserved.execution_id(),
            "Generation",
            &connection,
            issue,
        )
        .await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn finish_connection_probe(
        &self,
        id: &str,
        expected_revision: i64,
        current: &RequestIdentity,
    ) -> Result<(), Error> {
        uuid(id)?;
        if expected_revision < 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let row=sqlx::query("SELECT e.identity,h.http_status,f.status AS result,u.total,u.revision FROM resource_executions e JOIN resource_probe_approvals a ON a.execution_id=e.id LEFT JOIN resource_header_facts h ON h.execution_id=e.id LEFT JOIN resource_result_facts f ON f.execution_id=e.id LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.id=? AND e.scope='ConnectionTest' AND e.purpose='ConnectionTest'").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        if row.get::<String, _>("identity") != current.encode()? {
            return Err(Error::StaleBudgetSnapshot);
        }
        let connection = &current.facts().connection_id;
        let prior:Option<(String,i64)>=sqlx::query_as("SELECT connection_id,expected_revision FROM resource_connection_releases WHERE probe_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == (connection.clone(), expected_revision) {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let (revision, through, _, _) = state_in(&mut tx, connection).await?;
        if revision != expected_revision {
            return Err(Error::StaleBudgetSnapshot);
        }
        if !row
            .get::<Option<i64>, _>("http_status")
            .is_some_and(|s| (200..300).contains(&s))
            || row.get::<Option<String>, _>("result").as_deref() != Some("Valid")
            || row.get::<Option<i64>, _>("total").is_none()
        {
            return Err(Error::AccountingReviewRequired);
        }
        let settled:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_account_versions WHERE execution_id=? AND account='ConnectionTest' AND usage_revision=? AND overrun=0)").bind(id).bind(row.get::<i64,_>("revision")).fetch_one(&mut *tx).await.map_err(storage)?;
        if !settled {
            return Err(Error::AccountingReviewRequired);
        }
        sqlx::query("INSERT INTO resource_connection_releases VALUES(?,?,?,?)")
            .bind(id)
            .bind(connection)
            .bind(expected_revision)
            .bind(through)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
mod late_usage_tests {
    use super::*;
    use mederium_domain::resources::usage::{NormalizedUsage, Report, ReportedUsage};
    #[tokio::test]
    async fn late_usage_correction_does_not_create_connection_isolation() {
        {
            let (store, old, clock, now) =
                crate::resource_stamina_retry::tests::failed_fixture().await;
            let connection = &old.identity().facts().connection_id;
            let previous = store
                .resources()
                .resource_connection_hold(connection)
                .await
                .unwrap()
                .unwrap();
            assert!(!previous.active);
            for total in [1500, 1600] {
                let usage = NormalizedUsage::resolve(
                    Report::Valid(
                        ReportedUsage::new(
                            Some(total - 600),
                            Some(600),
                            Some(0),
                            Some(0),
                            Some(total),
                        )
                        .unwrap(),
                    ),
                    None,
                    None,
                )
                .unwrap();
                let review = store
                    .resources()
                    .prepare_usage_review(
                        old.generation_id(),
                        usage,
                        super::super::QuantityEvidenceSource::ProviderStatement,
                        &clock,
                        now,
                    )
                    .await
                    .unwrap();
                store
                    .resources()
                    .approve_usage_review(
                        &uuid::Uuid::new_v4().to_string(),
                        &review.review_id,
                        &clock,
                        now,
                    )
                    .await
                    .unwrap();
                store
                    .resources()
                    .settle_world(old.generation_id())
                    .await
                    .unwrap();
                let mut tx = store.resources().pool.begin().await.unwrap();
                assert_eq!(
                    ResourceLedger::connection_ready_in(&mut tx, connection).await,
                    Ok(previous.revision)
                );
                tx.commit().await.unwrap();
                store.resources().recover_connection_issues().await.unwrap();
                let current = store
                    .resources()
                    .resource_connection_hold(connection)
                    .await
                    .unwrap()
                    .unwrap();
                assert!(!current.active);
                assert_eq!(current.revision, previous.revision);
            }
            sqlx::query("INSERT INTO resource_result_failures VALUES(?, 'CredentialEcho')")
                .bind(old.generation_id())
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let mut tx = store.resources().pool.begin().await.unwrap();
            assert_eq!(
                ResourceLedger::connection_ready_in(&mut tx, connection).await,
                Err(Error::GateClosed)
            );
            tx.commit().await.unwrap();
            store.resources().recover_connection_issues().await.unwrap();
            let security = store
                .resources()
                .resource_connection_hold(connection)
                .await
                .unwrap()
                .unwrap();
            assert!(security.active);
            assert_eq!(security.reason, "SecurityRejected");
            assert_eq!(
                store
                    .resources()
                    .usage_history(old.generation_id())
                    .await
                    .unwrap()
                    .len(),
                3
            );
            let world = store.catalog().await.unwrap().world.unwrap();
            assert_eq!(
                store
                    .resources()
                    .world(&world.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .held,
                0
            );
            store.close().await;
        }
    }
}
