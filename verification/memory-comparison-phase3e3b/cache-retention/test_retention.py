import unittest

from extract import Block, render, units
from retention import Event, History, Settings, choose, replay


class RetentionTests(unittest.TestCase):
    def setUp(self):
        self.blocks = [Block(i, 0, str(i) * 15) for i in range(1, 9)]
        self.cfg = Settings(short=10, long=6, half_life=10)
        self.first = self.blocks[0]

    def test_empty_and_tie(self):
        cfg = self.cfg
        self.assertEqual(choose([], [], {}, 10, "B11", cfg), [])
        for contenders in (self.blocks[:2], self.blocks[:2][::-1]):
            self.assertEqual(choose([], contenders, {}, 10, "B11", cfg), [self.blocks[1]])

    def test_decay_and_distinct_turns(self):
        state = History().touch(8, 10).touch(8, 10).touch(18, 10)
        self.assertEqual((state.count, state.last), (2, 18))
        self.assertAlmostEqual(state.at(28, 10), .75)
        self.assertIsNone(History().last)
        early = History().touch(2, 10).touch(3, 10).touch(4, 10)
        late = History().touch(24, 10)
        stats = {self.first.key: early, self.blocks[1].key: late}
        self.assertEqual(choose([], self.blocks[:2], stats, 25, "B11", self.cfg), [self.first])
        self.assertEqual(choose([], self.blocks[:2], stats, 25, "B12", self.cfg), [self.blocks[1]])

    def test_capacity_includes_wrapper_and_separator(self):
        first, second = self.blocks[:2]
        boundary = units(render([first, second]))
        for method in ("B10", "B11", "B12", "B13", "B14", "B15"):
            cfg = Settings(short=10, long=boundary-1)
            oversized = Block(3, 0, "あ" * 100)
            kept = choose([], [first, second, oversized], {}, 10, method, cfg)
            self.assertLessEqual(units(render(kept)), cfg.long)
            self.assertNotIn(oversized, kept)
            self.assertEqual(len(kept), 1)
            self.assertEqual(choose([], [oversized], {}, 10, method, cfg), [])

    def test_admission_can_reject_or_replace(self):
        old, new = self.blocks[:2]
        steps = {old.key: History().touch(4, 10).touch(5, 10)}
        self.assertEqual(choose([old], [new], steps, 5, "B15", self.cfg), [old])
        self.assertEqual(choose([old], [new], {new.key: steps[old.key]}, 5, "B15", self.cfg), [new])

    def test_miss_no_restore_relearning_and_no_future_effect(self):
        source = self.blocks + [Block(9, 0, self.first.text)]
        trials = [Event(3, "a", (1,)), Event(8, "a", (1,)), Event(9, "a", (9,))]
        result = replay(source, trials, "B10", self.cfg, "a")
        self.assertEqual([r["hit"] for r in result["refs"]], ["complete", "miss", "complete"])
        self.assertTrue(all(1 not in job["long_ids"] for job in result["jobs"] if job["turn"] >= 8))
        previous = replay(source, trials[:1], "B10", self.cfg, "a")
        self.assertEqual(result["jobs"][0]["hash"], previous["jobs"][0]["hash"])
        self.assertEqual(result, replay(source, trials, "B10", self.cfg, "a"))
        with self.assertRaises(ValueError):
            replay(source, [Event(1, "a", (2,))], "B10", self.cfg, "a")

    def test_other_resident_use_and_partial_hit(self):
        events = [Event(1, "b", (1,)), Event(2, "a", (1, 2)), Event(8, "a", (1, 8))]
        result = replay(self.blocks, events, "B10", self.cfg, "a")
        self.assertEqual([r["hit"] for r in result["refs"]], ["complete", "partial"])
        self.assertEqual(result, replay(self.blocks, events[1:], "B10", self.cfg, "a"))

    def test_only_old_state_remaining_is_a_distinct_result(self):
        from retention import state_pair
        self.assertEqual(state_pair({1}, 1, 2), "stale")
        self.assertEqual(state_pair({2}, 1, 2), "current_only")
        self.assertEqual(state_pair(set(), 1, 2), "missing")


    def test_rejects_nonchronological_experience_order(self):
        with self.assertRaises(ValueError):
            replay(self.blocks[::-1], [], "B10", self.cfg, "a")
