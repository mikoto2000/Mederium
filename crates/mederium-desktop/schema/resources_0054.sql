-- Transfer acceptance history contains only identifiers and fingerprints.
-- Local world deletion leaves these tombstones available for replay.
CREATE TABLE resident_transfer_acceptances (
    id TEXT PRIMARY KEY,
    source_store_id TEXT NOT NULL,
    package_id TEXT NOT NULL,
    payload_fingerprint TEXT NOT NULL CHECK(length(payload_fingerprint)=64),
    source_world_id TEXT NOT NULL,
    source_place_id TEXT,
    source_resident_id TEXT NOT NULL,
    world_id TEXT NOT NULL REFERENCES worlds(id),
    place_id TEXT NOT NULL,
    resident_id TEXT NOT NULL UNIQUE,
    prior_acceptance_id TEXT REFERENCES resident_transfer_acceptances(id)
) STRICT;

CREATE UNIQUE INDEX resident_transfer_first_acceptance
    ON resident_transfer_acceptances(source_store_id, package_id)
    WHERE prior_acceptance_id IS NULL;

CREATE TRIGGER resident_transfer_acceptance_no_update
    BEFORE UPDATE ON resident_transfer_acceptances
BEGIN
    SELECT RAISE(ABORT,'ResidentTransferAcceptanceImmutable');
END;

CREATE TRIGGER resident_transfer_acceptance_no_delete
    BEFORE DELETE ON resident_transfer_acceptances
BEGIN
    SELECT RAISE(ABORT,'ResidentTransferAcceptanceImmutable');
END;
