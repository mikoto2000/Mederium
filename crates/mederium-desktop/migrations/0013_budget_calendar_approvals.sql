CREATE TABLE budget_calendar_approvals (
    command_id TEXT PRIMARY KEY,
    expected_revision INTEGER NOT NULL CHECK(expected_revision>0),
    approved_utc_ms INTEGER NOT NULL,
    applied_utc_ms INTEGER NOT NULL,
    applied_revision INTEGER NOT NULL CHECK(applied_revision>expected_revision)
) STRICT;
