CREATE TABLE inference_mode (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    mode TEXT NOT NULL CHECK(mode IN ('Mock','Native')),
    revision INTEGER NOT NULL CHECK(revision>=0)
) STRICT;
INSERT INTO inference_mode VALUES(1,'Mock',0);
CREATE TABLE inference_mode_commands (
    command_id TEXT PRIMARY KEY,
    expected_revision INTEGER NOT NULL,
    mode TEXT NOT NULL CHECK(mode IN ('Mock','Native'))
) STRICT;
