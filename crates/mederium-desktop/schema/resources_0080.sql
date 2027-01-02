-- Explicit resident deletion keeps stable IDs and settled audit separate from live state.
CREATE TABLE resident_deletions (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    operation_id TEXT NOT NULL UNIQUE REFERENCES resource_commands(id),
    revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;

CREATE TRIGGER resident_deletion_no_update BEFORE UPDATE ON resident_deletions
BEGIN SELECT RAISE(ABORT,'ResidentDeletionImmutable'); END;
CREATE TRIGGER resident_deletion_no_delete BEFORE DELETE ON resident_deletions
BEGIN SELECT RAISE(ABORT,'ResidentDeletionImmutable'); END;

CREATE TABLE resident_resource_identities (
    agent_id TEXT PRIMARY KEY
) STRICT;
INSERT INTO resident_resource_identities SELECT agent_id FROM resource_residents;

CREATE TRIGGER resident_resource_identity AFTER INSERT ON resource_residents
BEGIN
    INSERT INTO resident_resource_identities VALUES(NEW.agent_id) ON CONFLICT DO NOTHING;
END;

-- Reparent accounting and evaluation references without changing their existing rows.
PRAGMA legacy_alter_table=ON;
CREATE TABLE speech_energy_debits_next (
    turn_id TEXT PRIMARY KEY REFERENCES simulation_turns(id),
    agent_id TEXT NOT NULL REFERENCES agents(id),
    estimated_tokens INTEGER NOT NULL CHECK(estimated_tokens>0),
    before_raw INTEGER NOT NULL CHECK(before_raw>=0),
    after_raw INTEGER NOT NULL CHECK(after_raw BETWEEN 0 AND before_raw)
) STRICT;
INSERT INTO speech_energy_debits_next SELECT * FROM speech_energy_debits;
DROP TABLE speech_energy_debits;
ALTER TABLE speech_energy_debits_next RENAME TO speech_energy_debits;
CREATE TRIGGER speech_energy_debits_no_update BEFORE UPDATE ON speech_energy_debits
BEGIN SELECT RAISE(ABORT,'SpeechEnergyDebitImmutable'); END;
CREATE TRIGGER speech_energy_debits_no_delete BEFORE DELETE ON speech_energy_debits
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'SpeechEnergyDebitImmutable'); END;
CREATE TRIGGER speech_energy_debits_requires_live_resident BEFORE INSERT ON speech_energy_debits
WHEN NOT EXISTS(SELECT 1 FROM resident_energy WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentStateRequired'); END;

CREATE TABLE turn_recovery_receipts_next (
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    agent_id TEXT NOT NULL REFERENCES agents(id),
    before_raw INTEGER NOT NULL,
    after_raw INTEGER NOT NULL,
    held INTEGER NOT NULL CHECK(held>=0),
    own_requested INTEGER NOT NULL CHECK(own_requested>=0),
    own_applied INTEGER NOT NULL CHECK(own_applied BETWEEN 0 AND own_requested),
    other_requested INTEGER NOT NULL CHECK(other_requested>=0),
    other_applied INTEGER NOT NULL CHECK(other_applied BETWEEN 0 AND other_requested),
    PRIMARY KEY(turn_id,agent_id),
    CHECK(after_raw-before_raw=own_applied+other_applied)
) STRICT;
INSERT INTO turn_recovery_receipts_next SELECT * FROM turn_recovery_receipts;
DROP TABLE turn_recovery_receipts;
ALTER TABLE turn_recovery_receipts_next RENAME TO turn_recovery_receipts;
CREATE TRIGGER turn_recovery_no_update BEFORE UPDATE ON turn_recovery_receipts
BEGIN SELECT RAISE(ABORT,'TurnRecoveryImmutable'); END;
CREATE TRIGGER turn_recovery_no_delete BEFORE DELETE ON turn_recovery_receipts
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'TurnRecoveryImmutable'); END;
CREATE TRIGGER turn_recovery_receipts_requires_live_resident BEFORE INSERT ON turn_recovery_receipts
WHEN NOT EXISTS(SELECT 1 FROM resident_energy WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentStateRequired'); END;

CREATE TABLE care_targets_next (
    command_id TEXT NOT NULL REFERENCES care_queue(command_id),
    agent_id TEXT NOT NULL REFERENCES resident_resource_identities(agent_id),
    eligible INTEGER NOT NULL CHECK(eligible IN (0,1)),
    PRIMARY KEY(command_id,agent_id)
) STRICT;
INSERT INTO care_targets_next SELECT * FROM care_targets;
DROP TABLE care_targets;
ALTER TABLE care_targets_next RENAME TO care_targets;
CREATE TRIGGER care_targets_immutable_update BEFORE UPDATE ON care_targets
BEGIN SELECT RAISE(ABORT,'CareTargetsImmutable'); END;
CREATE TRIGGER care_targets_immutable_delete BEFORE DELETE ON care_targets
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'CareTargetsImmutable'); END;
CREATE TRIGGER care_targets_requires_live_resident BEFORE INSERT ON care_targets
WHEN NOT EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentStateRequired'); END;

