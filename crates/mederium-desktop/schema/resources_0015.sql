-- Generation 2 product logical schema 1. Fresh tables only; no old store is opened.
CREATE TABLE product_generation (
 singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 generation INTEGER NOT NULL CHECK(generation=2),
 logical_version INTEGER NOT NULL CHECK(logical_version=1)
) STRICT;
INSERT INTO product_generation VALUES(1,2,1);
CREATE TABLE checkpoint (
 singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 lifecycle TEXT NOT NULL CHECK(lifecycle IN ('Stopped','Running','Pausing','Paused','Stopping','Dormant','Error')),
 run_intent INTEGER NOT NULL CHECK(run_intent IN (0,1)),
 opened_once INTEGER NOT NULL CHECK(opened_once IN (0,1))
) STRICT;
INSERT INTO checkpoint VALUES(1,'Paused',0,0);

CREATE TABLE connections (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision)
) STRICT;
CREATE TABLE model_profiles (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), connection_id TEXT NOT NULL REFERENCES connections(id),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.connectionId')=connection_id)
) STRICT;
CREATE TABLE worlds (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), singleton INTEGER NOT NULL UNIQUE CHECK(singleton=1),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision)
) STRICT;
CREATE TABLE places (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), world_id TEXT NOT NULL UNIQUE REFERENCES worlds(id),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.worldId')=world_id)
) STRICT;
CREATE TABLE agents (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), world_id TEXT NOT NULL REFERENCES worlds(id),
    model_profile_id TEXT REFERENCES model_profiles(id), data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.worldId')=world_id)
) STRICT;

CREATE TABLE memberships (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    present INTEGER NOT NULL CHECK(present IN (0,1)),
    revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;
CREATE TABLE management_receipts (
    id TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL
) STRICT;
CREATE TABLE publication_pending (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    command_id TEXT NOT NULL UNIQUE REFERENCES management_receipts(id),
    kind TEXT NOT NULL CHECK(kind IN ('ThemeIntroduced','AgentJoined','AgentLeft')),
    text TEXT NOT NULL,
    subject_agent_id TEXT REFERENCES agents(id)
) STRICT;
CREATE TABLE simulation_turns (
    id TEXT PRIMARY KEY,
    number INTEGER NOT NULL UNIQUE CHECK(number>0),
    snapshot TEXT NOT NULL,
    participant_ids TEXT NOT NULL,
    outcome TEXT CHECK(outcome IN ('spoken','silent','failed','interrupted')),
    terminal_result TEXT
) STRICT;
CREATE UNIQUE INDEX simulation_single_active ON simulation_turns((1)) WHERE outcome IS NULL;
CREATE TABLE simulation_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    subject_agent_id TEXT REFERENCES agents(id),
    visibility TEXT NOT NULL CHECK(visibility IN ('Place','Self','Management')),
    kind TEXT NOT NULL,
    payload TEXT NOT NULL
) STRICT;
CREATE UNIQUE INDEX simulation_one_utterance ON simulation_events(turn_id) WHERE kind='UtterancePublished';
CREATE TABLE experienced_turns (
    agent_id TEXT NOT NULL REFERENCES agents(id),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    PRIMARY KEY(agent_id,turn_id)
) STRICT;
CREATE TABLE agent_experiences (
    agent_id TEXT NOT NULL REFERENCES agents(id),
    event_id TEXT NOT NULL REFERENCES simulation_events(id),
    PRIMARY KEY(agent_id,event_id)
) STRICT;

CREATE TABLE management_targets (
    target TEXT PRIMARY KEY,
    accepted_revision INTEGER NOT NULL CHECK(accepted_revision>=0),
    applied_revision INTEGER NOT NULL CHECK(applied_revision>=0 AND applied_revision<=accepted_revision),
    applied_payload TEXT NOT NULL,
    preview TEXT NOT NULL
) STRICT;
CREATE TABLE pending_commands (
    accept_sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    fingerprint TEXT NOT NULL,
    target TEXT NOT NULL REFERENCES management_targets(target),
    before_revision INTEGER NOT NULL CHECK(before_revision>=0),
    after_revision INTEGER NOT NULL CHECK(after_revision>before_revision),
    payload TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('Accepted','Applied','Rejected','DependencyFailed')),
    safe_code TEXT,
    UNIQUE(target,after_revision)
) STRICT;

CREATE TABLE control_receipts (
    id TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    result TEXT NOT NULL
) STRICT;

