CREATE TABLE budget_connection_test_settings (
    world_id TEXT PRIMARY KEY REFERENCES worlds(id),
    account_id TEXT NOT NULL UNIQUE REFERENCES budget_account_definitions(account_id),
    revision INTEGER NOT NULL CHECK(revision>0),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=world_id AND json_extract(data,'$.accountId')=account_id
      AND json_extract(data,'$.revision')=revision)
) STRICT;
