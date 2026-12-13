import itertools
import os
from pathlib import Path
import unittest

from fact_extraction import Fact, arrange
from fact_selection import choose_knapsack, frozen
from hybrid import render, units


def fact(text, level, turn):
    return Fact(text,(f'E{turn:03}',),level,turn)


def brute_force(facts, limit):
    rows, values = arrange(facts)
    best = (-1,0,())
    chosen = []
    for count in range(len(rows)+1):
        for group in itertools.combinations(rows,count):
            if len({row.text.strip() for row in group})!=len(group):
                continue
            rendered = render(group)
            if units(rendered)>limit:
                continue
            score = sum(values[row.id].importance for row in group)
            key = (score,-len(rendered.encode()),tuple(row in group for row in rows))
            if key>best:
                best,chosen=key,group
    return render(chosen),[values[row.id] for row in chosen]


class KnapsackTests(unittest.TestCase):
    def test_exact_against_exhaustive_utf8_costs(self):
        facts = [fact('紙',4,1),fact('鍵',3,2),fact('🚩',3,3),
                 fact('大きい紙',5,4),fact('no',2,5)]
        for limit in range(16):
            with self.subTest(limit=limit):
                result = choose_knapsack(facts,limit)
                self.assertEqual(result,brute_force(facts,limit))
                self.assertLessEqual(units(result[0]),limit)

    def test_tie_break_cost_then_earliest_id(self):
        facts = [fact('long word',4,1),fact('a',4,2),fact('b',4,3)]
        self.assertEqual(choose_knapsack(facts,3)[1],[facts[1]])
        self.assertEqual(choose_knapsack(facts[::-1],3),choose_knapsack(facts,3))

    def test_duplicate_with_different_cost_and_value(self):
        # Legacy dedup normalizes surrounding whitespace even though the E10-B
        # output parser normally rejects it. Keep at most one alternative.
        facts = [fact(' a ',5,1),fact('a',4,2),fact('語',4,3)]
        for limit in range(12):
            self.assertEqual(choose_knapsack(facts,limit),brute_force(facts,limit))

    def test_fixed_sources_and_three_controls(self):
        root=os.environ.get('MEDERIUM_RESEARCH_ROOT')
        if not root:
            self.skipTest('fixed artifacts are outside Git')
        facts,case,controls,_=frozen(Path(root))
        self.assertEqual(len(facts),127)
        self.assertEqual(set(controls),{'H1','H1-R','H1-D'})
        self.assertEqual(set(case['pool'][0].id[:1]),{'E'})
        allowed={r.id for r in case['pool']}
        body, selected=choose_knapsack(facts,4000)
        self.assertTrue(all(x in facts and set(x.sources)<=allowed for x in selected))
        self.assertFalse(any(x.turn>268 for x in selected))
        self.assertEqual(len({x.text.strip() for x in selected}),len(selected))
        self.assertLessEqual(units(body),4000)
