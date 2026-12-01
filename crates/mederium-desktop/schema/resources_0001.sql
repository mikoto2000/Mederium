-- Generation 2 isolated resource component. Never installed in the legacy DB.
CREATE TABLE world_token_settings (
 world_id TEXT PRIMARY KEY,
 revision INTEGER NOT NULL CHECK(revision>0),
 mode TEXT NOT NULL CHECK(mode IN ('Capped','Uncapped')),
 capacity INTEGER CHECK(capacity>0),
 cycle TEXT NOT NULL CHECK(cycle IN ('Daily','Monthly','Manual')),
 timezone TEXT NOT NULL,
 alert_enabled INTEGER NOT NULL CHECK(alert_enabled IN (0,1)),
 alert_threshold INTEGER NOT NULL CHECK(alert_threshold BETWEEN 0 AND 100),
 current_period TEXT NOT NULL,
 CHECK((mode='Capped' AND capacity IS NOT NULL) OR (mode='Uncapped' AND capacity IS NULL)),
 FOREIGN KEY(current_period,world_id) REFERENCES world_token_periods(id,world_id) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TABLE world_token_periods (
 id TEXT PRIMARY KEY,
 world_id TEXT NOT NULL REFERENCES world_token_settings(world_id),
 starts_ms INTEGER NOT NULL,
 ends_ms INTEGER CHECK(ends_ms>starts_ms),
 cycle TEXT NOT NULL CHECK(cycle IN ('Daily','Monthly','Manual')),
 timezone TEXT NOT NULL,
 capacity INTEGER CHECK(capacity>0),
 consumed INTEGER NOT NULL CHECK(consumed>=0),
 held INTEGER NOT NULL CHECK(held>=0),
 revision INTEGER NOT NULL CHECK(revision>0),
 UNIQUE(world_id,starts_ms),
 UNIQUE(id,world_id),
 CHECK((cycle='Manual' AND ends_ms IS NULL) OR (cycle!='Manual' AND ends_ms IS NOT NULL))
) STRICT;
CREATE TABLE resource_commands (
 id TEXT PRIMARY KEY,
 operation TEXT NOT NULL,
 request TEXT NOT NULL CHECK(json_valid(request)),
 receipt TEXT NOT NULL CHECK(json_valid(receipt))
) STRICT;
CREATE TRIGGER resource_commands_immutable_update BEFORE UPDATE ON resource_commands
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
CREATE TRIGGER resource_commands_immutable_delete BEFORE DELETE ON resource_commands
BEGIN SELECT RAISE(ABORT,'ResourceReceiptImmutable'); END;
