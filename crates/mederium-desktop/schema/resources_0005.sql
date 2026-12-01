CREATE TABLE resource_executions (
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
 input_upper INTEGER NOT NULL CHECK(input_upper>=0),
 output_upper INTEGER NOT NULL CHECK(output_upper>0),
 reservation_total INTEGER NOT NULL CHECK(reservation_total>0 AND reservation_total=input_upper+output_upper),
 bound_evidence TEXT NOT NULL CHECK(bound_evidence IN ('VerifiedEnvelope','ExactTokenizer','VerifiedRemoteCount')),
 created_ms INTEGER NOT NULL CHECK(created_ms>=0),
 UNIQUE(id,world_id,period_id),
 FOREIGN KEY(period_id,world_id) REFERENCES world_token_periods(id,world_id),
 CHECK((scope='World' AND period_id IS NOT NULL AND configuration_revision>0 AND purpose!='ConnectionTest') OR (scope='ConnectionTest' AND period_id IS NULL AND configuration_revision IS NULL AND purpose='ConnectionTest'))
) STRICT;
CREATE TRIGGER resource_execution_immutable_update BEFORE UPDATE ON resource_executions
BEGIN SELECT RAISE(ABORT,'ResourceExecutionImmutable'); END;
CREATE TRIGGER resource_execution_immutable_delete BEFORE DELETE ON resource_executions
BEGIN SELECT RAISE(ABORT,'ResourceExecutionImmutable'); END;
CREATE TABLE resource_world_holds (
 execution_id TEXT PRIMARY KEY,
 world_id TEXT NOT NULL,
 period_id TEXT NOT NULL,
 held INTEGER NOT NULL CHECK(held>=0),
 accounted INTEGER NOT NULL CHECK(accounted>=0),
 revision INTEGER NOT NULL CHECK(revision>0),
 FOREIGN KEY(execution_id,world_id,period_id) REFERENCES resource_executions(id,world_id,period_id)
) STRICT;
CREATE TRIGGER resource_world_hold_no_delete BEFORE DELETE ON resource_world_holds
BEGIN SELECT RAISE(ABORT,'ResourceHoldHistoryRequired'); END;
CREATE TABLE resource_send_intents (
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 recorded_ms INTEGER NOT NULL CHECK(recorded_ms>=0)
) STRICT;
CREATE TRIGGER resource_intent_immutable_update BEFORE UPDATE ON resource_send_intents
BEGIN SELECT RAISE(ABORT,'ResourceIntentImmutable'); END;
CREATE TRIGGER resource_intent_immutable_delete BEFORE DELETE ON resource_send_intents
BEGIN SELECT RAISE(ABORT,'ResourceIntentImmutable'); END;
CREATE TABLE resource_dispatch_claims (
 execution_id TEXT PRIMARY KEY REFERENCES resource_send_intents(execution_id),
 claimed_ms INTEGER NOT NULL CHECK(claimed_ms>=0)
) STRICT;
CREATE TRIGGER resource_claim_immutable_update BEFORE UPDATE ON resource_dispatch_claims
BEGIN SELECT RAISE(ABORT,'ResourceClaimImmutable'); END;
CREATE TRIGGER resource_claim_immutable_delete BEFORE DELETE ON resource_dispatch_claims
BEGIN SELECT RAISE(ABORT,'ResourceClaimImmutable'); END;
