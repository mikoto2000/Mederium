CREATE TABLE model_contract_versions (
    profile_id TEXT NOT NULL REFERENCES model_profiles(id),
    revision INTEGER NOT NULL CHECK(revision > 0),
    profile_revision INTEGER NOT NULL CHECK(profile_revision > 0),
    connection_revision INTEGER NOT NULL CHECK(connection_revision > 0),
    spec_json TEXT NOT NULL CHECK(json_valid(spec_json)),
    PRIMARY KEY(profile_id, revision)
) STRICT;
CREATE TABLE model_contract_receipts (
    command_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    input_json TEXT NOT NULL CHECK(json_valid(input_json)),
    FOREIGN KEY(profile_id, revision) REFERENCES model_contract_versions(profile_id, revision)
) STRICT;
