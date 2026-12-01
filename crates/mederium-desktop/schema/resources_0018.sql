-- Non-generative metadata HTTP is separate from resource_executions and usage.
CREATE TABLE resource_metadata_counts (
 id TEXT PRIMARY KEY,
 generation_id TEXT NOT NULL UNIQUE,
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 count_sha256 TEXT NOT NULL CHECK(length(count_sha256)=64),
 generation_sha256 TEXT NOT NULL CHECK(length(generation_sha256)=64),
 max_total_output INTEGER NOT NULL CHECK(max_total_output>0),
 session_id TEXT NOT NULL,
 clock_epoch INTEGER NOT NULL CHECK(clock_epoch>=0),
 created_utc_ms INTEGER NOT NULL CHECK(created_utc_ms>=0),
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 CHECK(id!=generation_id)
) STRICT;
CREATE TABLE resource_metadata_claims (count_id TEXT PRIMARY KEY REFERENCES resource_metadata_counts(id), claimed_utc_ms INTEGER NOT NULL CHECK(claimed_utc_ms>=0)) STRICT;
CREATE TABLE resource_metadata_headers (count_id TEXT PRIMARY KEY REFERENCES resource_metadata_claims(count_id), status INTEGER NOT NULL CHECK(status BETWEEN 100 AND 599)) STRICT;
CREATE TABLE resource_metadata_completions (
 count_id TEXT PRIMARY KEY REFERENCES resource_metadata_claims(count_id),
 status TEXT NOT NULL CHECK(status IN ('Complete','Failed','NotDispatched')),
 input_tokens INTEGER CHECK(input_tokens>=0),
 CHECK((status='Complete' AND input_tokens IS NOT NULL) OR (status IN ('Failed','NotDispatched') AND input_tokens IS NULL))
) STRICT;
CREATE TRIGGER resource_metadata_counts_immutable_update BEFORE UPDATE ON resource_metadata_counts
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_counts_immutable_delete BEFORE DELETE ON resource_metadata_counts
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_claims_immutable_update BEFORE UPDATE ON resource_metadata_claims
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_claims_immutable_delete BEFORE DELETE ON resource_metadata_claims
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_headers_immutable_update BEFORE UPDATE ON resource_metadata_headers
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_headers_immutable_delete BEFORE DELETE ON resource_metadata_headers
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_completions_immutable_update BEFORE UPDATE ON resource_metadata_completions
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
CREATE TRIGGER resource_metadata_completions_immutable_delete BEFORE DELETE ON resource_metadata_completions
BEGIN SELECT RAISE(ABORT,'MetadataCountImmutable'); END;
