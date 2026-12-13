import json
import unittest

from fact_b2_confirmation import (B2_PROMPT, ORDER, ContractFailure, SourceBoundary,
                                  parse_b2, can_advance)
from fact_extraction import PROMPT, choose, parse
from hybrid import Candidate, units


class B2Tests(unittest.TestCase):
    def setUp(self):
        self.pool = [Candidate(f'E{i:03}', i, 0, 'input', False) for i in (10, 11, 12)]
        self.items = [['first',['E011','E010'],5],['second',['E010'],4]]

    def test_strictly_separate_formats(self):
        self.assertEqual(PROMPT.splitlines()[:-1], B2_PROMPT.splitlines()[:-1])
        raw = json.dumps({'items': self.items})
        facts, unreferenced = parse_b2(raw, self.pool, 'stop')
        self.assertEqual(unreferenced, ('E012',))
        self.assertEqual(facts[0].sources, ('E010','E011'))
        with self.assertRaises(ValueError):
            parse(raw, self.pool)
        for invalid in (raw[:-1], '{"items":[],"items":[]}',
                        json.dumps({'items':self.items,'omitted':['E012']})):
            with self.subTest(raw=invalid), self.assertRaises(ContractFailure):
                parse_b2(invalid, self.pool, 'stop')
        with self.assertRaises(ContractFailure):
            parse_b2(raw, self.pool, 'length')
        for method in ('H1','H-size'):
            body, selected = choose(facts, method, 10)
            self.assertEqual((body, selected), choose(facts, method, 10))
            self.assertLessEqual(units(body),10)

    def test_structure_vs_source_boundary(self):
        for ids in ([], ['E010','E010'], [1]):
            with self.subTest(ids=ids), self.assertRaises(ContractFailure):
                parse_b2(json.dumps({'items':[['f',ids,1]]}), self.pool, 'stop')
        for unknown in ('E001','E999','M004'):
            with self.subTest(unknown=unknown), self.assertRaises(SourceBoundary):
                parse_b2(json.dumps({'items':[['f',[unknown],1]]}), self.pool, 'stop')
        with self.assertRaises(ContractFailure):
            parse_b2(json.dumps({'items':[['f',['E010'],True]]}), self.pool, 'stop')

    def test_progress(self):
        self.assertEqual(ORDER, ('A1','A2','A3','B1','B2','B3','S61'))
        self.assertTrue(can_advance('A2', {'A1':False}))
        self.assertFalse(can_advance('A3', {'A1':False,'A2':False}))
        self.assertFalse(can_advance('B1', {'A1':True,'A2':False,'A3':False}))
        self.assertTrue(can_advance('S61', dict.fromkeys(ORDER[:-1],True)))
