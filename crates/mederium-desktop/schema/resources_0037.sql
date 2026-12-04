DROP TRIGGER resource_resident_source_immutable;
CREATE TRIGGER resource_resident_identity_immutable BEFORE UPDATE OF agent_id,world_id ON resource_residents
BEGIN SELECT RAISE(ABORT,'ResidentIdentityImmutable'); END;
