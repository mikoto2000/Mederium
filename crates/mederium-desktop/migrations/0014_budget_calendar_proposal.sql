ALTER TABLE budget_calendar_state ADD COLUMN proposal TEXT CHECK(proposal IS NULL OR json_valid(proposal));
