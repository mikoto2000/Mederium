CREATE TABLE native_input_count_intents (
    count_execution_id TEXT PRIMARY KEY REFERENCES native_execution_bindings(execution_id),
    generation_execution_id TEXT NOT NULL UNIQUE CHECK(length(generation_execution_id)=36)
) STRICT;
CREATE TRIGGER native_input_count_intents_immutable BEFORE UPDATE ON native_input_count_intents
BEGIN SELECT RAISE(ABORT, 'immutable input count intent'); END;
CREATE TRIGGER native_input_count_intents_no_delete BEFORE DELETE ON native_input_count_intents
BEGIN SELECT RAISE(ABORT, 'immutable input count intent'); END;
CREATE TABLE native_input_count_receipts (
    count_execution_id TEXT PRIMARY KEY REFERENCES native_execution_bindings(execution_id),
    generation_execution_id TEXT NOT NULL UNIQUE CHECK(length(generation_execution_id)=36),
    input_tokens INTEGER NOT NULL CHECK(input_tokens>=0),
    completed_at_ms INTEGER NOT NULL
) STRICT;
CREATE TRIGGER native_input_count_receipts_immutable BEFORE UPDATE ON native_input_count_receipts
BEGIN SELECT RAISE(ABORT, 'immutable input count receipt'); END;
CREATE TABLE native_token_bound_failures (
    execution_id TEXT PRIMARY KEY REFERENCES native_execution_bindings(execution_id),
    counted_input INTEGER NOT NULL CHECK(counted_input>=0),
    max_output INTEGER NOT NULL CHECK(max_output>0),
    observed_input INTEGER NOT NULL CHECK(observed_input>=0),
    observed_output INTEGER NOT NULL CHECK(observed_output>=0)
) STRICT;
CREATE TRIGGER native_token_bound_failures_immutable BEFORE UPDATE ON native_token_bound_failures
BEGIN SELECT RAISE(ABORT, 'immutable token bound failure'); END;
CREATE TRIGGER native_token_bound_failures_no_delete BEFORE DELETE ON native_token_bound_failures
BEGIN SELECT RAISE(ABORT, 'immutable token bound failure'); END;
CREATE TRIGGER native_input_count_receipts_no_delete BEFORE DELETE ON native_input_count_receipts
BEGIN SELECT RAISE(ABORT, 'immutable input count receipt'); END;
