CREATE TABLE observation_runtime_details(
    place_id TEXT PRIMARY KEY REFERENCES places(id) ON DELETE CASCADE,
    run_generation INTEGER NOT NULL CHECK(run_generation>=0),
    stop_reason TEXT,
    recovery_turn_id TEXT REFERENCES simulation_turns(id) ON DELETE SET NULL
) STRICT;

ALTER TABLE observation_lifecycle_events ADD COLUMN run_generation INTEGER NOT NULL DEFAULT 0;
ALTER TABLE observation_lifecycle_events ADD COLUMN stop_reason TEXT;
DROP TRIGGER record_observation_lifecycle;
CREATE TRIGGER record_observation_lifecycle AFTER UPDATE OF lifecycle,run_intent ON place_checkpoints
WHEN OLD.lifecycle<>NEW.lifecycle OR OLD.run_intent<>NEW.run_intent
BEGIN
    INSERT INTO observation_lifecycle_events(
        world_id,place_id,prior_lifecycle,lifecycle,run_intent,run_generation,stop_reason)
    SELECT p.world_id,p.id,OLD.lifecycle,NEW.lifecycle,NEW.run_intent,
           COALESCE(r.run_generation,0),r.stop_reason
    FROM places p LEFT JOIN observation_runtime_details r ON r.place_id=p.id WHERE p.id=NEW.place_id;
END;
