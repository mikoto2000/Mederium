-- Definitions and private state survive changes to the current world and place.
CREATE TEMP TABLE membership_upgrade_witness(ok INTEGER NOT NULL CHECK(ok=1));
INSERT INTO membership_upgrade_witness
SELECT NOT EXISTS(
    SELECT 1 FROM agents a JOIN retired_worlds w ON w.id=a.world_id
) AND NOT EXISTS(
    SELECT 1 FROM resource_residents r JOIN agents a ON a.id=r.agent_id
    WHERE r.world_id IS NOT a.world_id
) AND NOT EXISTS(
    SELECT 1 FROM resident_placements l JOIN agents a ON a.id=l.agent_id
    JOIN places p ON p.id=l.place_id WHERE p.world_id IS NOT a.world_id
) AND NOT EXISTS(
    SELECT 1 FROM memberships m WHERE m.present=1 AND (
        NOT EXISTS(SELECT 1 FROM resident_placements l WHERE l.agent_id=m.agent_id)
        OR EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=m.agent_id))
);
DROP TABLE membership_upgrade_witness;

DROP TRIGGER initial_resident_placement;
DROP TRIGGER initial_resident_placements_after_place;
DROP TRIGGER resource_resident_identity_immutable;

CREATE TABLE agents_next (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), world_id TEXT REFERENCES worlds(id),
    model_profile_id TEXT REFERENCES model_profiles(id), data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision
        AND json_extract(data,'$.worldId') IS world_id)
) STRICT;
INSERT INTO agents_next SELECT * FROM agents;
CREATE TABLE resource_residents_next (
    agent_id TEXT PRIMARY KEY,
    world_id TEXT,
    soul_sha256 TEXT NOT NULL CHECK(length(soul_sha256)=64),
    empty_soul INTEGER NOT NULL CHECK(empty_soul IN (0,1)),
    state TEXT NOT NULL CHECK(state IN ('Pending','Evaluating','Assessed')),
    revision INTEGER NOT NULL CHECK(revision>0),
    active_execution TEXT,
    CHECK((state='Evaluating')=(active_execution IS NOT NULL))
) STRICT;
INSERT INTO resource_residents_next SELECT * FROM resource_residents;
DROP TABLE agents;
DROP TABLE resource_residents;
PRAGMA legacy_alter_table=ON;
ALTER TABLE agents_next RENAME TO agents;
ALTER TABLE resource_residents_next RENAME TO resource_residents;
PRAGMA legacy_alter_table=OFF;

CREATE TRIGGER retired_agent_no_reuse BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM retired_world_entities WHERE kind='Agent' AND id=NEW.id)
  OR EXISTS(SELECT 1 FROM retired_worlds WHERE id=NEW.world_id)
BEGIN SELECT RAISE(ABORT,'RetiredAgent'); END;
CREATE TRIGGER resident_catalog_owner_on_insert BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=NEW.id AND world_id IS NOT NEW.world_id)
BEGIN SELECT RAISE(ABORT,'ResidentResourceOwner'); END;
CREATE TRIGGER retired_resident_no_definition_update BEFORE UPDATE ON agents
WHEN EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'RetiredResident'); END;
CREATE TRIGGER resident_world_guard BEFORE UPDATE OF id,world_id ON agents
WHEN NEW.id IS NOT OLD.id OR (NEW.world_id IS NOT OLD.world_id AND (
    EXISTS(SELECT 1 FROM retired_worlds WHERE id=NEW.world_id)
    OR EXISTS(SELECT 1 FROM resident_placements WHERE agent_id=OLD.id)
    OR EXISTS(SELECT 1 FROM memberships WHERE agent_id=OLD.id AND present=1)))
BEGIN SELECT RAISE(ABORT,'ResidentMembershipOwner'); END;
CREATE TRIGGER resident_current_resource_owner AFTER UPDATE OF world_id ON agents
WHEN NEW.world_id IS NOT OLD.world_id
BEGIN
    UPDATE resource_residents SET world_id=NEW.world_id,revision=revision+1 WHERE agent_id=NEW.id;
