-- Installed only in the experiment worker's isolated G2 database.
CREATE TABLE IF NOT EXISTS experiment_committed_memory (
    job_id TEXT PRIMARY KEY REFERENCES memory_jobs(id), agent_id TEXT NOT NULL,
    revision INTEGER NOT NULL, through_turn INTEGER NOT NULL,
    source_id TEXT REFERENCES memory_sources(id), UNIQUE(agent_id, revision)
) STRICT;
CREATE TRIGGER IF NOT EXISTS experiment_remember_commit AFTER UPDATE OF status ON memory_jobs
WHEN NEW.status='Committed' AND OLD.status<>'Committed' BEGIN
    SELECT CASE WHEN NOT EXISTS (SELECT 1 FROM memory_heads WHERE agent_id=NEW.agent_id
        AND revision=NEW.expected_head_revision+1 AND compacted_through=NEW.compacted_through)
        THEN RAISE(ABORT,'ExperimentMemoryRevisionMismatch') END;
    INSERT INTO experiment_committed_memory SELECT NEW.id,agent_id,revision,compacted_through,summary_source_id
        FROM memory_heads WHERE agent_id=NEW.agent_id;
END;
CREATE TRIGGER IF NOT EXISTS experiment_archive_source_update BEFORE UPDATE OF text,content_hash,event_id,turn_number,ordinal,job_id,kind ON memory_sources
WHEN OLD.kind IN ('PreviousSummary','Experience') OR EXISTS (SELECT 1 FROM experiment_committed_memory WHERE source_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'ExperimentSourceImmutable'); END;
CREATE TRIGGER IF NOT EXISTS experiment_archive_source_delete BEFORE DELETE ON memory_sources
WHEN OLD.kind IN ('PreviousSummary','Experience') OR EXISTS (SELECT 1 FROM experiment_committed_memory WHERE source_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'ExperimentSourceImmutable'); END;
CREATE TABLE IF NOT EXISTS experiment_memory_failures (
    seq INTEGER PRIMARY KEY, job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    generation INTEGER NOT NULL, status TEXT NOT NULL, reason TEXT
) STRICT;
CREATE TRIGGER IF NOT EXISTS experiment_remember_failure AFTER UPDATE OF status,failure ON memory_jobs
WHEN (NEW.status<>OLD.status OR NEW.failure IS NOT OLD.failure)
    AND (NEW.status IN ('BudgetWaiting','ResultMissing','NoProgress','LimitReached','ConfigurationBlocked','Superseded') OR NEW.failure IS NOT NULL)
BEGIN INSERT INTO experiment_memory_failures(job_id,generation,status,reason)
    VALUES(NEW.id,NEW.generation,NEW.status,NEW.failure); END;
