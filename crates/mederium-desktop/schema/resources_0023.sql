-- One explicitly approved fixed-SOUL retry count, before its C1 new reservation.
CREATE TABLE resource_stamina_retry_reviews (
 id TEXT PRIMARY KEY,
 old_execution_id TEXT NOT NULL REFERENCES stamina_completions(execution_id),
 execution_id TEXT NOT NULL UNIQUE,
 world_id TEXT NOT NULL,
 agent_id TEXT NOT NULL REFERENCES resource_residents(agent_id),
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
 max_tokens INTEGER NOT NULL CHECK(max_tokens>0),
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono)
) STRICT;
CREATE TABLE resource_stamina_retry_scope_approvals (
 review_id TEXT PRIMARY KEY REFERENCES resource_stamina_retry_reviews(id),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TABLE resource_stamina_retry_metadata (
 scope_id TEXT PRIMARY KEY REFERENCES resource_stamina_retry_scope_approvals(review_id),
 count_id TEXT NOT NULL UNIQUE REFERENCES resource_metadata_counts(id)
) STRICT;
CREATE TRIGGER resource_stamina_retry_reviews_immutable_update BEFORE UPDATE ON resource_stamina_retry_reviews
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_reviews_immutable_delete BEFORE DELETE ON resource_stamina_retry_reviews
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_scope_approvals_immutable_update BEFORE UPDATE ON resource_stamina_retry_scope_approvals
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_scope_approvals_immutable_delete BEFORE DELETE ON resource_stamina_retry_scope_approvals
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_metadata_immutable_update BEFORE UPDATE ON resource_stamina_retry_metadata
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_metadata_immutable_delete BEFORE DELETE ON resource_stamina_retry_metadata
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
