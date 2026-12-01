CREATE TABLE generation2_turn_executions (
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
 agent_id TEXT NOT NULL REFERENCES agents(id),
 role TEXT NOT NULL CHECK(role IN ('Decision','Utterance','Summary'))
) STRICT;
CREATE UNIQUE INDEX generation2_one_decision ON generation2_turn_executions(turn_id,agent_id) WHERE role='Decision';
CREATE UNIQUE INDEX generation2_one_utterance ON generation2_turn_executions(turn_id) WHERE role='Utterance';
CREATE TABLE turn_no_inference_witness (
 turn_id TEXT PRIMARY KEY REFERENCES simulation_turns(id),
 world_id TEXT NOT NULL,
 configuration_revision INTEGER NOT NULL CHECK(configuration_revision>0),
 minimum_reservation INTEGER NOT NULL CHECK(minimum_reservation>0),
 source_hash TEXT NOT NULL CHECK(length(source_hash)=64)
) STRICT;
CREATE TABLE turn_recovery_receipts (
 turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
 agent_id TEXT NOT NULL REFERENCES resident_energy(agent_id),
 before_raw INTEGER NOT NULL,
 after_raw INTEGER NOT NULL,
 held INTEGER NOT NULL CHECK(held>=0),
 own_requested INTEGER NOT NULL CHECK(own_requested>=0),
 own_applied INTEGER NOT NULL CHECK(own_applied BETWEEN 0 AND own_requested),
 other_requested INTEGER NOT NULL CHECK(other_requested>=0),
 other_applied INTEGER NOT NULL CHECK(other_applied BETWEEN 0 AND other_requested),
 PRIMARY KEY(turn_id,agent_id),
 CHECK(after_raw-before_raw=own_applied+other_applied)
) STRICT;
CREATE TRIGGER generation2_turn_execution_no_update BEFORE UPDATE ON generation2_turn_executions
BEGIN SELECT RAISE(ABORT,'TurnExecutionImmutable'); END;
CREATE TRIGGER generation2_turn_execution_no_delete BEFORE DELETE ON generation2_turn_executions
BEGIN SELECT RAISE(ABORT,'TurnExecutionImmutable'); END;
CREATE TRIGGER turn_witness_no_update BEFORE UPDATE ON turn_no_inference_witness
BEGIN SELECT RAISE(ABORT,'TurnWitnessImmutable'); END;
CREATE TRIGGER turn_witness_no_delete BEFORE DELETE ON turn_no_inference_witness
BEGIN SELECT RAISE(ABORT,'TurnWitnessImmutable'); END;
CREATE TRIGGER turn_recovery_no_update BEFORE UPDATE ON turn_recovery_receipts
BEGIN SELECT RAISE(ABORT,'TurnRecoveryImmutable'); END;
CREATE TRIGGER turn_recovery_no_delete BEFORE DELETE ON turn_recovery_receipts
BEGIN SELECT RAISE(ABORT,'TurnRecoveryImmutable'); END;
