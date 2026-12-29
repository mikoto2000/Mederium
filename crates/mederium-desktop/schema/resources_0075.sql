-- Observation backup acceptance may restore assessed stamina and memory traits
-- captured from native state without creating a local execution or sending record.
CREATE UNIQUE INDEX observation_backup_receipt_world_pair
    ON observation_backup_receipts(operation_id,world_id);

CREATE TABLE observation_backup_profile_origins (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    world_id TEXT NOT NULL,
    soul_sha256 TEXT NOT NULL CHECK(length(soul_sha256)=64 AND soul_sha256 NOT GLOB '*[^0-9a-f]*'),
    stamina_assessed INTEGER NOT NULL CHECK(stamina_assessed IN (0,1)),
    traits_assessed INTEGER NOT NULL CHECK(traits_assessed IN (0,1)),
    CHECK(stamina_assessed OR traits_assessed),
    FOREIGN KEY(operation_id,world_id) REFERENCES observation_backup_receipts(operation_id,world_id)
) STRICT;

CREATE TRIGGER observation_backup_profile_origin_owner BEFORE INSERT ON observation_backup_profile_origins
WHEN NOT EXISTS (
    SELECT 1 FROM agents a JOIN resource_residents r ON r.agent_id=a.id AND r.world_id=a.world_id
    WHERE a.id=NEW.agent_id AND a.world_id=NEW.world_id AND r.soul_sha256=NEW.soul_sha256)
BEGIN SELECT RAISE(ABORT,'ObservationBackupProfileOwnerRequired'); END;

CREATE TRIGGER observation_backup_profile_origin_no_update
BEFORE UPDATE ON observation_backup_profile_origins
BEGIN SELECT RAISE(ABORT,'ObservationBackupProfileOriginImmutable'); END;

DROP TRIGGER resident_transfer_stamina_requires_origin;
CREATE TRIGGER resident_transfer_stamina_requires_origin BEFORE INSERT ON resident_assessments
WHEN NEW.execution_id IS NULL AND NOT EXISTS (
    SELECT 1 FROM resident_remembered_transfers m WHERE m.agent_id=NEW.agent_id)
AND NOT EXISTS (
    SELECT 1 FROM world_set_profile_origins d WHERE d.agent_id=NEW.agent_id AND d.stamina_assessed=1)
AND NOT EXISTS (
    SELECT 1 FROM observation_backup_profile_origins d WHERE d.agent_id=NEW.agent_id AND d.stamina_assessed=1)
BEGIN SELECT RAISE(ABORT,'TransferAssessmentOriginRequired'); END;

DROP TRIGGER resident_transfer_memory_traits_requires_origin;
CREATE TRIGGER resident_transfer_memory_traits_requires_origin BEFORE INSERT ON resident_memory_traits
WHEN NEW.origin='Assessed' AND NEW.execution_id IS NULL AND NOT EXISTS (
    SELECT 1 FROM resident_remembered_transfers m WHERE m.agent_id=NEW.agent_id AND m.trait_origin IS NOT NULL)
AND NOT EXISTS (
    SELECT 1 FROM world_set_profile_origins d
    WHERE d.agent_id=NEW.agent_id AND d.traits_assessed=1 AND d.soul_sha256=NEW.soul_hash)
AND NOT EXISTS (
    SELECT 1 FROM observation_backup_profile_origins d
    WHERE d.agent_id=NEW.agent_id AND d.traits_assessed=1 AND d.soul_sha256=NEW.soul_hash)
BEGIN SELECT RAISE(ABORT,'TransferTraitsOriginRequired'); END;
