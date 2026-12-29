-- Observation backup acceptance is a first acceptance per archive only.
-- A repeated operation, restart retry, or re-import of the same verified
-- archive returns this receipt. The same package id with a different source or
-- logical content fingerprint is a conflict. Receipts keep identifiers and
-- digests only; never backup payloads.
CREATE TABLE observation_backup_receipts (
    operation_id TEXT PRIMARY KEY,
    package_id TEXT NOT NULL,
    source TEXT NOT NULL CHECK(length(source) BETWEEN 1 AND 1024),
    fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64 AND fingerprint NOT GLOB '*[^0-9a-f]*'),
    world_id TEXT NOT NULL UNIQUE REFERENCES worlds(id),
    selected_place_id TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX observation_backup_first_acceptance
    ON observation_backup_receipts(package_id);

CREATE TRIGGER observation_backup_receipt_no_update
BEFORE UPDATE ON observation_backup_receipts
BEGIN SELECT RAISE(ABORT,'ObservationBackupReceiptImmutable'); END;

CREATE TRIGGER observation_backup_receipt_no_delete
BEFORE DELETE ON observation_backup_receipts
BEGIN SELECT RAISE(ABORT,'ObservationBackupReceiptImmutable'); END;
