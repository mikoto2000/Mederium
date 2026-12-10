CREATE TABLE resource_decision_corrections (
 turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
 agent_id TEXT NOT NULL REFERENCES agents(id),
 original_execution_id TEXT NOT NULL UNIQUE REFERENCES resource_decision_failures(execution_id),
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
 PRIMARY KEY(turn_id,agent_id),
 CHECK(original_execution_id<>execution_id)
) STRICT;
CREATE TRIGGER resource_decision_corrections_no_update BEFORE UPDATE ON resource_decision_corrections
BEGIN SELECT RAISE(ABORT,'ResourceDecisionCorrectionImmutable'); END;
CREATE TRIGGER resource_decision_corrections_no_delete BEFORE DELETE ON resource_decision_corrections
BEGIN SELECT RAISE(ABORT,'ResourceDecisionCorrectionImmutable'); END;
