-- Companion pre-approval: one standing consent per profile that the public, model and cost were explained at approval time.
CREATE TABLE companion_approvals(
    id TEXT PRIMARY KEY,
    profile_revision INTEGER NOT NULL CHECK(profile_revision>0),
    model_profile_id TEXT NOT NULL REFERENCES model_profiles(id),
    connection_id TEXT NOT NULL REFERENCES connections(id),
    connection_revision INTEGER NOT NULL CHECK(connection_revision>0),
    profile_model_revision INTEGER NOT NULL CHECK(profile_model_revision>0),
    approved_ms INTEGER NOT NULL CHECK(approved_ms>=0)
) STRICT;
CREATE TRIGGER companion_approval_revoked_after_retirement
AFTER INSERT ON retired_model_profiles
BEGIN
    DELETE FROM companion_approvals WHERE model_profile_id=NEW.profile_id;
END;
