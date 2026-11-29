CREATE TABLE native_header_receipts (
    execution_id TEXT PRIMARY KEY REFERENCES native_dispatch_attempts(execution_id),
    status INTEGER NOT NULL CHECK(status BETWEEN 100 AND 999)
) STRICT;
