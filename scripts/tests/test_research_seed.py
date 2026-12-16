import hashlib
import json
import unittest
from pathlib import Path

from scripts.experiment_harness.core import HarnessError, canonical, read_json
from scripts.experiment_harness.research_seed import validate

FIXTURES = Path("scripts/experiment_harness/fixtures")


class ResearchEnvelopeTests(unittest.TestCase):
    def test_shared_validation_vectors(self):
        seed = (FIXTURES / "research-seed-v1.json").read_bytes()
        cases = read_json((FIXTURES / "research-validation-vectors-v1.json").read_bytes())
        for case in cases:
            with self.subTest(case=case["name"]):
                env = read_json((FIXTURES / "research-envelope-v1.json").read_bytes())
                data = seed
                variant = case.get("artifact")
                if variant == "twoSources":
                    state = read_json(seed)
                    state["sources"].append(dict(state["sources"][0], id="00000000-0000-4000-8000-000000000007"))
                    data = canonical(state)
                elif variant == "noSources":
                    state = read_json(seed)
                    state["sources"] = []
                    state["residents"][0].update(long=None, frontier=0, memoryRevision=0)
                    data = canonical(state)
                elif variant == "invalidUtf8":
                    data = b"\xff"
                elif variant == "loneSurrogate":
                    data = b'{"contract":"\\ud800"}'
                env["artifact"].update(size=len(data), sha256=hashlib.sha256(data).hexdigest())
                if "sourceIds" in case:
                    env["provenance"]["sourceIds"] = case["sourceIds"]
                if "methodJson" in case:
                    env["provenance"]["method"] = json.loads(case["methodJson"])
                if "version" in case:
                    env["version"] = case["version"]
                if case["accept"]:
                    self.assertEqual(validate(env, data)["artifactSha256"], env["artifact"]["sha256"])
                else:
                    with self.assertRaises(HarnessError):
                        validate(env, data)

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
