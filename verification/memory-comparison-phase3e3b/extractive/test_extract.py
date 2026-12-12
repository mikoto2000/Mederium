import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from extract import Block, batches, render, select, units, verified_bytes, make_blocks

def b(n, text, speaker=None):
    return Block(n, 0, text, speaker=speaker)

class ExtractTests(unittest.TestCase):
    def test_empty_and_exact(self):
        for method in ("B0", "B1", "B2", "B3", "B4"):
            self.assertEqual(select([], method, 4)[0], [])
            a = [b(1, "a")]
            self.assertEqual(select(a, method, units(render(a)))[0], a)
        self.assertEqual(batches([], "B0", 4, 1)[0], [])

    def test_budget_never_truncates_and_can_skip_large(self):
        items = [b(1, "短"), b(2, "長"*20)]
        self.assertEqual(select(items, "B0", units(render(items[:1])))[0], items[:1])
        self.assertEqual(select(items[1:], "B0", 1)[0], [])

    def test_metadata_and_separator_cost(self):
        items = [b(1, "ab", "話者"), b(2, "字", "主体")]
        bound = len(render(items).encode()) // 4
        if len(render(items).encode()) % 4 == 0:
            bound -= 1
        result, _ = select(items, "B0", bound)
        self.assertEqual(len(result), 1)
        self.assertLessEqual(units(render(result)), bound)
        self.assertIn("主体", render(result))
        self.assertIn("2", render(result))

    def test_utf8(self):
        self.assertEqual([units(t) for t in ("", "日a", "😀a", "é日本")], [0, 1, 2, 2])

    def test_repetition_chronology_and_stable_tie(self):
        a = [b(2, "反復"), b(1, "反復")]
        self.assertEqual(select(a, "B1", 100)[0], list(reversed(a)))
        self.assertEqual(select(a, "B3", units(render(a[:1])))[0], a[1:])

    def test_state_and_units(self):
        row = {"turn": 2, "events":[{"speaker":"甲","text":"渡す約束。中止した。"},{"speaker":"乙","text":"本人は未確認。"}]}
        u3 = make_blocks([row], "U3")
        self.assertEqual(len(u3), 1)
        self.assertIn("中止した。",render(u3))
        self.assertIn("乙",render(u3))
        self.assertEqual(len(make_blocks([row], "U2")),2)
        self.assertEqual(len(make_blocks([row], "U1")),3)

    def test_capacity_and_no_resurrection(self):
        source=[b(n,"約束取消") for n in range(1,21)]
        jobs, checkpoints, _ = batches(source, "B0", 6, 5)
        self.assertTrue(jobs)
        prior=set()
        for job in jobs:
            keys={tuple(k) for k in job["kept"]}
            self.assertTrue(all(job["from"] <= k[0] <= job["frontier"] or k in prior for k in keys))
            self.assertLessEqual(job["units"],5)
            prior=keys
        self.assertEqual(len(checkpoints),20)

    def test_minimal_prefix(self):
        source=[b(n,"あ"*c) for n,c in enumerate([3,2,2,3],1)]
        jobs,_,_ = batches(source,"B0",6,99)
        self.assertEqual(jobs[0]["frontier"],2)
        self.assertEqual(jobs[0]["after_short"],2)

    def test_manifest_rejects_changed_material(self):
        with TemporaryDirectory(dir=Path.cwd()) as tmp:
            p=Path(tmp)/"series"
            p.write_bytes(b"before")
            h=hashlib.sha256(b"before").hexdigest()
            self.assertEqual(verified_bytes(p,h),b"before")
            p.write_bytes(b"changed")
            with self.assertRaises(ValueError):
                verified_bytes(p,h)

if __name__ == "__main__":
    unittest.main()
