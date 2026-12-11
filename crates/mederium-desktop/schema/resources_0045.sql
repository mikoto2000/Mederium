CREATE TABLE memory_turn_capacity (
    agent_id TEXT NOT NULL,
    turn_id TEXT NOT NULL,
    meter TEXT NOT NULL,
    units INTEGER NOT NULL CHECK(units>=0),
    PRIMARY KEY(agent_id,turn_id),
    FOREIGN KEY(agent_id,turn_id) REFERENCES experienced_turns(agent_id,turn_id) ON DELETE CASCADE
) STRICT;

CREATE TABLE memory_summary_capacity (
    body_hash TEXT NOT NULL,
    meter TEXT NOT NULL,
    units INTEGER NOT NULL CHECK(units>=0),
    PRIMARY KEY(body_hash,meter)
) STRICT;
