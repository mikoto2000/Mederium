import unittest
import numpy as np
from extract import Block, render, units
from related import Settings, clusters, select, similarity, trajectory, relation_metrics
from embedding import cache_key, normalize_vectors, verify_model

def blocks(*text):
    return [Block(i,0,s,speaker=f"speaker-{i%3}") for i,s in enumerate(text,1)]

class RelatedTests(unittest.TestCase):
    def test_empty_and_window_edges(self):
        self.assertEqual(clusters([], "B7", Settings(window=2))[0], [])
        a=blocks("約束した","未確認","取り消した","にわか雨")
        groups,links=clusters(a,"B7",Settings(temporal_window=2,neighbors=3))
        self.assertIn((0,2), links)
        self.assertNotIn((0,3),links)
        self.assertTrue(any({0,2}<=set(g) for g in groups))

    def test_overlap_and_bounds(self):
        a=blocks(*["長い記録"*8]*12)
        cfg=Settings(window=2, group_bytes=165,max_blocks=2)
        groups,_=clusters(a,"B7",cfg)
        self.assertLessEqual(max(map(len,groups)),2)
        self.assertTrue(all(len(render([a[i] for i in g]).encode())<=165 for g in groups if len(g)>1))
        sel, data=select(a,"B7",cfg,budget=85)
        self.assertEqual(len({b.key for b in sel}),len(sel))
        self.assertLessEqual(units(render(sel)),85)
        self.assertGreater(data["group_count"],0)

    def test_oversized_group_is_not_clipped_to_old_state(self):
        a=blocks("約束した","取り消した")
        cfg=Settings(window=2,group_bytes=500)
        self.assertEqual(select(a,"B7",cfg,budget=units(render(a[:1])))[0],[])
        sel,_=select(a,"B7",cfg,budget=units(render(a)))
        self.assertEqual(sel,a)
        self.assertIn("speaker-2",render(sel))

    def test_semantic_proximity_does_not_rewrite_states(self):
        a=blocks("札を届ける約束","本人受取は未確認","本人が受取を確認","別の人の札")
        v=normalize_vectors([[1,0],[.9,.1],[.8,.1],[0,1]],2)
        matrix=similarity(v)
        sel,data=select(a,"B9",Settings(window=3),vectors=v,budget=100)
        self.assertEqual(sel,a)
        self.assertLess(matrix[0][3],matrix[0][2])
        label={"pairs":[{"old":2,"new":3,"kind":"本人受取"}],"negative":[(1,4)]}
        r=relation_metrics(data,label)
        self.assertEqual(r["both"],1)
        self.assertEqual(r["stale"],0)

    def test_updated_candidate_set_and_no_resurrection(self):
        a=blocks(*["長い約束の記録"*2]*24)
        rows, checkpoints=trajectory(a,"B7",Settings(window=2),short_limit=25,budget=22)
        self.assertTrue(rows)
        old=set()
        for row in rows:
            kept=set(row["selected_turns"])
            self.assertLessEqual(max(kept,default=0),row["frontier"])
            self.assertTrue(all(row["first"]<=n<=row["frontier"] or n in old for n in kept))
            old=kept
        self.assertEqual(len(checkpoints),24)

    def test_vector_identity_and_invalid_inputs(self):
        self.assertNotEqual(cache_key({"revision":"1"},"x"),cache_key({"revision":"2"},"x"))
        self.assertNotEqual(cache_key({"revision":"1"},"x"),cache_key({"revision":"1"},"y"))
        for data in ([[float("nan"),1]], [[0,0]], [[1,2,3]]):
            with self.assertRaises(ValueError):
                normalize_vectors(data,2)
        with self.assertRaises(FileNotFoundError):
            verify_model("absent.model","0"*64)
        with self.assertRaises(ValueError):
            similarity(np.array([[float("inf"),0]]))

    def test_tied_neighbors_and_selection_repeat(self):
        a=blocks(*["同じ対象という記述"]*5)
        v=normalize_vectors([[1,0]]*5,2)
        cfg=Settings(window=2,neighbors=1)
        self.assertEqual(select(a,"B9",cfg,vectors=v)[1]["sha256"],
                         select(a,"B9",cfg,vectors=v)[1]["sha256"])
        groups,links=clusters(a,"B9",cfg,similarity(v))
        self.assertIn((0,1),links)
        self.assertNotIn((0,2),links)

if __name__=="__main__":
    unittest.main()
