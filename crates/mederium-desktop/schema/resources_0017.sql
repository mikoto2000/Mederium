-- Token capability evidence is separate from the retired pricing contracts.
CREATE TABLE resource_token_model_versions (
 profile_id TEXT NOT NULL REFERENCES model_profiles(id),
 revision INTEGER NOT NULL CHECK(revision>0),
 profile_revision INTEGER NOT NULL CHECK(profile_revision>0),
 connection_revision INTEGER NOT NULL CHECK(connection_revision>0),
 data TEXT NOT NULL CHECK(json_valid(data)),
 PRIMARY KEY(profile_id,revision),
 CHECK(json_extract(data,'$.profileId')=profile_id AND json_extract(data,'$.revision')=revision AND json_extract(data,'$.profileRevision')=profile_revision AND json_extract(data,'$.connectionRevision')=connection_revision)
) STRICT;
CREATE TRIGGER resource_token_model_immutable_update BEFORE UPDATE ON resource_token_model_versions
BEGIN SELECT RAISE(ABORT,'TokenModelImmutable'); END;
CREATE TRIGGER resource_token_model_immutable_delete BEFORE DELETE ON resource_token_model_versions
BEGIN SELECT RAISE(ABORT,'TokenModelImmutable'); END;
