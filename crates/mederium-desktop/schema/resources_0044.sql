CREATE TABLE resource_decision_output_limits (
 execution_id TEXT PRIMARY KEY REFERENCES resource_result_failures(execution_id),
 basis TEXT NOT NULL CHECK(basis IN ('Explicit','ConfirmedUsage')),
 sent_limit INTEGER NOT NULL CHECK(sent_limit > 0 AND sent_limit <= 4294967295)
) STRICT;
CREATE TRIGGER resource_decision_output_limits_no_update BEFORE UPDATE ON resource_decision_output_limits
BEGIN SELECT RAISE(ABORT,'ResourceDecisionOutputLimitImmutable'); END;
CREATE TRIGGER resource_decision_output_limits_no_delete BEFORE DELETE ON resource_decision_output_limits
BEGIN SELECT RAISE(ABORT,'ResourceDecisionOutputLimitImmutable'); END;

-- Preserve prior correction links while allowing originals with non-JSON failures.
DROP TRIGGER resource_decision_corrections_no_update;
DROP TRIGGER resource_decision_corrections_no_delete;
ALTER TABLE resource_decision_corrections RENAME TO resource_decision_corrections_v43;
CREATE TABLE resource_decision_corrections (
 turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
 agent_id TEXT NOT NULL REFERENCES agents(id),
 original_execution_id TEXT NOT NULL UNIQUE REFERENCES resource_result_failures(execution_id),
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
 PRIMARY KEY(turn_id,agent_id),
 CHECK(original_execution_id<>execution_id)
) STRICT;
INSERT INTO resource_decision_corrections SELECT * FROM resource_decision_corrections_v43;
DROP TABLE resource_decision_corrections_v43;
CREATE TRIGGER resource_decision_corrections_no_update BEFORE UPDATE ON resource_decision_corrections
BEGIN SELECT RAISE(ABORT,'ResourceDecisionCorrectionImmutable'); END;
CREATE TRIGGER resource_decision_corrections_no_delete BEFORE DELETE ON resource_decision_corrections
BEGIN SELECT RAISE(ABORT,'ResourceDecisionCorrectionImmutable'); END;
