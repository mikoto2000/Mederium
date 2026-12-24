-- Display metadata for each World account receipt and signed correction.
-- The immutable delta is copied from the same settlement transaction.
CREATE TABLE resource_world_settlement_times (
 period_id TEXT NOT NULL REFERENCES world_token_periods(id),
 period_revision INTEGER NOT NULL CHECK(period_revision>1),
 execution_id TEXT NOT NULL REFERENCES resource_executions(id),
 usage_revision INTEGER NOT NULL CHECK(usage_revision>0),
 settled_ms INTEGER CHECK(settled_ms>=0),
 delta INTEGER NOT NULL,
 PRIMARY KEY(period_id,period_revision),
 UNIQUE(execution_id,usage_revision)
) STRICT, WITHOUT ROWID;
CREATE TRIGGER resource_world_settlement_time_no_update BEFORE UPDATE ON resource_world_settlement_times
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_world_settlement_time_no_delete BEFORE DELETE ON resource_world_settlement_times
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;

CREATE INDEX resource_executions_world_period
ON resource_executions(world_id,period_id,id) WHERE scope='World';
