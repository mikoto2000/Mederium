CREATE TABLE memory_capacity_legacy_jobs (
    job_id TEXT PRIMARY KEY REFERENCES memory_jobs(id),
    previous_status TEXT NOT NULL,
    previous_failure TEXT
) STRICT;
INSERT INTO memory_capacity_legacy_jobs
SELECT id,status,failure FROM memory_jobs
WHERE status NOT IN ('Committed','Superseded')
 AND context_json->>'prompt_revision'='resource-summary-v2';
UPDATE memory_jobs SET status='ConfigurationBlocked',failure='MemoryLegacyCapacityJob'
WHERE id IN (SELECT job_id FROM memory_capacity_legacy_jobs);

CREATE TABLE memory_capacity_retries (
    job_id TEXT PRIMARY KEY REFERENCES memory_jobs(id),
    original_execution_id TEXT NOT NULL UNIQUE REFERENCES memory_attempts(execution_id),
    execution_id TEXT NOT NULL UNIQUE REFERENCES memory_attempts(execution_id)
) STRICT;
