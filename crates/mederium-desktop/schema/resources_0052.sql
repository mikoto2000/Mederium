-- The current world keeps its original shape; retired IDs have no definition
-- or name, but preserve foreign keys from historical metadata usage.
CREATE TABLE worlds_next (
    id TEXT PRIMARY KEY,
    revision INTEGER NOT NULL CHECK(revision>0),
    singleton INTEGER UNIQUE CHECK(singleton=1),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision),
    CHECK(singleton IS NOT NULL OR data=json_object('id',id,'revision',revision))
) STRICT;
INSERT INTO worlds_next SELECT * FROM worlds;
DROP TABLE worlds;
PRAGMA legacy_alter_table=ON;
ALTER TABLE worlds_next RENAME TO worlds;
PRAGMA legacy_alter_table=OFF;

CREATE TRIGGER retired_world_no_reuse BEFORE INSERT ON worlds
WHEN NEW.singleton IS NULL OR EXISTS(SELECT 1 FROM worlds WHERE id=NEW.id AND singleton IS NULL)
BEGIN SELECT RAISE(ABORT,'RetiredWorld'); END;
CREATE TRIGGER retired_world_no_update BEFORE UPDATE ON worlds
WHEN OLD.singleton IS NULL
BEGIN SELECT RAISE(ABORT,'RetiredWorld'); END;
CREATE TRIGGER retired_world_no_delete BEFORE DELETE ON worlds
WHEN OLD.singleton IS NULL
BEGIN SELECT RAISE(ABORT,'RetiredWorld'); END;

CREATE TABLE retired_world_entities (
    kind TEXT NOT NULL CHECK(kind IN ('Agent','Place')),
    id TEXT NOT NULL,
    PRIMARY KEY(kind,id)
) STRICT;
CREATE TRIGGER retired_agent_no_reuse BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM retired_world_entities WHERE kind='Agent' AND id=NEW.id)
     OR EXISTS(SELECT 1 FROM worlds WHERE id=NEW.world_id AND singleton IS NULL)
BEGIN SELECT RAISE(ABORT,'RetiredAgent'); END;
CREATE TRIGGER retired_place_no_reuse BEFORE INSERT ON places
WHEN EXISTS(SELECT 1 FROM retired_world_entities WHERE kind='Place' AND id=NEW.id)
     OR EXISTS(SELECT 1 FROM worlds WHERE id=NEW.world_id AND singleton IS NULL)
BEGIN SELECT RAISE(ABORT,'RetiredPlace'); END;

-- The native lifecycle transaction enters this guard only after revalidation.
-- It clears the guard before committing. Dispatch and usage facts keep all
-- original append-only triggers.
CREATE TABLE world_purge_guard (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    world_id TEXT NOT NULL REFERENCES worlds(id)
) STRICT;
CREATE TRIGGER world_purge_requires_stopped_active_world BEFORE INSERT ON world_purge_guard
WHEN NOT EXISTS(SELECT 1 FROM worlds WHERE id=NEW.world_id AND singleton=1)
  OR NOT EXISTS(SELECT 1 FROM checkpoint WHERE singleton=1 AND lifecycle='Stopped' AND run_intent=0)
BEGIN SELECT RAISE(ABORT,'WorldPurgeRequiresStop'); END;
CREATE TRIGGER world_retirement_requires_guard BEFORE UPDATE OF singleton ON worlds
WHEN NEW.singleton IS NULL AND NOT EXISTS(
    SELECT 1 FROM world_purge_guard WHERE world_id=OLD.id)
BEGIN SELECT RAISE(ABORT,'WorldPurgeRequired'); END;

