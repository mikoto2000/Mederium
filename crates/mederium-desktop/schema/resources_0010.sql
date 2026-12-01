CREATE TABLE resource_probe_reviews (
 id TEXT PRIMARY KEY,
 execution_id TEXT NOT NULL UNIQUE,
 world_id TEXT NOT NULL,
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 input_upper INTEGER NOT NULL CHECK(input_upper>=0),
 output_upper INTEGER NOT NULL CHECK(output_upper>0),
 reservation_total INTEGER NOT NULL CHECK(reservation_total=input_upper+output_upper),
 bound_evidence TEXT NOT NULL CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 retained_holds INTEGER NOT NULL CHECK(retained_holds>=0),
 UNIQUE(id,execution_id)
) STRICT;
CREATE TABLE resource_probe_approvals (
 review_id TEXT PRIMARY KEY,
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED,
 FOREIGN KEY(review_id,execution_id) REFERENCES resource_probe_reviews(id,execution_id)
) STRICT;
CREATE TABLE resource_probe_holds (
 execution_id TEXT PRIMARY KEY REFERENCES resource_probe_approvals(execution_id),
 held INTEGER NOT NULL CHECK(held>=0),
 accounted INTEGER NOT NULL CHECK(accounted>=0),
 revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;
CREATE TRIGGER resource_probe_review_no_update BEFORE UPDATE ON resource_probe_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_probe_review_no_delete BEFORE DELETE ON resource_probe_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_probe_approval_no_update BEFORE UPDATE ON resource_probe_approvals
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_probe_approval_no_delete BEFORE DELETE ON resource_probe_approvals
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_probe_hold_no_delete BEFORE DELETE ON resource_probe_holds
BEGIN SELECT RAISE(ABORT,'ResourceHoldHistoryRequired'); END;
