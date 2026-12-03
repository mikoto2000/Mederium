-- Replace the execution table atomically while retaining every original row and key.
CREATE TABLE resource_executions_next (
 id TEXT PRIMARY KEY,
 cohort_id TEXT NOT NULL,
 world_id TEXT NOT NULL,
 period_id TEXT,
 scope TEXT NOT NULL CHECK(scope IN ('World','ConnectionTest')),
 agent_id TEXT,
 turn_id TEXT,
 purpose TEXT NOT NULL CHECK(purpose IN ('Decision','Utterance','Summary','Stamina','ConnectionTest')),
 configuration_revision INTEGER,
 identity TEXT NOT NULL CHECK(json_valid(identity)),
 input_upper INTEGER CHECK(input_upper>=0),
 output_upper INTEGER CHECK(output_upper>0),
 reservation_total INTEGER CHECK(reservation_total>0 AND reservation_total=input_upper+output_upper),
 bound_evidence TEXT CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 created_ms INTEGER NOT NULL CHECK(created_ms>=0),
 CHECK(
   (scope='World' AND input_upper IS NULL AND output_upper IS NULL AND reservation_total IS NULL AND bound_evidence IS NULL)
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

ALTER TABLE resource_energy_credits ADD COLUMN unapplied_debit INTEGER NOT NULL DEFAULT 0 CHECK(unapplied_debit>=0);
ALTER TABLE turn_no_inference_witness RENAME COLUMN minimum_reservation TO minimum_energy;