CREATE TABLE stamina_attempts_next (
    execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
    agent_id TEXT NOT NULL REFERENCES resident_resource_identities(agent_id),
    resident_revision INTEGER NOT NULL CHECK(resident_revision>0)
) STRICT;
INSERT INTO stamina_attempts_next SELECT * FROM stamina_attempts;
DROP TABLE stamina_attempts;
ALTER TABLE stamina_attempts_next RENAME TO stamina_attempts;
CREATE TRIGGER stamina_attempt_immutable_update BEFORE UPDATE ON stamina_attempts
BEGIN SELECT RAISE(ABORT,'StaminaAttemptImmutable'); END;
CREATE TRIGGER stamina_attempt_immutable_delete BEFORE DELETE ON stamina_attempts
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaAttemptImmutable'); END;
CREATE TRIGGER stamina_attempts_requires_live_resident BEFORE INSERT ON stamina_attempts
WHEN NOT EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentStateRequired'); END;

CREATE TABLE resource_stamina_retry_reviews_next (
    id TEXT PRIMARY KEY,
    old_execution_id TEXT NOT NULL REFERENCES stamina_completions(execution_id),
    execution_id TEXT NOT NULL UNIQUE,
    world_id TEXT NOT NULL,
    agent_id TEXT NOT NULL REFERENCES resident_resource_identities(agent_id),
    identity TEXT NOT NULL CHECK(json_valid(identity)),
    snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
    session_id TEXT NOT NULL,
    created_mono INTEGER NOT NULL CHECK(created_mono>=0),
    expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono)
) STRICT;
INSERT INTO resource_stamina_retry_reviews_next SELECT * FROM resource_stamina_retry_reviews;
DROP TABLE resource_stamina_retry_reviews;
ALTER TABLE resource_stamina_retry_reviews_next RENAME TO resource_stamina_retry_reviews;
CREATE TRIGGER resource_stamina_retry_reviews_immutable_update BEFORE UPDATE ON resource_stamina_retry_reviews
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_reviews_immutable_delete BEFORE DELETE ON resource_stamina_retry_reviews
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
CREATE TRIGGER resource_stamina_retry_reviews_requires_live_resident BEFORE INSERT ON resource_stamina_retry_reviews
WHEN NOT EXISTS(SELECT 1 FROM resource_residents WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'ResidentStateRequired'); END;

PRAGMA legacy_alter_table=OFF;

-- These two records contain evaluation text. Only the exact subject of
-- a durable deletion can lose that text through this entry point.
DROP TRIGGER resident_assessment_immutable_delete;
CREATE TRIGGER resident_assessment_immutable_delete BEFORE DELETE ON resident_assessments
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
 AND NOT EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=OLD.agent_id)
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;

DROP TRIGGER stamina_candidate_immutable_delete;
CREATE TRIGGER stamina_candidate_immutable_delete BEFORE DELETE ON stamina_candidates
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
 AND NOT EXISTS(
    SELECT 1 FROM resident_deletions d JOIN stamina_attempts s ON s.agent_id=d.agent_id
    WHERE s.execution_id=OLD.execution_id)
BEGIN SELECT RAISE(ABORT,'StaminaCandidateImmutable'); END;

-- Allow the one transition to an ID-only row. The receipt itself is immutable.
CREATE TRIGGER deleted_resident_no_definition_update BEFORE UPDATE ON agents
WHEN EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=OLD.id)
 AND NOT (OLD.data<>NEW.data AND OLD.revision=NEW.revision AND OLD.id=NEW.id
    AND NEW.world_id IS NULL AND NEW.model_profile_id IS NULL
    AND NEW.data=json_object('id',OLD.id,'revision',OLD.revision))
BEGIN SELECT RAISE(ABORT,'DeletedResident'); END;

CREATE TRIGGER deleted_resident_no_definition_insert BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=NEW.id)
BEGIN SELECT RAISE(ABORT,'DeletedResident'); END;

CREATE TRIGGER deleted_resident_no_resource_insert BEFORE INSERT ON resource_residents
WHEN EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'DeletedResident'); END;

CREATE TRIGGER deleted_resident_no_execution BEFORE INSERT ON resource_executions
WHEN EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'DeletedResident'); END;

-- A new revision on a legacy Energy account would require a live energy
-- balance to settle. Preserve its settled revisions after resident deletion.
CREATE VIEW deleted_resident_energy_executions AS
SELECT e.id AS execution_id FROM resident_deletions d
JOIN resource_executions e ON e.agent_id=d.agent_id
JOIN resource_required_accounts a ON a.execution_id=e.id AND a.account='Energy';

