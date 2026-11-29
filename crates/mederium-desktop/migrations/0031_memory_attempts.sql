CREATE TABLE memory_steps (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    generation INTEGER NOT NULL DEFAULT 0 CHECK(generation>=0),
    depth INTEGER NOT NULL CHECK(depth BETWEEN 1 AND 16),
    ranges_json TEXT NOT NULL CHECK(json_valid(ranges_json)),
    input_hash TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Planned' CHECK(status IN ('Planned','Prepared','Accepted','ResultMissing','NoProgress','LimitReached','ConfigurationBlocked','BudgetWaiting')),
    selected_execution_id TEXT,
    output_source_id TEXT REFERENCES memory_sources(id),
    input_tokens INTEGER CHECK(input_tokens>=0),
    output_tokens INTEGER CHECK(output_tokens>=0),
    UNIQUE(job_id,ordinal)
) STRICT;
CREATE TABLE memory_attempts (
    execution_id TEXT PRIMARY KEY,
    step_id TEXT NOT NULL REFERENCES memory_steps(id),
    generation INTEGER NOT NULL CHECK(generation>0),
    replaces_execution_id TEXT REFERENCES memory_attempts(execution_id),
    state TEXT NOT NULL CHECK(state IN ('Prepared','Accepted','ResultMissing','Rejected')),
    failure TEXT,
    UNIQUE(step_id,generation)
) STRICT;
CREATE TABLE memory_attempt_commands (
    command_id TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL,
    execution_id TEXT NOT NULL REFERENCES memory_attempts(execution_id)
) STRICT;
CREATE UNIQUE INDEX memory_one_accepted_attempt ON memory_attempts(step_id) WHERE state='Accepted';