END;
CREATE TRIGGER resource_resident_owner_on_insert BEFORE INSERT ON resource_residents
WHEN EXISTS(SELECT 1 FROM agents WHERE id=NEW.agent_id AND world_id IS NOT NEW.world_id)
BEGIN SELECT RAISE(ABORT,'ResidentResourceOwner'); END;
CREATE TRIGGER resource_resident_owner_on_update BEFORE UPDATE OF agent_id,world_id ON resource_residents
WHEN NEW.agent_id IS NOT OLD.agent_id OR (NEW.world_id IS NOT OLD.world_id AND NOT EXISTS(
    SELECT 1 FROM agents WHERE id=NEW.agent_id AND world_id IS NEW.world_id))
BEGIN SELECT RAISE(ABORT,'ResidentResourceOwner'); END;
CREATE TRIGGER resident_invite_requires_place_insert BEFORE INSERT ON memberships
WHEN NEW.present=1 AND NOT EXISTS(SELECT 1 FROM resident_placements WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentNotPlaced'); END;
CREATE TRIGGER resident_invite_requires_place_update BEFORE UPDATE ON memberships
WHEN NEW.present=1 AND NOT EXISTS(SELECT 1 FROM resident_placements WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentNotPlaced'); END;
CREATE TRIGGER placed_participant_cannot_be_removed BEFORE DELETE ON resident_placements
WHEN EXISTS(SELECT 1 FROM memberships WHERE agent_id=OLD.agent_id AND present=1)
BEGIN SELECT RAISE(ABORT,'ResidentStillPresent'); END;
CREATE TRIGGER placed_participant_cannot_be_moved BEFORE UPDATE ON resident_placements
WHEN NEW.place_id<>OLD.place_id AND EXISTS(
    SELECT 1 FROM memberships WHERE agent_id=OLD.agent_id AND present=1)
BEGIN SELECT RAISE(ABORT,'ResidentStillPresent'); END;
CREATE TRIGGER world_retirement_requires_detachment BEFORE UPDATE OF data ON worlds
WHEN NEW.data=json_object('id',NEW.id,'revision',NEW.revision)
  AND EXISTS(SELECT 1 FROM agents a WHERE a.world_id=OLD.id AND
      NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id))
BEGIN SELECT RAISE(ABORT,'WorldHasResidents'); END;

-- Historical origins and private experience outlive the public place record.
-- The public chronology is removed with the place. New origins still need a live place.
CREATE TABLE observation_turn_origins_next (
    turn_id TEXT PRIMARY KEY REFERENCES simulation_turns(id) ON DELETE CASCADE,
    world_id TEXT NOT NULL REFERENCES worlds(id),
    place_id TEXT NOT NULL
) STRICT;
INSERT INTO observation_turn_origins_next SELECT * FROM observation_turn_origins;
DROP TABLE observation_turn_origins;
PRAGMA legacy_alter_table=ON;
ALTER TABLE observation_turn_origins_next RENAME TO observation_turn_origins;
PRAGMA legacy_alter_table=OFF;
CREATE INDEX observation_turns_by_place ON observation_turn_origins(place_id,turn_id);
CREATE TRIGGER observation_origin_requires_place BEFORE INSERT ON observation_turn_origins
WHEN NOT EXISTS(SELECT 1 FROM places WHERE id=NEW.place_id AND world_id=NEW.world_id)
BEGIN SELECT RAISE(ABORT,'ObservationOriginOwner'); END;
CREATE TRIGGER observation_origin_immutable BEFORE UPDATE ON observation_turn_origins
BEGIN SELECT RAISE(ABORT,'ObservationOriginImmutable'); END;
CREATE TRIGGER assign_observation_turn_position AFTER INSERT ON observation_turn_origins
BEGIN
    INSERT INTO observation_turn_positions VALUES(
        NEW.turn_id,NEW.place_id,
        1+COALESCE((SELECT max(position) FROM observation_turn_positions WHERE place_id=NEW.place_id),0)
    );
END;

-- Residents that move continue from their own previous H1 position.
DROP TRIGGER resident_memory_cursor_requires_new_resident;
CREATE TRIGGER resident_memory_cursor_covers_history BEFORE INSERT ON resident_memory_cursors
WHEN NEW.high_water < COALESCE((
    SELECT max(t.number) FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
    WHERE x.agent_id=NEW.agent_id
),0)
BEGIN SELECT RAISE(ABORT,'ResidentMemoryCursorBelowHistory'); END;
CREATE TRIGGER resident_memory_cursor_adopts_history AFTER INSERT ON resident_memory_cursors
BEGIN
    INSERT INTO resident_memory_positions
    SELECT x.agent_id,x.turn_id,t.number FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
    WHERE x.agent_id=NEW.agent_id;
END;

CREATE TRIGGER resident_execution_requires_current_world BEFORE INSERT ON resource_executions
WHEN EXISTS(SELECT 1 FROM agents a WHERE a.id=NEW.agent_id AND
    (a.world_id IS NULL OR a.world_id IS NOT NEW.world_id))
BEGIN SELECT RAISE(ABORT,'ResidentExecutionOwner'); END;

CREATE TABLE local_resident_transfers_next (
    id TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL,
    source_resident_id TEXT NOT NULL,
    world_id TEXT NOT NULL,
    place_id TEXT NOT NULL,
    resident_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('Relocate','Copy','Move')),
    acceptance_id TEXT REFERENCES resident_transfer_acceptances(id),
    CHECK((acceptance_id IS NULL)=(resident_id=source_resident_id)),
    CHECK(kind<>'Copy' OR acceptance_id IS NOT NULL),
    CHECK(kind<>'Relocate' OR acceptance_id IS NULL)
) STRICT;
INSERT INTO local_resident_transfers_next SELECT * FROM local_resident_transfers;
DROP TABLE local_resident_transfers;
PRAGMA legacy_alter_table=ON;
ALTER TABLE local_resident_transfers_next RENAME TO local_resident_transfers;
PRAGMA legacy_alter_table=OFF;

