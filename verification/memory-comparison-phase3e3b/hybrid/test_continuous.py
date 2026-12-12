import unittest

from continuous import CYCLE, Memory, commit, job, load_state, remember, score, snapshot
from hybrid import units


class ContinuousTests(unittest.TestCase):
    def stage(self, texts, short=12):
        state = Memory()
        for text in texts:
            state = remember(state, text)
        return state, job(state, short)

    def test_empty_and_natural_prefix(self):
        before = Memory()
        self.assertIsNone(job(before,12))
        before, pending = self.stage(['あ'*8,'い'*8])
        self.assertEqual(pending.turns,(1,))
        self.assertEqual(snapshot(before)['long_units'],0)
        after = commit(before,pending,'{"items":[{"id":"E001","importance":5}]}',100)
        self.assertEqual(after.frontier,1)
        self.assertEqual(snapshot(after)['short_units'],6)
        self.assertEqual(load_state(snapshot(after)),after)

    def test_forgetting_and_relearning(self):
        s,p = self.stage(['あ'*8,'い'*8])
        s = commit(s,p,'{"items":[{"id":"E001","importance":5}]}',8)
        s = remember(s,'あ'*8)
        p = job(s,12)
        self.assertEqual([row.id for row in p.pool],['E001','E002'])
        s = commit(s,p,'{"items":[{"id":"E001","importance":1},{"id":"E002","importance":5}]}',8)
        s = remember(s,'う'*8)
        p = job(s,12)
        self.assertEqual([row.id for row in p.pool],['E002','E003'])
        self.assertEqual(p.pool[-1].text,'あ'*8)
        s = commit(s,p,'{"items":[{"id":"E002","importance":4},{"id":"E003","importance":5}]}',100)
        self.assertEqual(s.frontier,3)

    def test_reinputs_exact_block_and_id(self):
        s,p = self.stage(['語る。晴「本人が受取」','次の経験です。'], 14)
        s = commit(s,p,'{"items":[{"id":"E001","importance":5}]}',100)
        parent = s.long[0]
        s = remember(s,'新しい話題です。' * 2)
        p = job(s,14)
        self.assertEqual(p.pool[0].id,parent.id)
        self.assertEqual(p.pool[0].text,parent.text)
        self.assertTrue(p.pool[0].parent)

    def test_invalid_response_and_capacity_failure_preserve_state(self):
        from unittest.mock import patch
        s,p = self.stage(['あ'*8,'い'*8])
        before = snapshot(s)
        with self.assertRaises(ValueError):
            commit(s,p,'{"items":[]}',100)
        with patch('continuous.select',return_value=list(p.pool)), self.assertRaises(ValueError):
            commit(s,p,'{"items":[{"id":"E001","importance":5}]}',1)
        self.assertEqual(snapshot(s),before)

    def test_persisted_state_rejects_missing_pending_experience(self):
        state, _ = self.stage(['あ'*8,'い'*8])
        forged = snapshot(state)
        forged['short'].pop()
        with self.assertRaises(ValueError):
            load_state(forged)

    def test_run_limit_stops_before_observer_or_send(self):
        from continuous_run import MAX_CALLS, Observer
        from run import stamp
        observer = object.__new__(Observer)
        observer.count, observer.total, observer.origin = MAX_CALLS, 0, stamp()
        with self.assertRaisesRegex(ValueError,'experiment limit'):
            observer.evaluate(1,None,None)

    def test_score_uses_current_input_and_restatement(self):
        rows = [{'id':'state','source':[1,2],'category':'状態更新'},
                {'id':'other','source':[3],'category':'保持必須'}]
        self.assertEqual(score(rows,{1,2},2)[0]['grade'],1)
        self.assertEqual(score(rows,{1},2)[0]['grade'],.5)
        self.assertEqual(score(rows,{2},2)[0]['grade'],1)
        self.assertIsNone(score(rows,{1},2)[1]['grade'])
        self.assertEqual(CYCLE['reading'],(300,(114,172,226,283)))
