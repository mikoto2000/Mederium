"""Offline transaction contract of the experiment-only memory archive."""
import sqlite3
import unittest
from pathlib import Path

SCHEMA = Path("crates/mederium-desktop/src/experiment/archive.sql")


class ArchiveTests(unittest.TestCase):
    def test_page_reservation_survives_restart_and_holds_unfinished_slots(self):
        import tempfile
        from contextlib import closing
        from scripts.experiment_harness import baseline_evidence
        from scripts.experiment_harness.core import HarnessError
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "journal.sqlite"
            with closing(sqlite3.connect(path)) as db:
                db.execute("CREATE TABLE operations(label TEXT PRIMARY KEY, request BLOB NOT NULL)")
                db.execute("INSERT INTO operations VALUES(?,?)", ("old:capture", b'{"method":"capturePage"}'))
                db.commit()
                for i in range(511):
                    baseline_evidence.reserve_page(db, f"phase:capture:public:{i}")
            with closing(sqlite3.connect(path)) as db:
                baseline_evidence.reserve_page(db, "old:capture")
                baseline_evidence.reserve_page(db, "phase:capture:public:510")
                with self.assertRaisesRegex(HarnessError, "CaptureReservationExhausted"):
                    baseline_evidence.reserve_page(db, "phase:capture:public:512")

    def test_commit_reference_survives_replacement_and_failure_history(self):
        with sqlite3.connect(":memory:") as db:
            db.executescript("""
                CREATE TABLE memory_heads(agent_id TEXT,revision INTEGER,compacted_through INTEGER,summary_source_id TEXT);
                CREATE TABLE memory_jobs(id TEXT PRIMARY KEY,agent_id TEXT,expected_head_revision INTEGER,
                    compacted_through INTEGER,status TEXT,failure TEXT,generation INTEGER);
                CREATE TABLE memory_sources(id TEXT PRIMARY KEY,job_id TEXT,kind TEXT,text TEXT,content_hash TEXT);
            """)
            db.executescript(SCHEMA.read_text(encoding="utf8"))
            db.execute("INSERT INTO memory_heads VALUES('a',0,0,NULL)")
            for n in (1,2):
                db.execute("INSERT INTO memory_jobs VALUES(?,?,?,?,'Ready',NULL,1)",(str(n),'a',n-1,n))
                db.execute("INSERT INTO memory_sources VALUES(?,?,'Staging',?,?)",(str(n),str(n),'本文'+str(n),'hash'))
                db.execute("UPDATE memory_jobs SET status='ResultMissing',failure='Timeout' WHERE id=?",(str(n),))
                db.execute("UPDATE memory_heads SET revision=?,compacted_through=?,summary_source_id=?",(n,n,str(n)))
                db.execute("UPDATE memory_jobs SET status='Committed',failure=NULL WHERE id=?",(str(n),))
            self.assertEqual(db.execute("SELECT s.text FROM experiment_committed_memory c JOIN memory_sources s ON s.id=c.source_id ORDER BY revision").fetchall(), [('本文1',),('本文2',)])
            self.assertEqual(db.execute("SELECT count(*) FROM experiment_memory_failures").fetchone()[0],2)
            with self.assertRaises(sqlite3.IntegrityError):
                db.execute("UPDATE memory_sources SET text='changed' WHERE id='1'")
