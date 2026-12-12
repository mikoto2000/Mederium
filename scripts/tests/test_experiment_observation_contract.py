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

from scripts.experiment_harness.__main__ import report
from scripts.experiment_harness.core import Journal, canonical
from scripts.experiment_harness.mederium import trial_root
from scripts.tests import test_experiment_worker_cli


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
            if evidence := os.environ.get("MEDERIUM_TEST_AR03_EVIDENCE"):
                destination = Path(evidence)
                destination.mkdir()
                for label, path in (("parent", journal), ("child", child)):
                    fixture = destination / label
                    fixture.mkdir()
                    shutil.copy2(path, fixture / "run.sqlite")
                    shutil.copy2(definition, fixture / "plan.json")
                    with Journal(path) as run:
                        target = fixture / run.trial
                        target.mkdir()
                        for name in ("observations", "captures", "checkpoints"):
                            if (source := native / run.trial / name).is_dir():
                                shutil.copytree(source, target / name)

    def check_faults(self, journal, directory, state):
        def no_version(row):
            row["capacity"].pop("evaluationVersion")

        observations = {
            "0:observe:1": ("0", "observations", 0),
            "1:before-change": ("1", "conditionChange", "before-change"),
            "1:after-change": ("1", "conditionChange", "after-change"),
        }
        for name, label, change, reseal in (
            ("T03 current missing", "0:observe:1", no_version, False),
            ("T04/T10 resealed periodic missing", "0:observe:1", no_version, True),
            ("T05 downgraded", "0:observe:1", lambda row: row.update(observationVersion=2), False),
            ("T06 resealed downgraded", "0:observe:1", lambda row: row.update(observationVersion=2), True),
            ("T07 unknown", "0:observe:1", lambda row: row["capacity"].update(evaluationVersion="unknown"), True),
            ("T08 wrong type", "0:observe:1", lambda row: row["capacity"].update(evaluationVersion=[3]), True),
            ("T11 before change", "1:before-change", no_version, True),
            ("T11 after change", "1:after-change", no_version, True),
        ):
            with self.subTest(name=name):
                phase, group, key = observations[label]
                candidate = copy.deepcopy(state)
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