CREATE TABLE credential_states (
    connection_id TEXT PRIMARY KEY REFERENCES connections(id),
    config_revision INTEGER NOT NULL CHECK(config_revision>0),
    revision INTEGER NOT NULL CHECK(revision>0),
    generation INTEGER CHECK(generation>0),
    state TEXT NOT NULL CHECK(state IN ('Stored','Empty','Indeterminate')),
    CHECK(state!='Stored' OR generation IS NOT NULL),
    CHECK(state!='Empty' OR generation IS NULL)
) STRICT;
CREATE TABLE credential_operations (
    command_id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES connections(id),
    config_revision INTEGER NOT NULL CHECK(config_revision>0),
    expected_revision INTEGER NOT NULL CHECK(expected_revision>=0),
    result_revision INTEGER NOT NULL CHECK(result_revision>expected_revision),
    kind TEXT NOT NULL CHECK(kind IN ('Set','Delete')),
    generation INTEGER CHECK(generation>0),
    state TEXT NOT NULL CHECK(state IN ('Prepared','Applied','Failed','CleanupPending')),
    CHECK((kind='Set' AND generation IS NOT NULL) OR (kind='Delete' AND generation IS NULL))
) STRICT;
CREATE UNIQUE INDEX credential_generation_once ON credential_operations(connection_id,generation) WHERE kind='Set';
CREATE TRIGGER credential_operation_identity_immutable BEFORE UPDATE OF command_id,connection_id,config_revision,expected_revision,result_revision,kind,generation ON credential_operations BEGIN
    SELECT RAISE(ABORT,'CredentialOperationImmutable');
END;

CREATE TABLE connection_route_approvals (
    connection_id TEXT NOT NULL REFERENCES connections(id),
    revision INTEGER NOT NULL CHECK(revision > 0),
    config_revision INTEGER NOT NULL CHECK(config_revision > 0),
    route_json TEXT NOT NULL CHECK(json_valid(route_json)),
    plaintext TEXT NOT NULL CHECK(plaintext IN ('Denied','BodyOnly','DedicatedKeyAndBody')),
    PRIMARY KEY(connection_id, revision)
) STRICT;
CREATE TABLE route_approval_receipts (
    command_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL,
    connection_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    plaintext TEXT NOT NULL CHECK(plaintext IN ('Denied','BodyOnly','DedicatedKeyAndBody')),
    FOREIGN KEY(connection_id, revision) REFERENCES connection_route_approvals(connection_id, revision)
) STRICT;

CREATE TABLE model_contract_versions (
    profile_id TEXT NOT NULL REFERENCES model_profiles(id),
    revision INTEGER NOT NULL CHECK(revision > 0),
    profile_revision INTEGER NOT NULL CHECK(profile_revision > 0),
    connection_revision INTEGER NOT NULL CHECK(connection_revision > 0),
    spec_json TEXT NOT NULL CHECK(json_valid(spec_json)),
    PRIMARY KEY(profile_id, revision)
) STRICT;
CREATE TABLE model_contract_receipts (
    command_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    input_json TEXT NOT NULL CHECK(json_valid(input_json)),
    FOREIGN KEY(profile_id, revision) REFERENCES model_contract_versions(profile_id, revision)
) STRICT;

CREATE TABLE inference_mode (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    mode TEXT NOT NULL CHECK(mode IN ('Mock','Native')),
    revision INTEGER NOT NULL CHECK(revision>=0)
) STRICT;
INSERT INTO inference_mode VALUES(1,'Mock',0);
CREATE TABLE inference_mode_commands (
    command_id TEXT PRIMARY KEY,
    expected_revision INTEGER NOT NULL,
    mode TEXT NOT NULL CHECK(mode IN ('Mock','Native'))
) STRICT;

