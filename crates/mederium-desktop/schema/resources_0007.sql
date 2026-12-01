CREATE TABLE resource_store_identity (
 singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 id TEXT NOT NULL UNIQUE
) STRICT;
CREATE TRIGGER resource_store_identity_no_update BEFORE UPDATE ON resource_store_identity
BEGIN SELECT RAISE(ABORT,'ResourceStoreIdentityImmutable'); END;
CREATE TRIGGER resource_store_identity_no_delete BEFORE DELETE ON resource_store_identity
BEGIN SELECT RAISE(ABORT,'ResourceStoreIdentityImmutable'); END;
