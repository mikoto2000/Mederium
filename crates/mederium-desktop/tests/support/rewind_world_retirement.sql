-- Remove v53 objects that depend on the v52 schema before replaying migrations.
DROP VIEW resource_turn_retry_sources;
DROP TRIGGER resource_decision_correction_single_slot;
DROP TABLE resource_turn_retry_releases;
DROP TABLE resource_turn_retries;

-- Remove v52-only trigger changes before replaying older migrations.
DROP TRIGGER resource_memory_recovery_execution_no_delete;
CREATE TRIGGER resource_memory_recovery_execution_no_delete BEFORE DELETE ON resource_memory_recovery_executions
BEGIN SELECT RAISE(ABORT,'MemoryRecoveryExecutionImmutable'); END;
DROP TRIGGER resource_memory_recovery_metadata_no_delete;
CREATE TRIGGER resource_memory_recovery_metadata_no_delete BEFORE DELETE ON resource_memory_recovery_metadata
BEGIN SELECT RAISE(ABORT,'MemoryCountImmutable'); END;
DROP TRIGGER resource_memory_recovery_run_no_delete;
CREATE TRIGGER resource_memory_recovery_run_no_delete BEFORE DELETE ON resource_memory_recovery_runs
BEGIN SELECT RAISE(ABORT,'MemoryRunRetained'); END;
DROP TRIGGER resource_memory_recovery_approval_no_delete;
CREATE TRIGGER resource_memory_recovery_approval_no_delete BEFORE DELETE ON resource_memory_recovery_approvals
BEGIN SELECT RAISE(ABORT,'MemoryApprovalImmutable'); END;
DROP TRIGGER resource_memory_recovery_review_no_delete;
CREATE TRIGGER resource_memory_recovery_review_no_delete BEFORE DELETE ON resource_memory_recovery_reviews
BEGIN SELECT RAISE(ABORT,'MemoryReviewImmutable'); END;
DROP TRIGGER resource_memory_wave_execution_no_delete;
CREATE TRIGGER resource_memory_wave_execution_no_delete BEFORE DELETE ON resource_memory_wave_executions
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
DROP TRIGGER resource_memory_wave_no_delete;
CREATE TRIGGER resource_memory_wave_no_delete BEFORE DELETE ON resource_memory_waves
BEGIN SELECT RAISE(ABORT,'MemoryWaveImmutable'); END;
DROP TRIGGER resource_stamina_retry_scope_approvals_immutable_delete;
CREATE TRIGGER resource_stamina_retry_scope_approvals_immutable_delete BEFORE DELETE ON resource_stamina_retry_scope_approvals
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
DROP TRIGGER resource_stamina_retry_reviews_immutable_delete;
CREATE TRIGGER resource_stamina_retry_reviews_immutable_delete BEFORE DELETE ON resource_stamina_retry_reviews
BEGIN SELECT RAISE(ABORT,'StaminaRetryScopeImmutable'); END;
DROP TRIGGER stamina_candidate_immutable_delete;
CREATE TRIGGER stamina_candidate_immutable_delete BEFORE DELETE ON stamina_candidates
BEGIN SELECT RAISE(ABORT,'StaminaCandidateImmutable'); END;
DROP TRIGGER stamina_completion_immutable_delete;
CREATE TRIGGER stamina_completion_immutable_delete BEFORE DELETE ON stamina_completions
BEGIN SELECT RAISE(ABORT,'StaminaCompletionImmutable'); END;
DROP TRIGGER stamina_attempt_immutable_delete;
CREATE TRIGGER stamina_attempt_immutable_delete BEFORE DELETE ON stamina_attempts
BEGIN SELECT RAISE(ABORT,'StaminaAttemptImmutable'); END;
DROP TRIGGER care_completion_immutable_delete;
CREATE TRIGGER care_completion_immutable_delete BEFORE DELETE ON care_completions
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
DROP TRIGGER care_energy_receipt_immutable_delete;
CREATE TRIGGER care_energy_receipt_immutable_delete BEFORE DELETE ON care_energy_receipts
BEGIN SELECT RAISE(ABORT,'CareReceiptImmutable'); END;
DROP TRIGGER care_targets_immutable_delete;
CREATE TRIGGER care_targets_immutable_delete BEFORE DELETE ON care_targets
BEGIN SELECT RAISE(ABORT,'CareTargetsImmutable'); END;
DROP TRIGGER care_queue_immutable_delete;
CREATE TRIGGER care_queue_immutable_delete BEFORE DELETE ON care_queue
BEGIN SELECT RAISE(ABORT,'CareQueueImmutable'); END;
DROP TRIGGER speech_energy_debits_no_delete;
CREATE TRIGGER speech_energy_debits_no_delete BEFORE DELETE ON speech_energy_debits
BEGIN SELECT RAISE(ABORT,'SpeechEnergyDebitImmutable'); END;
DROP TRIGGER turn_recovery_no_delete;
CREATE TRIGGER turn_recovery_no_delete BEFORE DELETE ON turn_recovery_receipts
BEGIN SELECT RAISE(ABORT,'TurnRecoveryImmutable'); END;
DROP TRIGGER resident_assessment_immutable_delete;
CREATE TRIGGER resident_assessment_immutable_delete BEFORE DELETE ON resident_assessments
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;
DROP TRIGGER resource_decision_corrections_no_delete;
CREATE TRIGGER resource_decision_corrections_no_delete BEFORE DELETE ON resource_decision_corrections
BEGIN SELECT RAISE(ABORT,'ResourceDecisionCorrectionImmutable'); END;
DROP TRIGGER generation2_turn_execution_no_delete;
CREATE TRIGGER generation2_turn_execution_no_delete BEFORE DELETE ON generation2_turn_executions
BEGIN SELECT RAISE(ABORT,'TurnExecutionImmutable'); END;
DROP TRIGGER turn_witness_no_delete;
CREATE TRIGGER turn_witness_no_delete BEFORE DELETE ON turn_no_inference_witness
BEGIN SELECT RAISE(ABORT,'TurnWitnessImmutable'); END;

DROP TRIGGER world_retirement_requires_guard;
DROP TRIGGER retired_world_no_reuse;
DROP TRIGGER retired_world_no_update;
DROP TRIGGER retired_world_no_delete;
DROP TRIGGER retired_agent_no_reuse;
DROP TRIGGER retired_place_no_reuse;
DROP TABLE world_purge_guard;
DROP TABLE retired_world_entities;
