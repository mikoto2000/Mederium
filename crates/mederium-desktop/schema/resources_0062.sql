-- A management command retains its original owner through application and replay.
CREATE TABLE management_target_scopes(
    target TEXT PRIMARY KEY REFERENCES management_targets(target) ON DELETE CASCADE,
    world_id TEXT NOT NULL REFERENCES worlds(id),
    place_id TEXT
) STRICT;
INSERT INTO management_target_scopes
SELECT m.target,
       COALESCE(w.id,p.world_id,a.world_id,pp.world_id,s.world_id),
       CASE WHEN m.target LIKE 'theme:%' THEN COALESCE(pp.id,s.id) END
FROM management_targets m
LEFT JOIN worlds w ON m.target='world:'||w.id
LEFT JOIN places p ON m.target='place:'||p.id
LEFT JOIN agents a ON m.target IN ('agent:'||a.id,'membership:'||a.id)
LEFT JOIN publication_pending q ON m.target='theme:'||q.command_id
LEFT JOIN publication_places qp ON qp.sequence=q.sequence
LEFT JOIN places pp ON pp.id=qp.place_id
LEFT JOIN selected_observation_place s ON m.target LIKE 'theme:%' AND
    (SELECT count(*) FROM worlds v WHERE NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=v.id))=1
WHERE COALESCE(w.id,p.world_id,a.world_id,pp.world_id,s.world_id) IS NOT NULL;

CREATE TABLE management_receipt_scopes(
    command_id TEXT PRIMARY KEY REFERENCES management_receipts(id) ON DELETE CASCADE,
    world_id TEXT NOT NULL REFERENCES worlds(id)
) STRICT;
INSERT INTO management_receipt_scopes
SELECT r.id,COALESCE(p.world_id,t.world_id,(SELECT MIN(id) FROM worlds w
    WHERE NOT EXISTS(SELECT 1 FROM retired_worlds d WHERE d.id=w.id) HAVING count(*)=1))
FROM management_receipts r
LEFT JOIN publication_pending q ON q.command_id=r.id
LEFT JOIN publication_places qp ON qp.sequence=q.sequence
LEFT JOIN places p ON p.id=qp.place_id
LEFT JOIN pending_commands c ON c.id=r.id
LEFT JOIN management_target_scopes t ON t.target=c.target
WHERE COALESCE(p.world_id,t.world_id,(SELECT MIN(id) FROM worlds w
    WHERE NOT EXISTS(SELECT 1 FROM retired_worlds d WHERE d.id=w.id) HAVING count(*)=1)) IS NOT NULL;

CREATE TRIGGER scope_management_receipt AFTER INSERT ON management_receipts
BEGIN
    INSERT INTO management_receipt_scopes
    SELECT NEW.id,w.id FROM worlds w WHERE w.singleton=1;
END;
