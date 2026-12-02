ALTER TABLE world_token_settings ADD COLUMN alert_revision INTEGER NOT NULL DEFAULT 1 CHECK(alert_revision>0);
CREATE TABLE budget_alert_receipts (
 world_id TEXT NOT NULL,
 period_id TEXT NOT NULL,
 alert_revision INTEGER NOT NULL CHECK(alert_revision>0),
 threshold INTEGER NOT NULL CHECK(threshold BETWEEN 0 AND 100),
 capacity INTEGER NOT NULL CHECK(capacity>0),
 available TEXT NOT NULL CHECK(length(available) BETWEEN 1 AND 41),
 dismissed INTEGER NOT NULL DEFAULT 0 CHECK(dismissed IN (0,1)),
 PRIMARY KEY(world_id,period_id,alert_revision),
 FOREIGN KEY(period_id,world_id) REFERENCES world_token_periods(id,world_id)
) STRICT;
CREATE TRIGGER budget_alert_receipt_immutable_update BEFORE UPDATE OF world_id,period_id,alert_revision,threshold,capacity,available ON budget_alert_receipts
BEGIN SELECT RAISE(ABORT,'BudgetAlertImmutable'); END;
CREATE TRIGGER budget_alert_receipt_immutable_delete BEFORE DELETE ON budget_alert_receipts
BEGIN SELECT RAISE(ABORT,'BudgetAlertImmutable'); END;
CREATE TRIGGER budget_alert_dismiss_once BEFORE UPDATE OF dismissed ON budget_alert_receipts WHEN NEW.dismissed < OLD.dismissed
BEGIN SELECT RAISE(ABORT,'BudgetAlertDismissOnce'); END;
