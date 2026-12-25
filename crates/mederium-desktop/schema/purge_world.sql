-- All key sets are frozen inside the existing guarded SQLite writer transaction.
CREATE TEMP TABLE purge_agents AS SELECT id FROM agents WHERE world_id=(SELECT world_id FROM world_purge_guard);
CREATE TEMP TABLE purge_places AS SELECT id FROM places WHERE world_id=(SELECT world_id FROM world_purge_guard);
CREATE TEMP TABLE purge_turns AS SELECT turn_id AS id FROM observation_turn_origins WHERE world_id=(SELECT world_id FROM world_purge_guard);
CREATE TEMP TABLE purge_jobs AS SELECT id FROM memory_jobs WHERE agent_id IN (SELECT id FROM purge_agents);
CREATE TEMP TABLE purge_memory_attempts AS SELECT a.execution_id AS id
FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id WHERE s.job_id IN (SELECT id FROM purge_jobs);
CREATE TEMP TABLE purge_review AS SELECT id FROM resource_memory_recovery_reviews WHERE world_id=(SELECT world_id FROM world_purge_guard);
CREATE TEMP TABLE purge_targets AS
SELECT target FROM management_target_scopes WHERE world_id=(SELECT world_id FROM world_purge_guard)
UNION SELECT 'world:'||(SELECT world_id FROM world_purge_guard)
UNION SELECT 'place:'||id FROM purge_places
UNION SELECT 'agent:'||id FROM purge_agents
UNION SELECT 'membership:'||id FROM purge_agents;

DELETE FROM companion_history WHERE world_id=(SELECT world_id FROM world_purge_guard);

INSERT INTO retired_world_entities SELECT 'Place',id FROM purge_places;
INSERT INTO retired_world_entities SELECT 'Agent',id FROM purge_agents;
DELETE FROM current_activity_kinds WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM current_activities WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM agent_experiences WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM experienced_turns WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM publication_pending
WHERE sequence IN (SELECT sequence FROM publication_places WHERE place_id IN (SELECT id FROM purge_places))
   OR command_id IN (SELECT command_id FROM management_receipt_scopes
                     WHERE world_id=(SELECT world_id FROM world_purge_guard));
