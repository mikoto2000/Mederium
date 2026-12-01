CREATE TABLE resource_clock_reviews (
 id TEXT PRIMARY KEY,
 session_id TEXT NOT NULL,
 clock_revision INTEGER NOT NULL CHECK(clock_revision>0),
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 candidate_utc_ms INTEGER NOT NULL,
 snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
 approved_command_id TEXT REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TRIGGER resource_clock_review_proposal_immutable BEFORE UPDATE OF session_id,clock_revision,created_mono,expires_mono,candidate_utc_ms,snapshot ON resource_clock_reviews
BEGIN SELECT RAISE(ABORT,'ResourceClockProposalImmutable'); END;
CREATE TRIGGER resource_clock_review_approval_once BEFORE UPDATE OF approved_command_id ON resource_clock_reviews
WHEN OLD.approved_command_id IS NOT NULL OR NEW.approved_command_id IS NULL
BEGIN SELECT RAISE(ABORT,'ResourceClockApprovalOnce'); END;
