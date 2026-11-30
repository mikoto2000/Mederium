CREATE TABLE current_activities (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    text TEXT NOT NULL CHECK(length(text) BETWEEN 1 AND 64 AND length(CAST(text AS BLOB))<=256),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id)
) STRICT;
CREATE UNIQUE INDEX simulation_one_activity_change ON simulation_events(turn_id,subject_agent_id) WHERE kind='ActivityChanged';
