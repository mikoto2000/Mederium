CREATE TABLE budget_calendar_state (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    high_water_ms INTEGER,
    review TEXT CHECK(review IN ('backward','forward','monotonic','unobserved','period_gap')),
    revision INTEGER NOT NULL CHECK(revision>=0)
) STRICT;
INSERT INTO budget_calendar_state VALUES(1,NULL,NULL,0);
