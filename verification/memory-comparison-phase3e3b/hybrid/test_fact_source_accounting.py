import json
import os
from pathlib import Path
import unittest

from fact_extraction import choose, parse
from fact_source_accounting import diagnose, saved_a1
from hybrid import Candidate, units


class SourceAccountingTests(unittest.TestCase):
    def setUp(self):
        self.pool = [Candidate(f'E{i:03}', i, 0, 'input', False) for i in (10, 11, 12)]
        self.items = [['first', ['E011', 'E010'], 5], ['second', ['E010'], 4]]

    def diagnose(self, items, omitted, finish='stop'):
        return diagnose(json.dumps({'items': items, 'omitted': omitted}), self.pool, finish)

    def test_shared_and_multiple_citations_stable(self):
        raw = json.dumps({'items': self.items, 'omitted': []})
        with self.assertRaisesRegex(ValueError, 'source accounting'):
            parse(raw, self.pool)
        result = self.diagnose(self.items, [])
        self.assertEqual(result, diagnose(raw, list(reversed(self.pool)), 'stop'))
        self.assertEqual(result.referenced, ('E010', 'E011'))
        self.assertEqual(result.unreferenced, ('E012',))
        self.assertEqual(result.unreported, ('E012',))
        self.assertEqual(result.facts[0].sources, ('E010', 'E011'))

    def test_explicit_list_preserved_without_repair_of_original(self):
        result = self.diagnose([self.items[1]], ['E012'])
        self.assertEqual(result.declared_omitted, ('E012',))
        self.assertEqual(result.unreferenced, ('E011', 'E012'))
        self.assertEqual(result.unreported, ('E011',))

    def test_keeps_other_validation(self):
        for sources in ([], ['E020'], ['E009'], ['E010', 'E010'], [[]]):
            with self.subTest(sources=sources), self.assertRaisesRegex(ValueError, 'invalid source'):
                self.diagnose([['text', sources, 5]], [])
        for omitted in (['E010'], ['E012','E012'], ['E013'], [[]]):
            with self.subTest(omitted=omitted), self.assertRaisesRegex(ValueError, 'source accounting'):
                self.diagnose(self.items, omitted)
        for weight in (True, 0, 6, 2.5):
            with self.subTest(weight=weight), self.assertRaisesRegex(ValueError, 'importance'):
                self.diagnose([['text', ['E010'], weight]], [])
        with self.assertRaises(json.JSONDecodeError):
            diagnose('{"items":[', self.pool, 'stop')
        with self.assertRaisesRegex(ValueError, 'finish'):
            self.diagnose(self.items, [], finish='length')
        with self.assertRaisesRegex(ValueError, 'envelope'):
            diagnose(json.dumps({'items': self.items}), self.pool, 'stop')

    @unittest.skipUnless(os.environ.get('MEDERIUM_RESEARCH_ROOT'), 'isolated artifacts required')
    def test_frozen_a1_is_rejected_only_by_old_source_accounting(self):
        result, _ = saved_a1(Path(os.environ['MEDERIUM_RESEARCH_ROOT']))
        self.assertEqual((len(result.facts), len(result.referenced)), (173, 175))
        self.assertEqual(result.unreported, ('E192',))
        for method in ('H1', 'H-size'):
            body, selected = choose(result.facts, method)
            self.assertTrue(selected)
            self.assertLessEqual(units(body), 4000)
            self.assertEqual((body, selected), choose(result.facts, method))
