CREATE TABLE memory_turn_capacity (
    agent_id TEXT NOT NULL REFERENCES agents(id),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    meter TEXT NOT NULL,
    units INTEGER NOT NULL CHECK(units >= 0),
    PRIMARY KEY(agent_id, turn_id)
) STRICT;

CREATE TABLE memory_summary_capacity (
    content_hash TEXT NOT NULL,
    meter TEXT NOT NULL,
    units INTEGER NOT NULL CHECK(units >= 0),
    PRIMARY KEY(content_hash, meter)
) STRICT;