CREATE TABLE memory_heads (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
    summary_source_id TEXT REFERENCES memory_sources(id),
    compacted_through INTEGER NOT NULL DEFAULT 0 CHECK(compacted_through>=0)
) STRICT;
CREATE TABLE memory_jobs (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents(id),
    expected_head_revision INTEGER NOT NULL CHECK(expected_head_revision>=0),
    generation INTEGER NOT NULL DEFAULT 1 CHECK(generation>0),
    source_turn_count INTEGER NOT NULL CHECK(source_turn_count>=0),
    compacted_through INTEGER NOT NULL CHECK(compacted_through>=0),
    context_json TEXT NOT NULL,
    snapshot_hash TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Preparing' CHECK(status IN ('Preparing','Running','BudgetWaiting','ResultMissing','NoProgress','LimitReached','ConfigurationBlocked','Ready','Committed','Superseded')),
    started_steps INTEGER NOT NULL DEFAULT 0 CHECK(started_steps BETWEEN 0 AND 128),
    failure TEXT
) STRICT;
CREATE UNIQUE INDEX memory_one_active_job ON memory_jobs(agent_id) WHERE status NOT IN ('Committed','Superseded');
CREATE TABLE memory_job_turns (
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id),
    turn_number INTEGER NOT NULL CHECK(turn_number>0),
    PRIMARY KEY(job_id,turn_id),
    UNIQUE(job_id,turn_number)
) STRICT;
CREATE TABLE memory_sources (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    kind TEXT NOT NULL CHECK(kind IN ('PreviousSummary','Experience','Staging')),
    event_id TEXT REFERENCES simulation_events(id),
    turn_number INTEGER NOT NULL CHECK(turn_number>=0),
    text TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    producer_step_id TEXT,
    UNIQUE(job_id,ordinal)
) STRICT;

CREATE TABLE memory_steps (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    generation INTEGER NOT NULL DEFAULT 0 CHECK(generation>=0),
    depth INTEGER NOT NULL CHECK(depth BETWEEN 1 AND 16),
    ranges_json TEXT NOT NULL CHECK(json_valid(ranges_json)),
    input_hash TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Planned' CHECK(status IN ('Planned','Prepared','Accepted','ResultMissing','NoProgress','LimitReached','ConfigurationBlocked','BudgetWaiting')),
    selected_execution_id TEXT,
    output_source_id TEXT REFERENCES memory_sources(id),
    input_tokens INTEGER CHECK(input_tokens>=0),
    output_tokens INTEGER CHECK(output_tokens>=0),
    UNIQUE(job_id,ordinal)
) STRICT;
CREATE TABLE memory_attempts (
    execution_id TEXT PRIMARY KEY,
    step_id TEXT NOT NULL REFERENCES memory_steps(id),
    generation INTEGER NOT NULL CHECK(generation>0),
    replaces_execution_id TEXT REFERENCES memory_attempts(execution_id),
    state TEXT NOT NULL CHECK(state IN ('Prepared','Accepted','ResultMissing','Rejected')),
    failure TEXT,
    UNIQUE(step_id,generation)
) STRICT;
CREATE TABLE memory_attempt_commands (
    command_id TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL,
    execution_id TEXT NOT NULL REFERENCES memory_attempts(execution_id)
) STRICT;
CREATE UNIQUE INDEX memory_one_accepted_attempt ON memory_attempts(step_id) WHERE state='Accepted';

CREATE TABLE memory_candidates (
    execution_id TEXT PRIMARY KEY REFERENCES memory_attempts(execution_id),
    text TEXT NOT NULL CHECK(length(CAST(text AS BLOB)) BETWEEN 1 AND 1048576),
    content_hash TEXT NOT NULL
) STRICT;
CREATE TRIGGER memory_candidate_immutable BEFORE UPDATE ON memory_candidates
BEGIN SELECT RAISE(ABORT, 'immutable memory candidate'); END;

CREATE TABLE memory_frontiers (
    job_id TEXT PRIMARY KEY REFERENCES memory_jobs(id),
    revision INTEGER NOT NULL CHECK(revision>=0),
    nodes_json TEXT NOT NULL CHECK(json_valid(nodes_json))
) STRICT;
ALTER TABLE memory_steps ADD COLUMN frontier_revision INTEGER CHECK(frontier_revision>=0);
ALTER TABLE memory_steps ADD COLUMN frontier_start INTEGER CHECK(frontier_start>=0);
ALTER TABLE memory_steps ADD COLUMN frontier_count INTEGER CHECK(frontier_count>0);
ALTER TABLE memory_steps ADD COLUMN output_limit INTEGER NOT NULL DEFAULT 0 CHECK(output_limit>=0);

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