DELETE FROM memberships WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM resource_memory_recovery_executions WHERE review_id IN (SELECT id FROM purge_review);
DELETE FROM resource_memory_recovery_metadata WHERE review_id IN (SELECT id FROM purge_review);
DELETE FROM resource_memory_recovery_runs WHERE review_id IN (SELECT id FROM purge_review);
DELETE FROM resource_memory_recovery_approvals WHERE review_id IN (SELECT id FROM purge_review);
DELETE FROM resource_memory_recovery_reviews WHERE id IN (SELECT id FROM purge_review);
DELETE FROM resource_memory_wave_executions WHERE wave_id IN (SELECT id FROM resource_memory_waves WHERE world_id=(SELECT world_id FROM world_purge_guard));
DELETE FROM resource_memory_waves WHERE world_id=(SELECT world_id FROM world_purge_guard);
DELETE FROM memory_capacity_retries WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_capacity_legacy_jobs WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_h1_commits WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_h1_results WHERE source_id IN (SELECT id FROM memory_sources WHERE job_id IN (SELECT id FROM purge_jobs));
DELETE FROM memory_generation_receipts WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_recovery_receipts WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_candidates WHERE execution_id IN (SELECT id FROM purge_memory_attempts);
DELETE FROM memory_attempt_commands WHERE execution_id IN (SELECT id FROM purge_memory_attempts);
DELETE FROM memory_attempts WHERE execution_id IN (SELECT id FROM purge_memory_attempts);
DELETE FROM memory_measurements WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_frontiers WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_heads WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM memory_steps WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_sources WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_job_turns WHERE job_id IN (SELECT id FROM purge_jobs);
DELETE FROM memory_jobs WHERE id IN (SELECT id FROM purge_jobs);
DELETE FROM resource_stamina_retry_scope_approvals WHERE review_id IN (SELECT id FROM resource_stamina_retry_reviews WHERE agent_id IN (SELECT id FROM purge_agents));
DELETE FROM resource_stamina_retry_reviews WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM stamina_candidates WHERE execution_id IN (SELECT execution_id FROM stamina_attempts WHERE agent_id IN (SELECT id FROM purge_agents));
DELETE FROM stamina_completions WHERE execution_id IN (SELECT execution_id FROM stamina_attempts WHERE agent_id IN (SELECT id FROM purge_agents));
DELETE FROM stamina_attempts WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM care_completions WHERE command_id IN (SELECT command_id FROM care_queue WHERE world_id=(SELECT world_id FROM world_purge_guard));
DELETE FROM care_energy_receipts WHERE command_id IN (SELECT command_id FROM care_queue WHERE world_id=(SELECT world_id FROM world_purge_guard));
DELETE FROM care_targets WHERE command_id IN (SELECT command_id FROM care_queue WHERE world_id=(SELECT world_id FROM world_purge_guard));
DELETE FROM care_queue WHERE world_id=(SELECT world_id FROM world_purge_guard);
DELETE FROM speech_energy_debits WHERE turn_id IN (SELECT id FROM purge_turns);
DELETE FROM turn_recovery_receipts WHERE turn_id IN (SELECT id FROM purge_turns);
DELETE FROM resident_energy WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM resident_assessments WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM resident_memory_traits WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM resource_residents WHERE agent_id IN (SELECT id FROM purge_agents);
DELETE FROM resource_decision_corrections WHERE turn_id IN (SELECT id FROM purge_turns);
DELETE FROM resource_turn_retries WHERE original_execution_id IN (
    SELECT execution_id FROM generation2_turn_executions WHERE turn_id IN (SELECT id FROM purge_turns)
);
DELETE FROM observation_generation_retries WHERE root_execution_id IN (
    SELECT execution_id FROM generation2_turn_executions WHERE turn_id IN (SELECT id FROM purge_turns)
);
DELETE FROM generation2_turn_executions WHERE turn_id IN (SELECT id FROM purge_turns);
DELETE FROM turn_no_inference_witness WHERE world_id=(SELECT world_id FROM world_purge_guard);
DELETE FROM memory_turn_capacity WHERE turn_id IN (SELECT id FROM purge_turns);
DELETE FROM simulation_events WHERE turn_id IN (SELECT id FROM purge_turns);
DELETE FROM simulation_turns WHERE id IN (SELECT id FROM purge_turns);
DELETE FROM memory_h1_reset_required WHERE world_id=(SELECT world_id FROM world_purge_guard);
DELETE FROM world_vigor WHERE world_id=(SELECT world_id FROM world_purge_guard);
DELETE FROM agents WHERE id IN (SELECT id FROM purge_agents);
DELETE FROM places WHERE id IN (SELECT id FROM purge_places);

DELETE FROM pending_commands WHERE target IN (SELECT target FROM purge_targets);
DELETE FROM management_targets WHERE target IN (SELECT target FROM purge_targets);
DELETE FROM management_receipts WHERE id IN (SELECT command_id FROM management_receipt_scopes WHERE world_id=(SELECT world_id FROM world_purge_guard));
UPDATE checkpoint SET opened_once=0 WHERE singleton=1;
UPDATE worlds SET singleton=NULL,data=json_object('id',id,'revision',revision)
WHERE id=(SELECT world_id FROM world_purge_guard);
DELETE FROM world_purge_guard;

DROP TABLE purge_targets;
DROP TABLE purge_review;
DROP TABLE purge_memory_attempts;
DROP TABLE purge_jobs;
DROP TABLE purge_turns;
DROP TABLE purge_places;
DROP TABLE purge_agents;
