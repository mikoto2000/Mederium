-- Explicit finite probe scope precedes its one non-generative HTTP count.
CREATE TABLE resource_probe_scope_reviews (
 id TEXT PRIMARY KEY,
 generation_id TEXT NOT NULL UNIQUE,
 world_id TEXT NOT NULL,
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 max_tokens INTEGER NOT NULL CHECK(max_tokens>0),
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono)
) STRICT;
CREATE TABLE resource_probe_scope_approvals (
 review_id TEXT PRIMARY KEY REFERENCES resource_probe_scope_reviews(id),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TABLE resource_probe_scope_metadata (
 scope_id TEXT PRIMARY KEY REFERENCES resource_probe_scope_approvals(review_id),
 count_id TEXT NOT NULL UNIQUE REFERENCES resource_metadata_counts(id)
) STRICT;
CREATE TRIGGER resource_probe_scope_reviews_immutable_update BEFORE UPDATE ON resource_probe_scope_reviews
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_reviews_immutable_delete BEFORE DELETE ON resource_probe_scope_reviews
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_approvals_immutable_update BEFORE UPDATE ON resource_probe_scope_approvals
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_approvals_immutable_delete BEFORE DELETE ON resource_probe_scope_approvals
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_metadata_immutable_update BEFORE UPDATE ON resource_probe_scope_metadata
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_metadata_immutable_delete BEFORE DELETE ON resource_probe_scope_metadata
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TABLE resource_probe_scope_generations (
 scope_id TEXT PRIMARY KEY REFERENCES resource_probe_scope_approvals(review_id),
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id)
) STRICT;
CREATE TRIGGER resource_probe_scope_generations_immutable_update BEFORE UPDATE ON resource_probe_scope_generations
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_generations_immutable_delete BEFORE DELETE ON resource_probe_scope_generations
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
