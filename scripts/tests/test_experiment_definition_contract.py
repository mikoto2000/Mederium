"""Shared product-definition vectors, checked at the public Python and native boundaries."""
import copy
import json
import os
from pathlib import Path
import tempfile
import unittest
import uuid

from scripts.experiment_harness.core import HarnessError, Journal, digest, validate
from scripts.experiment_harness.mederium import Mederium, validate_mederium

VECTORS = Path("scripts/experiment_harness/fixtures/product-definitions-v2.json")
SAMPLE = Path("scripts/experiment_harness/examples/fake-600.json")


class ProductDefinitionTests(unittest.TestCase):
    def cases(self):
        vectors = json.loads(VECTORS.read_bytes())
        for case in vectors["cases"]:
            plan = json.loads(SAMPLE.read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            definitions = copy.deepcopy(vectors["definitions"])
            for keys, value in case.get("changes", []):
                part = definitions
                for key in keys[:-1]:
                    part = part[key]
                if value == {"delete": True}:
                    del part[keys[-1]]
                else:
                    part[keys[-1]] = value
            plan["setup"]["definitions"] = definitions
            plan["setup"]["definitionsDigest"] = (vectors["digest"] if case.get("keepDigest") else digest(definitions))
            yield case, plan

    def test_python_vectors(self):
        for case, plan in self.cases():
            with self.subTest(case=case["id"]):
                if case["accept"]:
                    validate_mederium(validate(plan).value)
                else:
                    with self.assertRaises(HarnessError):
                        validate_mederium(validate(plan).value)

    @unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "requires native worker")
    def test_native_initialize_vectors(self):
        for case, plan in self.cases():
            with self.subTest(case=case["id"]), tempfile.TemporaryDirectory() as tmp:
                with Journal.create(Path(tmp)/"journal", validate(plan)) as journal, journal.owner(), Mederium(journal, os.environ["MEDERIUM_TEST_WORKER"]) as worker:
                    params = plan["setup"] | {"settingsVersion": 1}
                    if case["accept"]:
                        self.assertEqual(worker.call("initialize", "initialize", params, 0)["status"], "completed")
                    else:
                        with self.assertRaises(HarnessError):
                            worker.call("initialize", "initialize", params, 0)
                        self.assertEqual(worker.status()["completedTurns"], 0)
