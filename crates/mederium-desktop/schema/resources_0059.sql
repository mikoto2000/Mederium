-- Local retirements preserve the original resident, including its durable accounts.
CREATE TABLE local_resident_transfers (
    id TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL,
    source_resident_id TEXT NOT NULL,
    world_id TEXT NOT NULL,
    place_id TEXT NOT NULL,
    resident_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('Relocate','Copy','Move')),
    acceptance_id TEXT REFERENCES resident_transfer_acceptances(id),
    CHECK((kind='Relocate')=(acceptance_id IS NULL)),
    CHECK((kind='Relocate')=(resident_id=source_resident_id))
) STRICT;
CREATE TABLE resident_retirements (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    transfer_id TEXT NOT NULL UNIQUE REFERENCES local_resident_transfers(id)
) STRICT;
CREATE TRIGGER retired_resident_no_reinvite_insert BEFORE INSERT ON memberships
WHEN NEW.present=1 AND EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'RetiredResident'); END;
CREATE TRIGGER retired_resident_no_reinvite_update BEFORE UPDATE ON memberships
WHEN NEW.present=1 AND EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'RetiredResident'); END;
CREATE TRIGGER retired_resident_no_new_execution BEFORE INSERT ON resource_executions
WHEN EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'RetiredResident'); END;
CREATE TRIGGER retired_resident_no_definition_update BEFORE UPDATE ON agents
WHEN EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'RetiredResident'); END;

DROP VIEW selected_resident_placements;
CREATE VIEW selected_resident_placements AS
SELECT r.agent_id,r.place_id FROM resident_placements r JOIN selected_observation_place p ON p.id=r.place_id
WHERE NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=r.agent_id);

