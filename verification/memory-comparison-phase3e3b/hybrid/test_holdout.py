import os
from pathlib import Path
import unittest

from holdout import audit, material
from hybrid import render, select, units


@unittest.skipUnless(os.environ.get('MEDERIUM_RESEARCH_ROOT'), 'fixed artifacts are outside Git')
class HoldoutTests(unittest.TestCase):
    def test_frozen_material_and_audit(self):
        root = Path(os.environ['MEDERIUM_RESEARCH_ROOT'])
        pool = material(root)
        self.assertEqual(len(pool),96)
        self.assertIn('真琴:',pool[2].text)
        self.assertGreater(units(render(pool)),4000)
        selected = select(pool,'B4')
        record = {'kept':[row.id for row in selected], 'body':render(selected)}
        result = audit(root,record)
        self.assertEqual((result['denominator'],len(result['negatives'])),(8,6))
        self.assertLessEqual(result['units'],4000)
        with self.assertRaises(ValueError):
            audit(root,record | {'body': '\n'})
