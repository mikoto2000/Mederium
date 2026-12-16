CREATE TABLE memory_h1_results (
    source_id TEXT PRIMARY KEY REFERENCES memory_sources(id),
    selection_version TEXT NOT NULL,
    entries TEXT NOT NULL CHECK (json_valid(entries)),
    entries_sha256 TEXT NOT NULL CHECK (length(entries_sha256)=64)
) STRICT;

-- Existing observations are preserved. The new engine is not authorized to
-- use those observations until a separately approved reset has completed.
CREATE TABLE memory_h1_reset_required (
    world_id TEXT PRIMARY KEY REFERENCES worlds(id)
) STRICT;
INSERT INTO memory_h1_reset_required
SELECT id FROM worlds
WHERE EXISTS (SELECT 1 FROM simulation_turns)
   OR EXISTS (SELECT 1 FROM memory_jobs)
   OR EXISTS (SELECT 1 FROM memory_heads WHERE revision<>0 OR compacted_through<>0 OR summary_source_id IS NOT NULL);

CREATE TABLE memory_h1_commits (
    job_id TEXT PRIMARY KEY REFERENCES memory_jobs(id),
    selection_version TEXT NOT NULL,
    short_before INTEGER NOT NULL,
    short_after INTEGER NOT NULL,
    long_before INTEGER NOT NULL,
    long_after INTEGER NOT NULL,
    parent_kept INTEGER NOT NULL,
    parent_dropped INTEGER NOT NULL,
    new_kept INTEGER NOT NULL,
    new_dropped INTEGER NOT NULL,
    age_turns TEXT NOT NULL CHECK (json_valid(age_turns))
) STRICT;
