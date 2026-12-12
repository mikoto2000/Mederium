import json
import os
import unittest
from pathlib import Path

from fixed_fixture import extract, reconstruct
from preflight import compact, digest, get_json, P3_WIRE, SYSTEM, V3, wire_digest
from p3_reachability import audit

ROOT = os.environ.get("MEDERIUM_E3_ARTIFACT_ROOT")


@unittest.skipUnless(ROOT, "requires frozen synthetic experiment artifacts")
class FixedFixtureTest(unittest.TestCase):
    def test_reconstruction_uses_capacity_and_original_content(self):
        root = Path(ROOT)
        system = get_json(root / V3 / "p1-v1-dry/fixed-wire.json")["input"][0]["content"]
        expected = get_json(Path(__file__).with_name("materials.json"))
        for key, material in expected.items():
            with self.subTest(material=key):
                fixture = extract(root, key)
                wire = reconstruct(fixture, system)
                self.assertEqual(digest(wire["input"][0]["content"]), SYSTEM)
                self.assertEqual(wire_digest(wire), material["normalized_input_sha256"])
                self.assertEqual(wire["max_output_tokens"], 8000)
                if key == "P3":
                    self.assertEqual(digest(compact(wire)), P3_WIRE)
                    self.assertIsNone(reconstruct(fixture, system, at=372))
                    self.assertIsNone(reconstruct(fixture, system, at=373))
                    retry = reconstruct(fixture, system, retry=True)
                    self.assertNotEqual(wire_digest(wire), wire_digest(retry))
                    self.assertEqual(json.loads(retry["input"][1]["content"])["ownMemorySource"],
                                     self.expected_retry_summary(root))

    @staticmethod
    def expected_retry_summary(root):
        rows = json.loads((root / "p3e-3b-e3-isolated-worker-01/native-fixed-wire-fixtures.json").read_bytes())
        return next(summary for fixture, retry, summary, _ in rows if fixture == "P3Capacity" and retry)

    def test_reachable_population_preserves_original_missing_items(self):
        report = audit(Path(ROOT))
        self.assertEqual(report["denominator"], 106)
        self.assertEqual(report["categoryDenominators"], {
            "状態更新": 37, "保持必須": 38, "優先度低下": 6, "忘却可能": 12, "混入禁止": 13,
        })
        by_id = {row["id"]: row for row in report["items"]}
        self.assertEqual(by_id["1-handoff"]["experienceTurns"], [191])
        self.assertEqual(by_id["2-handoff"]["classification"], "combined")
        self.assertEqual(by_id["3-handoff"]["classification"], "lost")
        self.assertIn("inputError", by_id["4-relationship"])
        self.assertEqual(by_id["Y01"]["classification"], "outside")
