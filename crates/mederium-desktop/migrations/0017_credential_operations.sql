CREATE TABLE credential_states (
    connection_id TEXT PRIMARY KEY REFERENCES connections(id),
    config_revision INTEGER NOT NULL CHECK(config_revision>0),
    revision INTEGER NOT NULL CHECK(revision>0),
    generation INTEGER CHECK(generation>0),
    state TEXT NOT NULL CHECK(state IN ('Stored','Empty','Indeterminate')),
    CHECK(state!='Stored' OR generation IS NOT NULL),
    CHECK(state!='Empty' OR generation IS NULL)
) STRICT;
CREATE TABLE credential_operations (
    command_id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES connections(id),
    config_revision INTEGER NOT NULL CHECK(config_revision>0),
    expected_revision INTEGER NOT NULL CHECK(expected_revision>=0),
    result_revision INTEGER NOT NULL CHECK(result_revision>expected_revision),
    kind TEXT NOT NULL CHECK(kind IN ('Set','Delete')),
    generation INTEGER CHECK(generation>0),
    state TEXT NOT NULL CHECK(state IN ('Prepared','Applied','Failed','CleanupPending')),
    CHECK((kind='Set' AND generation IS NOT NULL) OR (kind='Delete' AND generation IS NULL))
) STRICT;
CREATE UNIQUE INDEX credential_generation_once ON credential_operations(connection_id,generation) WHERE kind='Set';
CREATE TRIGGER credential_operation_identity_immutable BEFORE UPDATE OF command_id,connection_id,config_revision,expected_revision,result_revision,kind,generation ON credential_operations BEGIN
    SELECT RAISE(ABORT,'CredentialOperationImmutable');
END;
