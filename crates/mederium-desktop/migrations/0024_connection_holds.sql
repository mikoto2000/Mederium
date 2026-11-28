CREATE TABLE native_connection_hold_events (
    execution_id TEXT PRIMARY KEY REFERENCES native_execution_bindings(execution_id),
    connection_id TEXT NOT NULL REFERENCES connections(id),
    reason TEXT NOT NULL CHECK(reason IN ('Transport','ProviderRejected','RecoveredUnknown','CredentialUnavailable','SecurityRejected'))
) STRICT;
CREATE TABLE native_connection_holds (
    connection_id TEXT PRIMARY KEY REFERENCES connections(id),
    revision INTEGER NOT NULL CHECK(revision > 0),
    active INTEGER NOT NULL CHECK(active IN (0,1)),
    execution_id TEXT NOT NULL REFERENCES native_connection_hold_events(execution_id),
    reason TEXT NOT NULL CHECK(reason IN ('Transport','ProviderRejected','RecoveredUnknown','CredentialUnavailable','SecurityRejected'))
) STRICT;
