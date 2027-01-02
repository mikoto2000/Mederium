-- Connection checks and explicit response probes are not owned by a world.
-- A NULL world_id marks a world-independent connection-test record; existing
-- rows keep their world and all immutability triggers are preserved.
CREATE TABLE resource_executions_next (
 id TEXT PRIMARY KEY,
 cohort_id TEXT NOT NULL,
 world_id TEXT,
 period_id TEXT,
 scope TEXT NOT NULL CHECK(scope IN ('World','ConnectionTest')),
 agent_id TEXT,
 turn_id TEXT,
 purpose TEXT NOT NULL CHECK(purpose IN ('Decision','Utterance','Summary','Stamina','MemoryTraits','ConnectionTest')),
 configuration_revision INTEGER,
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 input_upper INTEGER CHECK(input_upper>=0),
 output_upper INTEGER CHECK(output_upper>0),
 reservation_total INTEGER CHECK(reservation_total>0 AND reservation_total=input_upper+output_upper),
 bound_evidence TEXT CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 created_ms INTEGER NOT NULL CHECK(created_ms>=0),
 CHECK(
   (scope='World' AND world_id IS NOT NULL AND input_upper IS NULL AND output_upper IS NULL AND reservation_total IS NULL AND bound_evidence IS NULL)
   OR
   (scope='ConnectionTest' AND json_extract(identity,'$.promptVersion') IS 'connection-test-compatible-v1'
    AND input_upper IS NULL AND bound_evidence IS NULL AND output_upper IS NOT NULL
    AND reservation_total IS NOT NULL AND reservation_total>=output_upper)
   OR
   (input_upper IS NOT NULL AND output_upper IS NOT NULL AND reservation_total IS NOT NULL AND bound_evidence IS NOT NULL)
 ),
 UNIQUE(id,world_id,period_id),
 FOREIGN KEY(period_id,world_id) REFERENCES world_token_periods(id,world_id),
 CHECK((scope='World' AND period_id IS NOT NULL AND configuration_revision>0 AND purpose!='ConnectionTest') OR (scope='ConnectionTest' AND period_id IS NULL AND configuration_revision IS NULL AND purpose='ConnectionTest'))
) STRICT;

INSERT INTO resource_executions_next (
 id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,
 identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms
)
SELECT id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,
 identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms
FROM resource_executions;
DROP TABLE resource_executions;
-- Dependent tables still refer to the stable name during the rebuild.
PRAGMA legacy_alter_table=ON;
ALTER TABLE resource_executions_next RENAME TO resource_executions;
PRAGMA legacy_alter_table=OFF;
CREATE TRIGGER resource_execution_immutable_update BEFORE UPDATE ON resource_executions
BEGIN SELECT RAISE(ABORT,'ResourceExecutionImmutable'); END;
CREATE TRIGGER resource_execution_immutable_delete BEFORE DELETE ON resource_executions
BEGIN SELECT RAISE(ABORT,'ResourceExecutionImmutable'); END;
CREATE INDEX resource_usage_world_time ON resource_executions(world_id,created_ms,id);
CREATE INDEX resource_executions_world_period
ON resource_executions(world_id,period_id,id) WHERE scope='World';

CREATE TABLE resource_probe_reviews_next (
 id TEXT PRIMARY KEY,
 execution_id TEXT NOT NULL UNIQUE,
 world_id TEXT,
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono),
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 input_upper INTEGER CHECK(input_upper>=0),
 output_upper INTEGER NOT NULL CHECK(output_upper>0),
 reservation_total INTEGER NOT NULL CHECK(reservation_total=input_upper+output_upper),
 bound_evidence TEXT CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 retained_holds INTEGER NOT NULL CHECK(retained_holds>=0),
 CHECK((input_upper IS NOT NULL AND bound_evidence IS NOT NULL)
    OR (json_extract(identity,'$.promptVersion') IS 'connection-test-compatible-v1'
        AND input_upper IS NULL AND bound_evidence IS NULL AND reservation_total>=output_upper)),
 UNIQUE(id,execution_id)
) STRICT;
INSERT INTO resource_probe_reviews_next SELECT * FROM resource_probe_reviews;
DROP TABLE resource_probe_reviews;
PRAGMA legacy_alter_table=ON;
ALTER TABLE resource_probe_reviews_next RENAME TO resource_probe_reviews;
PRAGMA legacy_alter_table=OFF;
CREATE TRIGGER resource_probe_review_no_update BEFORE UPDATE ON resource_probe_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;
CREATE TRIGGER resource_probe_review_no_delete BEFORE DELETE ON resource_probe_reviews
BEGIN SELECT RAISE(ABORT,'ResourceReviewImmutable'); END;

CREATE TABLE resource_probe_scope_reviews_next (
 id TEXT PRIMARY KEY,
 generation_id TEXT NOT NULL UNIQUE,
 world_id TEXT,
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 max_tokens INTEGER NOT NULL CHECK(max_tokens>0),
 session_id TEXT NOT NULL,
 created_mono INTEGER NOT NULL CHECK(created_mono>=0),
 expires_mono INTEGER NOT NULL CHECK(expires_mono>created_mono)
) STRICT;
INSERT INTO resource_probe_scope_reviews_next SELECT * FROM resource_probe_scope_reviews;
DROP TABLE resource_probe_scope_reviews;
PRAGMA legacy_alter_table=ON;
ALTER TABLE resource_probe_scope_reviews_next RENAME TO resource_probe_scope_reviews;
PRAGMA legacy_alter_table=OFF;
CREATE TRIGGER resource_probe_scope_reviews_immutable_update BEFORE UPDATE ON resource_probe_scope_reviews
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;
CREATE TRIGGER resource_probe_scope_reviews_immutable_delete BEFORE DELETE ON resource_probe_scope_reviews
BEGIN SELECT RAISE(ABORT,'ProbeScopeImmutable'); END;

CREATE TABLE resource_metadata_context_next (
 count_id TEXT PRIMARY KEY REFERENCES resource_metadata_counts(id),
 world_id TEXT,
 period_id TEXT,
 scope TEXT NOT NULL CHECK(scope IN ('World','ConnectionTest')),
 CHECK(scope!='World' OR (world_id IS NOT NULL AND period_id IS NOT NULL)),
 CHECK(scope!='ConnectionTest' OR period_id IS NULL),
 FOREIGN KEY(period_id,world_id) REFERENCES world_token_periods(id,world_id)
) STRICT;
INSERT INTO resource_metadata_context_next SELECT * FROM resource_metadata_context;
DROP TABLE resource_metadata_context;
PRAGMA legacy_alter_table=ON;
ALTER TABLE resource_metadata_context_next RENAME TO resource_metadata_context;
PRAGMA legacy_alter_table=OFF;
CREATE TRIGGER resource_metadata_context_no_update BEFORE UPDATE ON resource_metadata_context
BEGIN SELECT RAISE(ABORT,'MetadataContextImmutable'); END;
CREATE TRIGGER resource_metadata_context_no_delete BEFORE DELETE ON resource_metadata_context
BEGIN SELECT RAISE(ABORT,'MetadataContextImmutable'); END;
