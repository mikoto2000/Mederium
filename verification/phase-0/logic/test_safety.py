"""Small disposable models: passing these does not certify a product adapter."""
import hashlib
import io
import json
import sqlite3
import tempfile
import unittest
import zipfile
from pathlib import Path
from safety import reserve, settle, fragments, publish, validate_zip, permitted, apply

class Safety(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(':memory:')
        self.db.executescript('CREATE TABLE accounts(id TEXT PRIMARY KEY, balance INTEGER);'
            'INSERT INTO accounts VALUES("app",10),("world",5),("agent",3);'
            'CREATE TABLE ops(id TEXT PRIMARY KEY, sent INTEGER DEFAULT 0);'
            'CREATE TABLE holds(op TEXT, account TEXT, amount INTEGER, actual INTEGER, PRIMARY KEY(op,account));')

    def test_atomic_reservation_and_duplicate(self):
        self.assertFalse(reserve(self.db,'bad',{'app':2,'world':6}))
        self.assertEqual(self.db.execute('SELECT sum(balance) FROM accounts').fetchone()[0],18)
        self.assertTrue(reserve(self.db,'x',{'app':4,'world':4,'agent':1}))
        self.assertFalse(reserve(self.db,'x',{'app':4}))
        self.assertEqual(self.db.execute('SELECT balance FROM accounts WHERE id="app"').fetchone()[0],6)

    def test_partial_settlement_idempotency(self):
        reserve(self.db,'x',{'app':4,'agent':1})
        self.db.execute('UPDATE ops SET sent=1 WHERE id="x"'); self.db.commit()
        settle(self.db,'x','agent',1); settle(self.db,'x','agent',1)
        self.assertIsNone(self.db.execute('SELECT actual FROM holds WHERE account="app"').fetchone()[0])
        settle(self.db,'x','app',2); settle(self.db,'x','app',2)
        self.assertEqual(self.db.execute('SELECT balance FROM accounts WHERE id="app"').fetchone()[0],8)

    def test_unicode_coverage_and_finite_publish(self):
        text=('推し👩‍💻e\u0301\n'*1000)
        parts=fragments(text,31)
        self.assertEqual(''.join(parts),text)
        self.assertTrue(all(len(p.encode())<=31 for p in parts))
        state={'head':'old','attempt':2,'source':text}
        self.assertFalse(publish(state,1,'late'))
        self.assertFalse(publish(state,2,''))
        self.assertEqual(state['head'],'old')
        self.assertTrue(publish(state,2,'短い要約'))
        self.assertFalse(publish(state,2,'duplicate'))
        self.assertEqual(state['source'],text)

    def test_guard_all_paths_independent_of_lifecycle(self):
        for lifecycle in ('Paused','Stopped','Running','BudgetWaiting','Error'):
            for path in ('start','resume','test','decision','speech','summary','recovery','free'):
                self.assertFalse(permitted(lifecycle,path,True))
        self.assertTrue(permitted('Paused','view',True))
        self.assertTrue(permitted('Stopped','export',True))

    def test_fifo_revisions_and_dependency(self):
        state={'a':0,'b':0}; seen=set()
        self.assertTrue(apply(state,seen,'1','a',0))
        self.assertTrue(apply(state,seen,'2','b',0))
        self.assertFalse(apply(state,seen,'3','a',0))
        self.assertTrue(apply(state,seen,'1','a',0))
        self.assertEqual(state,{'a':1,'b':1})

    def test_archive_validation(self):
        def archive(name,data):
            buf=io.BytesIO()
            with zipfile.ZipFile(buf,'w',zipfile.ZIP_DEFLATED) as z:
                z.writestr(name,data)
            return buf.getvalue()
        payload=b'# WORLD\n'
        manifest={'WORLD.md':hashlib.sha256(payload).hexdigest()}
        self.assertTrue(validate_zip(archive('WORLD.md',payload),manifest))
        for name in ('../secret','/absolute','C:/secret','..\\secret'):
            self.assertFalse(validate_zip(archive(name,payload),{name:hashlib.sha256(payload).hexdigest()}))
        self.assertFalse(validate_zip(archive('WORLD.md',b'changed'),manifest))
        self.assertFalse(validate_zip(archive('WORLD.md',b'a'*2000000),manifest))

if __name__=='__main__': unittest.main()
