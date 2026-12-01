CREATE TABLE world_vigor (
 world_id TEXT PRIMARY KEY,
 value TEXT NOT NULL CHECK(value IN ('Calm','Moderate','Lively')),
 revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;
CREATE TABLE care_queue (
 command_id TEXT PRIMARY KEY REFERENCES resource_commands(id),
 world_id TEXT NOT NULL,
 eligible INTEGER NOT NULL CHECK(eligible>=0),
 excluded INTEGER NOT NULL CHECK(excluded>=0)
) STRICT;
CREATE TABLE care_targets (
 command_id TEXT NOT NULL REFERENCES care_queue(command_id),
 agent_id TEXT NOT NULL REFERENCES resource_residents(agent_id),
 eligible INTEGER NOT NULL CHECK(eligible IN (0,1)),
 PRIMARY KEY(command_id,agent_id)
) STRICT;
CREATE TABLE care_energy_receipts (
 command_id TEXT NOT NULL,
 agent_id TEXT NOT NULL,
 before_raw INTEGER NOT NULL,
 after_raw INTEGER NOT NULL,
 held INTEGER NOT NULL CHECK(held>=0),
 requested INTEGER NOT NULL CHECK(requested>=0),
 applied INTEGER NOT NULL CHECK(applied>=0 AND applied<=requested),
 PRIMARY KEY(command_id,agent_id),
 FOREIGN KEY(command_id,agent_id) REFERENCES care_targets(command_id,agent_id),
 CHECK(after_raw-before_raw=applied)
) STRICT;
CREATE TABLE care_completions (
 command_id TEXT PRIMARY KEY REFERENCES care_queue(command_id),
 applied_residents INTEGER NOT NULL CHECK(applied_residents>=0)
) STRICT;
CREATE TRIGGER care_queue_immutable_update BEFORE UPDATE ON care_queue
BEGIN SELECT RAISE(ABORT,'CareQueueImmutable'); END;
CREATE TRIGGER care_queue_immutable_delete BEFORE DELETE ON care_queue
BEGIN SELECT RAISE(ABORT,'CareQueueImmutable'); END;
CREATE TRIGGER care_targets_immutable_update BEFORE UPDATE ON care_targets
BEGIN SELECT RAISE(ABORT,'CareTargetsImmutable'); END;
CREATE TRIGGER care_targets_immutable_delete BEFORE DELETE ON care_targets
BEGIN SELECT RAISE(ABORT,'CareTargetsImmutable'); END;
CREATE TRIGGER care_energy_receipt_immutable_update BEFORE UPDATE ON care_energy_receipts
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
CREATE TRIGGER care_energy_receipt_immutable_delete BEFORE DELETE ON care_energy_receipts
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
CREATE TRIGGER care_completion_immutable_update BEFORE UPDATE ON care_completions
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
CREATE TRIGGER care_completion_immutable_delete BEFORE DELETE ON care_completions
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
