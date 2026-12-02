CREATE TABLE resource_metadata_context (
 count_id TEXT PRIMARY KEY REFERENCES resource_metadata_counts(id),
 world_id TEXT NOT NULL REFERENCES worlds(id),
 period_id TEXT,
 scope TEXT NOT NULL CHECK(scope IN ('World','ConnectionTest')),
 CHECK(scope!='World' OR period_id IS NOT NULL),
 FOREIGN KEY(period_id,world_id) REFERENCES world_token_periods(id,world_id)
) STRICT;
CREATE TRIGGER resource_metadata_context_no_update BEFORE UPDATE ON resource_metadata_context
BEGIN SELECT RAISE(ABORT,'MetadataContextImmutable'); END;
CREATE TRIGGER resource_metadata_context_no_delete BEFORE DELETE ON resource_metadata_context
BEGIN SELECT RAISE(ABORT,'MetadataContextImmutable'); END;
CREATE INDEX resource_usage_world_time ON resource_executions(world_id,created_ms,id);
CREATE INDEX resource_metadata_time ON resource_metadata_counts(created_utc_ms,id);
