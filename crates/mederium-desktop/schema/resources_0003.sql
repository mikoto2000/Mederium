CREATE TABLE resource_period_closures (
 period_id TEXT PRIMARY KEY,
 world_id TEXT NOT NULL,
 closed_ms INTEGER NOT NULL CHECK(closed_ms>=0),
 command_id TEXT NOT NULL REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(period_id,world_id) REFERENCES world_token_periods(id,world_id)
) STRICT;
CREATE TRIGGER resource_period_closures_immutable_update BEFORE UPDATE ON resource_period_closures
BEGIN SELECT RAISE(ABORT,'ResourcePeriodClosureImmutable'); END;
CREATE TRIGGER resource_period_closures_immutable_delete BEFORE DELETE ON resource_period_closures
BEGIN SELECT RAISE(ABORT,'ResourcePeriodClosureImmutable'); END;
