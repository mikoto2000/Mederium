import tempfile
import unittest
from pathlib import Path
import json

from fact_extraction import Fact, choose
from fact_relation_diagnostic import choose_related
from fact_run import save_material
from hybrid import Candidate, digest, units


class RelationTests(unittest.TestCase):
    def setUp(self):
        self.facts = (
            Fact('short first', ('E001',), 5, 1),
            Fact('older plan', ('E002',), 2, 2),
            Fact('latest plan confirmed', ('E003',), 1, 3),
            Fact('another detail', ('E004',), 4, 4),
        )

    def test_capacity_and_no_relation_control(self):
        self.assertEqual(choose(self.facts, 'H-size', 13), choose_related(self.facts, (), budget=13))
        body, chosen = choose_related(self.facts, ((2,3),), budget=13)
        self.assertIn(self.facts[2],chosen)
        self.assertLessEqual(units(body),13)
        _, with_history = choose_related(self.facts, ((2,3),), budget=100)
        self.assertIn(self.facts[1],with_history)

    def test_invalid_relationships(self):
        for edges in (((1,1),),((0,3),),((1,99),),((2,3),(3,2)),((2,3),(2,3)),((True,3),)):
            with self.subTest(edges=edges), self.assertRaises(ValueError):
                choose_related(self.facts, edges)

    def test_parent_direction_and_one_sided_annotation(self):
        facts = (Fact('old',('M020',),5,167),Fact('new',('M021',),2,167))
        self.assertEqual(choose_related(facts, ((1,2),), budget=4)[1], [facts[1]])
        self.assertEqual(choose_related(facts, (), standalone=(2,), budget=4)[1], [facts[1]])
        with self.assertRaises(ValueError):
            choose_related(facts, ((2,1),))

    def test_duplicate_body_uses_one_existing_serialization(self):
        facts = self.facts + (Fact('latest plan confirmed', ('E005',),4,5),)
        body, selected = choose_related(facts, ((2,3),), budget=100)
        self.assertEqual(len(selected),4)
        self.assertEqual(body.count('latest plan confirmed'),1)

    def test_material_sha_uses_wire_system(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            save_material(path, 'X', {'wire':{'input':[{'role':'system','content':'actual SYSTEM'}]},
                                      'pool':[Candidate('E001',1,0,'text',False)], 'rubric':[]})
            metadata=json.loads((path/'X-material.json').read_bytes())
            self.assertEqual(metadata['system_sha'],digest('actual SYSTEM'))
