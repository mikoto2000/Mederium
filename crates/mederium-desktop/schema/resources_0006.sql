CREATE TABLE resource_header_facts (
 execution_id TEXT PRIMARY KEY REFERENCES resource_dispatch_claims(execution_id),
 http_status INTEGER NOT NULL CHECK(http_status BETWEEN 100 AND 599)
) STRICT;
CREATE TRIGGER resource_headers_no_update BEFORE UPDATE ON resource_header_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_headers_no_delete BEFORE DELETE ON resource_header_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TABLE resource_communication_facts (
 execution_id TEXT PRIMARY KEY REFERENCES resource_dispatch_claims(execution_id),
 status TEXT NOT NULL CHECK(status IN ('Response','Interrupted'))
) STRICT;
CREATE TABLE resource_result_facts (
 execution_id TEXT PRIMARY KEY REFERENCES resource_communication_facts(execution_id),
 status TEXT NOT NULL CHECK(status IN ('Valid','Invalid','Missing'))
) STRICT;
CREATE TABLE resource_usage_facts (
 execution_id TEXT PRIMARY KEY REFERENCES resource_communication_facts(execution_id),
 status TEXT NOT NULL CHECK(status IN ('Known','Unknown','Invalid')),
 total INTEGER CHECK(total>=0),
 evidence TEXT NOT NULL CHECK(json_valid(evidence)),
 CHECK((status='Known' AND total IS NOT NULL) OR (status!='Known' AND total IS NULL))
) STRICT;
CREATE TABLE resource_required_accounts (
 execution_id TEXT NOT NULL REFERENCES resource_executions(id),
 account TEXT NOT NULL CHECK(account IN ('World','Energy','ConnectionTest')),
 PRIMARY KEY(execution_id,account)
) STRICT;
INSERT INTO resource_required_accounts SELECT execution_id,'World' FROM resource_world_holds;
CREATE TABLE resource_account_receipts (
 execution_id TEXT NOT NULL,
 account TEXT NOT NULL,
 target INTEGER NOT NULL CHECK(target>=0),
 delta INTEGER NOT NULL,
 released INTEGER NOT NULL CHECK(released>=0),
 overrun INTEGER NOT NULL CHECK(overrun IN (0,1)),
 PRIMARY KEY(execution_id,account),
 FOREIGN KEY(execution_id,account) REFERENCES resource_required_accounts(execution_id,account),
 FOREIGN KEY(execution_id) REFERENCES resource_usage_facts(execution_id)
) STRICT;
CREATE TABLE resource_unsent_receipts (
 execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
 released INTEGER NOT NULL CHECK(released>=0)
) STRICT;
CREATE TRIGGER resource_communication_no_update BEFORE UPDATE ON resource_communication_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_communication_no_delete BEFORE DELETE ON resource_communication_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_result_no_update BEFORE UPDATE ON resource_result_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_result_no_delete BEFORE DELETE ON resource_result_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_usage_no_update BEFORE UPDATE ON resource_usage_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_usage_no_delete BEFORE DELETE ON resource_usage_facts
BEGIN SELECT RAISE(ABORT,'ResourceFactImmutable'); END;
CREATE TRIGGER resource_required_no_update BEFORE UPDATE ON resource_required_accounts
BEGIN SELECT RAISE(ABORT,'ResourceAccountImmutable'); END;
CREATE TRIGGER resource_required_no_delete BEFORE DELETE ON resource_required_accounts
BEGIN SELECT RAISE(ABORT,'ResourceAccountImmutable'); END;
CREATE TRIGGER resource_account_no_update BEFORE UPDATE ON resource_account_receipts
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_account_no_delete BEFORE DELETE ON resource_account_receipts
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_unsent_no_update BEFORE UPDATE ON resource_unsent_receipts
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_unsent_no_delete BEFORE DELETE ON resource_unsent_receipts
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
