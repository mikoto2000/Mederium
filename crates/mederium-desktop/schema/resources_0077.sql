ALTER TABLE companion_profile ADD COLUMN model_profile_id TEXT REFERENCES model_profiles(id);

CREATE TRIGGER clear_companion_model_after_retirement
AFTER INSERT ON retired_model_profiles
BEGIN
    UPDATE companion_profile
    SET model_profile_id=NULL, revision=revision+1
    WHERE model_profile_id=NEW.profile_id;
END;
