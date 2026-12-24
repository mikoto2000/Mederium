-- Recover old unset ownership only where the surviving catalog identifies one place.
INSERT INTO observation_turn_origins(turn_id,world_id,place_id)
SELECT t.id,min(p.world_id),min(p.id)
FROM simulation_turns t
JOIN places p ON CASE WHEN json_valid(t.snapshot) AND json_type(t.snapshot)='object' THEN
    (json_type(t.snapshot,'$.worldId') IS NULL OR json_extract(t.snapshot,'$.worldId')=p.world_id)
    AND (json_type(t.snapshot,'$.placeId') IS NULL OR json_extract(t.snapshot,'$.placeId')=p.id)
    ELSE 0 END
WHERE NOT EXISTS(SELECT 1 FROM observation_turn_origins o WHERE o.turn_id=t.id)
  AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=p.world_id)
GROUP BY t.id HAVING count(*)=1;

-- The migration transaction must fail before advertising a version that hides history.
CREATE TEMP TABLE observation_upgrade_witness(ok INTEGER NOT NULL CHECK(ok=1));
INSERT INTO observation_upgrade_witness
SELECT NOT EXISTS(
    SELECT 1 FROM simulation_turns t LEFT JOIN observation_turn_origins o ON o.turn_id=t.id
    WHERE o.turn_id IS NULL OR NOT CASE WHEN json_valid(t.snapshot) AND json_type(t.snapshot)='object'
      THEN (json_type(t.snapshot,'$.worldId') IS NULL OR json_extract(t.snapshot,'$.worldId') IS o.world_id)
       AND (json_type(t.snapshot,'$.placeId') IS NULL OR json_extract(t.snapshot,'$.placeId') IS o.place_id)
      ELSE 0 END
) AND NOT EXISTS(
    SELECT 1 FROM experienced_turns x JOIN agents a ON a.id=x.agent_id
    JOIN observation_turn_origins o ON o.turn_id=x.turn_id WHERE a.world_id<>o.world_id
) AND NOT EXISTS(
    SELECT 1 FROM agent_experiences x JOIN agents a ON a.id=x.agent_id
    JOIN simulation_events e ON e.id=x.event_id JOIN observation_turn_origins o ON o.turn_id=e.turn_id
    WHERE a.world_id<>o.world_id
);
DROP TABLE observation_upgrade_witness;

-- Public chronology is independent of global turn IDs and resident H1 positions.
CREATE TABLE observation_turn_positions(
    turn_id TEXT PRIMARY KEY REFERENCES observation_turn_origins(turn_id) ON DELETE CASCADE,
    place_id TEXT NOT NULL REFERENCES places(id),
    position INTEGER NOT NULL CHECK(position>0),
    UNIQUE(place_id,position)
) STRICT;
INSERT INTO observation_turn_positions
SELECT o.turn_id,o.place_id,row_number() OVER (PARTITION BY o.place_id ORDER BY t.number)
FROM observation_turn_origins o JOIN simulation_turns t ON t.id=o.turn_id;
CREATE TRIGGER assign_observation_turn_position AFTER INSERT ON observation_turn_origins
BEGIN
    INSERT INTO observation_turn_positions VALUES(
        NEW.turn_id,NEW.place_id,
        1+COALESCE((SELECT max(position) FROM observation_turn_positions WHERE place_id=NEW.place_id),0)
    );
END;
