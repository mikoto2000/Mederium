CREATE TABLE budget_timezone_settings (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    world_id TEXT NOT NULL UNIQUE REFERENCES worlds(id),
    timezone TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision>=0)
) STRICT;
INSERT INTO budget_timezone_settings SELECT 1,world_id,json_extract(data,'$.timezone'),0 FROM budget_global_settings;
CREATE TABLE budget_timezone_transitions (
    account_id TEXT PRIMARY KEY REFERENCES budget_account_definitions(account_id),
    timezone TEXT NOT NULL,
    from_sequence INTEGER NOT NULL,
    after_ms INTEGER NOT NULL,
    setting_revision INTEGER NOT NULL CHECK(setting_revision>0),
    FOREIGN KEY(account_id,from_sequence) REFERENCES budget_periods(account_id,sequence)
) STRICT;
CREATE TABLE budget_period_calendars (
    account_id TEXT NOT NULL,
    period_sequence INTEGER NOT NULL,
    timezone TEXT NOT NULL,
    PRIMARY KEY(account_id,period_sequence),
    FOREIGN KEY(account_id,period_sequence) REFERENCES budget_periods(account_id,sequence)
) STRICT;
INSERT INTO budget_period_calendars SELECT p.account_id,p.sequence,d.timezone FROM budget_periods p JOIN budget_account_definitions d ON d.account_id=p.account_id;
