CREATE TABLE resource_overrun_reviews (
 id TEXT PRIMARY KEY,
 execution_id TEXT NOT NULL REFERENCES resource_executions(id),
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 usage_revision INTEGER NOT NULL CHECK(usage_revision>0),
 violation_revision INTEGER NOT NULL CHECK(violation_revision>0),
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 input_upper INTEGER NOT NULL CHECK(input_upper>=0),
 output_upper INTEGER NOT NULL CHECK(output_upper>0),
 reservation_total INTEGER NOT NULL CHECK(reservation_total=input_upper+output_upper),
 bound_evidence TEXT NOT NULL CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 UNIQUE(id,execution_id,violation_revision)
) STRICT;
CREATE TABLE resource_overrun_acks (
 review_id TEXT PRIMARY KEY REFERENCES resource_overrun_reviews(id),
 execution_id TEXT NOT NULL REFERENCES resource_executions(id),
 violation_revision INTEGER NOT NULL CHECK(violation_revision>0),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED,
 UNIQUE(execution_id,violation_revision),
 FOREIGN KEY(review_id,execution_id,violation_revision) REFERENCES resource_overrun_reviews(id,execution_id,violation_revision)
) STRICT;
CREATE TRIGGER resource_overrun_review_no_update BEFORE UPDATE ON resource_overrun_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_overrun_review_no_delete BEFORE DELETE ON resource_overrun_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_overrun_ack_no_update BEFORE UPDATE ON resource_overrun_acks
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_overrun_ack_no_delete BEFORE DELETE ON resource_overrun_acks
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
