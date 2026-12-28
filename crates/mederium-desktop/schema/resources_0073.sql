CREATE TABLE observation_bookmarks (
    event_sequence INTEGER PRIMARY KEY REFERENCES simulation_events(sequence) ON DELETE CASCADE,
    place_id TEXT NOT NULL REFERENCES places(id) ON DELETE CASCADE
) STRICT;

CREATE INDEX observation_bookmarks_place_sequence
ON observation_bookmarks(place_id,event_sequence);
