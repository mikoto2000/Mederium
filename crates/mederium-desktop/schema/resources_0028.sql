CREATE TABLE resource_result_failures (
 execution_id TEXT PRIMARY KEY REFERENCES resource_result_facts(execution_id),
 failure TEXT NOT NULL CHECK(failure IN (
  'PurposeContract','Missing','CredentialEcho','HttpStatus','Malformed',
  'Truncated','ToolRequested','Refused','Empty','Unsupported'
 ))
) STRICT;
CREATE TRIGGER resource_result_failures_require_failed_result BEFORE INSERT ON resource_result_failures
WHEN NOT EXISTS(SELECT 1 FROM resource_result_facts r WHERE r.execution_id=NEW.execution_id AND r.status IN ('Invalid','Missing'))
BEGIN SELECT RAISE(ABORT,'ResourceResultFailureRequiresFailedResult'); END;
CREATE TRIGGER resource_result_failures_no_update BEFORE UPDATE ON resource_result_failures
BEGIN SELECT RAISE(ABORT,'ResourceResultFailureImmutable'); END;
CREATE TRIGGER resource_result_failures_no_delete BEFORE DELETE ON resource_result_failures
BEGIN SELECT RAISE(ABORT,'ResourceResultFailureImmutable'); END;
