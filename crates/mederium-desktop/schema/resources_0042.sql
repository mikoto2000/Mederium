CREATE TABLE resource_generation_timeouts (
 connection_id TEXT PRIMARY KEY REFERENCES connections(id) ON DELETE CASCADE,
 seconds INTEGER NOT NULL CHECK(seconds BETWEEN 120 AND 600)
) STRICT;

CREATE TABLE resource_generation_timings (
 execution_id TEXT PRIMARY KEY REFERENCES resource_dispatch_claims(execution_id),
 timeout_ms INTEGER NOT NULL CHECK(timeout_ms > 0),
 elapsed_ms INTEGER CHECK(elapsed_ms >= 0)
) STRICT;
