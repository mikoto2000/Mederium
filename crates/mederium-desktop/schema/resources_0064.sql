-- Themes may be applied before a world's first place exists.
INSERT INTO publication_places(sequence,place_id)
SELECT q.sequence,p.id
FROM publication_pending q JOIN management_receipt_scopes r ON r.command_id=q.command_id
JOIN places p ON p.world_id=r.world_id
WHERE q.kind='ThemeIntroduced'
  AND NOT EXISTS(SELECT 1 FROM publication_places o WHERE o.sequence=q.sequence)
  AND NOT EXISTS(SELECT 1 FROM places other WHERE other.world_id=p.world_id AND other.id<>p.id);

UPDATE management_target_scopes
SET place_id=(SELECT p.id FROM places p WHERE p.world_id=management_target_scopes.world_id)
WHERE target LIKE 'theme:%' AND place_id IS NULL
  AND (SELECT count(*) FROM places p WHERE p.world_id=management_target_scopes.world_id)=1;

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
