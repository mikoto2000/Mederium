ALTER TABLE checkpoint ADD COLUMN opened_once INTEGER NOT NULL DEFAULT 0 CHECK(opened_once IN (0,1));
