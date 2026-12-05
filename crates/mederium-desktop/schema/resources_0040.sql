-- Existing turns and legacy execution accounts retain their original receipts.
CREATE TABLE speech_energy_debits (
 turn_id TEXT PRIMARY KEY REFERENCES simulation_turns(id),
 agent_id TEXT NOT NULL REFERENCES resident_energy(agent_id),
 estimated_tokens INTEGER NOT NULL CHECK(estimated_tokens>0),
 before_raw INTEGER NOT NULL CHECK(before_raw>=0),
 after_raw INTEGER NOT NULL CHECK(after_raw BETWEEN 0 AND before_raw)
) STRICT;
CREATE TRIGGER speech_energy_debits_no_update BEFORE UPDATE ON speech_energy_debits
BEGIN SELECT RAISE(ABORT,'SpeechEnergyDebitImmutable'); END;
CREATE TRIGGER speech_energy_debits_no_delete BEFORE DELETE ON speech_energy_debits
BEGIN SELECT RAISE(ABORT,'SpeechEnergyDebitImmutable'); END;
