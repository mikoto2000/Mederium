import sqlite3
import unittest
from safety import commit_head, next_stage

class MemoryRecovery(unittest.TestCase):
    def test_atomic_head_rejects_late_duplicate_and_missing(self):
        db=sqlite3.connect(':memory:')
        db.executescript("CREATE TABLE memory(id INTEGER PRIMARY KEY,head TEXT,revision INTEGER,selected_attempt INTEGER);"
            "INSERT INTO memory VALUES(1,'old',2,3); CREATE TABLE staging(attempt INTEGER PRIMARY KEY,body TEXT);"
            "INSERT INTO staging VALUES(1,'late'),(2,NULL),(3,'new');")
        self.assertFalse(commit_head(db,1,2))
        self.assertFalse(commit_head(db,2,2))
        self.assertEqual(db.execute('SELECT head FROM memory').fetchone()[0],'old')
        self.assertTrue(commit_head(db,3,2))
        self.assertFalse(commit_head(db,3,2))
        self.assertEqual(db.execute('SELECT head,revision FROM memory').fetchone(),('new',3))
        self.assertEqual(db.execute('SELECT count(*) FROM staging').fetchone()[0],3)

    def test_bounded_attempts_and_no_progress(self):
        self.assertEqual(next_stage(10,5,0,0),'continue')
        self.assertEqual(next_stage(10,10,0,0),'stop-no-progress')
        self.assertEqual(next_stage(10,5,16,0),'stop-limit')
        self.assertEqual(next_stage(10,5,0,128),'stop-limit')

if __name__=='__main__': unittest.main()
