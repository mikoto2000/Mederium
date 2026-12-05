-- Historical contracts keep their foreign key to the original registration.
CREATE TABLE retired_model_profiles (
    profile_id TEXT PRIMARY KEY REFERENCES model_profiles(id)
) STRICT;

CREATE VIEW active_model_profiles AS
SELECT p.* FROM model_profiles p
WHERE NOT EXISTS (SELECT 1 FROM retired_model_profiles r WHERE r.profile_id=p.id);
