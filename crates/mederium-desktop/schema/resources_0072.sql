CREATE TABLE default_resident_model (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    profile_id TEXT REFERENCES model_profiles(id),
    revision INTEGER NOT NULL CHECK(revision>=0)
) STRICT;
INSERT INTO default_resident_model VALUES(1,NULL,0);

CREATE TRIGGER clear_default_resident_model_after_retirement
AFTER INSERT ON retired_model_profiles
BEGIN
    UPDATE default_resident_model
    SET profile_id=NULL, revision=revision+1
    WHERE profile_id=NEW.profile_id;
END;
