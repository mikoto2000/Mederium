CREATE TABLE resource_memory_waves (
 id TEXT PRIMARY KEY,
 world_id TEXT NOT NULL,
 participants TEXT NOT NULL CHECK(json_valid(participants))
) STRICT;
CREATE TABLE resource_memory_wave_executions (
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 wave_id TEXT NOT NULL REFERENCES resource_memory_waves(id),
 job_id TEXT NOT NULL REFERENCES memory_jobs(id),
 step_id TEXT NOT NULL REFERENCES memory_steps(id),
 UNIQUE(wave_id,job_id)
) STRICT;
CREATE TRIGGER resource_memory_wave_no_update BEFORE UPDATE ON resource_memory_waves
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
CREATE TRIGGER resource_memory_wave_no_delete BEFORE DELETE ON resource_memory_waves
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
CREATE TRIGGER resource_memory_wave_execution_no_update BEFORE UPDATE ON resource_memory_wave_executions
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
CREATE TRIGGER resource_memory_wave_execution_no_delete BEFORE DELETE ON resource_memory_wave_executions
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
