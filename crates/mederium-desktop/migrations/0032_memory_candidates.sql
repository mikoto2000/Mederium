CREATE TABLE memory_candidates (
    execution_id TEXT PRIMARY KEY REFERENCES memory_attempts(execution_id),
    text TEXT NOT NULL CHECK(length(CAST(text AS BLOB)) BETWEEN 1 AND 1048576),
    content_hash TEXT NOT NULL
) STRICT;
CREATE TRIGGER memory_candidate_immutable BEFORE UPDATE ON memory_candidates
BEGIN SELECT RAISE(ABORT, 'immutable memory candidate'); END;
