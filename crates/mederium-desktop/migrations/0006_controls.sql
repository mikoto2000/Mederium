CREATE TABLE control_receipts (
    id TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    result TEXT NOT NULL
) STRICT;
CREATE TABLE simulation_executions (
    execution_id TEXT PRIMARY KEY REFERENCES executions(id),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id)
) STRICT;
CREATE TABLE execution_results (
    execution_id TEXT PRIMARY KEY REFERENCES executions(id),
    text TEXT NOT NULL CHECK(length(CAST(text AS BLOB))<=1048576),
    validation TEXT NOT NULL CHECK(validation IN ('Valid','Invalid'))
) STRICT;
