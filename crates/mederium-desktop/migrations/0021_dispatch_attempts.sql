CREATE TABLE native_dispatch_attempts (
    execution_id TEXT PRIMARY KEY REFERENCES native_execution_bindings(execution_id),
    claimed_at_ms INTEGER NOT NULL
) STRICT;
