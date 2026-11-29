CREATE TABLE native_final_receipts (
    execution_id TEXT PRIMARY KEY REFERENCES native_execution_bindings(execution_id),
    fact_json TEXT NOT NULL CHECK(json_valid(fact_json))
) STRICT;
