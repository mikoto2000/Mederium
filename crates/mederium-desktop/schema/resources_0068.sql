-- Companion content uses existing world/place identities, without changing observation ownership.
CREATE TABLE companion_profile(
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    revision INTEGER NOT NULL CHECK(revision>0),
    name TEXT NOT NULL,
    soul TEXT NOT NULL,
    memory_bytes INTEGER NOT NULL CHECK(memory_bytes BETWEEN 0 AND 65536)
) STRICT;
INSERT INTO companion_profile VALUES(1,1,'監視文鳥',
    '利用者と一緒に箱庭を眺める文鳥。公開された出来事を短く伝え、見えなかったことは見えなかったと話す。',8192);

CREATE INDEX companion_public_events_by_turn ON simulation_events(turn_id,sequence) WHERE visibility='Place';

CREATE VIEW companion_public_events AS
SELECT o.world_id, p.place_id, p.position, e.turn_id, e.sequence, e.id AS event_id, e.kind,
       CASE
           WHEN e.kind='SilenceRecorded' THEN '場は静かだった。'
           WHEN e.kind='ActivityChanged' THEN e.payload->>'currentActivity'
           ELSE e.payload->>'text'
       END AS text,
       CASE WHEN e.kind='UtterancePublished' THEN e.payload->>'speaker' END AS speaker
FROM simulation_events e
JOIN simulation_turns t ON t.id=e.turn_id
JOIN observation_turn_origins o ON o.turn_id=t.id
JOIN observation_turn_positions p ON p.turn_id=t.id AND p.place_id=o.place_id
JOIN places l ON l.id=o.place_id AND l.world_id=o.world_id
WHERE e.visibility='Place' AND t.outcome IN ('spoken','silent')
  AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=o.world_id)
  AND CASE
      WHEN e.kind='SilenceRecorded' THEN t.outcome='silent'
      WHEN e.kind IN ('UtterancePublished','ThemeIntroduced','AgentJoined','AgentLeft','ActivityChanged')
        THEN CASE WHEN json_valid(e.payload)
             THEN json_type(e.payload, CASE WHEN e.kind='ActivityChanged' THEN '$.currentActivity' ELSE '$.text' END)='text'
             ELSE 0 END
      ELSE 0
  END;

CREATE TABLE companion_history(
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_id TEXT NOT NULL UNIQUE,
    world_id TEXT NOT NULL REFERENCES worlds(id),
    place_id TEXT REFERENCES places(id) ON DELETE CASCADE,
    mode TEXT NOT NULL CHECK(mode IN ('Chat','Diary')),
    receipt TEXT NOT NULL CHECK(json_valid(receipt))
) STRICT;
CREATE INDEX companion_history_scope ON companion_history(world_id,place_id,mode,sequence);
CREATE TABLE companion_reviewed(
    turn_id TEXT PRIMARY KEY REFERENCES observation_turn_origins(turn_id) ON DELETE CASCADE
) STRICT;
CREATE TABLE companion_memos(
    sequence INTEGER PRIMARY KEY REFERENCES companion_history(sequence) ON DELETE CASCADE,
    body TEXT NOT NULL CHECK(json_valid(body)),
    bytes INTEGER NOT NULL CHECK(bytes>0)
) STRICT;

CREATE TABLE companion_periods(
    id TEXT PRIMARY KEY,
    world_id TEXT NOT NULL REFERENCES worlds(id),
    capacity INTEGER NOT NULL CHECK(capacity>=0),
    consumed INTEGER NOT NULL DEFAULT 0 CHECK(consumed>=0),
    held INTEGER NOT NULL DEFAULT 0 CHECK(held>=0),
    starts_ms INTEGER NOT NULL CHECK(starts_ms>=0),
    closed INTEGER NOT NULL DEFAULT 0 CHECK(closed IN (0,1)),
    UNIQUE(id,world_id)
) STRICT;
CREATE UNIQUE INDEX companion_one_current_period ON companion_periods(world_id) WHERE closed=0;
CREATE TABLE companion_executions(
    id TEXT PRIMARY KEY,
    world_id TEXT NOT NULL,
    place_id TEXT,
    period_id TEXT NOT NULL,
    purpose TEXT NOT NULL CHECK(purpose IN ('Chat','Diary')),
    connection_id TEXT NOT NULL REFERENCES connections(id),
    connection_name TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    model TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    upper INTEGER NOT NULL CHECK(upper>0),
    used_ms INTEGER NOT NULL CHECK(used_ms>=0),
    http_status INTEGER CHECK(http_status BETWEEN 100 AND 599),
    communication TEXT NOT NULL DEFAULT 'Claimed' CHECK(communication IN ('Claimed','Response','Interrupted','NotDispatched')),
    result TEXT NOT NULL DEFAULT 'Unavailable' CHECK(result IN ('Unavailable','Valid','Invalid')),
    reported INTEGER CHECK(reported>=0),
    known INTEGER CHECK(known>=0),
    usage_revision INTEGER NOT NULL DEFAULT 0 CHECK(usage_revision>=0),
    accounted INTEGER NOT NULL DEFAULT 0 CHECK(accounted>=0),
    settlement TEXT NOT NULL DEFAULT 'Held' CHECK(settlement IN ('Held','Settled')),
    overrun INTEGER NOT NULL DEFAULT 0 CHECK(overrun IN (0,1)),
    overrun_cleared INTEGER NOT NULL DEFAULT 0 CHECK(overrun_cleared IN (0,1)),
    coverage TEXT NOT NULL CHECK(json_valid(coverage)),
    FOREIGN KEY(period_id,world_id) REFERENCES companion_periods(id,world_id)
) STRICT;
CREATE INDEX companion_usage_world ON companion_executions(world_id,used_ms DESC);
CREATE TABLE companion_cancelled(id TEXT PRIMARY KEY) STRICT;
CREATE TABLE companion_usage_corrections(
    approval_id TEXT PRIMARY KEY,
    execution_id TEXT NOT NULL REFERENCES companion_executions(id),
    previous_total INTEGER,
    previous_revision INTEGER NOT NULL CHECK(previous_revision>=0),
    total INTEGER NOT NULL CHECK(total>=0),
    source TEXT NOT NULL CHECK(source='ProviderStatement')
) STRICT;
