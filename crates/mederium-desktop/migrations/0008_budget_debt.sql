CREATE TABLE budget_debt_entries (
    sequence INTEGER PRIMARY KEY,
    execution_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    origin_sequence INTEGER NOT NULL,
    at_sequence INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('Opened','Evidence','Absorbed')),
    actual INTEGER NOT NULL DEFAULT 0 CHECK(actual>=0),
    origin_coverage INTEGER NOT NULL DEFAULT 0 CHECK(origin_coverage>=0),
    evidence_revision INTEGER NOT NULL DEFAULT 0 CHECK(evidence_revision>=0),
    amount INTEGER NOT NULL DEFAULT 0 CHECK(amount>=0),
    FOREIGN KEY(execution_id,account_id) REFERENCES reservations(execution_id,account_id),
    FOREIGN KEY(account_id,origin_sequence) REFERENCES budget_periods(account_id,sequence),
    FOREIGN KEY(account_id,at_sequence) REFERENCES budget_periods(account_id,sequence),
    CHECK((kind='Absorbed' AND amount>0 AND actual=0 AND origin_coverage=0 AND evidence_revision=0)
       OR (kind='Evidence' AND amount=0 AND evidence_revision>0)
       OR (kind='Opened' AND amount=0))
) STRICT;
CREATE UNIQUE INDEX budget_debt_opened_once ON budget_debt_entries(execution_id,account_id) WHERE kind='Opened';
CREATE UNIQUE INDEX budget_debt_evidence_once ON budget_debt_entries(execution_id,account_id,evidence_revision) WHERE kind='Evidence';
CREATE INDEX budget_debt_replay ON budget_debt_entries(account_id,execution_id,sequence);
CREATE TABLE budget_debt_effects (
    entry_sequence INTEGER PRIMARY KEY REFERENCES budget_debt_entries(sequence),
    absorption INTEGER NOT NULL CHECK(absorption>=0),
    refund INTEGER NOT NULL CHECK(refund>=0),
    CHECK(absorption=0 OR refund=0)
) STRICT;
CREATE TABLE budget_origin_coverage_entries (
    sequence INTEGER PRIMARY KEY,
    execution_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    previous_coverage INTEGER NOT NULL CHECK(previous_coverage>=0),
    next_coverage INTEGER NOT NULL CHECK(next_coverage>=0),
    evidence_revision INTEGER NOT NULL CHECK(evidence_revision>0),
    FOREIGN KEY(execution_id,account_id) REFERENCES reservations(execution_id,account_id)
) STRICT;
