CREATE TABLE management_targets (
    target TEXT PRIMARY KEY,
    accepted_revision INTEGER NOT NULL CHECK(accepted_revision>=0),
    applied_revision INTEGER NOT NULL CHECK(applied_revision>=0 AND applied_revision<=accepted_revision),
    applied_payload TEXT NOT NULL,
    preview TEXT NOT NULL
) STRICT;
CREATE TABLE pending_commands (
    accept_sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    fingerprint TEXT NOT NULL,
    target TEXT NOT NULL REFERENCES management_targets(target),
    before_revision INTEGER NOT NULL CHECK(before_revision>=0),
    after_revision INTEGER NOT NULL CHECK(after_revision>before_revision),
    payload TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('Accepted','Applied','Rejected','DependencyFailed')),
    safe_code TEXT,
    UNIQUE(target,after_revision)
) STRICT;
