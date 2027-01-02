-- A deletion can address any live world. Retirement remains scoped to the
-- world named by the purge guard and requires an explicitly stopped checkpoint.
DROP TRIGGER world_purge_requires_stopped_active_world;
CREATE TRIGGER world_purge_requires_stopped_live_world BEFORE INSERT ON world_purge_guard
WHEN NOT EXISTS(
      SELECT 1 FROM worlds w WHERE w.id=NEW.world_id
        AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
    )
  OR NOT EXISTS(SELECT 1 FROM checkpoint WHERE singleton=1 AND lifecycle='Stopped' AND run_intent=0)
BEGIN SELECT RAISE(ABORT,'WorldPurgeRequiresStop'); END;
