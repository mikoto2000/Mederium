import unittest
from pathlib import Path

from scripts.experiment_harness.core import HarnessError, read_json
from scripts.experiment_harness.research_seed import validate

FIXTURES = Path("scripts/experiment_harness/fixtures")


class ResearchEnvelopeTests(unittest.TestCase):
    def test_shared_envelope_and_mutations(self):
        data = (FIXTURES / "research-seed-v1.json").read_bytes()
        raw = (FIXTURES / "research-envelope-v1.json").read_bytes()
        good = read_json(raw)
        self.assertEqual(validate(good, data)["artifactSha256"], good["artifact"]["sha256"])
        for key, value in [("version", 2), ("kind", "fresh"), ("unknown", None)]:
            with self.subTest(key=key), self.assertRaises(HarnessError):
                validate(dict(good, **{key: value}), data)
        with self.assertRaises(HarnessError):
            validate(good, data + b" ")
        good["provenance"]["sourceKind"] = "product"
        with self.assertRaises(HarnessError):
            validate(good, data)
