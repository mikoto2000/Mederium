-- Definition-only imports have no local execution or observation to attribute.
CREATE TABLE world_set_receipts (
    operation_id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64 AND fingerprint NOT GLOB '*[^0-9a-f]*'),
    world_id TEXT NOT NULL UNIQUE REFERENCES worlds(id),
    initial_place_id TEXT NOT NULL,
    additional_copy INTEGER NOT NULL CHECK(additional_copy IN (0,1)),
    UNIQUE(operation_id,world_id)
) STRICT;
CREATE UNIQUE INDEX world_set_first_acceptance ON world_set_receipts(package_id)
WHERE additional_copy=0;

CREATE TABLE world_set_profile_origins (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    world_id TEXT NOT NULL,
    soul_sha256 TEXT NOT NULL CHECK(length(soul_sha256)=64 AND soul_sha256 NOT GLOB '*[^0-9a-f]*'),
    stamina_assessed INTEGER NOT NULL CHECK(stamina_assessed IN (0,1)),
    traits_assessed INTEGER NOT NULL CHECK(traits_assessed IN (0,1)),
    CHECK(stamina_assessed OR traits_assessed),
    FOREIGN KEY(operation_id,world_id) REFERENCES world_set_receipts(operation_id,world_id)
) STRICT;

CREATE TRIGGER world_set_profile_origin_owner BEFORE INSERT ON world_set_profile_origins
WHEN NOT EXISTS(
    SELECT 1 FROM agents a JOIN resource_residents r ON r.agent_id=a.id AND r.world_id=a.world_id
    WHERE a.id=NEW.agent_id AND a.world_id=NEW.world_id AND r.state='Pending'
      AND r.soul_sha256=NEW.soul_sha256)
BEGIN SELECT RAISE(ABORT,'WorldSetProfileOwnerRequired'); END;

DROP TRIGGER resident_transfer_stamina_requires_origin;
CREATE TRIGGER resident_transfer_stamina_requires_origin BEFORE INSERT ON resident_assessments
WHEN NEW.execution_id IS NULL AND NOT EXISTS(
    SELECT 1 FROM resident_remembered_transfers m WHERE m.agent_id=NEW.agent_id)
AND NOT EXISTS(
    SELECT 1 FROM world_set_profile_origins d WHERE d.agent_id=NEW.agent_id AND d.stamina_assessed=1)
BEGIN SELECT RAISE(ABORT,'TransferAssessmentOriginRequired'); END;

DROP TRIGGER resident_transfer_memory_traits_requires_origin;
CREATE TRIGGER resident_transfer_memory_traits_requires_origin BEFORE INSERT ON resident_memory_traits
WHEN NEW.origin='Assessed' AND NEW.execution_id IS NULL AND NOT EXISTS(
    SELECT 1 FROM resident_remembered_transfers m WHERE m.agent_id=NEW.agent_id AND m.trait_origin IS NOT NULL)
AND NOT EXISTS(
    SELECT 1 FROM world_set_profile_origins d
    WHERE d.agent_id=NEW.agent_id AND d.traits_assessed=1 AND d.soul_sha256=NEW.soul_hash)
BEGIN SELECT RAISE(ABORT,'TransferTraitsOriginRequired'); END;

CREATE TRIGGER world_set_receipt_no_update BEFORE UPDATE ON world_set_receipts
BEGIN SELECT RAISE(ABORT,'WorldSetReceiptImmutable'); END;
CREATE TRIGGER world_set_receipt_no_delete BEFORE DELETE ON world_set_receipts
BEGIN SELECT RAISE(ABORT,'WorldSetReceiptImmutable'); END;
CREATE TRIGGER world_set_profile_origin_no_update BEFORE UPDATE ON world_set_profile_origins
BEGIN SELECT RAISE(ABORT,'WorldSetProfileOriginImmutable'); END;
