-- A live world can be unselected. Retired worlds retain only historical identifiers.
CREATE TABLE worlds_next (
    id TEXT PRIMARY KEY,
    revision INTEGER NOT NULL CHECK(revision>0),
    singleton INTEGER UNIQUE CHECK(singleton=1),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision),
    CHECK(singleton IS NULL OR data<>json_object('id',id,'revision',revision))
) STRICT;
INSERT INTO worlds_next SELECT * FROM worlds;

CREATE TABLE places_next (
    id TEXT PRIMARY KEY,
    revision INTEGER NOT NULL CHECK(revision>0),
    world_id TEXT NOT NULL REFERENCES worlds(id),
    data TEXT NOT NULL CHECK(json_valid(data)),
    UNIQUE(id,world_id),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.worldId')=world_id)
) STRICT;
INSERT INTO places_next SELECT * FROM places;

DROP TABLE places;
DROP TABLE worlds;
PRAGMA legacy_alter_table=ON;
ALTER TABLE worlds_next RENAME TO worlds;
ALTER TABLE places_next RENAME TO places;
PRAGMA legacy_alter_table=OFF;

CREATE VIEW retired_worlds AS
SELECT id FROM worlds WHERE singleton IS NULL AND data=json_object('id',id,'revision',revision);

CREATE TRIGGER retired_world_no_reuse BEFORE INSERT ON worlds
WHEN NEW.data=json_object('id',NEW.id,'revision',NEW.revision)
  OR EXISTS(SELECT 1 FROM retired_worlds WHERE id=NEW.id)
BEGIN SELECT RAISE(ABORT,'RetiredWorld'); END;
CREATE TRIGGER retired_world_no_update BEFORE UPDATE ON worlds
WHEN EXISTS(SELECT 1 FROM retired_worlds WHERE id=OLD.id)
BEGIN SELECT RAISE(ABORT,'RetiredWorld'); END;
CREATE TRIGGER retired_world_no_delete BEFORE DELETE ON worlds
WHEN EXISTS(SELECT 1 FROM retired_worlds WHERE id=OLD.id)
BEGIN SELECT RAISE(ABORT,'RetiredWorld'); END;
CREATE TRIGGER world_retirement_requires_guard BEFORE UPDATE ON worlds
WHEN NEW.data=json_object('id',NEW.id,'revision',NEW.revision)
 AND NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE world_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'WorldPurgeRequired'); END;

DROP TRIGGER retired_agent_no_reuse;
CREATE TRIGGER retired_agent_no_reuse BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM retired_world_entities WHERE kind='Agent' AND id=NEW.id)
  OR EXISTS(SELECT 1 FROM retired_worlds WHERE id=NEW.world_id)
BEGIN SELECT RAISE(ABORT,'RetiredAgent'); END;
CREATE TRIGGER retired_place_no_reuse BEFORE INSERT ON places
WHEN EXISTS(SELECT 1 FROM retired_world_entities WHERE kind='Place' AND id=NEW.id)
  OR EXISTS(SELECT 1 FROM retired_worlds WHERE id=NEW.world_id)
BEGIN SELECT RAISE(ABORT,'RetiredPlace'); END;

CREATE TABLE world_selected_places (
    world_id TEXT PRIMARY KEY REFERENCES worlds(id),
    place_id TEXT NOT NULL,
    FOREIGN KEY(place_id,world_id) REFERENCES places(id,world_id) ON DELETE CASCADE
) STRICT;
INSERT INTO world_selected_places(world_id,place_id) SELECT world_id,id FROM places;

CREATE VIEW selected_observation_place AS
SELECT p.* FROM worlds w JOIN world_selected_places s ON s.world_id=w.id
JOIN places p ON p.id=s.place_id AND p.world_id=w.id WHERE w.singleton=1;

CREATE TABLE place_checkpoints (
    place_id TEXT PRIMARY KEY REFERENCES places(id) ON DELETE CASCADE,
    lifecycle TEXT NOT NULL CHECK(lifecycle IN ('Stopped','Running','Pausing','Paused','Stopping','Dormant','Error')),
    run_intent INTEGER NOT NULL CHECK(run_intent IN (0,1)),
    opened_once INTEGER NOT NULL CHECK(opened_once IN (0,1))
) STRICT;
INSERT INTO place_checkpoints
SELECT p.id,
       CASE WHEN w.singleton=1 THEN c.lifecycle ELSE 'Stopped' END,
       CASE WHEN w.singleton=1 THEN c.run_intent ELSE 0 END,
       CASE WHEN w.singleton=1 THEN c.opened_once ELSE 0 END
FROM places p JOIN worlds w ON w.id=p.world_id CROSS JOIN checkpoint c WHERE c.singleton=1;

CREATE TRIGGER initialize_place_observation AFTER INSERT ON places
BEGIN
    INSERT INTO world_selected_places VALUES(NEW.world_id,NEW.id) ON CONFLICT(world_id) DO NOTHING;
    INSERT INTO place_checkpoints
    SELECT NEW.id,
           CASE WHEN s.id IS NULL THEN 'Stopped' ELSE c.lifecycle END,
           CASE WHEN s.id IS NULL THEN 0 ELSE c.run_intent END,
           CASE WHEN s.id IS NULL THEN 0 ELSE c.opened_once END
    FROM checkpoint c LEFT JOIN selected_observation_place s ON s.id=NEW.id WHERE c.singleton=1;
END;

CREATE TRIGGER persist_selected_checkpoint AFTER UPDATE OF lifecycle,run_intent,opened_once ON checkpoint
WHEN NEW.singleton=1
BEGIN
    UPDATE place_checkpoints SET lifecycle=NEW.lifecycle,run_intent=NEW.run_intent,opened_once=NEW.opened_once
    WHERE place_id=(SELECT id FROM selected_observation_place);
END;

