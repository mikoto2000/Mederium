-- Local proof of a generation's store, without the credential or store path.
-- A row without a fingerprint represents a write that never reached the vault.
CREATE TABLE credential_store_bindings (
    command_id TEXT PRIMARY KEY REFERENCES credential_operations(command_id) ON DELETE CASCADE,
    fingerprint BLOB CHECK(fingerprint IS NULL OR length(fingerprint)=32),
    removed INTEGER NOT NULL DEFAULT 0 CHECK(removed IN (0,1)),
    CHECK(removed=0 OR fingerprint IS NOT NULL)
) STRICT;

CREATE TRIGGER credential_store_binding_immutable
BEFORE UPDATE ON credential_store_bindings
WHEN NEW.command_id IS NOT OLD.command_id
  OR (OLD.fingerprint IS NOT NULL AND NEW.fingerprint IS NOT OLD.fingerprint)
  OR NEW.removed < OLD.removed
BEGIN
    SELECT RAISE(ABORT,'CredentialStoreBindingImmutable');
END;
