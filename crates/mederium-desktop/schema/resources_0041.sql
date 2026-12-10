CREATE TABLE resource_decision_failures (
 execution_id TEXT PRIMARY KEY REFERENCES resource_result_failures(execution_id),
 code TEXT NOT NULL CHECK(code IN (
  'BodyTooLarge','InvalidJson','MissingRequiredField','TypeMismatch','UnknownKey',
  'DuplicateKey','OutOfRange','BlankReason','ReasonTooLong','InvalidActivityKind',
  'InvalidActivityText','IncompleteActivityPair','ActivityKindOnlyChange'
 )),
 field TEXT CHECK(field IN ('wantsToSpeak','speakingDesire','reason','currentActivity','activityKind'))
) STRICT;
CREATE TRIGGER resource_decision_failures_require_decision BEFORE INSERT ON resource_decision_failures
WHEN NOT EXISTS(
 SELECT 1 FROM resource_result_failures f
 JOIN resource_executions e ON e.id=f.execution_id
 JOIN resource_result_facts r ON r.execution_id=f.execution_id
 WHERE f.execution_id=NEW.execution_id AND f.failure='PurposeContract' AND e.purpose='Decision' AND r.status='Invalid'
)
BEGIN SELECT RAISE(ABORT,'ResourceDecisionFailureRequiresInvalidDecision'); END;
CREATE TRIGGER resource_decision_failures_no_update BEFORE UPDATE ON resource_decision_failures
BEGIN SELECT RAISE(ABORT,'ResourceDecisionFailureImmutable'); END;
CREATE TRIGGER resource_decision_failures_no_delete BEFORE DELETE ON resource_decision_failures
BEGIN SELECT RAISE(ABORT,'ResourceDecisionFailureImmutable'); END;
