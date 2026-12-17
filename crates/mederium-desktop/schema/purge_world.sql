-- The catalog contains just one active world's scene/operation tables.
-- The guarded SQLite writer transaction holds the scope until this ends.
INSERT INTO retired_world_entities SELECT 'Place',id FROM places;
INSERT INTO retired_world_entities SELECT 'Agent',id FROM agents;
DELETE FROM current_activity_kinds;
DELETE FROM current_activities;
DELETE FROM agent_experiences;
DELETE FROM experienced_turns;
DELETE FROM publication_pending;
DELETE FROM memberships;
DELETE FROM resource_memory_recovery_executions;
DELETE FROM resource_memory_recovery_metadata;
DELETE FROM resource_memory_recovery_runs;
DELETE FROM resource_memory_recovery_approvals;
DELETE FROM resource_memory_recovery_reviews;
DELETE FROM resource_memory_wave_executions;
DELETE FROM resource_memory_waves;
DELETE FROM memory_capacity_retries;
DELETE FROM memory_capacity_legacy_jobs;
DELETE FROM memory_h1_commits;
DELETE FROM memory_h1_results;
DELETE FROM memory_generation_receipts;
DELETE FROM memory_recovery_receipts;
DELETE FROM memory_candidates;
DELETE FROM memory_attempt_commands;
DELETE FROM memory_attempts;
DELETE FROM memory_measurements;
DELETE FROM memory_frontiers;
DELETE FROM memory_heads;
DELETE FROM memory_steps;
DELETE FROM memory_sources;
DELETE FROM memory_job_turns;
DELETE FROM memory_jobs;
DELETE FROM resource_stamina_retry_scope_approvals;
DELETE FROM resource_stamina_retry_reviews;
DELETE FROM stamina_candidates;
DELETE FROM stamina_completions;
DELETE FROM stamina_attempts;
DELETE FROM care_completions;
DELETE FROM care_energy_receipts;
DELETE FROM care_targets;
DELETE FROM care_queue;
DELETE FROM speech_energy_debits;
DELETE FROM turn_recovery_receipts;
DELETE FROM resident_energy;
DELETE FROM resident_assessments;
DELETE FROM resident_memory_traits;
DELETE FROM resource_residents;
DELETE FROM resource_decision_corrections;
DELETE FROM generation2_turn_executions;
DELETE FROM turn_no_inference_witness;
DELETE FROM memory_turn_capacity;
DELETE FROM simulation_events;
DELETE FROM simulation_turns;
DELETE FROM memory_h1_reset_required;
DELETE FROM world_vigor;
DELETE FROM agents;
DELETE FROM places;

DELETE FROM pending_commands
WHERE target NOT LIKE 'connection:%' AND target NOT LIKE 'profile:%';
DELETE FROM management_targets
WHERE target NOT LIKE 'connection:%' AND target NOT LIKE 'profile:%';
DELETE FROM management_receipts;
DELETE FROM control_receipts;
UPDATE checkpoint SET opened_once=0 WHERE singleton=1;
UPDATE worlds SET singleton=NULL,data=json_object('id',id,'revision',revision)
WHERE id=(SELECT world_id FROM world_purge_guard);
DELETE FROM world_purge_guard;
