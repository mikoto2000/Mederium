CREATE TABLE resource_retry_reviews (
 id TEXT PRIMARY KEY,
 old_execution_id TEXT NOT NULL REFERENCES resource_executions(id),
 execution_id TEXT NOT NULL UNIQUE,
 world_id TEXT NOT NULL,
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
 agent_id TEXT NOT NULL,
 turn_id TEXT,
 purpose TEXT NOT NULL CHECK(purpose IN ('Decision','Utterance','Summary','Stamina')),
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 input_upper INTEGER NOT NULL CHECK(input_upper>=0),
 output_upper INTEGER NOT NULL CHECK(output_upper>0),
 reservation_total INTEGER NOT NULL CHECK(reservation_total=input_upper+output_upper),
 bound_evidence TEXT NOT NULL CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 UNIQUE(id,execution_id)
) STRICT;
CREATE TABLE resource_retry_approvals (
 review_id TEXT PRIMARY KEY,
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
 dispatch_snapshot TEXT NOT NULL CHECK(json_valid(dispatch_snapshot)),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(review_id,execution_id) REFERENCES resource_retry_reviews(id,execution_id)
) STRICT;
CREATE TRIGGER resource_retry_review_no_update BEFORE UPDATE ON resource_retry_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_retry_review_no_delete BEFORE DELETE ON resource_retry_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_retry_approval_no_update BEFORE UPDATE ON resource_retry_approvals
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_retry_approval_no_delete BEFORE DELETE ON resource_retry_approvals
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
