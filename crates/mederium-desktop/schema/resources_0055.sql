-- A transferred head retains its original H1 positions. New local experiences
-- advance the receiving resident's cursor independently of scene turn numbers.
CREATE TABLE resident_memory_cursors (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    high_water INTEGER NOT NULL CHECK(high_water>=0)
) STRICT;

CREATE TABLE resident_memory_positions (
    agent_id TEXT NOT NULL REFERENCES resident_memory_cursors(agent_id) ON DELETE CASCADE,
    turn_id TEXT NOT NULL,
    position INTEGER NOT NULL CHECK(position>0),
    PRIMARY KEY(agent_id,turn_id),
    UNIQUE(agent_id,position),
    FOREIGN KEY(agent_id,turn_id) REFERENCES experienced_turns(agent_id,turn_id) ON DELETE CASCADE
) STRICT;

CREATE TRIGGER resident_memory_cursor_requires_new_resident
    BEFORE INSERT ON resident_memory_cursors
    WHEN EXISTS(SELECT 1 FROM experienced_turns WHERE agent_id=NEW.agent_id)
BEGIN
    SELECT RAISE(ABORT,'MemoryCursorRequiresNewResident');
END;

CREATE TRIGGER resident_memory_position_after_experience
    AFTER INSERT ON experienced_turns
    WHEN EXISTS(SELECT 1 FROM resident_memory_cursors WHERE agent_id=NEW.agent_id)
BEGIN
    UPDATE resident_memory_cursors SET high_water=high_water+1 WHERE agent_id=NEW.agent_id;
    INSERT INTO resident_memory_positions(agent_id,turn_id,position)
        SELECT NEW.agent_id,NEW.turn_id,high_water FROM resident_memory_cursors WHERE agent_id=NEW.agent_id;
END;

-- Preserve the exact historic position for residents without a transferred head.
CREATE VIEW resident_memory_turns AS
    SELECT x.agent_id,x.turn_id,t.outcome,
           CASE WHEN c.agent_id IS NULL THEN t.number ELSE p.position END AS position
    FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
    LEFT JOIN resident_memory_cursors c ON c.agent_id=x.agent_id
    LEFT JOIN resident_memory_positions p ON p.agent_id=x.agent_id AND p.turn_id=x.turn_id;

CREATE VIEW resident_memory_events AS
    SELECT x.agent_id,e.id,e.turn_id,e.sequence,e.visibility,e.kind,e.payload,e.subject_agent_id,
           t.number AS observation_number,t.outcome,
           CASE WHEN c.agent_id IS NULL THEN t.number ELSE p.position END AS position
    FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id
    JOIN simulation_turns t ON t.id=e.turn_id
    LEFT JOIN resident_memory_cursors c ON c.agent_id=x.agent_id
    LEFT JOIN resident_memory_positions p ON p.agent_id=x.agent_id AND p.turn_id=e.turn_id;
