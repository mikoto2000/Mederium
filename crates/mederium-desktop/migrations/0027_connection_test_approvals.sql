CREATE TABLE native_connection_test_approvals (
    command_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL UNIQUE,
    execution_id TEXT NOT NULL UNIQUE,
    connection_id TEXT NOT NULL REFERENCES connections(id),
    snapshot_json TEXT NOT NULL CHECK(json_valid(snapshot_json)),
    expires_at_ms INTEGER NOT NULL,
    FOREIGN KEY(execution_id) REFERENCES native_execution_bindings(execution_id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
