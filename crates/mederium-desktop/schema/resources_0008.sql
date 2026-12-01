CREATE TABLE resource_usage_reviews (
 id TEXT PRIMARY KEY,
 execution_id TEXT NOT NULL REFERENCES resource_usage_facts(execution_id),
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 expected_revision INTEGER NOT NULL CHECK(expected_revision>0),
 total INTEGER NOT NULL CHECK(total>=0),
 evidence TEXT NOT NULL CHECK(json_valid(evidence)),
 source TEXT NOT NULL CHECK(source IN ('ProviderStatement','VerifiedAdapterRecount'))
) STRICT;
CREATE TABLE resource_usage_revisions (
 execution_id TEXT NOT NULL REFERENCES resource_usage_facts(execution_id),
 revision INTEGER NOT NULL CHECK(revision>1),
 total INTEGER NOT NULL CHECK(total>=0),
 evidence TEXT NOT NULL CHECK(json_valid(evidence)),
 review_id TEXT NOT NULL UNIQUE REFERENCES resource_usage_reviews(id),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id) DEFERRABLE INITIALLY DEFERRED,
 PRIMARY KEY(execution_id,revision)
) STRICT;
CREATE VIEW resource_usage_versions AS
 SELECT execution_id,1 AS revision,status,total,evidence FROM resource_usage_facts
 UNION ALL
 SELECT execution_id,revision,'Known' AS status,total,evidence FROM resource_usage_revisions;
CREATE VIEW resource_effective_usage AS
 SELECT u.* FROM resource_usage_versions u WHERE u.revision=(SELECT max(v.revision) FROM resource_usage_versions v WHERE v.execution_id=u.execution_id);
CREATE TABLE resource_account_adjustments (
 execution_id TEXT NOT NULL,
 account TEXT NOT NULL,
 usage_revision INTEGER NOT NULL CHECK(usage_revision>1),
 target INTEGER NOT NULL CHECK(target>=0),
 delta INTEGER NOT NULL,
 released INTEGER NOT NULL CHECK(released>=0),
 overrun INTEGER NOT NULL CHECK(overrun IN (0,1)),
 PRIMARY KEY(execution_id,account,usage_revision),
 FOREIGN KEY(execution_id,usage_revision) REFERENCES resource_usage_revisions(execution_id,revision),
 FOREIGN KEY(execution_id,account) REFERENCES resource_required_accounts(execution_id,account)
) STRICT;
CREATE VIEW resource_account_versions AS
 SELECT execution_id,account,1 AS usage_revision,target,delta,released,overrun FROM resource_account_receipts
 UNION ALL
 SELECT execution_id,account,usage_revision,target,delta,released,overrun FROM resource_account_adjustments;
CREATE TRIGGER resource_usage_review_no_update BEFORE UPDATE ON resource_usage_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_usage_review_no_delete BEFORE DELETE ON resource_usage_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_usage_revision_no_update BEFORE UPDATE ON resource_usage_revisions
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_usage_revision_no_delete BEFORE DELETE ON resource_usage_revisions
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_account_adjustment_no_update BEFORE UPDATE ON resource_account_adjustments
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_account_adjustment_no_delete BEFORE DELETE ON resource_account_adjustments
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
