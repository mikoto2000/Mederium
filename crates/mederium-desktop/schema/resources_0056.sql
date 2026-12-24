-- A remembered file creates a local resident. Provenance remains private and
-- never participates in dispatch, local executions or public chronology.
CREATE TABLE resident_remembered_transfers (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    acceptance_id TEXT NOT NULL UNIQUE REFERENCES resident_transfer_acceptances(id),
    stamina_origin TEXT NOT NULL CHECK(json_valid(stamina_origin)),
    trait_origin TEXT CHECK(trait_origin IS NULL OR json_valid(trait_origin)),
    memory_snapshot TEXT NOT NULL CHECK(json_valid(memory_snapshot))
) STRICT;

CREATE TABLE resident_assessments_next (
    agent_id TEXT PRIMARY KEY REFERENCES resource_residents(agent_id),
    execution_id TEXT UNIQUE REFERENCES resource_executions(id),
    stamina_level INTEGER NOT NULL CHECK(stamina_level BETWEEN 1 AND 5),
    capacity INTEGER NOT NULL CHECK(capacity>0),
    policy_version INTEGER NOT NULL CHECK(policy_version=1),
    reason TEXT,
    CHECK((execution_id IS NULL AND reason IS NULL)
       OR (execution_id IS NOT NULL AND reason IS NOT NULL
           AND length(reason) BETWEEN 1 AND 500 AND length(CAST(reason AS BLOB))<=2048)),
    UNIQUE(agent_id,capacity)
) STRICT;
INSERT INTO resident_assessments_next SELECT * FROM resident_assessments;
DROP TABLE resident_assessments;
PRAGMA legacy_alter_table=ON;
ALTER TABLE resident_assessments_next RENAME TO resident_assessments;
PRAGMA legacy_alter_table=OFF;
CREATE TRIGGER resident_assessment_immutable_update BEFORE UPDATE ON resident_assessments
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;
CREATE TRIGGER resident_assessment_immutable_delete BEFORE DELETE ON resident_assessments
WHEN NOT EXISTS(SELECT 1 FROM world_purge_guard WHERE singleton=1)
BEGIN SELECT RAISE(ABORT,'AssessmentImmutable'); END;
CREATE TRIGGER resident_transfer_stamina_requires_origin BEFORE INSERT ON resident_assessments
WHEN NEW.execution_id IS NULL AND NOT EXISTS(
    SELECT 1 FROM resident_remembered_transfers m WHERE m.agent_id=NEW.agent_id)
BEGIN SELECT RAISE(ABORT,'TransferAssessmentOriginRequired'); END;

CREATE TABLE resident_memory_traits_next (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision > 0),
    origin TEXT NOT NULL CHECK(origin IN ('Provisional','Assessed')),
    short_capacity INTEGER NOT NULL CHECK(short_capacity > 0),
    long_capacity INTEGER NOT NULL CHECK(long_capacity > 0),
    short_level INTEGER CHECK(short_level BETWEEN 1 AND 5),
    long_level INTEGER CHECK(long_level BETWEEN 1 AND 5),
    short_basis TEXT CHECK(short_basis IN ('Supported','InsufficientEvidence','Indeterminate')),
    long_basis TEXT CHECK(long_basis IN ('Supported','InsufficientEvidence','Indeterminate')),
    soul_hash TEXT CHECK(length(soul_hash) = 64 AND soul_hash NOT GLOB '*[^0-9a-f]*'),
    evaluation_version TEXT,
    table_version TEXT NOT NULL CHECK(length(table_version) > 0),
    execution_id TEXT UNIQUE REFERENCES resource_executions(id),
    CHECK(
        (origin = 'Provisional'
            AND short_level IS NULL AND long_level IS NULL
            AND short_basis IS NULL AND long_basis IS NULL
            AND soul_hash IS NULL AND evaluation_version IS NULL AND execution_id IS NULL)
        OR
        (origin = 'Assessed'
            AND short_level IS NOT NULL AND long_level IS NOT NULL
            AND short_basis IS NOT NULL AND long_basis IS NOT NULL
            AND (short_basis = 'Supported' OR short_level = 3)
            AND (long_basis = 'Supported' OR long_level = 3)
            AND soul_hash IS NOT NULL AND evaluation_version IS NOT NULL)
    )
) STRICT;
INSERT INTO resident_memory_traits_next SELECT * FROM resident_memory_traits;
DROP TABLE resident_memory_traits;
PRAGMA legacy_alter_table=ON;
ALTER TABLE resident_memory_traits_next RENAME TO resident_memory_traits;
PRAGMA legacy_alter_table=OFF;
CREATE TRIGGER resident_transfer_memory_traits_requires_origin BEFORE INSERT ON resident_memory_traits
WHEN NEW.origin='Assessed' AND NEW.execution_id IS NULL AND NOT EXISTS(
    SELECT 1 FROM resident_remembered_transfers m
    WHERE m.agent_id=NEW.agent_id AND m.trait_origin IS NOT NULL)
BEGIN SELECT RAISE(ABORT,'TransferTraitsOriginRequired'); END;
CREATE TRIGGER resident_transfer_memory_traits_update_requires_origin BEFORE UPDATE ON resident_memory_traits
WHEN NEW.origin='Assessed' AND NEW.execution_id IS NULL AND NOT EXISTS(
    SELECT 1 FROM resident_remembered_transfers m
    WHERE m.agent_id=NEW.agent_id AND m.trait_origin IS NOT NULL)
BEGIN SELECT RAISE(ABORT,'TransferTraitsOriginRequired'); END;

CREATE TABLE memory_transferred_job_turns (
    job_id TEXT NOT NULL REFERENCES memory_jobs(id) ON DELETE CASCADE,
    turn_id TEXT NOT NULL CHECK(turn_id GLOB 'portable:*'),
    turn_number INTEGER NOT NULL CHECK(turn_number>0),
    PRIMARY KEY(job_id,turn_id),
    UNIQUE(job_id,turn_number)
) STRICT;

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
    FROM resident_remembered_transfers m, json_each(m.memory_snapshot,'$.recent') r;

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
         json_each(r.value,'$.events') e;
