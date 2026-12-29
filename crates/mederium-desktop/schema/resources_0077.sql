-- Observation backup reference accounting keeps the captured world's confirmed
-- spending, period limits and settlement origins as read-only history owned by
-- the restored world. It is never current budget, reservation, settlement,
-- usage detail, CSV, alert or recovery input.
CREATE TABLE observation_backup_reference_settings (
    world_id TEXT PRIMARY KEY REFERENCES worlds(id),
    operation_id TEXT NOT NULL,
    source_world_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision>0),
    mode TEXT NOT NULL CHECK(mode IN ('Capped','Uncapped')),
    capacity INTEGER CHECK(capacity>0),
    cycle TEXT NOT NULL CHECK(cycle IN ('Daily','Monthly','Manual')),
    timezone TEXT NOT NULL,
    current_period_id TEXT NOT NULL,
    CHECK((mode='Capped' AND capacity IS NOT NULL) OR (mode='Uncapped' AND capacity IS NULL)),
    FOREIGN KEY(operation_id,world_id) REFERENCES observation_backup_receipts(operation_id,world_id),
    FOREIGN KEY(world_id,current_period_id) REFERENCES observation_backup_reference_periods(world_id,period_id) DEFERRABLE INITIALLY DEFERRED
) STRICT;

CREATE TABLE observation_backup_reference_periods (
    world_id TEXT NOT NULL REFERENCES observation_backup_reference_settings(world_id),
    period_id TEXT NOT NULL,
    source_world_id TEXT NOT NULL,
    source_period_id TEXT NOT NULL,
    starts_ms INTEGER NOT NULL,
    ends_ms INTEGER CHECK(ends_ms>starts_ms),
    cycle TEXT NOT NULL CHECK(cycle IN ('Daily','Monthly','Manual')),
    timezone TEXT NOT NULL,
    capacity INTEGER CHECK(capacity>0),
    consumed INTEGER NOT NULL CHECK(consumed>=0),
    revision INTEGER NOT NULL CHECK(revision>0),
    series_complete INTEGER NOT NULL CHECK(series_complete IN (0,1)),
    PRIMARY KEY(world_id,period_id),
    UNIQUE(world_id,starts_ms),
    CHECK((cycle='Manual' AND ends_ms IS NULL) OR (cycle!='Manual' AND ends_ms IS NOT NULL))
) STRICT;

CREATE TABLE observation_backup_reference_settlements (
    world_id TEXT NOT NULL,
    period_id TEXT NOT NULL,
    period_revision INTEGER NOT NULL CHECK(period_revision>1),
    execution_id TEXT NOT NULL CHECK(length(execution_id) BETWEEN 1 AND 128),
    usage_revision INTEGER NOT NULL CHECK(usage_revision>0),
    settled_ms INTEGER CHECK(settled_ms>=0),
    delta INTEGER NOT NULL,
    PRIMARY KEY(world_id,period_id,period_revision),
    UNIQUE(world_id,execution_id,usage_revision),
    FOREIGN KEY(world_id,period_id) REFERENCES observation_backup_reference_periods(world_id,period_id)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER observation_backup_reference_settings_no_update BEFORE UPDATE ON observation_backup_reference_settings
BEGIN SELECT RAISE(ABORT,'ObservationBackupReferenceAccountingImmutable'); END;
CREATE TRIGGER observation_backup_reference_settings_no_delete BEFORE DELETE ON observation_backup_reference_settings
BEGIN SELECT RAISE(ABORT,'ObservationBackupReferenceAccountingImmutable'); END;
CREATE TRIGGER observation_backup_reference_periods_no_update BEFORE UPDATE ON observation_backup_reference_periods
BEGIN SELECT RAISE(ABORT,'ObservationBackupReferenceAccountingImmutable'); END;
CREATE TRIGGER observation_backup_reference_periods_no_delete BEFORE DELETE ON observation_backup_reference_periods
BEGIN SELECT RAISE(ABORT,'ObservationBackupReferenceAccountingImmutable'); END;
CREATE TRIGGER observation_backup_reference_settlements_no_update BEFORE UPDATE ON observation_backup_reference_settlements
BEGIN SELECT RAISE(ABORT,'ObservationBackupReferenceAccountingImmutable'); END;
CREATE TRIGGER observation_backup_reference_settlements_no_delete BEFORE DELETE ON observation_backup_reference_settlements
BEGIN SELECT RAISE(ABORT,'ObservationBackupReferenceAccountingImmutable'); END;
