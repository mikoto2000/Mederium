import unittest
from pathlib import Path

from score import compare, ratings_from, verify_material


class OfflineScoring(unittest.TestCase):
    def test_frozen_material(self):
        self.assertEqual(verify_material(Path(__file__).parent), [60, 100, 120, 140, 160])

    def test_missing_ratings_are_not_counted_as_forgetting(self):
        baseline = {"fact-a": 1, "fact-b": 0}
        self.assertEqual(compare(baseline, {"fact-a": 0.5}), {
            "paired": 1, "baseline": 1, "candidate": 0.5,
            "candidate_minus_baseline": -0.5, "missing": ["fact-b"],
        })
        with self.assertRaises(ValueError):
            compare(baseline, {"fact-a": 2})

    def test_duplicate_ratings_are_rejected(self):
        with self.assertRaises(ValueError):
            ratings_from([{"id": "fact-a", "score": 1}, {"id": "fact-a", "score": 0}])

    def test_no_comparable_checkpoints(self):
        self.assertEqual(compare({"fact-a": 1}, {})["candidate"], None)