ALTER TABLE memory_steps ADD COLUMN job_generation INTEGER NOT NULL DEFAULT 1 CHECK(job_generation>0);
ALTER TABLE memory_attempts ADD COLUMN job_generation INTEGER NOT NULL DEFAULT 1 CHECK(job_generation>0);
CREATE TABLE memory_generation_receipts (
    command_id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    old_generation INTEGER NOT NULL CHECK(old_generation>0),
    new_generation INTEGER NOT NULL CHECK(new_generation>old_generation),
    old_started_steps INTEGER NOT NULL,
    old_measurements INTEGER NOT NULL,
    max_steps INTEGER NOT NULL CHECK(max_steps BETWEEN 1 AND 128),
    max_money_per_step INTEGER CHECK(max_money_per_step>=0),
    postprocess_step_id TEXT REFERENCES memory_steps(id),
    old_frontier_json TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    UNIQUE(job_id,new_generation)
) STRICT;
CREATE TABLE memory_recovery_receipts (
    command_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL,
    job_id TEXT NOT NULL REFERENCES memory_jobs(id),
    action TEXT NOT NULL CHECK(action IN ('Continue','Reevaluate')),
    generation INTEGER NOT NULL CHECK(generation>0)
) STRICT;
CREATE TRIGGER memory_generation_receipt_immutable BEFORE UPDATE ON memory_generation_receipts BEGIN
    SELECT RAISE(ABORT,'immutable memory generation receipt');
END;
CREATE TRIGGER memory_recovery_receipt_immutable BEFORE UPDATE ON memory_recovery_receipts BEGIN
    SELECT RAISE(ABORT,'immutable memory recovery receipt');
END;

CREATE TABLE current_activities (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    text TEXT NOT NULL CHECK(length(text) BETWEEN 1 AND 64 AND length(CAST(text AS BLOB))<=256),
    turn_id TEXT NOT NULL REFERENCES simulation_turns(id)
) STRICT;
CREATE UNIQUE INDEX simulation_one_activity_change ON simulation_events(turn_id,subject_agent_id) WHERE kind='ActivityChanged';

ALTER TABLE model_contract_versions ADD COLUMN facts_json TEXT;
-- Reconstruct only where the archived revisions match the current records.
-- Stale legacy records remain unconfirmed; never infer their previous facts.
UPDATE model_contract_versions AS v SET facts_json=(
    SELECT json_object('url',json_extract(c.data,'$.url'),'authMode',json_extract(c.data,'$.authMode'),
        'modelId',json_extract(p.data,'$.modelId'),'billingClass',json_extract(p.data,'$.billingClass'),
        'contextLimit',json_extract(p.data,'$.contextLimit'),'maxOutput',json_extract(p.data,'$.maxOutput'))
    FROM model_profiles p JOIN connections c ON c.id=p.connection_id
    WHERE p.id=v.profile_id AND p.revision=v.profile_revision AND c.revision=v.connection_revision
);

-- Only the registered body is immutable. Names, icons and model bindings remain editable.
CREATE TRIGGER immutable_world_markdown_update BEFORE UPDATE OF data ON worlds
WHEN json_extract(OLD.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown')
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TRIGGER immutable_agent_markdown_update BEFORE UPDATE OF data ON agents
WHEN json_extract(OLD.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown')
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TRIGGER immutable_world_markdown_insert BEFORE INSERT ON worlds
WHEN EXISTS(SELECT 1 FROM worlds w WHERE w.id=NEW.id AND json_extract(w.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown'))
  OR EXISTS(SELECT 1 FROM management_targets t WHERE t.target='world:'||NEW.id
    AND json_extract(t.preview,'$.value.markdown') IS NOT json_extract(NEW.data,'$.markdown')
    AND EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=t.target AND p.status='Accepted'))
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TRIGGER immutable_agent_markdown_insert BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM agents a WHERE a.id=NEW.id AND json_extract(a.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown'))
  OR EXISTS(SELECT 1 FROM management_targets t WHERE t.target='agent:'||NEW.id
    AND json_extract(t.preview,'$.value.markdown') IS NOT json_extract(NEW.data,'$.markdown')
    AND EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=t.target AND p.status='Accepted'))
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TABLE current_activity_kinds (
 agent_id TEXT PRIMARY KEY REFERENCES current_activities(agent_id),
 kind TEXT NOT NULL CHECK(kind IN ('NORMAL','REST','MAINTENANCE')),
 turn_id TEXT NOT NULL REFERENCES simulation_turns(id)
) STRICT;
CREATE TRIGGER generation2_terminal_turn_immutable BEFORE UPDATE ON simulation_turns
WHEN OLD.outcome IS NOT NULL
BEGIN SELECT RAISE(ABORT,'TerminalTurnImmutable'); END;