CREATE TRIGGER deleted_resident_no_energy_usage_revision BEFORE INSERT ON resource_usage_revisions
WHEN EXISTS(SELECT 1 FROM deleted_resident_energy_executions WHERE execution_id=NEW.execution_id)
BEGIN SELECT RAISE(ABORT,'DeletedResidentEnergy'); END;

CREATE TRIGGER resident_delete_live_definition BEFORE INSERT ON resident_deletions
WHEN NOT EXISTS(
    SELECT 1 FROM agents a WHERE a.id=NEW.agent_id AND a.revision=NEW.revision
      AND NOT EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=a.id)
      AND NOT EXISTS(SELECT 1 FROM memberships WHERE agent_id=a.id AND present=1)
)
 OR NOT EXISTS(
    SELECT 1 FROM resource_commands c WHERE c.id=NEW.operation_id
      AND c.operation='DeleteResident' AND c.receipt->>'agentId'=NEW.agent_id
 )
 OR NOT EXISTS(SELECT 1 FROM checkpoint WHERE singleton=1 AND lifecycle='Stopped' AND run_intent=0)
BEGIN SELECT RAISE(ABORT,'ResidentNotDeletable'); END;

CREATE TRIGGER remove_resident_private_state AFTER INSERT ON resident_deletions
BEGIN
    DELETE FROM publication_pending WHERE subject_agent_id=NEW.agent_id;
    DELETE FROM pending_commands WHERE target IN ('agent:'||NEW.agent_id,'membership:'||NEW.agent_id);
    DELETE FROM management_targets WHERE target IN ('agent:'||NEW.agent_id,'membership:'||NEW.agent_id);
    DELETE FROM current_activity_kinds WHERE agent_id=NEW.agent_id;
    DELETE FROM current_activities WHERE agent_id=NEW.agent_id;
    DELETE FROM memberships WHERE agent_id=NEW.agent_id;
    DELETE FROM resident_placements WHERE agent_id=NEW.agent_id;

    DELETE FROM world_set_initial_memory WHERE agent_id=NEW.agent_id;
    DELETE FROM resident_remembered_transfers WHERE agent_id=NEW.agent_id;
    DELETE FROM resident_memory_traits WHERE agent_id=NEW.agent_id;
    DELETE FROM resident_memory_positions WHERE agent_id=NEW.agent_id;
    DELETE FROM resident_memory_cursors WHERE agent_id=NEW.agent_id;
    DELETE FROM memory_turn_capacity WHERE agent_id=NEW.agent_id;
    DELETE FROM experienced_turns WHERE agent_id=NEW.agent_id;
    DELETE FROM agent_experiences WHERE agent_id=NEW.agent_id;
    DELETE FROM memory_heads WHERE agent_id=NEW.agent_id;

    -- Stable job and step IDs still connect dispatch and recovery evidence.
    DELETE FROM memory_candidates WHERE execution_id IN (
        SELECT a.execution_id FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id
        JOIN memory_jobs j ON j.id=s.job_id WHERE j.agent_id=NEW.agent_id);
    DELETE FROM memory_frontiers WHERE job_id IN (SELECT id FROM memory_jobs WHERE agent_id=NEW.agent_id);
    DELETE FROM memory_job_turns WHERE job_id IN (SELECT id FROM memory_jobs WHERE agent_id=NEW.agent_id);
    DELETE FROM memory_transferred_job_turns WHERE job_id IN (SELECT id FROM memory_jobs WHERE agent_id=NEW.agent_id);
    DELETE FROM memory_h1_results WHERE source_id IN (
        SELECT s.id FROM memory_sources s JOIN memory_jobs j ON j.id=s.job_id WHERE j.agent_id=NEW.agent_id);
    UPDATE memory_steps SET ranges_json='[]',input_hash='',output_source_id=NULL,
        frontier_revision=NULL,frontier_start=NULL,frontier_count=NULL
        WHERE job_id IN (SELECT id FROM memory_jobs WHERE agent_id=NEW.agent_id);
    DELETE FROM memory_sources WHERE job_id IN (SELECT id FROM memory_jobs WHERE agent_id=NEW.agent_id);
    UPDATE memory_jobs SET expected_head_revision=0,source_turn_count=0,compacted_through=0,
        context_json='{}',snapshot_hash='',failure=NULL WHERE agent_id=NEW.agent_id;
    DELETE FROM simulation_events WHERE subject_agent_id=NEW.agent_id AND visibility='Self';

    DELETE FROM stamina_candidates WHERE execution_id IN (
        SELECT execution_id FROM stamina_attempts WHERE agent_id=NEW.agent_id);
    DELETE FROM resident_energy WHERE agent_id=NEW.agent_id;
    DELETE FROM resident_assessments WHERE agent_id=NEW.agent_id;
    DELETE FROM resource_residents WHERE agent_id=NEW.agent_id;

    UPDATE agents SET world_id=NULL,model_profile_id=NULL,
        data=json_object('id',id,'revision',revision) WHERE id=NEW.agent_id;
END;
