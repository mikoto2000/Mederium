"""SQLite upgrade regression for the scene-publication queue."""

from pathlib import Path
import sqlite3
import unittest


SCHEMA = Path(__file__).resolve().parents[1] / "crates/mederium-desktop/schema"


class SceneMigrationTests(unittest.TestCase):
    def test_upgrade_retains_places_and_deleted_sequence_high_water(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.execute("PRAGMA foreign_keys=ON")
        for version in range(1, 71):
            db.executescript(
                (SCHEMA / f"resources_{version:04}.sql").read_text(encoding="utf-8")
            )
        db.executescript("""
            INSERT INTO worlds VALUES('world-a',1,1,'{"id":"world-a","revision":1,"name":"A"}');
            INSERT INTO worlds VALUES('world-b',1,NULL,'{"id":"world-b","revision":1,"name":"B"}');
            INSERT INTO places VALUES('place-a',1,'world-a','{"id":"place-a","revision":1,"worldId":"world-a"}');
            INSERT INTO places VALUES('place-b',1,'world-b','{"id":"place-b","revision":1,"worldId":"world-b"}');
            INSERT INTO management_receipts VALUES('theme','theme'),('removed','removed'),('scene','scene');
            INSERT INTO publication_pending(sequence,command_id,kind,text)
            VALUES(4,'theme','ThemeIntroduced','legacy theme'),(12,'removed','ThemeIntroduced','deleted theme');
            DELETE FROM publication_pending WHERE sequence=12;
        """)
        db.executescript(
            "BEGIN IMMEDIATE;\n"
            + (SCHEMA / "resources_0071.sql").read_text(encoding="utf-8")
            + "\nCOMMIT;"
        )
        (scene,) = db.execute("""
            INSERT INTO publication_pending(command_id,kind,text)
            VALUES('scene','SceneIntroduced','mist') RETURNING sequence
        """).fetchone()
        self.assertEqual(scene, 13)
        db.execute("INSERT INTO publication_places VALUES(?, 'place-b')", (scene,))
        self.assertEqual(
            db.execute("SELECT sequence,place_id FROM publication_places ORDER BY sequence").fetchall(),
            [(4, "place-a"), (13, "place-b")],
        )
        self.assertEqual(
            db.execute("SELECT command_id,text FROM selected_publication_pending").fetchall(),
            [("theme", "legacy theme")],
        )
        db.execute("DELETE FROM publication_pending WHERE sequence=?", (scene,))
        self.assertEqual(db.execute("SELECT * FROM publication_places").fetchall(), [(4, "place-a")])
        self.assertEqual(db.execute("PRAGMA foreign_key_check").fetchall(), [])


if __name__ == "__main__":
    unittest.main()
