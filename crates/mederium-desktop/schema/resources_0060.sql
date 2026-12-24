-- A place owns its lifecycle transitions and the existing restart outcomes of its turns.
CREATE TABLE observation_lifecycle_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    world_id TEXT NOT NULL,
    place_id TEXT NOT NULL,
    prior_lifecycle TEXT NOT NULL,
    lifecycle TEXT NOT NULL,
    run_intent INTEGER NOT NULL CHECK(run_intent IN (0,1)),
    FOREIGN KEY(place_id,world_id) REFERENCES places(id,world_id) ON DELETE CASCADE
) STRICT;
CREATE INDEX observation_lifecycle_by_place ON observation_lifecycle_events(place_id,sequence);
CREATE TRIGGER record_observation_lifecycle AFTER UPDATE OF lifecycle,run_intent ON place_checkpoints
WHEN OLD.lifecycle<>NEW.lifecycle OR OLD.run_intent<>NEW.run_intent
BEGIN
    INSERT INTO observation_lifecycle_events(world_id,place_id,prior_lifecycle,lifecycle,run_intent)
    SELECT world_id,id,OLD.lifecycle,NEW.lifecycle,NEW.run_intent FROM places WHERE id=NEW.place_id;
END;

CREATE VIEW observation_recovery_events AS
SELECT o.world_id,o.place_id,t.id AS turn_id,t.number
FROM observation_turn_origins o JOIN simulation_turns t ON t.id=o.turn_id
WHERE t.outcome='interrupted' AND CASE WHEN json_valid(t.terminal_result)
    THEN json_extract(t.terminal_result,'$.reason')='restart' ELSE 0 END;
