-- Remove v74 through v77 observation backup objects before replaying earlier migrations.
DROP TRIGGER observation_backup_remembered_memory_no_update;
DROP TABLE observation_backup_remembered_memory;
DROP TRIGGER observation_backup_reference_settings_no_update;
DROP TRIGGER observation_backup_reference_settings_no_delete;
DROP TRIGGER observation_backup_reference_periods_no_update;
DROP TRIGGER observation_backup_reference_periods_no_delete;
DROP TRIGGER observation_backup_reference_settlements_no_update;
DROP TRIGGER observation_backup_reference_settlements_no_delete;
DROP TABLE observation_backup_reference_settlements;
DROP TABLE observation_backup_reference_periods;
DROP TABLE observation_backup_reference_settings;
DROP TRIGGER observation_backup_profile_origin_owner;
DROP TRIGGER observation_backup_profile_origin_no_update;
DROP TABLE observation_backup_profile_origins;
DROP TRIGGER observation_backup_receipt_no_update;
DROP TRIGGER observation_backup_receipt_no_delete;
DROP TABLE observation_backup_receipts;

-- Remove v73 bookmark references before replaying earlier migrations.
DROP TABLE observation_bookmarks;

-- Remove the resident registration default before replaying earlier migrations.
DROP TRIGGER clear_default_resident_model_after_retirement;
DROP TABLE default_resident_model;

-- Remove v68 through v70 companion objects before replaying the pre-companion schema.
DROP TABLE companion_stale_contracts;
DROP TABLE companion_usage_corrections;
DROP TABLE companion_cancelled;
DROP TABLE companion_executions;
DROP TABLE companion_periods;
DROP TABLE companion_memos;
DROP TABLE companion_history;
DROP TABLE companion_reviewed;
DROP VIEW companion_public_events;
DROP INDEX companion_public_events_by_turn;
DROP TABLE companion_profile;

-- Remove v67 world-set provenance and its replacements of the v56 triggers.
DROP TRIGGER resident_transfer_stamina_requires_origin;
DROP TRIGGER resident_transfer_memory_traits_requires_origin;
DROP TABLE world_set_profile_origins;
DROP TABLE world_set_receipts;

-- Remove v66 observation retry facts before replaying older migrations.
DROP TRIGGER observation_retry_blocks_correction;
DROP TABLE observation_retry_issue_releases;
DROP TABLE observation_generation_retries;
DROP VIEW observation_retry_evidence;
DROP VIEW resource_retry_unsent_evidence;
DROP VIEW resource_retry_response_evidence;

DROP TABLE resource_world_settlement_times;
DROP INDEX resource_executions_world_period;

DROP TRIGGER place_adopts_world_publications;
DROP TRIGGER scope_management_receipt;
DROP TABLE management_receipt_scopes;
DROP TABLE management_target_scopes;

DROP TRIGGER assign_observation_turn_position;
DROP TABLE observation_turn_positions;
DROP VIEW observation_recovery_events;
DROP TRIGGER record_observation_lifecycle;
DROP TABLE observation_lifecycle_events;
DROP TABLE observation_runtime_details;

DROP TRIGGER retired_resident_no_definition_update;
DROP TRIGGER retired_resident_no_new_execution;
DROP TRIGGER retired_resident_no_reinvite_update;
DROP TRIGGER retired_resident_no_reinvite_insert;
DROP TABLE resident_retirements;
DROP TABLE local_resident_transfers;

-- Remove scope ownership before replaying earlier migrations.
DROP INDEX simulation_one_active_per_place;
CREATE UNIQUE INDEX simulation_single_active ON simulation_turns((1)) WHERE outcome IS NULL;
DROP TRIGGER record_observation_turn_origin;
DROP TABLE observation_turn_origins;
DROP VIEW selected_publication_pending;
DROP VIEW selected_resident_placements;
DROP TRIGGER assign_publication_place;
DROP TABLE publication_places;
DROP TRIGGER resident_placement_owner_on_update;
DROP TRIGGER resident_placement_owner_on_insert;
DROP TRIGGER initial_resident_placements_after_place;
DROP TRIGGER initial_resident_placement;
DROP TABLE resident_placements;

-- Remove the place checkpoints and selection before replaying earlier migrations.
DROP TRIGGER persist_selected_checkpoint;
DROP TRIGGER initialize_place_observation;
DROP TABLE place_checkpoints;
DROP VIEW selected_observation_place;
DROP TABLE world_selected_places;
DROP VIEW retired_worlds;

-- Remove v54 memory positions, v53 acceptance storage and v52 trigger changes before replaying older migrations.
DROP VIEW resident_memory_events;
DROP VIEW resident_memory_turns;
DROP TRIGGER resident_memory_position_after_experience;
DROP TRIGGER resident_memory_cursor_requires_new_resident;
DROP TABLE resident_memory_positions;
DROP TABLE resident_memory_cursors;
DROP TABLE memory_transferred_job_turns;
DROP TRIGGER resident_transfer_memory_traits_update_requires_origin;
DROP TABLE resident_remembered_transfers;
DROP TABLE resident_transfer_acceptances;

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
