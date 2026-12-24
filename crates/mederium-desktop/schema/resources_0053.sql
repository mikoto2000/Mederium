-- Original cohort links and historical R39/R40 links remain readable.
CREATE TABLE resource_turn_retries (
 original_execution_id TEXT PRIMARY KEY REFERENCES generation2_turn_executions(execution_id),
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
 kind TEXT NOT NULL CHECK(kind IN ('Response','Transport')),
 CHECK(original_execution_id<>execution_id)
) STRICT;
CREATE TRIGGER resource_turn_retry_no_update BEFORE UPDATE ON resource_turn_retries
BEGIN SELECT RAISE(ABORT,'ResourceTurnRetryImmutable'); END;
CREATE TRIGGER resource_turn_retry_no_delete BEFORE DELETE ON resource_turn_retries
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard)
BEGIN SELECT RAISE(ABORT,'ResourceTurnRetryImmutable'); END;
CREATE TRIGGER resource_turn_retry_single_slot BEFORE INSERT ON resource_turn_retries
WHEN EXISTS(SELECT 1 FROM resource_decision_corrections c WHERE c.original_execution_id=NEW.original_execution_id)
  OR EXISTS(SELECT 1 FROM resource_turn_retries r WHERE r.execution_id=NEW.original_execution_id)
BEGIN SELECT RAISE(ABORT,'ResourceTurnRetryAlreadyLinked'); END;
CREATE TRIGGER resource_decision_correction_single_slot BEFORE INSERT ON resource_decision_corrections
WHEN EXISTS(SELECT 1 FROM resource_turn_retries r WHERE r.original_execution_id=NEW.original_execution_id)
BEGIN SELECT RAISE(ABORT,'ResourceTurnRetryAlreadyLinked'); END;

-- Keep the narrow release next to connection evidence even after world purge.
CREATE TABLE resource_turn_retry_releases (
 original_execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id)
) STRICT;
CREATE TRIGGER resource_turn_retry_release_no_update BEFORE UPDATE ON resource_turn_retry_releases
BEGIN SELECT RAISE(ABORT,'ResourceTurnRetryReleaseImmutable'); END;
CREATE TRIGGER resource_turn_retry_release_no_delete BEFORE DELETE ON resource_turn_retry_releases
BEGIN SELECT RAISE(ABORT,'ResourceTurnRetryReleaseImmutable'); END;

CREATE VIEW resource_turn_retry_sources AS
SELECT x.execution_id, x.turn_id, x.agent_id, x.role, e.identity, e.period_id, e.configuration_revision,
       CASE c.status WHEN 'Interrupted' THEN 'Transport' ELSE 'Response' END AS kind,
       CASE WHEN x.role='Decision' AND f.failure='PurposeContract' AND d.code='ActivityKindOnlyChange'
              THEN d.code
            WHEN x.role='Decision' AND f.failure='Truncated'
              AND json_extract(u.evidence,'$.output.source')='Reported'
              AND json_extract(u.evidence,'$.output.tokens')=l.sent_limit THEN l.basis
       END AS correction
FROM generation2_turn_executions x
JOIN resource_executions e ON e.id=x.execution_id
JOIN resource_dispatch_claims claim ON claim.execution_id=e.id
JOIN resource_communication_facts c ON c.execution_id=e.id
JOIN resource_result_facts r ON r.execution_id=e.id
JOIN resource_effective_usage u ON u.execution_id=e.id
LEFT JOIN resource_header_facts h ON h.execution_id=e.id
LEFT JOIN resource_result_failures f ON f.execution_id=e.id
LEFT JOIN resource_decision_failures d ON d.execution_id=e.id
LEFT JOIN resource_decision_output_limits l ON l.execution_id=e.id
LEFT JOIN resource_transport_failures t ON t.execution_id=e.id
WHERE e.scope='World' AND e.reservation_total IS NULL AND e.purpose=x.role AND x.role IN ('Decision','Utterance')
  AND ((c.status='Response' AND r.status='Invalid' AND h.http_status BETWEEN 200 AND 299
        AND f.failure IN ('PurposeContract','Missing','Malformed','Truncated','Empty'))
    OR (c.status='Interrupted' AND r.status='Missing'
        AND ((t.reason IN ('TotalTimeout','ConnectionInterrupted') AND t.evidence='Unknown')
          OR (t.reason IN ('TotalTimeout','BodyIdleTimeout','BodyRead')
              AND t.evidence='ResponseHeaders' AND h.http_status BETWEEN 200 AND 299))));
