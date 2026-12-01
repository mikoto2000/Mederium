-- Resident resources can be registered before the world budget is configured.
-- SOUL text is owned by the catalog; only its exact immutable digest is here.
CREATE TABLE resource_residents (
 agent_id TEXT PRIMARY KEY,
 world_id TEXT NOT NULL,
 soul_sha256 TEXT NOT NULL CHECK(length(soul_sha256)=64),
 empty_soul INTEGER NOT NULL CHECK(empty_soul IN (0,1)),
 state TEXT NOT NULL CHECK(state IN ('Pending','Evaluating','Assessed')),
 revision INTEGER NOT NULL CHECK(revision>0),
 active_execution TEXT,
 CHECK((state='Evaluating')=(active_execution IS NOT NULL))
) STRICT;
CREATE TRIGGER resource_resident_source_immutable BEFORE UPDATE OF agent_id,world_id,soul_sha256,empty_soul ON resource_residents
BEGIN SELECT RAISE(ABORT,'ResidentSourceImmutable'); END;
CREATE TABLE resident_assessments (
 agent_id TEXT PRIMARY KEY REFERENCES resource_residents(agent_id),
 execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
 stamina_level INTEGER NOT NULL CHECK(stamina_level BETWEEN 1 AND 5),
 capacity INTEGER NOT NULL CHECK(capacity>0),
 policy_version INTEGER NOT NULL CHECK(policy_version=1),
 reason TEXT NOT NULL CHECK(length(reason) BETWEEN 1 AND 500 AND length(CAST(reason AS BLOB))<=2048),
 UNIQUE(agent_id,capacity)
) STRICT;
CREATE TRIGGER resident_assessment_immutable_update BEFORE UPDATE ON resident_assessments
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;
CREATE TRIGGER resident_assessment_immutable_delete BEFORE DELETE ON resident_assessments
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;
CREATE TABLE resident_energy (
 agent_id TEXT PRIMARY KEY REFERENCES resident_assessments(agent_id),
 capacity INTEGER NOT NULL CHECK(capacity>0),
 raw INTEGER NOT NULL CHECK(raw<=capacity),
 held INTEGER NOT NULL CHECK(held BETWEEN 0 AND capacity),
 revision INTEGER NOT NULL CHECK(revision>0),
 FOREIGN KEY(agent_id,capacity) REFERENCES resident_assessments(agent_id,capacity)
) STRICT;
CREATE TRIGGER resident_energy_capacity_immutable BEFORE UPDATE OF agent_id,capacity ON resident_energy
BEGIN SELECT RAISE(ABORT,'EnergyCapacityImmutable'); END;
CREATE TABLE stamina_attempts (
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 agent_id TEXT NOT NULL REFERENCES resource_residents(agent_id),
 resident_revision INTEGER NOT NULL CHECK(resident_revision>0)
) STRICT;
CREATE TABLE stamina_candidates (
 execution_id TEXT PRIMARY KEY REFERENCES stamina_attempts(execution_id),
 stamina_level INTEGER NOT NULL CHECK(stamina_level BETWEEN 1 AND 5),
 capacity INTEGER NOT NULL CHECK(capacity>0),
 reason TEXT NOT NULL CHECK(length(reason) BETWEEN 1 AND 500 AND length(CAST(reason AS BLOB))<=2048)
) STRICT;
CREATE TRIGGER stamina_attempt_immutable_update BEFORE UPDATE ON stamina_attempts
BEGIN SELECT RAISE(ABORT,'StaminaAttemptImmutable'); END;
CREATE TRIGGER stamina_attempt_immutable_delete BEFORE DELETE ON stamina_attempts
BEGIN SELECT RAISE(ABORT,'StaminaAttemptImmutable'); END;
CREATE TRIGGER stamina_candidate_immutable_update BEFORE UPDATE ON stamina_candidates
BEGIN SELECT RAISE(ABORT,'StaminaCandidateImmutable'); END;
CREATE TRIGGER stamina_candidate_immutable_delete BEFORE DELETE ON stamina_candidates
BEGIN SELECT RAISE(ABORT,'StaminaCandidateImmutable'); END;
CREATE TABLE stamina_completions (
 execution_id TEXT PRIMARY KEY REFERENCES stamina_attempts(execution_id),
 successful INTEGER NOT NULL CHECK(successful IN (0,1))
) STRICT;
CREATE TRIGGER stamina_completion_immutable_update BEFORE UPDATE ON stamina_completions
BEGIN SELECT RAISE(ABORT,'StaminaCompletionImmutable'); END;
CREATE TRIGGER stamina_completion_immutable_delete BEFORE DELETE ON stamina_completions
BEGIN SELECT RAISE(ABORT,'StaminaCompletionImmutable'); END;
