-- Append-only connection quarantine. Configuration changes cannot clear it.
CREATE TABLE resource_connection_issues (
 sequence INTEGER PRIMARY KEY AUTOINCREMENT,
 source_id TEXT NOT NULL,
 source_kind TEXT NOT NULL CHECK(source_kind IN ('Generation','Metadata')),
 connection_id TEXT NOT NULL REFERENCES connections(id),
 reason TEXT NOT NULL CHECK(reason IN ('Transport','ProviderRejected','RecoveredUnknown','CredentialUnavailable','SecurityRejected')),
 evidence_revision INTEGER NOT NULL DEFAULT 0 CHECK(evidence_revision>=0),
 UNIQUE(source_id,reason,evidence_revision)
) STRICT;
CREATE TABLE resource_connection_releases (
 probe_id TEXT PRIMARY KEY REFERENCES resource_probe_approvals(execution_id),
 connection_id TEXT NOT NULL REFERENCES connections(id),
 expected_revision INTEGER NOT NULL CHECK(expected_revision>=0),
 through_sequence INTEGER NOT NULL CHECK(through_sequence>=0)
) STRICT;
CREATE TRIGGER resource_connection_issues_immutable_update BEFORE UPDATE ON resource_connection_issues
BEGIN SELECT RAISE(ABORT,'ConnectionFactImmutable'); END;
CREATE TRIGGER resource_connection_issues_immutable_delete BEFORE DELETE ON resource_connection_issues
BEGIN SELECT RAISE(ABORT,'ConnectionFactImmutable'); END;
CREATE TRIGGER resource_connection_releases_immutable_update BEFORE UPDATE ON resource_connection_releases
BEGIN SELECT RAISE(ABORT,'ConnectionFactImmutable'); END;
CREATE TRIGGER resource_connection_releases_immutable_delete BEFORE DELETE ON resource_connection_releases
BEGIN SELECT RAISE(ABORT,'ConnectionFactImmutable'); END;
