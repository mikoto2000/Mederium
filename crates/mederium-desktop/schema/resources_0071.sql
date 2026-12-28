-- Extend the durable queue while preserving published migration source and queue order.
DROP VIEW selected_publication_pending;
DROP TRIGGER assign_publication_place;
DROP TRIGGER place_adopts_world_publications;

CREATE TEMP TABLE scene_0071_publication_places AS SELECT sequence,place_id FROM publication_places;
DROP TABLE publication_places;

CREATE TABLE publication_pending_next (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    command_id TEXT NOT NULL UNIQUE REFERENCES management_receipts(id),
    kind TEXT NOT NULL CHECK(kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','SceneIntroduced')),
    text TEXT NOT NULL,
    subject_agent_id TEXT REFERENCES agents(id),
    CHECK(kind<>'SceneIntroduced' OR subject_agent_id IS NULL)
) STRICT;
INSERT INTO publication_pending_next SELECT * FROM publication_pending;
UPDATE sqlite_sequence SET seq=MAX(seq,COALESCE(
    (SELECT seq FROM sqlite_sequence WHERE name='publication_pending'),0))
WHERE name='publication_pending_next';
INSERT INTO sqlite_sequence(name,seq)
SELECT 'publication_pending_next',seq FROM sqlite_sequence
WHERE name='publication_pending'
  AND NOT EXISTS(SELECT 1 FROM sqlite_sequence WHERE name='publication_pending_next');

DROP TABLE publication_pending;
ALTER TABLE publication_pending_next RENAME TO publication_pending;

CREATE TABLE publication_places (
    sequence INTEGER PRIMARY KEY REFERENCES publication_pending(sequence) ON DELETE CASCADE,
    place_id TEXT NOT NULL REFERENCES places(id) ON DELETE CASCADE
) STRICT;
INSERT INTO publication_places SELECT sequence,place_id FROM scene_0071_publication_places;
DROP TABLE scene_0071_publication_places;
CREATE INDEX publications_by_place ON publication_places(place_id,sequence);

CREATE TRIGGER assign_publication_place AFTER INSERT ON publication_pending
WHEN NEW.kind<>'SceneIntroduced'
BEGIN
    INSERT INTO publication_places
    SELECT NEW.sequence,COALESCE(r.place_id,s.id)
    FROM (SELECT 1) LEFT JOIN resident_placements r ON r.agent_id=NEW.subject_agent_id
    LEFT JOIN selected_observation_place s ON NEW.subject_agent_id IS NULL
    WHERE COALESCE(r.place_id,s.id) IS NOT NULL;
END;

CREATE VIEW selected_publication_pending AS
SELECT q.* FROM publication_pending q JOIN publication_places s ON s.sequence=q.sequence
JOIN selected_observation_place p ON p.id=s.place_id;

CREATE TRIGGER place_adopts_world_publications AFTER INSERT ON places
WHEN NOT EXISTS(SELECT 1 FROM places other WHERE other.world_id=NEW.world_id AND other.id<>NEW.id)
BEGIN
    INSERT INTO publication_places(sequence,place_id)
    SELECT q.sequence,NEW.id
    FROM publication_pending q JOIN management_receipt_scopes r ON r.command_id=q.command_id
    WHERE r.world_id=NEW.world_id AND q.kind='ThemeIntroduced'
      AND NOT EXISTS(SELECT 1 FROM publication_places o WHERE o.sequence=q.sequence);

    UPDATE management_target_scopes SET place_id=NEW.id
    WHERE world_id=NEW.world_id AND target LIKE 'theme:%' AND place_id IS NULL;
END;

DROP VIEW companion_public_events;
CREATE VIEW companion_public_events AS
SELECT o.world_id, p.place_id, p.position, e.turn_id, e.sequence, e.id AS event_id, e.kind,
       CASE
           WHEN e.kind='SilenceRecorded' THEN '場は静かだった。'
           WHEN e.kind='ActivityChanged' THEN e.payload->>'currentActivity'
           ELSE e.payload->>'text'
       END AS text,
       CASE WHEN e.kind='UtterancePublished' THEN e.payload->>'speaker' END AS speaker
FROM simulation_events e
JOIN simulation_turns t ON t.id=e.turn_id
JOIN observation_turn_origins o ON o.turn_id=t.id
JOIN observation_turn_positions p ON p.turn_id=t.id AND p.place_id=o.place_id
JOIN places l ON l.id=o.place_id AND l.world_id=o.world_id
WHERE e.visibility='Place' AND t.outcome IN ('spoken','silent')
  AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=o.world_id)
  AND CASE
      WHEN e.kind='SilenceRecorded' THEN t.outcome='silent'
      WHEN e.kind IN ('UtterancePublished','ThemeIntroduced','AgentJoined','AgentLeft','ActivityChanged','SceneIntroduced')
        THEN CASE WHEN json_valid(e.payload)
             THEN json_type(e.payload, CASE WHEN e.kind='ActivityChanged' THEN '$.currentActivity' ELSE '$.text' END)='text'
             ELSE 0 END
      ELSE 0
  END;
