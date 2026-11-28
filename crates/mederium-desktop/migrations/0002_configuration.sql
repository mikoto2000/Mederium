CREATE TABLE connections (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision)
) STRICT;
CREATE TABLE model_profiles (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), connection_id TEXT NOT NULL REFERENCES connections(id),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.connectionId')=connection_id)
) STRICT;
CREATE TABLE worlds (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), singleton INTEGER NOT NULL UNIQUE CHECK(singleton=1),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision)
) STRICT;
CREATE TABLE places (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), world_id TEXT NOT NULL UNIQUE REFERENCES worlds(id),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.worldId')=world_id)
) STRICT;
CREATE TABLE agents (
    id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), world_id TEXT NOT NULL REFERENCES worlds(id),
    model_profile_id TEXT REFERENCES model_profiles(id), data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.worldId')=world_id)
) STRICT;
