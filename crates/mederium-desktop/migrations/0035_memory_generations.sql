ALTER TABLE memory_steps ADD COLUMN job_generation INTEGER NOT NULL DEFAULT 1 CHECK(job_generation>0);
ALTER TABLE memory_attempts ADD COLUMN job_generation INTEGER NOT NULL DEFAULT 1 CHECK(job_generation>0);
CREATE TABLE memory_generation_receipts (
    command_id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    old_generation INTEGER NOT NULL CHECK(old_generation>0),
    new_generation INTEGER NOT NULL CHECK(new_generation>old_generation),
    old_started_steps INTEGER NOT NULL,
    old_measurements INTEGER NOT NULL,
    max_steps INTEGER NOT NULL CHECK(max_steps BETWEEN 1 AND 128),
    max_money_per_step INTEGER CHECK(max_money_per_step>=0),
    postprocess_step_id TEXT REFERENCES memory_steps(id),
    old_frontier_json TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    UNIQUE(job_id,new_generation)
) STRICT;
CREATE TABLE memory_recovery_receipts (
    command_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    action TEXT NOT NULL CHECK(action IN ('Continue','Reevaluate')),
    generation INTEGER NOT NULL CHECK(generation>0)
) STRICT;
CREATE TRIGGER memory_generation_receipt_immutable BEFORE UPDATE ON memory_generation_receipts BEGIN
    SELECT RAISE(ABORT,'immutable memory generation receipt');
END;
CREATE TRIGGER memory_recovery_receipt_immutable BEFORE UPDATE ON memory_recovery_receipts BEGIN
    SELECT RAISE(ABORT,'immutable memory recovery receipt');
END;
