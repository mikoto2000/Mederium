-- A separate record keeps memory traits independent of stamina and energy.
-- No row represents a newly registered resident awaiting the first assessment.
CREATE TABLE resident_memory_traits (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision > 0),
    origin TEXT NOT NULL CHECK(origin IN ('Provisional','Assessed')),
    short_capacity INTEGER NOT NULL CHECK(short_capacity > 0),
    long_capacity INTEGER NOT NULL CHECK(long_capacity > 0),
    short_level INTEGER CHECK(short_level BETWEEN 1 AND 5),
    long_level INTEGER CHECK(long_level BETWEEN 1 AND 5),
    short_basis TEXT CHECK(short_basis IN ('Supported','InsufficientEvidence','Indeterminate')),
    long_basis TEXT CHECK(long_basis IN ('Supported','InsufficientEvidence','Indeterminate')),
    soul_hash TEXT CHECK(length(soul_hash) = 64 AND soul_hash NOT GLOB '*[^0-9a-f]*'),
    evaluation_version TEXT,
    table_version TEXT NOT NULL CHECK(length(table_version) > 0),
    execution_id TEXT UNIQUE REFERENCES resource_executions(id),
    CHECK(
        (origin = 'Provisional'
            AND short_level IS NULL AND long_level IS NULL
            AND short_basis IS NULL AND long_basis IS NULL
            AND soul_hash IS NULL AND evaluation_version IS NULL AND execution_id IS NULL)
        OR
        (origin = 'Assessed'
            AND short_level IS NOT NULL AND long_level IS NOT NULL
            AND short_basis IS NOT NULL AND long_basis IS NOT NULL
            AND (short_basis = 'Supported' OR short_level = 3)
            AND (long_basis = 'Supported' OR long_level = 3)
            AND soul_hash IS NOT NULL AND evaluation_version IS NOT NULL AND execution_id IS NOT NULL)
    )
) STRICT;
