import os
from pathlib import Path
import unittest

from fact_confirmation import budgets, freeze_confirmation, possible


class ConfirmationTests(unittest.TestCase):
    def test_group_gates(self):
        self.assertTrue(possible('B3',{'B1':False,'B2':True}))
        self.assertFalse(possible('B3',{'B1':False,'B2':False}))
        self.assertTrue(possible('A1',{'B1':False,'B2':True,'B3':True}))
        self.assertFalse(possible('S61',{'B1':True,'B2':True,'B3':True,'A1':False,'A2':True,'A3':False}))

    def test_limits(self):
        self.assertTrue(budgets(6,153999,6000))
        for args in ((7,0,0),(6,154000,0),(6,0,6700)):
            self.assertFalse(budgets(*args))

    def test_fixed_materials(self):
        path=os.getenv('MEDERIUM_RESEARCH_ROOT')
        if not path:
            self.skipTest('requires protected research artifacts')
        sources=freeze_confirmation(Path(path))
        self.assertEqual({k:len(v['pool']) for k,v in sources.items()},{'B':178,'A':190,'S6':96})
        self.assertEqual([len(sources[m]['rubric']) for m in ('B','A','S6')],[103,106,9])
        for case in sources.values():
            self.assertEqual(case['wire']['max_output_tokens'],8000)
            self.assertEqual(case['wire']['reasoning'],{'effort':'none'})
