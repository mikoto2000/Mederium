"""AR-03 regressions exercised through the saved-artifact report."""
import copy
import hashlib
import json
import os
import shutil
import tempfile
import unittest
import uuid
from pathlib import Path
from unittest.mock import patch

from scripts.experiment_harness import artifacts
from scripts.experiment_harness.__main__ import report
from scripts.experiment_harness.core import Journal, canonical
from scripts.experiment_harness.mederium import trial_root
from scripts.tests import test_experiment_worker_cli
from scripts.tests.experiment_observation_audit import check_baseline_observations


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "requires isolated native worker")
class ObservationContractTests(unittest.TestCase):
    cli = test_experiment_worker_cli.WorkerCliTests.cli

    def test_report_rejects_incomplete_or_downgraded_current_observations(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["setup"]["baselineEvidence"] = 1
            for index, phase in enumerate(plan["phases"], 1):
                phase["target"] = index
                phase["options"]["observeAt"] = [index]
                phase["options"]["capture"]["estimatedRows"] = 16
            definition, journal, child = (root / name for name in ("plan.json", "run.sqlite", "fork.sqlite"))
            definition.write_bytes(canonical(plan))
            worker = ("--worker", os.environ["MEDERIUM_TEST_WORKER"])
            self.cli("init", definition, journal)
            run = self.cli("start", journal, *worker)
            complete = self.cli("report", journal)
            self.assertTrue(complete["materialsComplete"], complete.get("materialsError"))
            self.cli("fork", journal, child, "--phase", 1, *worker)
            self.cli("resume", child, *worker)
            self.assertTrue(self.cli("report", child)["materialsComplete"])

            native = trial_root(plan["experimentId"])
            for path in (journal, child):
                with Journal(path) as saved:
                    phase = saved.snapshot()["artifacts"]["1"]
                    check_baseline_observations(self, saved, native / saved.trial,
                                                phase["checkpoint"], phase["observations"])
            original = native / run["trialId"]
            copies = root / "artifacts"
            copies.mkdir()
            checked = copies / run["trialId"]
            checked.mkdir()
            for name in ("observations", "captures", "checkpoints"):
                shutil.copytree(original / name, checked / name)
            shutil.copy2(journal, root / "copy.sqlite")
            with Journal(root / "copy.sqlite") as run, patch(
                "scripts.experiment_harness.mederium.trial_root", return_value=copies
            ):
                state = run.snapshot()
                self.assertTrue(report(run)["materialsComplete"])
                self.check_faults(run, checked, state)
                self.check_unproven_origin(run, checked, state)
            if evidence := os.environ.get("MEDERIUM_TEST_AR03_EVIDENCE"):
                destination = Path(evidence)
                destination.mkdir()
                for label, path in (("parent", journal), ("child", child)):
                    fixture = destination / label
                    fixture.mkdir()
                    shutil.copy2(path, fixture / "run.sqlite")
                    with Journal(path) as run:
                        (fixture / "plan.json").write_bytes(canonical(run.plan))
                        target = fixture / run.trial
                        target.mkdir()
                        for name in ("observations", "captures", "checkpoints"):
                            if (source := native / run.trial / name).is_dir():
                                shutil.copytree(source, target / name)

    def check_unproven_origin(self, journal, directory, state):
        _, origin = journal.lookup("initialize")
        archived = "5f9498068a198070b024645ddf4998b834c18bc66055a775149f23b256af5ac8"
        unmarked = copy.deepcopy(origin)
        del unmarked["result"]["observationContract"]
        candidate = copy.deepcopy(state)
        journal.finish(unmarked)
        self.assertEqual(report(journal)["materialsError"], "ObservationContractUnknown")
        # Reseal the copied manifests as well as the journal. The independently
        # hashed Native initialization receipt inside each checkpoint still binds v3.
        for phase, value in candidate["artifacts"].items():
            receipt = value["checkpoint"]
            path = directory / "checkpoints" / receipt["artifactId"] / "manifest.json"
            manifest = json.loads(path.read_bytes())
            manifest["compatibleBuild"] = archived
            raw = canonical(manifest)
            path.write_bytes(raw)
            receipt["digest"] = hashlib.sha256(raw).hexdigest()
            _, operation = journal.lookup(f"{phase}:checkpoint")
            journal.finish(operation | {"result": receipt})
        with patch.object(journal, "snapshot", return_value=candidate):
            result = report(journal)
        self.assertFalse(result["materialsComplete"])
        self.assertEqual(result["materialsError"], "ObservationContractUnknown")

    def check_faults(self, journal, directory, state):
        def no_version(row):
            row["capacity"].pop("evaluationVersion")

        observations = {
            "0:observe:1": ("0", "observations", 0),
            "1:before-change": ("1", "conditionChange", "before-change"),
            "1:after-change": ("1", "conditionChange", "after-change"),
        }
        first = state["initialObservation"]
        scheduled = state["artifacts"]["0"]["observations"][0]
        resident = artifacts.observation(directory, scheduled, 1)["residentMemory"][0]
        capacity = resident["capacity"]
        self.assertEqual(resident["observationVersion"], 3)
        self.assertEqual(capacity["evaluationVersion"], "resident-memory-traits-v2")
        self.assertIsNone(artifacts.observation(directory, first, 0)["residentMemory"][0]["capacity"])
        for name, label, change, reseal in (
            ("T03 current missing", "0:observe:1", no_version, False),
            ("T04/T10 resealed periodic missing", "0:observe:1", no_version, True),
            ("T05 downgraded", "0:observe:1", lambda row: row.update(observationVersion=2), False),
            ("T06 resealed downgraded", "0:observe:1", lambda row: row.update(observationVersion=2), True),
            ("T07 unknown", "0:observe:1", lambda row: row["capacity"].update(evaluationVersion="unknown"), True),
            ("T08 wrong type", "0:observe:1", lambda row: row["capacity"].update(evaluationVersion=[3]), True),
            ("T11 before change", "1:before-change", no_version, True),
            ("T11 after change", "1:after-change", no_version, True),
            ("float observation version", "0:observe:1", lambda row: row.update(observationVersion=3.0), True),
            ("boolean observation version", "0:observe:1", lambda row: row.update(observationVersion=True), True),
            ("old observation version", "0:observe:1", lambda row: row.update(observationVersion=1), True),
            ("impossible capacity", "0:observe:1", lambda row: row["capacity"].update(short=1, long=1), True),
            ("wrong origin", "0:observe:1", lambda row: row["capacity"].update(origin="Provisional"), True),
            ("invalid revision", "0:observe:1", lambda row: row["capacity"].update(revision=True), True),
            ("wrong table", "0:observe:1", lambda row: row["capacity"].update(tableVersion="unknown"), True),
            ("missing scheduled capacity", "0:observe:1", lambda row: row.update(capacity=None), True),
            ("evaluated and missing", "initial-observation", lambda row: row.update(capacity=capacity), True),
            ("duplicate reason", "initial-observation", lambda row: row["missing"].append(row["missing"][0]), True),
            ("recoverable reason", "initial-observation", lambda row: row["missing"][0].update(recoverableFromLaterState=True), True),
            ("unknown reason", "initial-observation", lambda row: row["missing"][0].update(reason="unknown"), True),
        ):
            with self.subTest(name=name):
                candidate = copy.deepcopy(state)
                if label == "initial-observation":
                    receipt = candidate["initialObservation"]
                else:
                    phase, group, key = observations[label]
                    receipt = candidate["artifacts"][phase][group][key]
                path = directory / "observations" / (receipt["artifactId"] + ".json")
                raw = path.read_bytes()
                observed = json.loads(raw)
                change(observed["residentMemory"][0])
                rewritten = canonical(observed)
                _, operation = journal.lookup(label)
                try:
                    path.write_bytes(rewritten)
                    if reseal:
                        receipt["digest"] = hashlib.sha256(rewritten).hexdigest()
                        # Exercise semantic validation even when the copied journal agrees.
                        journal.finish(operation | {"result": receipt})
                    with patch.object(journal, "snapshot", return_value=candidate):
                        failed = report(journal)
                    self.assertFalse(failed["materialsComplete"])
                    self.assertEqual(failed["materialsError"],
                                     "RequiredObservationMissing" if reseal else "ArtifactDigestMismatch")
                finally:
                    path.write_bytes(raw)
                    journal.finish(operation)
