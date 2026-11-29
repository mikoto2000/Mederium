CREATE TABLE budget_global_settings (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    world_id TEXT NOT NULL UNIQUE REFERENCES worlds(id),
    revision INTEGER NOT NULL CHECK(revision>0),
    linked INTEGER NOT NULL CHECK(linked IN (0,1)),
    app_daily_id TEXT NOT NULL REFERENCES budget_account_definitions(account_id),
    app_monthly_id TEXT NOT NULL REFERENCES budget_account_definitions(account_id),
    world_daily_id TEXT NOT NULL REFERENCES budget_account_definitions(account_id),
    world_monthly_id TEXT NOT NULL REFERENCES budget_account_definitions(account_id),
    data TEXT NOT NULL CHECK(json_valid(data)),
    CHECK(json_extract(data,'$.id')=world_id AND json_extract(data,'$.revision')=revision
      AND json_extract(data,'$.linked')=linked AND json_extract(data,'$.appDailyId')=app_daily_id
      AND json_extract(data,'$.appMonthlyId')=app_monthly_id AND json_extract(data,'$.worldDailyId')=world_daily_id
      AND json_extract(data,'$.worldMonthlyId')=world_monthly_id)
) STRICT;
