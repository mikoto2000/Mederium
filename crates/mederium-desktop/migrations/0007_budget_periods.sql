-- Existing account rows remain the active-period compatibility projection.
-- These triggers copy projections and journal deltas; they do not decide any
-- grant, reservation, settlement or calendar rule.
CREATE TABLE budget_periods (
    account_id TEXT NOT NULL REFERENCES budget_accounts(id),
    sequence INTEGER NOT NULL CHECK(sequence>0),
    starts_ms INTEGER,
    ends_ms INTEGER,
    base_capacity INTEGER NOT NULL CHECK(base_capacity>=0),
    grant_total INTEGER NOT NULL CHECK(grant_total>=0),
    consumed INTEGER NOT NULL CHECK(consumed>=0),
    held INTEGER NOT NULL CHECK(held>=0),
    revision INTEGER NOT NULL CHECK(revision>0),
    PRIMARY KEY(account_id,sequence),
    UNIQUE(account_id,starts_ms,ends_ms),
    CHECK((starts_ms IS NULL AND ends_ms IS NULL) OR
          (starts_ms IS NOT NULL AND ends_ms IS NOT NULL AND starts_ms<ends_ms))
) STRICT;
CREATE TABLE budget_account_periods (
    account_id TEXT PRIMARY KEY REFERENCES budget_accounts(id),
    current_sequence INTEGER NOT NULL CHECK(current_sequence>0),
    FOREIGN KEY(account_id,current_sequence) REFERENCES budget_periods(account_id,sequence)
) STRICT;
CREATE TABLE reservation_periods (
    execution_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    origin_sequence INTEGER NOT NULL,
    origin_coverage INTEGER NOT NULL DEFAULT 0 CHECK(origin_coverage>=0),
    PRIMARY KEY(execution_id,account_id),
    FOREIGN KEY(execution_id,account_id) REFERENCES reservations(execution_id,account_id),
    FOREIGN KEY(account_id,origin_sequence) REFERENCES budget_periods(account_id,sequence)
) STRICT;
CREATE TABLE budget_period_entries (
    sequence INTEGER PRIMARY KEY,
    account_id TEXT NOT NULL,
    period_sequence INTEGER NOT NULL,
    capacity_delta INTEGER NOT NULL,
    grant_delta INTEGER NOT NULL,
    consumed_delta INTEGER NOT NULL,
    held_delta INTEGER NOT NULL,
    revision INTEGER NOT NULL CHECK(revision>0),
    FOREIGN KEY(account_id,period_sequence) REFERENCES budget_periods(account_id,sequence)
) STRICT;
CREATE TABLE budget_period_commands (
    command_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    expected_revision INTEGER NOT NULL CHECK(expected_revision>0),
    period_sequence INTEGER NOT NULL,
    starts_ms INTEGER NOT NULL,
    ends_ms INTEGER NOT NULL CHECK(starts_ms<ends_ms),
    FOREIGN KEY(account_id,period_sequence) REFERENCES budget_periods(account_id,sequence)
) STRICT;
CREATE TRIGGER budget_period_initial_entry AFTER INSERT ON budget_periods BEGIN
    INSERT INTO budget_period_entries(account_id,period_sequence,capacity_delta,grant_delta,consumed_delta,held_delta,revision)
    VALUES(NEW.account_id,NEW.sequence,NEW.base_capacity,NEW.grant_total,NEW.consumed,NEW.held,NEW.revision);
END;
CREATE TRIGGER budget_period_delta_entry AFTER UPDATE ON budget_periods
WHEN NEW.base_capacity!=OLD.base_capacity OR NEW.grant_total!=OLD.grant_total
     OR NEW.consumed!=OLD.consumed OR NEW.held!=OLD.held BEGIN
    INSERT INTO budget_period_entries(account_id,period_sequence,capacity_delta,grant_delta,consumed_delta,held_delta,revision)
    VALUES(NEW.account_id,NEW.sequence,NEW.base_capacity-OLD.base_capacity,NEW.grant_total-OLD.grant_total,
           NEW.consumed-OLD.consumed,NEW.held-OLD.held,NEW.revision);
END;
INSERT INTO budget_periods
SELECT id,1,NULL,NULL,base_capacity,grant_total,consumed,held,revision FROM budget_accounts;
INSERT INTO budget_account_periods SELECT id,1 FROM budget_accounts;
INSERT INTO reservation_periods(execution_id,account_id,origin_sequence)
SELECT execution_id,account_id,1 FROM reservations;
CREATE TRIGGER budget_account_initial_period AFTER INSERT ON budget_accounts BEGIN
    INSERT INTO budget_periods VALUES(NEW.id,1,NULL,NULL,NEW.base_capacity,NEW.grant_total,NEW.consumed,NEW.held,NEW.revision);
    INSERT INTO budget_account_periods VALUES(NEW.id,1);
END;
CREATE TRIGGER budget_account_active_projection AFTER UPDATE ON budget_accounts BEGIN
    UPDATE budget_periods SET base_capacity=NEW.base_capacity,grant_total=NEW.grant_total,
           consumed=NEW.consumed,held=NEW.held,revision=NEW.revision
    WHERE account_id=NEW.id AND sequence=(SELECT current_sequence FROM budget_account_periods WHERE account_id=NEW.id);
END;
CREATE TRIGGER reservation_origin_period AFTER INSERT ON reservations BEGIN
    INSERT INTO reservation_periods(execution_id,account_id,origin_sequence)
    VALUES(NEW.execution_id,NEW.account_id,(SELECT current_sequence FROM budget_account_periods WHERE account_id=NEW.account_id));
END;
