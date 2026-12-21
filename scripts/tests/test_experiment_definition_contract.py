"""Shared product-definition vectors, checked at the public Python and native boundaries."""
import copy
import json
import os
from pathlib import Path
from unittest.mock import patch
import subprocess
import sqlite3
from contextlib import closing
import sys
import tempfile
import unittest
import uuid

from scripts.experiment_harness.core import HarnessError, Journal, digest, validate
from scripts.experiment_harness.mederium import (
    CURRENT_OBSERVATION, FIXED_BASELINE_OBSERVATION, Mederium, validate_mederium,
)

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

    def test_read_only_historical_observations_keep_original_missing_rules(self):
        from scripts.experiment_harness.mederium import check_resident_observation
        plan = next(self.cases())[1]
        plan["setup"]["baselineEvidence"] = 1
        definitions = plan["setup"]["definitions"]
        row = {"agentId": definitions["agents"][0]["id"], "missing": []}
        observed = {"residentMemory": [row]}
        with self.assertRaises(HarnessError):
            check_resident_observation(plan, observed, CURRENT_OBSERVATION)
        del definitions["contractVersion"]
        definitions["world"].update(memoryTurns=100, compressionPercent=20)
        check_resident_observation(plan, observed, FIXED_BASELINE_OBSERVATION)
        row["missing"] = [{"field": "energy", "reason": "NoEnergyRecordAtBoundary"}]
        check_resident_observation(plan, observed, FIXED_BASELINE_OBSERVATION, initial=True)
        with self.assertRaises(HarnessError):
            check_resident_observation(plan, observed, FIXED_BASELINE_OBSERVATION)
        with self.assertRaises(HarnessError):
            validate_mederium(validate(plan).value)

    def test_resident_capacity_boundary_is_consistent(self):
        from scripts.experiment_harness.mederium import check_resident_observation
        plan = next(self.cases())[1]
        plan["setup"]["baselineEvidence"] = 1
        agent = plan["setup"]["definitions"]["agents"][0]["id"]
        valid = {"short": 8000, "long": 4000, "origin": "Assessed", "revision": 1,
                 "tableVersion": "resident-memory-capacity-v1", "evaluationVersion": "resident-memory-traits-v2"}
        gap = {"field": "capacity", "reason": "NoMemoryTraitRecordAtBoundary",
               "recoverableFromLaterState": False}
        cases = (
            ("initial-null", 3, None, [gap], True, True),
            ("initial-assessed-and-reported-missing", 3, valid, [gap], True, False),
            ("initial-gap-recoverable", 3, None, [gap | {"recoverableFromLaterState": True}], True, False),
            ("initial-gap-duplicate", 3, None, [gap, gap], True, False),
            ("scheduled-valid", 3, valid, [], False, True),
            ("scheduled-impossible-table-values", 3, valid | {"short": 1, "long": 1}, [], False, False),
            ("scheduled-provisional", 3, valid | {"origin": "Provisional"}, [], False, False),
            ("scheduled-wrong-table", 3, valid | {"tableVersion": "unknown"}, [], False, False),
            ("scheduled-capacity-missing", 3, None, [], False, False),
            ("scheduled-version-float", 3.0, valid, [], False, False),
            ("scheduled-wrong-version", 1, valid, [], False, False),
            ("scheduled-version-bool", True, valid, [], False, False),
            ("initial-no-reason", 3, None, [], True, False),
            ("initial-unknown-reason", 3, None, [gap | {"reason": "unknown"}], True, False),
            ("initial-assessed", 3, valid, [], True, True),
            ("change-capacity-missing", 3, None, [gap], False, False),
            ("bad-revision", 3, valid | {"revision": True}, [], False, False),
            ("bad-capacity-type", 3, valid | {"short": 8000.0}, [], False, False),
            ("bad-evaluation-version", 3, valid | {"evaluationVersion": "unknown"}, [], False, False),
        )
        for label, version, capacity, missing, initial, accept in cases:
            with self.subTest(label=label):
                observed = {"residentMemory": [{"agentId": agent, "observationVersion": version,
                                                "capacity": capacity, "missing": missing}]}
                if accept:
                    check_resident_observation(plan, observed, CURRENT_OBSERVATION, initial=initial)
                else:
                    with self.assertRaisesRegex(HarnessError, "RequiredObservationMissing"):
                        check_resident_observation(plan, observed, CURRENT_OBSERVATION, initial=initial)

    def test_worker_version_refusal_precedes_owner_and_trial_changes(self):
        from scripts.experiment_harness.__main__ import execute, parse_args
        plan = next(self.cases())[1]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/"journal"
            with Journal.create(path, validate(plan)):
                pass
            before = path.read_bytes()
            binary = Path(tmp)/"mederium-experiment-dev.exe"
            binary.touch()
            mismatch = subprocess.CompletedProcess([], 0, b"another-contract", b"")
            with patch("subprocess.run", return_value=mismatch) as probe, patch.object(Journal, "owner") as owner:
                with self.assertRaises(HarnessError) as error:
                    args = parse_args(["start", str(path), "--worker", str(binary)])
                    args.worker_record = None
                    execute(args)
                self.assertEqual(error.exception.code, "UnsupportedProductDefinitionContract")
                self.assertEqual(probe.call_args.args[0], [str(binary), "--definition-contract"])
                owner.assert_not_called()
            self.assertEqual(path.read_bytes(), before)

    def test_unapproved_envelopes_never_create_a_journal(self):
        for case in json.loads(VECTORS.read_bytes())["envelopes"]:
            with self.subTest(mode=case["mode"]), tempfile.TemporaryDirectory() as tmp:
                plan = json.loads(Path(case["file"]).read_bytes())
                if case["mode"]:
                    plan["mode"] = case["mode"]
                path, journal = Path(tmp)/"plan.json", Path(tmp)/"run.sqlite"
                path.write_text(json.dumps(plan), encoding="utf8")
                result = subprocess.run([sys.executable, "-B", "-m", "scripts.experiment_harness",
                                         "init", str(path), str(journal)], capture_output=True, timeout=10)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(journal.exists())

    def test_python_vectors(self):
        vectors = json.loads(VECTORS.read_bytes())
        example = json.loads(SAMPLE.read_bytes())["setup"]
        self.assertEqual(digest(vectors["definitions"]), vectors["digest"])
        self.assertEqual((example["definitions"], example["definitionsDigest"]),
                         (vectors["definitions"], vectors["digest"]))
        for case, plan in self.cases():
            with self.subTest(case=case["id"]):
                if case["accept"]:
                    validate_mederium(validate(plan).value)
                else:
                    with self.assertRaises(HarnessError) as error:
                        validate_mederium(validate(plan).value)
                    if "error" in case:
                        self.assertEqual(error.exception.code, case["error"])

    @unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "requires native worker")
    def test_unversioned_worker_invocation_refuses_before_trial_claim(self):
        from scripts.experiment_harness.mederium import trial_root
        experiment, trial = str(uuid.uuid4()), str(uuid.uuid4())
        binary = os.environ["MEDERIUM_TEST_WORKER"]
        result = subprocess.run([binary, experiment, trial], input=b"", capture_output=True, timeout=10)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"UnsupportedProductDefinitionContract", result.stderr)
        self.assertFalse((trial_root(experiment) / trial).exists())

    @unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "requires native worker")
    def test_native_initialize_vectors(self):
        for case, plan in self.cases():
            with self.subTest(case=case["id"]), tempfile.TemporaryDirectory() as tmp:
                with Journal.create(Path(tmp)/"journal", validate(plan)) as journal, journal.owner(), Mederium(journal, os.environ["MEDERIUM_TEST_WORKER"]) as worker:
                    params = plan["setup"] | {"settingsVersion": 1}
                    if case["accept"]:
                        self.assertEqual(worker.call("initialize", "initialize", params, 0)["status"], "completed")
                        if case["id"] == "markdown-original":
                            database = worker.root / "generation-2" / "mederium.db"
                            with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
                                saved = json.loads(db.execute("SELECT data FROM agents").fetchone()[0])
                            self.assertEqual(saved["markdown"], params["definitions"]["agents"][0]["markdown"])
                    else:
                        with self.assertRaises(HarnessError) as error:
                            worker.call("initialize", "initialize", params, 0)
                        if "error" in case:
                            self.assertEqual(error.exception.code, case["error"])
                        self.assertEqual(worker.status()["completedTurns"], 0)
