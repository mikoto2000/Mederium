CREATE TABLE inference_evidence (
    execution_id TEXT NOT NULL REFERENCES executions(id),
    revision INTEGER NOT NULL CHECK(revision>0),
    evidence_json TEXT NOT NULL,
    PRIMARY KEY(execution_id,revision)
) STRICT;
-- One provider fee per execution/revision, independent of its four constraints.
CREATE TABLE execution_money_entries (
    execution_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    target INTEGER NOT NULL CHECK(target>=0),
    delta INTEGER NOT NULL,
    PRIMARY KEY(execution_id,revision),
    FOREIGN KEY(execution_id,revision) REFERENCES inference_evidence(execution_id,revision)
) STRICT;
