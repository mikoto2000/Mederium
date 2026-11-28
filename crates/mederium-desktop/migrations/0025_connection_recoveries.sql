CREATE TABLE native_connection_recoveries (
    command_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL UNIQUE,
    execution_id TEXT NOT NULL UNIQUE,
    connection_id TEXT NOT NULL REFERENCES connections(id),
    hold_revision INTEGER NOT NULL CHECK(hold_revision > 0),
    snapshot_json TEXT NOT NULL CHECK(json_valid(snapshot_json)),
    expires_at_ms INTEGER NOT NULL,
    FOREIGN KEY(execution_id) REFERENCES native_execution_bindings(execution_id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TABLE native_connection_recovery_results (
    execution_id TEXT PRIMARY KEY REFERENCES native_connection_recoveries(execution_id),
    resolved INTEGER NOT NULL CHECK(resolved IN (0,1))
) STRICT;
