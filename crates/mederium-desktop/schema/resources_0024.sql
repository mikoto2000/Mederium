-- Explicit finite Memory approval; no reservation, dispatch or quota refill.
CREATE TABLE resource_memory_recovery_reviews (
 id TEXT PRIMARY KEY,
 job_id TEXT NOT NULL REFERENCES memory_jobs(id),
 world_id TEXT NOT NULL,
 generation INTEGER NOT NULL CHECK(generation>0),
 action TEXT NOT NULL CHECK(action IN ('Continue','Reevaluate')),
 source_hash TEXT NOT NULL CHECK(length(source_hash)=64),
 fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64),
 budget_snapshot TEXT NOT NULL CHECK(json_valid(budget_snapshot)),
 session_id TEXT NOT NULL,
 clock_epoch INTEGER NOT NULL CHECK(clock_epoch>=0),
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 max_generations INTEGER NOT NULL CHECK(max_generations BETWEEN 1 AND 128),
 max_metadata_requests INTEGER NOT NULL CHECK(max_metadata_requests BETWEEN 1 AND 1152),
 max_tokens INTEGER NOT NULL CHECK(max_tokens>0),
 view_json TEXT NOT NULL CHECK(json_valid(view_json))
) STRICT;
CREATE TABLE resource_memory_recovery_approvals (
 review_id TEXT PRIMARY KEY REFERENCES resource_memory_recovery_reviews(id),
 command_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id),
 job_id TEXT NOT NULL REFERENCES memory_jobs(id),
 generation INTEGER NOT NULL CHECK(generation>0),
 activation_fingerprint TEXT NOT NULL CHECK(length(activation_fingerprint)=64)
) STRICT;
CREATE TRIGGER resource_memory_recovery_review_no_update BEFORE UPDATE ON resource_memory_recovery_reviews
BEGIN SELECT RAISE(ABORT,'MemoryReviewImmutable'); END;
CREATE TRIGGER resource_memory_recovery_review_no_delete BEFORE DELETE ON resource_memory_recovery_reviews
BEGIN SELECT RAISE(ABORT,'MemoryReviewImmutable'); END;
CREATE TRIGGER resource_memory_recovery_approval_no_update BEFORE UPDATE ON resource_memory_recovery_approvals
BEGIN SELECT RAISE(ABORT,'MemoryApprovalImmutable'); END;
CREATE TRIGGER resource_memory_recovery_approval_no_delete BEFORE DELETE ON resource_memory_recovery_approvals
BEGIN SELECT RAISE(ABORT,'MemoryApprovalImmutable'); END;

-- Native activation is spent once even if work stops before its first request.
CREATE TABLE resource_memory_recovery_runs (
 review_id TEXT PRIMARY KEY REFERENCES resource_memory_recovery_approvals(review_id),
 state TEXT NOT NULL CHECK(state IN ('Active','Finished'))
) STRICT;
CREATE TRIGGER resource_memory_recovery_run_no_delete BEFORE DELETE ON resource_memory_recovery_runs
BEGIN SELECT RAISE(ABORT,'MemoryRunRetained'); END;
CREATE TRIGGER resource_memory_recovery_run_terminal BEFORE UPDATE ON resource_memory_recovery_runs
WHEN OLD.review_id!=NEW.review_id OR OLD.state!='Active' OR NEW.state!='Finished'
BEGIN SELECT RAISE(ABORT,'MemoryRunTerminal'); END;

CREATE TABLE resource_memory_recovery_metadata (
 review_id TEXT NOT NULL REFERENCES resource_memory_recovery_runs(review_id),
 count_id TEXT PRIMARY KEY REFERENCES resource_metadata_counts(id),
 generation_id TEXT NOT NULL UNIQUE
) STRICT;
CREATE TRIGGER resource_memory_recovery_metadata_no_update BEFORE UPDATE ON resource_memory_recovery_metadata
BEGIN SELECT RAISE(ABORT,'MemoryCountImmutable'); END;
CREATE TRIGGER resource_memory_recovery_metadata_no_delete BEFORE DELETE ON resource_memory_recovery_metadata
BEGIN SELECT RAISE(ABORT,'MemoryCountImmutable'); END;

CREATE TABLE resource_memory_recovery_executions (
 review_id TEXT NOT NULL REFERENCES resource_memory_recovery_runs(review_id),
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 step_id TEXT NOT NULL REFERENCES memory_steps(id),
 dispatch_snapshot TEXT NOT NULL CHECK(json_valid(dispatch_snapshot))
) STRICT;
CREATE TRIGGER resource_memory_recovery_execution_no_update BEFORE UPDATE ON resource_memory_recovery_executions
BEGIN SELECT RAISE(ABORT,'MemoryRecoveryExecutionImmutable'); END;
CREATE TRIGGER resource_memory_recovery_execution_no_delete BEFORE DELETE ON resource_memory_recovery_executions
BEGIN SELECT RAISE(ABORT,'MemoryRecoveryExecutionImmutable'); END;
