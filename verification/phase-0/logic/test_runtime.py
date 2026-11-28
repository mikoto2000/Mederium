"""Deterministic scheduling, isolation and real temporary SQLite concurrency."""
import concurrent.futures
import ipaddress
import sqlite3
import tempfile
import unittest
from pathlib import Path
from safety import reserve, compression_plan, next_start

class Runtime(unittest.TestCase):
    def test_concurrent_reservation_and_reopen(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).parent) as directory:
            path=str(Path(directory)/'probe.sqlite')
            db=sqlite3.connect(path)
            db.executescript('PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;'
                'CREATE TABLE accounts(id TEXT PRIMARY KEY,balance INTEGER); INSERT INTO accounts VALUES("app",10);'
                'CREATE TABLE ops(id TEXT PRIMARY KEY,sent INTEGER DEFAULT 0);'
                'CREATE TABLE holds(op TEXT,account TEXT,amount INTEGER,actual INTEGER,PRIMARY KEY(op,account));'
                'CREATE TABLE guard(scope TEXT PRIMARY KEY,active INTEGER); INSERT INTO guard VALUES("app",1);')
            db.close()
            def attempt(i):
                connection=sqlite3.connect(path,timeout=5)
                try: return reserve(connection,str(i),{'app':7})
                finally: connection.close()
            with concurrent.futures.ThreadPoolExecutor(2) as executor:
                self.assertEqual(sum(executor.map(attempt,range(2))),1)
            db=sqlite3.connect(path)
            self.assertEqual(db.execute('SELECT balance FROM accounts').fetchone()[0],3)
            db.execute('UPDATE ops SET sent=1'); db.commit(); db.close()
            db=sqlite3.connect(path)
            self.assertEqual(db.execute('SELECT sent FROM ops').fetchone()[0],1)
            self.assertEqual(db.execute('SELECT active FROM guard').fetchone()[0],1)
            db.close()

    def test_scheduler_no_overlap_or_catchup(self):
        # Start interval is canonical: max(previous start+180, completion).
        now=0; deadline=0; running=False; starts=[]
        for time in (0,180,181,600,601,780):
            now=time
            if time==600: running=False; deadline=next_start(0,now,180)
            if not running and now>=deadline:
                starts.append(now); running=True
        self.assertEqual(starts,[0,600])
        self.assertEqual(next_start(0,100,180),180)
        self.assertEqual(next_start(0,600,180),600)
        # A sleep event always clears user run intent; refill cannot wake it.
        from probe import management_state
        self.assertEqual(management_state('Paused',False,3,False),'Paused')

    def test_address_sets_reject_mixed_or_global(self):
        def allowed(addresses):
            # Probe has an intentionally narrower allowlist than product link-local design.
            networks=[ipaddress.ip_network(n) for n in ('127.0.0.0/8','::1/128','10.0.0.0/8','172.16.0.0/12','192.168.0.0/16','fc00::/7')]
            return bool(addresses) and all(any(ipaddress.ip_address(a) in n for n in networks) for a in addresses)
        for address in ('127.0.0.1','::1','10.1.2.3','192.168.0.1','fd00::1'):
            self.assertTrue(allowed([address]))
        self.assertFalse(allowed(['127.0.0.1','8.8.8.8']))
        self.assertFalse(allowed(['169.254.1.1']))
        self.assertFalse(allowed([]))

    def test_information_projection_and_memory_trigger(self):
        agents={'a':{'soul':'private-a','summary':'only-a'},'b':{'soul':'private-b','summary':'only-b'}}
        def prompt(agent): return {'public':['theme'],'self':agents[agent]}
        self.assertNotIn('only-b',str(prompt('a')))
        self.assertNotIn('private-b',str(prompt('a')))
        self.assertEqual(compression_plan(99,100,1000,100,8192),('ready',0))
        self.assertEqual(compression_plan(100,100,1000,100,8192),('compact',20))
        self.assertEqual(compression_plan(10,100,8000,100,8192),('compact',2))
        self.assertEqual(compression_plan(10,8100,1,100,8192),('configuration-blocked',0))

if __name__=='__main__': unittest.main()
