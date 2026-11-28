ALTER TABLE checkpoint RENAME TO checkpoint_v3;
CREATE TABLE checkpoint (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    lifecycle TEXT NOT NULL CHECK(lifecycle IN ('Stopped','Running','Pausing','Paused','Stopping','BudgetWaiting','Error')),
    run_intent INTEGER NOT NULL CHECK(run_intent IN (0,1)),
    opened_once INTEGER NOT NULL CHECK(opened_once IN (0,1))
) STRICT;
INSERT INTO checkpoint SELECT * FROM checkpoint_v3;
DROP TABLE checkpoint_v3;
CREATE TABLE memberships (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    present INTEGER NOT NULL CHECK(present IN (0,1)),
    revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;
CREATE TABLE management_receipts (
    id TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL
) STRICT;
CREATE TABLE publication_pending (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    command_id TEXT NOT NULL UNIQUE REFERENCES management_receipts(id),
    kind TEXT NOT NULL CHECK(kind IN ('ThemeIntroduced','AgentJoined','AgentLeft')),
    text TEXT NOT NULL,
    subject_agent_id TEXT REFERENCES agents(id)
) STRICT;
CREATE TABLE simulation_turns (
    id TEXT PRIMARY KEY,
    number INTEGER NOT NULL UNIQUE CHECK(number>0),
    snapshot TEXT NOT NULL,
    participant_ids TEXT NOT NULL,
    outcome TEXT CHECK(outcome IN ('spoken','silent','failed','interrupted')),
    terminal_result TEXT
) STRICT;
CREATE UNIQUE INDEX simulation_single_active ON simulation_turns((1)) WHERE outcome IS NULL;
CREATE TABLE simulation_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    subject_agent_id TEXT REFERENCES agents(id),
    visibility TEXT NOT NULL CHECK(visibility IN ('Place','Self','Management')),
    kind TEXT NOT NULL,
    payload TEXT NOT NULL
) STRICT;
CREATE UNIQUE INDEX simulation_one_utterance ON simulation_events(turn_id) WHERE kind='UtterancePublished';
CREATE TABLE experienced_turns (
    agent_id TEXT NOT NULL REFERENCES agents(id),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    PRIMARY KEY(agent_id,turn_id)
) STRICT;
CREATE TABLE agent_experiences (
    agent_id TEXT NOT NULL REFERENCES agents(id),
    event_id TEXT NOT NULL REFERENCES simulation_events(id),
    PRIMARY KEY(agent_id,event_id)
) STRICT;
