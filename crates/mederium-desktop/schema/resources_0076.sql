-- Reference-only ledger. Existing usage, settlement and admission never read this table.
CREATE TABLE period_usage_adjustments (
    sequence INTEGER PRIMARY KEY,
    operation_id TEXT NOT NULL UNIQUE,
    world_id TEXT NOT NULL REFERENCES worlds(id),
    account TEXT NOT NULL CHECK(account IN ('World','Companion')),
    period_id TEXT NOT NULL,
    previous_id TEXT UNIQUE REFERENCES period_usage_adjustments(operation_id),
    confirmed_ms INTEGER NOT NULL CHECK(confirmed_ms>=0),
    delta INTEGER CHECK(delta BETWEEN -1000000000000 AND 1000000000000 AND delta<>0),
    reason TEXT NOT NULL CHECK(length(CAST(reason AS BLOB))<=1024),
    settled INTEGER NOT NULL CHECK(settled>=0),
    preview_reference INTEGER NOT NULL CHECK(preview_reference>=0),
    covered_target INTEGER CHECK(covered_target IS NULL OR (covered_target>=0 AND delta IS NOT NULL)),
    basis TEXT NOT NULL CHECK(json_valid(basis) AND json_type(basis)='array'),
    confirmation TEXT NOT NULL,
    CHECK(delta IS NOT NULL OR previous_id IS NOT NULL)
) STRICT;
CREATE INDEX period_usage_adjustment_scope
    ON period_usage_adjustments(world_id,account,period_id,sequence DESC);
CREATE INDEX companion_period_execution_lookup ON companion_executions(world_id,period_id,id);
CREATE TRIGGER period_usage_adjustment_owner BEFORE INSERT ON period_usage_adjustments
WHEN EXISTS(SELECT 1 FROM retired_worlds WHERE id=NEW.world_id)
  OR (NEW.account='World' AND NOT EXISTS(
      SELECT 1 FROM world_token_periods WHERE id=NEW.period_id AND world_id=NEW.world_id))
  OR (NEW.account='Companion' AND NOT EXISTS(
      SELECT 1 FROM companion_periods WHERE id=NEW.period_id AND world_id=NEW.world_id))
  OR NEW.previous_id IS NOT (
      SELECT operation_id FROM period_usage_adjustments
      WHERE world_id=NEW.world_id AND account=NEW.account AND period_id=NEW.period_id
      ORDER BY sequence DESC LIMIT 1)
BEGIN SELECT RAISE(ABORT,'PeriodUsageAdjustmentOwnerRequired'); END;
CREATE TRIGGER period_usage_adjustment_no_update BEFORE UPDATE ON period_usage_adjustments
BEGIN SELECT RAISE(ABORT,'PeriodUsageAdjustmentImmutable'); END;
CREATE TRIGGER period_usage_adjustment_no_delete BEFORE DELETE ON period_usage_adjustments
BEGIN SELECT RAISE(ABORT,'PeriodUsageAdjustmentImmutable'); END;
