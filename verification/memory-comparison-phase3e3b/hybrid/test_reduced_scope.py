from pathlib import Path
import os
import unittest

from reduced_scope import can_send, fixed_input, maximal_prefix, measure


class ReducedScopeTests(unittest.TestCase):
    def test_prefix_stops_before_non_fitting_block(self):
        self.assertEqual(maximal_prefix([{'text':'abcde'},{'text':'abcde'},{'text':'a'}],3),1)
        self.assertEqual(maximal_prefix([{'text':'abcde'},{'text':'a'}],3),2)

    def test_resource_ceiling(self):
        self.assertTrue(can_send(2,59999,2980))
        self.assertFalse(can_send(3,0,1))
        self.assertFalse(can_send(0,60000,1))
        self.assertFalse(can_send(0,0,3010))

    def test_capacity_and_literal_metrics(self):
        parent='first sentence covers a promise。another long sentence'
        self.assertEqual(measure('x'*16001,parent)['capacity_pass'],False)
        self.assertEqual(measure('x'*16000,parent)['capacity_pass'],True)
        self.assertEqual(measure('first sentence covers a promise',parent)['parent_literal'],[1,2])

    @unittest.skipUnless(os.environ.get('MEDERIUM_RESEARCH_ROOT'),'fixed isolated fixtures required')
    def test_full_material_and_denominators(self):
        wire, cut, metadata = fixed_input(Path(os.environ['MEDERIUM_RESEARCH_ROOT']))
        self.assertEqual((metadata['last'],metadata['selected_units'],metadata['next_units']),(214,1970,2002))
        self.assertEqual(len(cut['retained_short']),160)
        self.assertEqual(metadata['remaining_short_units'],6057)
        rows=cut['rubric']
        self.assertTrue(all(max(r['evidence_turns'],default=0)<=214
                            for r in rows if r['scope'] in ('input','combined')))
        self.assertTrue(all(max(r['evidence_turns'])>214 for r in rows if r['scope']=='short'))
        self.assertEqual(wire['max_output_tokens'],8000)
