-- Observation backup acceptance stores the captured H1 memory snapshot (canonical
-- summary, retained blocks and recent experiences) without impersonating a
-- resident transfer acceptance. It is private provenance: capability, dispatch
-- and send authorization never read it.
CREATE TABLE observation_backup_remembered_memory (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    operation_id TEXT NOT NULL,
    world_id TEXT NOT NULL,
    memory_snapshot TEXT NOT NULL CHECK(json_valid(memory_snapshot)),
    FOREIGN KEY(operation_id,world_id) REFERENCES observation_backup_receipts(operation_id,world_id)
) STRICT;

CREATE TRIGGER observation_backup_remembered_memory_no_update
BEFORE UPDATE ON observation_backup_remembered_memory
BEGIN SELECT RAISE(ABORT,'ObservationBackupRememberedMemoryImmutable'); END;

DROP VIEW resident_memory_turns;
DROP VIEW resident_memory_events;
CREATE VIEW resident_memory_turns AS
    SELECT x.agent_id,x.turn_id,t.outcome,
           CASE WHEN c.agent_id IS NULL THEN t.number ELSE p.position END AS position
    FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
    LEFT JOIN resident_memory_cursors c ON c.agent_id=x.agent_id
    LEFT JOIN resident_memory_positions p ON p.agent_id=x.agent_id AND p.turn_id=x.turn_id
    UNION ALL
    SELECT m.agent_id,'portable:'||m.agent_id||':'||json_extract(r.value,'$.position'),
           'transferred',json_extract(r.value,'$.position')
    FROM resident_remembered_transfers m, json_each(m.memory_snapshot,'$.recent') r
    UNION ALL
    SELECT m.agent_id,'portable:'||m.agent_id||':'||json_extract(r.value,'$.position'),
           'transferred',json_extract(r.value,'$.position')
    FROM observation_backup_remembered_memory m, json_each(m.memory_snapshot,'$.recent') r;

CREATE VIEW resident_memory_events AS
    SELECT x.agent_id,e.id,e.turn_id,e.sequence,e.visibility,e.kind,e.payload,e.subject_agent_id,
           t.number AS observation_number,t.outcome,
           CASE WHEN c.agent_id IS NULL THEN t.number ELSE p.position END AS position,
           NULL AS projected
    FROM agent_experiences x JOIN simulation_events e ON e.id=x.event_id
    JOIN simulation_turns t ON t.id=e.turn_id
    LEFT JOIN resident_memory_cursors c ON c.agent_id=x.agent_id
    LEFT JOIN resident_memory_positions p ON p.agent_id=x.agent_id AND p.turn_id=e.turn_id
    UNION ALL
    SELECT m.agent_id,
           'portable:'||m.agent_id||':'||json_extract(r.value,'$.position')||':'||e.key,
           'portable:'||m.agent_id||':'||json_extract(r.value,'$.position'),
           e.key+1,
           CASE json_extract(e.value,'$.visibility') WHEN 'ExperiencedPublic' THEN 'Place' ELSE 'Self' END,
           'TransferredExperience',NULL,NULL,0,'transferred',
           json_extract(r.value,'$.position'),json_extract(e.value,'$.text')
    FROM resident_remembered_transfers m, json_each(m.memory_snapshot,'$.recent') r,
         json_each(r.value,'$.events') e
    UNION ALL
    SELECT m.agent_id,
           'portable:'||m.agent_id||':'||json_extract(r.value,'$.position')||':'||e.key,
           'portable:'||m.agent_id||':'||json_extract(r.value,'$.position'),
           e.key+1,
           CASE json_extract(e.value,'$.visibility') WHEN 'ExperiencedPublic' THEN 'Place' ELSE 'Self' END,
           'TransferredExperience',NULL,NULL,0,'transferred',
           json_extract(r.value,'$.position'),json_extract(e.value,'$.text')
    FROM observation_backup_remembered_memory m, json_each(m.memory_snapshot,'$.recent') r,
         json_each(r.value,'$.events') e;
