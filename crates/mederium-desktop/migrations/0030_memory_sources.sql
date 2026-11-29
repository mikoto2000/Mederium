CREATE TABLE memory_heads (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
    summary_source_id TEXT REFERENCES memory_sources(id),
    compacted_through INTEGER NOT NULL DEFAULT 0 CHECK(compacted_through>=0)
) STRICT;
CREATE TABLE memory_jobs (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents(id),
    expected_head_revision INTEGER NOT NULL CHECK(expected_head_revision>=0),
    generation INTEGER NOT NULL DEFAULT 1 CHECK(generation>0),
    source_turn_count INTEGER NOT NULL CHECK(source_turn_count>=0),
    compacted_through INTEGER NOT NULL CHECK(compacted_through>=0),
    context_json TEXT NOT NULL,
    snapshot_hash TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Preparing' CHECK(status IN ('Preparing','Running','BudgetWaiting','ResultMissing','NoProgress','LimitReached','ConfigurationBlocked','Ready','Committed','Superseded')),
    started_steps INTEGER NOT NULL DEFAULT 0 CHECK(started_steps BETWEEN 0 AND 128),
    failure TEXT
) STRICT;
CREATE UNIQUE INDEX memory_one_active_job ON memory_jobs(agent_id) WHERE status NOT IN ('Committed','Superseded');
CREATE TABLE memory_job_turns (
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    turn_number INTEGER NOT NULL CHECK(turn_number>0),
    PRIMARY KEY(job_id,turn_id),
    UNIQUE(job_id,turn_number)
) STRICT;
CREATE TABLE memory_sources (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    kind TEXT NOT NULL CHECK(kind IN ('PreviousSummary','Experience','Staging')),
    event_id TEXT REFERENCES simulation_events(id),
    turn_number INTEGER NOT NULL CHECK(turn_number>=0),
    text TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    producer_step_id TEXT,
    UNIQUE(job_id,ordinal)
) STRICT;
