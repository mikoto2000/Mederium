import unittest

from continuity_oriented import accept, access, can_send
from continuous import Memory, experience, quality, remember, snapshot


class ContinuityTests(unittest.TestCase):
    def state(self):
        state = remember(remember(Memory(), 'a'*15980), 'e'*20)
        return remember(state, 'b'*16000)

    def test_low_research_score_does_not_block_technical_commit(self):
        state = self.state()
        rubric=[{'id':'missed','source':[1],'category':'保持必須'}]
        # The committed block can be different from the specific scored witness.
        s=remember(remember(remember(Memory(),'x'*20), 'a'*15980), 'b'*16000)
        updated,pending=accept(s,[s.short[1]])
        self.assertFalse(quality('pressure',rubric,updated,pending)['gate'])
        self.assertEqual(updated.frontier,2)
        self.assertEqual(updated.revision,1)
        self.assertEqual(updated.short,s.short[2:])

    def test_rejects_future_duplicate_and_missing_origin_atomically(self):
        state=self.state()
        original=snapshot(state)
        for kept in ([state.short[2]],[experience(4,'future')],[state.short[0],state.short[0]],[]):
            with self.subTest(kept=kept), self.assertRaises(ValueError):
                accept(state,kept)
            self.assertEqual(snapshot(state),original)
        with self.assertRaisesRegex(ValueError,'semantic stop'):
            accept(state,[state.short[0]],major=True)

    def test_old_and_new_branches_are_independent(self):
        state=self.state()
        new,_=accept(state,[state.short[0]])
        self.assertEqual((state.frontier,new.frontier),(0,2))
        self.assertEqual(access(new),({'E001'},{'E003'}))
        self.assertEqual(access(state),(set(),{'E001','E002','E003'}))

    def test_finite_ceiling(self):
        self.assertTrue(can_send(23,479999,13800))
        self.assertFalse(can_send(24,0,0))
        self.assertFalse(can_send(0,480000,0))
        self.assertFalse(can_send(0,0,13900))
