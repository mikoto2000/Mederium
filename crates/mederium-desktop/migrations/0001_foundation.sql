CREATE TABLE checkpoint (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    lifecycle TEXT NOT NULL CHECK(lifecycle IN ('Stopped','Paused','Running','BudgetWaiting','Error')),
    run_intent INTEGER NOT NULL CHECK(run_intent IN (0,1))
) STRICT;
INSERT INTO checkpoint VALUES(1,'Stopped',0);
CREATE TABLE accounting_guards (
    scope TEXT PRIMARY KEY,
    revision INTEGER NOT NULL CHECK(revision>0),
    blocked INTEGER NOT NULL CHECK(blocked=1)
) STRICT;
CREATE TABLE budget_accounts (
    id TEXT PRIMARY KEY,
    base_capacity INTEGER NOT NULL CHECK(base_capacity>=0),
    grant_total INTEGER NOT NULL CHECK(grant_total>=0),
    consumed INTEGER NOT NULL CHECK(consumed>=0),
    held INTEGER NOT NULL CHECK(held>=0),
    revision INTEGER NOT NULL CHECK(revision>0)
) STRICT;
CREATE TABLE executions (
    id TEXT PRIMARY KEY,
    transport_status TEXT NOT NULL CHECK(transport_status IN ('NotSent','SendIntentRecorded','Interrupted','CancelledBeforeSend','Responded')),
    result_status TEXT NOT NULL DEFAULT 'Pending' CHECK(result_status IN ('Pending','Valid','Invalid','Missing')),
    usage_status TEXT NOT NULL DEFAULT 'NotAvailable' CHECK(usage_status IN ('NotAvailable','Partial','Complete'))
) STRICT;
CREATE TABLE reservations (
    execution_id TEXT NOT NULL REFERENCES executions(id),
    account_id TEXT NOT NULL REFERENCES budget_accounts(id),
    reserved_amount INTEGER NOT NULL CHECK(reserved_amount>=0),
    held_remaining INTEGER NOT NULL CHECK(held_remaining>=0),
    accounted_total INTEGER NOT NULL DEFAULT 0 CHECK(accounted_total>=0),
    settlement_revision INTEGER NOT NULL DEFAULT 0 CHECK(settlement_revision>=0),
    state TEXT NOT NULL CHECK(state IN ('Held','Unknown','Settled','Released')),
    PRIMARY KEY(execution_id,account_id)
) STRICT;
CREATE TABLE usage_entries (
    execution_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    delta INTEGER NOT NULL,
    released INTEGER NOT NULL CHECK(released>=0),
    target INTEGER NOT NULL CHECK(target>=0),
    PRIMARY KEY(execution_id,account_id,revision),
    FOREIGN KEY(execution_id,account_id) REFERENCES reservations(execution_id,account_id)
) STRICT;
