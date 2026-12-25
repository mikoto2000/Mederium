-- The response, usage and account facts are verified independently.
CREATE VIEW resource_retry_response_evidence AS
SELECT f.execution_id,f.failure
FROM resource_result_failures f
JOIN resource_dispatch_claims d USING(execution_id)
JOIN resource_header_facts h USING(execution_id)
JOIN resource_communication_facts c USING(execution_id)
JOIN resource_result_facts r USING(execution_id)
WHERE c.status='Response' AND h.http_status BETWEEN 200 AND 299
  AND r.status IN ('Invalid','Missing')
  AND f.failure IN ('PurposeContract','Missing','Malformed','Truncated','Empty');

CREATE VIEW resource_retry_unsent_evidence AS
SELECT f.execution_id
FROM resource_transport_failures f JOIN resource_unsent_receipts n USING(execution_id)
WHERE f.evidence='NotDispatched' AND f.reason IN ('Connect','ConnectionInterrupted','TotalTimeout')
  AND NOT EXISTS(SELECT 1 FROM resource_header_facts h WHERE h.execution_id=f.execution_id)
  AND NOT EXISTS(SELECT 1 FROM resource_communication_facts c WHERE c.execution_id=f.execution_id);

CREATE VIEW observation_retry_evidence AS
SELECT valid.execution_id,'Response' AS kind,
       CASE WHEN f.failure='PurposeContract' AND d.code='ActivityKindOnlyChange' THEN d.code
            WHEN f.failure='Truncated' AND json_extract(u.evidence,'$.output.source')='Reported'
              AND json_extract(u.evidence,'$.output.tokens')=l.sent_limit THEN l.basis
       END AS correction
FROM resource_retry_response_evidence valid
JOIN resource_result_failures f USING(execution_id)
JOIN resource_usage_facts raw USING(execution_id)
JOIN resource_effective_usage u USING(execution_id)
LEFT JOIN resource_decision_failures d USING(execution_id)
LEFT JOIN resource_decision_output_limits l USING(execution_id)
UNION ALL
SELECT execution_id,'NotDispatched',NULL FROM resource_retry_unsent_evidence;

-- A v53 link remains historical. A new cohort can have one linear chain.
CREATE TABLE observation_generation_retries (
    execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
    root_execution_id TEXT NOT NULL REFERENCES generation2_turn_executions(execution_id),
    previous_execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
    ordinal INTEGER NOT NULL CHECK(ordinal BETWEEN 1 AND 3),
    kind TEXT NOT NULL CHECK(kind IN ('Response','NotDispatched')),
    UNIQUE(root_execution_id,ordinal),
    CHECK(execution_id<>root_execution_id AND execution_id<>previous_execution_id),
    CHECK((ordinal=1)=(previous_execution_id=root_execution_id))
) STRICT;
CREATE TRIGGER observation_retry_admission BEFORE INSERT ON observation_generation_retries
WHEN NOT EXISTS (
    SELECT 1 FROM generation2_turn_executions x
    JOIN resource_executions root ON root.id=x.execution_id
    JOIN resource_executions p ON p.id=NEW.previous_execution_id
    JOIN resource_executions e ON e.id=NEW.execution_id
    JOIN observation_retry_evidence f ON f.execution_id=p.id AND f.kind=NEW.kind
    WHERE x.execution_id=NEW.root_execution_id AND x.role IN ('Decision','Utterance')
      AND e.turn_id=x.turn_id AND p.turn_id=x.turn_id AND e.agent_id=x.agent_id AND p.agent_id=x.agent_id
      AND e.purpose=x.role AND p.purpose=x.role AND e.scope='World' AND p.scope='World'
      AND e.reservation_total IS NULL AND p.reservation_total IS NULL
      AND e.world_id=root.world_id AND p.world_id=root.world_id
      AND e.period_id=root.period_id AND p.period_id=root.period_id
      AND e.configuration_revision=root.configuration_revision AND p.configuration_revision=root.configuration_revision
      AND (NEW.ordinal=1 OR EXISTS(
          SELECT 1 FROM observation_generation_retries r WHERE r.execution_id=p.id
          AND r.root_execution_id=x.execution_id AND r.ordinal+1=NEW.ordinal))
      AND NOT EXISTS(SELECT 1 FROM resource_turn_retries r WHERE r.original_execution_id=x.execution_id)
      AND NOT EXISTS(SELECT 1 FROM resource_decision_corrections r WHERE r.original_execution_id=x.execution_id)
)
BEGIN SELECT RAISE(ABORT,'ObservationRetryInvalid'); END;
CREATE TRIGGER observation_retry_no_update BEFORE UPDATE ON observation_generation_retries
BEGIN SELECT RAISE(ABORT,'ObservationRetryImmutable'); END;
CREATE TRIGGER observation_retry_no_delete BEFORE DELETE ON observation_generation_retries
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard)
BEGIN SELECT RAISE(ABORT,'ObservationRetryImmutable'); END;
CREATE TRIGGER observation_retry_blocks_correction BEFORE INSERT ON resource_decision_corrections
WHEN EXISTS(SELECT 1 FROM observation_generation_retries WHERE root_execution_id=NEW.original_execution_id)
BEGIN SELECT RAISE(ABORT,'ObservationRetryAlreadyLinked'); END;

-- A successful retry can resolve multiple narrowly scoped no-send issues.
-- Keep resolution evidence with retained executions after world purge.
CREATE TABLE observation_retry_issue_releases (
    previous_execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
    successful_execution_id TEXT NOT NULL REFERENCES resource_executions(id)
) STRICT;
CREATE TRIGGER observation_retry_issue_release_no_update BEFORE UPDATE ON observation_retry_issue_releases
BEGIN SELECT RAISE(ABORT,'ObservationRetryReleaseImmutable'); END;
CREATE TRIGGER observation_retry_issue_release_no_delete BEFORE DELETE ON observation_retry_issue_releases
BEGIN SELECT RAISE(ABORT,'ObservationRetryReleaseImmutable'); END;
