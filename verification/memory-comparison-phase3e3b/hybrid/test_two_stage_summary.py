import json
import os
from pathlib import Path
import unittest

from two_stage_summary import (approved, bound_intermediate, can_send, fixed_plan, final_wire, metric)
from preflight import frame
from hybrid import digest


def wire(segments):
    return {'input':[{'role':'system','content':'source system'},
                     {'role':'user','content':json.dumps({'ownMemorySource':json.dumps({
                         'data':{'segments':segments}, 'sizeGoal':{'targetUnits':3600}})})}]}


class TwoStageTests(unittest.TestCase):
    def test_gate_has_hard_capacity_and_quality(self):
        self.assertTrue(approved(metric('a'*4368,1), {'quality_pass':True}))
        self.assertFalse(approved(metric('a'*4369,1), {'quality_pass':True}))
        self.assertFalse(approved(metric('short',1), {'quality_pass':False}))
        self.assertFalse(approved(metric('a'*16001,2), {'quality_pass':True}))

    def test_intermediate_binding_rejects_wrong_trial_or_changed_body(self):
        body='bound summary'
        response={'body':body,'response_id':'r1','body_status':'accepted'}
        review={'quality_pass':True,'body_sha':digest(body),'pair':1,'stage':1}
        self.assertEqual(bound_intermediate(1,response,metric(body,1),review),body)
        for pair, text in ((2,body),(1,'changed')):
            with self.subTest(pair=pair, text=text), self.assertRaises(ValueError):
                bound_intermediate(pair,response | {'body':text},metric(body,1),review)

    def test_final_wire_preserves_parent_only_and_marks_summary(self):
        first=wire([{'kind':'parent','text':'fixed parent'},{'kind':'experience','text':'raw experience'}])
        final=final_wire(first,'same pair compressed text')
        segments=frame(final)['data']['segments']
        self.assertEqual(len(segments),2)
        self.assertEqual(segments[0],frame(first)['data']['segments'][0])
        self.assertEqual(segments[1]['text'],'same pair compressed text')
        self.assertNotEqual(segments[1]['kind'],'experience')
        self.assertNotIn('raw experience',str(final))
        self.assertEqual(frame(final)['sizeGoal']['targetUnits'],3600)

    def test_time_and_call_ceiling(self):
        self.assertTrue(can_send(5,119999,6600))
        self.assertFalse(can_send(6,0,0))
        self.assertFalse(can_send(0,120000,0))
        self.assertFalse(can_send(0,0,6610))

    @unittest.skipUnless(os.environ.get('MEDERIUM_RESEARCH_ROOT'),'fixed isolated artifacts required')
    def test_fixed_input_boundaries_and_denominators(self):
        old, first, scoring, meta=fixed_plan(Path(os.environ['MEDERIUM_RESEARCH_ROOT']))
        original=frame(old)['data']['segments']
        self.assertEqual(frame(first)['data']['segments'],original[1:])
        self.assertEqual(len(original[1:]),101)
        self.assertEqual(meta['experience_units'],4063)
        self.assertEqual(len(scoring['stage1']),31)
        self.assertEqual(len(scoring['stage2']),106)
        self.assertEqual(first['max_output_tokens'],8000)
