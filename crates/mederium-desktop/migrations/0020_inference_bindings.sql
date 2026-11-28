CREATE TABLE native_execution_bindings (
    execution_id TEXT PRIMARY KEY REFERENCES executions(id),
    profile_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL CHECK(json_valid(snapshot_json)),
    FOREIGN KEY(profile_id, contract_revision) REFERENCES model_contract_versions(profile_id, revision)
) STRICT;
CREATE TRIGGER native_execution_binding_immutable BEFORE UPDATE ON native_execution_bindings
BEGIN SELECT RAISE(ABORT, 'immutable execution binding'); END;
