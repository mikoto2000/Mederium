-- Model discovery is optional metadata, separate from all LLM token accounts.
CREATE TABLE resource_model_list_claims (
 id TEXT PRIMARY KEY,
 connection_id TEXT NOT NULL REFERENCES connections(id),
 connection_revision INTEGER NOT NULL CHECK(connection_revision>0),
 connection_name TEXT NOT NULL,
 created_ms INTEGER NOT NULL CHECK(created_ms>=0),
 world_id TEXT REFERENCES worlds(id),
 period_id TEXT REFERENCES world_token_periods(id),
 CHECK(period_id IS NULL OR world_id IS NOT NULL)
) STRICT;
CREATE TABLE resource_model_list_outcomes (
 request_id TEXT PRIMARY KEY REFERENCES resource_model_list_claims(id),
 status TEXT NOT NULL CHECK(status IN ('Completed','Failed','Unknown','Unsent')),
 http_status INTEGER CHECK(http_status BETWEEN 100 AND 599),
 model_count INTEGER CHECK(model_count BETWEEN 0 AND 4096),
 CHECK((status='Completed' AND model_count IS NOT NULL AND http_status BETWEEN 200 AND 299) OR (status!='Completed' AND model_count IS NULL)),
 CHECK(status NOT IN ('Unknown','Unsent') OR http_status IS NULL)
) STRICT;
CREATE INDEX resource_model_list_period ON resource_model_list_claims(world_id,period_id,connection_id,created_ms);
CREATE TRIGGER resource_model_list_claims_no_update BEFORE UPDATE ON resource_model_list_claims BEGIN SELECT RAISE(ABORT,'MetadataClaimImmutable'); END;
CREATE TRIGGER resource_model_list_claims_no_delete BEFORE DELETE ON resource_model_list_claims BEGIN SELECT RAISE(ABORT,'MetadataClaimImmutable'); END;
CREATE TRIGGER resource_model_list_outcomes_no_update BEFORE UPDATE ON resource_model_list_outcomes BEGIN SELECT RAISE(ABORT,'MetadataOutcomeImmutable'); END;
CREATE TRIGGER resource_model_list_outcomes_no_delete BEFORE DELETE ON resource_model_list_outcomes BEGIN SELECT RAISE(ABORT,'MetadataOutcomeImmutable'); END;
