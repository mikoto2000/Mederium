CREATE TABLE resource_energy_holds (
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 agent_id TEXT NOT NULL REFERENCES resident_energy(agent_id),
 held INTEGER NOT NULL CHECK(held>=0),
 accounted INTEGER NOT NULL CHECK(accounted>=0),
 revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;
CREATE TRIGGER resource_energy_hold_no_delete BEFORE DELETE ON resource_energy_holds
BEGIN SELECT RAISE(ABORT,'ResourceHoldHistoryRequired'); END;
CREATE TRIGGER resource_energy_hold_owner_immutable BEFORE UPDATE OF execution_id,agent_id ON resource_energy_holds
BEGIN SELECT RAISE(ABORT,'ResourceHoldOwnerImmutable'); END;
CREATE TABLE resource_energy_credits (
 execution_id TEXT NOT NULL,
 usage_revision INTEGER NOT NULL CHECK(usage_revision>0),
 discarded_credit INTEGER NOT NULL CHECK(discarded_credit>=0),
 PRIMARY KEY(execution_id,usage_revision),
 FOREIGN KEY(execution_id) REFERENCES resource_executions(id)
) STRICT;
CREATE TRIGGER resource_energy_credit_no_update BEFORE UPDATE ON resource_energy_credits
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_energy_credit_no_delete BEFORE DELETE ON resource_energy_credits
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
