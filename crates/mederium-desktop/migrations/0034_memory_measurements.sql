CREATE TABLE memory_measurements (
    execution_id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    job_generation INTEGER NOT NULL CHECK(job_generation>0),
    measurement_key TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'Pending' CHECK(state IN ('Pending','Complete','Failed')),
    tokens INTEGER CHECK(tokens>=0),
    UNIQUE(job_id,job_generation,measurement_key,request_hash)
) STRICT;