DROP TRIGGER resource_memory_recovery_execution_no_delete;
CREATE TRIGGER resource_memory_recovery_execution_no_delete BEFORE DELETE ON resource_memory_recovery_executions
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryRecoveryExecutionImmutable'); END;
DROP TRIGGER resource_memory_recovery_metadata_no_delete;
CREATE TRIGGER resource_memory_recovery_metadata_no_delete BEFORE DELETE ON resource_memory_recovery_metadata
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryCountImmutable'); END;
DROP TRIGGER resource_memory_recovery_run_no_delete;
CREATE TRIGGER resource_memory_recovery_run_no_delete BEFORE DELETE ON resource_memory_recovery_runs
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryRunRetained'); END;
DROP TRIGGER resource_memory_recovery_approval_no_delete;
CREATE TRIGGER resource_memory_recovery_approval_no_delete BEFORE DELETE ON resource_memory_recovery_approvals
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryApprovalImmutable'); END;
DROP TRIGGER resource_memory_recovery_review_no_delete;
CREATE TRIGGER resource_memory_recovery_review_no_delete BEFORE DELETE ON resource_memory_recovery_reviews
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryReviewImmutable'); END;
DROP TRIGGER resource_memory_wave_execution_no_delete;
CREATE TRIGGER resource_memory_wave_execution_no_delete BEFORE DELETE ON resource_memory_wave_executions
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
DROP TRIGGER resource_memory_wave_no_delete;
CREATE TRIGGER resource_memory_wave_no_delete BEFORE DELETE ON resource_memory_waves
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
DROP TRIGGER resource_stamina_retry_scope_approvals_immutable_delete;
CREATE TRIGGER resource_stamina_retry_scope_approvals_immutable_delete BEFORE DELETE ON resource_stamina_retry_scope_approvals
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
DROP TRIGGER resource_stamina_retry_reviews_immutable_delete;
CREATE TRIGGER resource_stamina_retry_reviews_immutable_delete BEFORE DELETE ON resource_stamina_retry_reviews
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
DROP TRIGGER stamina_candidate_immutable_delete;
CREATE TRIGGER stamina_candidate_immutable_delete BEFORE DELETE ON stamina_candidates
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaCandidateImmutable'); END;
DROP TRIGGER stamina_completion_immutable_delete;
CREATE TRIGGER stamina_completion_immutable_delete BEFORE DELETE ON stamina_completions
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaCompletionImmutable'); END;
DROP TRIGGER stamina_attempt_immutable_delete;
CREATE TRIGGER stamina_attempt_immutable_delete BEFORE DELETE ON stamina_attempts
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'StaminaAttemptImmutable'); END;
DROP TRIGGER care_completion_immutable_delete;
CREATE TRIGGER care_completion_immutable_delete BEFORE DELETE ON care_completions
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
DROP TRIGGER care_energy_receipt_immutable_delete;
CREATE TRIGGER care_energy_receipt_immutable_delete BEFORE DELETE ON care_energy_receipts
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
DROP TRIGGER care_targets_immutable_delete;
CREATE TRIGGER care_targets_immutable_delete BEFORE DELETE ON care_targets
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'CareTargetsImmutable'); END;
DROP TRIGGER care_queue_immutable_delete;
CREATE TRIGGER care_queue_immutable_delete BEFORE DELETE ON care_queue
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'CareQueueImmutable'); END;
DROP TRIGGER speech_energy_debits_no_delete;
CREATE TRIGGER speech_energy_debits_no_delete BEFORE DELETE ON speech_energy_debits
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'SpeechEnergyDebitImmutable'); END;
DROP TRIGGER turn_recovery_no_delete;
CREATE TRIGGER turn_recovery_no_delete BEFORE DELETE ON turn_recovery_receipts
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'TurnRecoveryImmutable'); END;
DROP TRIGGER resident_assessment_immutable_delete;
CREATE TRIGGER resident_assessment_immutable_delete BEFORE DELETE ON resident_assessments
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;
DROP TRIGGER resource_decision_corrections_no_delete;
CREATE TRIGGER resource_decision_corrections_no_delete BEFORE DELETE ON resource_decision_corrections
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'ResourceDecisionCorrectionImmutable'); END;
DROP TRIGGER generation2_turn_execution_no_delete;
CREATE TRIGGER generation2_turn_execution_no_delete BEFORE DELETE ON generation2_turn_executions
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'TurnExecutionImmutable'); END;
DROP TRIGGER turn_witness_no_delete;
CREATE TRIGGER turn_witness_no_delete BEFORE DELETE ON turn_no_inference_witness
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'TurnWitnessImmutable'); END;