CREATE TABLE resident_transfer_acceptances_next (
    id TEXT PRIMARY KEY,
    source_store_id TEXT NOT NULL,
    package_id TEXT NOT NULL,
    payload_fingerprint TEXT NOT NULL CHECK(length(payload_fingerprint)=64),
    source_world_id TEXT NOT NULL,
    source_place_id TEXT,
    source_resident_id TEXT NOT NULL,
    world_id TEXT REFERENCES worlds(id),
    place_id TEXT,
    resident_id TEXT NOT NULL UNIQUE,
    prior_acceptance_id TEXT REFERENCES resident_transfer_acceptances(id),
    CHECK((world_id IS NULL)=(place_id IS NULL))
) STRICT;
INSERT INTO resident_transfer_acceptances_next SELECT * FROM resident_transfer_acceptances;
DROP TABLE resident_transfer_acceptances;
PRAGMA legacy_alter_table=ON;
ALTER TABLE resident_transfer_acceptances_next RENAME TO resident_transfer_acceptances;
PRAGMA legacy_alter_table=OFF;
CREATE UNIQUE INDEX resident_transfer_first_acceptance
    ON resident_transfer_acceptances(source_store_id,package_id) WHERE prior_acceptance_id IS NULL;
CREATE TRIGGER resident_transfer_acceptance_no_update BEFORE UPDATE ON resident_transfer_acceptances
BEGIN SELECT RAISE(ABORT,'ResidentTransferAcceptanceImmutable'); END;
CREATE TRIGGER resident_transfer_acceptance_no_delete BEFORE DELETE ON resident_transfer_acceptances
BEGIN SELECT RAISE(ABORT,'ResidentTransferAcceptanceImmutable'); END;

DROP TRIGGER resident_transfer_initial_memory_owner;
CREATE TRIGGER resident_transfer_initial_memory_owner BEFORE INSERT ON resident_transfer_initial_memory
WHEN NOT EXISTS (
    SELECT 1 FROM resident_remembered_transfers t JOIN resident_transfer_acceptances a ON a.id=t.acceptance_id
    JOIN agents owner ON owner.id=a.resident_id AND owner.world_id IS a.world_id
    JOIN memberships m ON m.agent_id=owner.id
    WHERE t.agent_id=NEW.agent_id AND owner.id=t.agent_id AND a.id=NEW.acceptance_id
      AND owner.model_profile_id IS NULL AND m.present=0
)
BEGIN SELECT RAISE(ABORT,'ResidentTransferInitialMemoryOwnerRequired'); END;
