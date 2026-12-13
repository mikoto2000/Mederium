import unittest
from fact_extraction import choose, parse, freeze_material
from hybrid import Candidate, units

POOL = [Candidate('E001',1,0,'一',False),Candidate('E002',2,0,'二',False)]
GOOD = '{"items":[["約束した。",["E001"],5],["取り消した。",["E001","E002"],4]],"omitted":[]}'

class ExtractionTests(unittest.TestCase):
    def test_multiple_facts_per_source(self):
        facts, omitted = parse(GOOD, POOL)
        self.assertEqual(len(facts),2)
        self.assertEqual(facts[1].sources,('E001','E002'))
        self.assertEqual(omitted,())

    def test_reject_malformed_and_out_of_scope(self):
        for raw in (GOOD[:-1],GOOD+'a',GOOD.replace('E002','E268'),
                    GOOD.replace('],5','],true'),GOOD.replace('],5','],6'),
                    GOOD.replace('"omitted":[]','"omitted":["E001"]'),
                    GOOD.replace(',"E002"',''), GOOD.replace('],5','],5.0'),
                    GOOD.replace('["E001"],5','["E001","E001"],5'),
                    GOOD.replace('"items":','"extra":0,"items":')):
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                parse(raw,POOL)

    def test_omission_and_duplicate_handling(self):
        facts, omitted = parse('{"items":[["事実",["E001"],5],["事実",["E001"],4]],"omitted":["E002"]}',POOL)
        self.assertEqual(omitted,('E002',))
        body, kept = choose(facts,'H1',4000)
        self.assertEqual(len(kept),1)
        self.assertEqual(body.count('事実'),1)
        self.assertEqual(choose(facts[::-1],'H1',4000),(body,kept))
        self.assertLessEqual(units(body),4000)
        self.assertEqual(choose(facts,'H1',1),('',[]))

    def test_fixed_materials(self):
        import os
        from pathlib import Path
        root=os.environ.get('MEDERIUM_RESEARCH_ROOT')
        if not root:
            self.skipTest('fixed artifacts are outside Git')
        cases=freeze_material(Path(root))
        self.assertEqual(len(cases['B']['pool']),178)
        self.assertEqual(len(cases['A']['rubric']),106)
        self.assertEqual(sum(r['category']=='保持必須' for r in cases['B']['rubric']),38)
        self.assertEqual(sum(r['category']=='状態更新' for r in cases['B']['rubric']),40)

    def test_stage_order_skips_nothing_and_requires_bound_quality_review(self):
        import json
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from fact_run import allowed
        with TemporaryDirectory() as directory:
            root = Path(directory)
            allowed('B1',{},root)
            with self.assertRaises(ValueError):
                allowed('A1',{},root)
            (root/'B1').mkdir()
            result = {'B1':{'status':'completed','candidate_sha':'fixed'}}
            gate = {'retention':35,'updates':38,'critical_all_correct':True,
                    'major_error_count':0,'candidate_sha':'fixed'}
            path = root/'B1'/'gate.json'
            path.write_text(json.dumps(gate),encoding='utf-8')
            allowed('A1',result,root)
            for bad in ({'retention':22},{'major_error_count':1},{'candidate_sha':'other'}):
                path.write_text(json.dumps(gate|bad),encoding='utf-8')
                with self.assertRaises(ValueError):
                    allowed('A1',result,root)
