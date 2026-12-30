CREATE TABLE world_set_initial_memory (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    world_id TEXT NOT NULL,
    resident_key TEXT NOT NULL,
    body TEXT NOT NULL CHECK(length(CAST(body AS BLOB)) BETWEEN 1 AND 1048576),
    body_sha256 TEXT NOT NULL CHECK(length(body_sha256)=64 AND body_sha256 NOT GLOB '*[^0-9a-f]*'),
    UNIQUE(operation_id,resident_key),
    FOREIGN KEY(operation_id,world_id) REFERENCES world_set_receipts(operation_id,world_id)
) STRICT;
CREATE TRIGGER world_set_initial_memory_owner BEFORE INSERT ON world_set_initial_memory
WHEN NOT EXISTS (
    SELECT 1 FROM agents a JOIN memberships m ON m.agent_id=a.id
    WHERE a.id=NEW.agent_id AND a.world_id=NEW.world_id AND a.model_profile_id IS NULL
      AND m.present=0
      AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
)
BEGIN SELECT RAISE(ABORT,'WorldSetInitialMemoryOwnerRequired'); END;
CREATE TRIGGER world_set_initial_memory_immutable BEFORE UPDATE ON world_set_initial_memory
BEGIN SELECT RAISE(ABORT,'WorldSetInitialMemoryImmutable'); END;

CREATE TABLE resident_transfer_initial_memory (
    agent_id TEXT PRIMARY KEY REFERENCES resident_remembered_transfers(agent_id) ON DELETE CASCADE,
    acceptance_id TEXT NOT NULL UNIQUE REFERENCES resident_transfer_acceptances(id),
    placement TEXT NOT NULL CHECK(length(CAST(placement AS BLOB)) <= 6295552 AND json_valid(placement))
) STRICT;
CREATE TRIGGER resident_transfer_initial_memory_owner BEFORE INSERT ON resident_transfer_initial_memory
WHEN NOT EXISTS (
    SELECT 1 FROM resident_remembered_transfers t JOIN resident_transfer_acceptances a ON a.id=t.acceptance_id
    JOIN agents owner ON owner.id=a.resident_id AND owner.world_id=a.world_id
    JOIN memberships m ON m.agent_id=owner.id
    WHERE t.agent_id=NEW.agent_id AND owner.id=t.agent_id AND a.id=NEW.acceptance_id
      AND owner.model_profile_id IS NULL AND m.present=0
)
BEGIN SELECT RAISE(ABORT,'ResidentTransferInitialMemoryOwnerRequired'); END;
CREATE TRIGGER resident_transfer_initial_memory_immutable BEFORE UPDATE ON resident_transfer_initial_memory
BEGIN SELECT RAISE(ABORT,'ResidentTransferInitialMemoryImmutable'); END;
