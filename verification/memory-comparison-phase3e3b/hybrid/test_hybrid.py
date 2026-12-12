import os
import unittest
from pathlib import Path
import hybrid

class HybridTests(unittest.TestCase):
    @unittest.skipUnless(os.environ.get('MEDERIUM_RESEARCH_ROOT'), 'fixed artifacts are outside Git')
    def test_fixed(self):
        first, candidates, e1 = hybrid.freeze(Path(os.environ['MEDERIUM_RESEARCH_ROOT']))
        self.assertEqual([84, 83, 101], [sum(not x.parent for x in v) for v in candidates.values()])
        self.assertEqual(e1['max_output_tokens'], 8000)
        self.assertEqual(e1['reasoning'], {'effort': 'none'})
        self.assertEqual({*first}, {'P1','P2','P3'})

    def test_contract(self):
        candidates = hybrid.partition('', ['a','b'], 0, 2)
        self.assertEqual(hybrid.ratings('{"items":[{"id":"E001","importance":1},{"id":"E002","importance":5}]}', candidates), {'E001':1,'E002':5})
        for data in ['{}', '{"items":[]}', '{"items":[{"id":"E003","importance":3}]}',
                     '{"items":[{"id":"E001","importance":true}]}',
                     '{"items":[{"id":"E001","importance":6}]}',
                     '{"items":[{"id":"E001","importance":1.0}]}',
                     '{"items":[{"id":"E001","importance":1},{"id":"E001","importance":2}]}',
                     '{"items":[', '{} trailing', '{"items":[],"items":[]}']:
            with self.subTest(data=data), self.assertRaises(ValueError):
                hybrid.ratings(data, candidates)
        with self.assertRaises(ValueError):
            hybrid.ratings('{"items":[]}', [])

    def test_partition_and_selection(self):
        parent = '一段。次。\n\n別段。'
        rows = hybrid.partition(parent, ['past','selected','future'], 1, 2)
        self.assertEqual(''.join(x.text for x in rows if x.parent), parent)
        self.assertEqual([x.id for x in rows if not x.parent], ['E002'])
        self.assertEqual(rows[-1].text, 'selected')
        picks = hybrid.select(rows, 'B0', budget=100)
        self.assertEqual(picks, hybrid.select(list(reversed(rows)), 'B0', budget=100))
        self.assertEqual(len(picks), len(rows))
        self.assertEqual(hybrid.select(rows, 'B1', budget=0), [])
        self.assertLessEqual(hybrid.units(hybrid.render(hybrid.select(rows, 'B4', budget=4))), 4)
        repeats = hybrid.partition('', ['same','same'], 0, 2)
        self.assertEqual(len(hybrid.select(repeats, 'B0')), 1)

    def test_usage(self):
        self.assertEqual(hybrid.usage({'usage':{'input_tokens':5,'output_tokens':4,'total_tokens':9}}), (5,4,9,None))
        with self.assertRaises(ValueError):
            hybrid.usage({'usage':{'input_tokens':5,'output_tokens':4,'total_tokens':10}})

if __name__ == '__main__':
    unittest.main()
