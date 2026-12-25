-- A newly discovered overrun invalidates existing companion contracts for the
-- same world and provider model, including alternate registrations.
CREATE TABLE companion_stale_contracts(
    world_id TEXT NOT NULL REFERENCES worlds(id),
    profile_id TEXT NOT NULL REFERENCES model_profiles(id),
    connection_id TEXT NOT NULL REFERENCES connections(id),
    model TEXT NOT NULL,
    through_revision INTEGER NOT NULL CHECK(through_revision>0),
    PRIMARY KEY(world_id,profile_id,connection_id,model)
) STRICT;
