CREATE TABLE memory_frontiers (
    job_id TEXT PRIMARY KEY REFERENCES memory_jobs(id),
    revision INTEGER NOT NULL CHECK(revision>=0),
    nodes_json TEXT NOT NULL CHECK(json_valid(nodes_json))
) STRICT;
ALTER TABLE memory_steps ADD COLUMN frontier_revision INTEGER CHECK(frontier_revision>=0);
ALTER TABLE memory_steps ADD COLUMN frontier_start INTEGER CHECK(frontier_start>=0);
ALTER TABLE memory_steps ADD COLUMN frontier_count INTEGER CHECK(frontier_count>0);
ALTER TABLE memory_steps ADD COLUMN output_limit INTEGER NOT NULL DEFAULT 0 CHECK(output_limit>=0);
