-- Scope membership and still-unpublished events while retaining existing IDs.
CREATE TABLE resident_placements (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    place_id TEXT NOT NULL REFERENCES places(id) ON DELETE CASCADE
) STRICT;
INSERT INTO resident_placements
SELECT a.id,s.place_id FROM agents a JOIN world_selected_places s ON s.world_id=a.world_id;
CREATE INDEX residents_by_place ON resident_placements(place_id,agent_id);
CREATE TRIGGER initial_resident_placement AFTER INSERT ON agents
BEGIN
    INSERT INTO resident_placements
    SELECT NEW.id,place_id FROM world_selected_places WHERE world_id=NEW.world_id;
END;
CREATE TRIGGER initial_resident_placements_after_place AFTER INSERT ON places
BEGIN
    INSERT INTO resident_placements
    SELECT a.id,NEW.id FROM agents a WHERE a.world_id=NEW.world_id
      AND NOT EXISTS(SELECT 1 FROM places p WHERE p.world_id=NEW.world_id AND p.id<>NEW.id)
    ON CONFLICT(agent_id) DO NOTHING;
END;
CREATE TRIGGER resident_placement_owner_on_insert BEFORE INSERT ON resident_placements
WHEN NOT EXISTS(SELECT 1 FROM agents a JOIN places p ON p.world_id=a.world_id
                WHERE a.id=NEW.agent_id AND p.id=NEW.place_id)
BEGIN SELECT RAISE(ABORT,'ResidentPlacementOwner'); END;
CREATE TRIGGER resident_placement_owner_on_update BEFORE UPDATE ON resident_placements
WHEN OLD.agent_id<>NEW.agent_id OR NOT EXISTS(
    SELECT 1 FROM agents a JOIN places p ON p.world_id=a.world_id
    WHERE a.id=NEW.agent_id AND p.id=NEW.place_id)
BEGIN SELECT RAISE(ABORT,'ResidentPlacementOwner'); END;

CREATE TABLE publication_places (
    sequence INTEGER PRIMARY KEY REFERENCES publication_pending(sequence) ON DELETE CASCADE,
    place_id TEXT NOT NULL REFERENCES places(id) ON DELETE CASCADE
) STRICT;
INSERT INTO publication_places
SELECT q.sequence,COALESCE(r.place_id,s.id)
FROM publication_pending q LEFT JOIN resident_placements r ON r.agent_id=q.subject_agent_id
LEFT JOIN selected_observation_place s ON q.subject_agent_id IS NULL
WHERE COALESCE(r.place_id,s.id) IS NOT NULL;
CREATE INDEX publications_by_place ON publication_places(place_id,sequence);
CREATE TRIGGER assign_publication_place AFTER INSERT ON publication_pending
BEGIN
    INSERT INTO publication_places
    SELECT NEW.sequence,COALESCE(r.place_id,s.id)
    FROM (SELECT 1) LEFT JOIN resident_placements r ON r.agent_id=NEW.subject_agent_id
    LEFT JOIN selected_observation_place s ON NEW.subject_agent_id IS NULL
    WHERE COALESCE(r.place_id,s.id) IS NOT NULL;
END;

CREATE VIEW selected_resident_placements AS
SELECT r.agent_id,r.place_id FROM resident_placements r JOIN selected_observation_place p ON p.id=r.place_id;

CREATE VIEW selected_publication_pending AS
SELECT q.* FROM publication_pending q JOIN publication_places s ON s.sequence=q.sequence
JOIN selected_observation_place p ON p.id=s.place_id;


-- Store ownership explicitly so adding another place never hides unambiguous v55 history.
CREATE TABLE observation_turn_origins (
    turn_id TEXT PRIMARY KEY REFERENCES simulation_turns(id) ON DELETE CASCADE,
    world_id TEXT NOT NULL,
    place_id TEXT NOT NULL,
    FOREIGN KEY(place_id,world_id) REFERENCES places(id,world_id)
) STRICT;
CREATE INDEX observation_turns_by_place ON observation_turn_origins(place_id,turn_id);
INSERT INTO observation_turn_origins
SELECT t.id,p.world_id,p.id FROM simulation_turns t JOIN places p ON CASE WHEN json_valid(t.snapshot) THEN
    (json_extract(t.snapshot,'$.worldId')=p.world_id
     OR (json_type(t.snapshot,'$.worldId') IS NULL AND (SELECT count(*) FROM worlds)=1))
    AND (json_extract(t.snapshot,'$.placeId')=p.id
     OR (json_type(t.snapshot,'$.placeId') IS NULL AND (SELECT count(*) FROM places WHERE world_id=p.world_id)=1))
    ELSE 0 END;
CREATE TRIGGER record_observation_turn_origin AFTER INSERT ON simulation_turns
BEGIN
    INSERT INTO observation_turn_origins
    SELECT NEW.id,p.world_id,p.id FROM places p WHERE CASE WHEN json_valid(NEW.snapshot) THEN
        (json_extract(NEW.snapshot,'$.worldId')=p.world_id
         OR (json_type(NEW.snapshot,'$.worldId') IS NULL AND (SELECT count(*) FROM worlds)=1))
        AND (json_extract(NEW.snapshot,'$.placeId')=p.id
         OR (json_type(NEW.snapshot,'$.placeId') IS NULL AND (SELECT count(*) FROM places WHERE world_id=p.world_id)=1))
        ELSE 0 END;
END;

DROP INDEX simulation_single_active;
CREATE UNIQUE INDEX simulation_one_active_per_place ON simulation_turns (
    COALESCE(CASE WHEN json_valid(snapshot) THEN json_extract(snapshot,'$.placeId') END,'')
) WHERE outcome IS NULL;

