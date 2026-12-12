import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
import uuid
from pathlib import Path


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "set MEDERIUM_TEST_WORKER")
class WorkerCliTests(unittest.TestCase):
    def cli(self, *args, ok=True):
        result = subprocess.run([sys.executable, "-B", "-m", "scripts.experiment_harness",
                                 *map(str, args)], capture_output=True, timeout=50)
        if ok:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return json.loads(result.stdout)

    def test_multiphase_worker_collection_and_stopped_fork(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["setup"]["baselineEvidence"] = 1
            plan["phases"][0]["target"] = 1
            plan["phases"][1]["target"] = 2
            for index, phase in enumerate(plan["phases"], 1):
                phase["options"]["observeAt"] = [index]
                phase["options"]["capture"]["estimatedRows"] = 16
            plan_path, journal, branch = [root / name for name in ("plan.json", "run.sqlite", "fork.sqlite")]
            plan_path.write_text(json.dumps(plan), encoding="utf-8")
            binary = os.environ["MEDERIUM_TEST_WORKER"]
            self.cli("init", plan_path, journal)
            result = self.cli("start", journal, "--worker", binary)
            self.assertEqual(result["state"], "Completed")
            self.assertEqual(result["progress"], 2)
            self.assertEqual(result["completedPhases"], [0, 1])
            self.assertEqual(result["artifacts"]["0"]["observations"][0]["completedTurns"], 1)
            from scripts.experiment_harness.artifacts import observation
            from scripts.experiment_harness.mederium import trial_root
            trial = trial_root(plan["experimentId"]) / result["trialId"]
            receipt = result["artifacts"]["0"]["observations"][0]
            state = observation(trial, receipt, 1)["residentMemory"][0]
            self.assertEqual(state["capacity"]["origin"], "Assessed")
            self.assertEqual(state["capacity"]["short"], 8000)
            self.assertEqual(state["capacity"]["long"], 4000)
            self.assertEqual(state["experienceTurns"], 1)
            self.assertEqual(state["shortTurns"], 1)
            self.assertEqual(state["shortUnits"], (state["shortBytes"] + 3) // 4)
            self.assertEqual(state["longBytes"], 0)
            self.assertTrue(result["artifacts"]["1"]["public"]["complete"])
            self.assertEqual(self.cli("report", journal)["evaluation"]["turns"]["normal"], 2)
            checked = self.cli("artifacts", journal)
            self.assertEqual(len(checked["verifiedPhases"]), 2)
            event_file = root / "events.jsonl"
            export = self.cli("events", journal, "--phase", 2, "--output", event_file)
            events = [json.loads(line) for line in event_file.read_bytes().splitlines()]
            self.assertEqual(len(events), export["eventCursor"])
            self.assertEqual([event["seq"] for event in events], list(range(1, len(events) + 1)))
            from scripts.experiment_harness.core import digest
            changed = json.loads(plan_path.read_bytes())
            changed["setup"]["definitions"]["agents"][0]["markdown"] += "合成差分"
            changed["setup"]["definitionsDigest"] = digest(changed["setup"]["definitions"])
            altered_path = root / "altered.json"
            altered_path.write_text(json.dumps(changed), encoding="utf8")
            rejected = self.cli("fork", journal, branch, "--phase", 1, "--worker", binary,
                                "--definition", altered_path, ok=False)
            self.assertEqual(rejected["error"], "ForkDefinitionMismatch")
            self.assertFalse(branch.exists())
            restored = self.cli("fork", journal, branch, "--phase", 1, "--worker", binary)
            self.assertEqual(restored["progress"], 1)
            self.assertEqual(restored["state"], "Paused")
            self.assertTrue(restored["lineage"]["sourceTrialId"])
            finished = self.cli("resume", branch, "--worker", binary)
            self.assertEqual(finished["state"], "Completed")
            self.assertEqual(finished["progress"], 2)

            # Simulate a missing receipt and then a missing observation file in a private journal.
            from scripts.experiment_harness.core import Journal
            with Journal(journal) as run:
                evidence = dict(result["artifacts"])
                changed = dict(evidence["1"])
                changed.pop("conditionChange")
                evidence["1"] = changed
                run.save(artifacts=evidence)
            self.assertFalse(self.cli("report", journal)["materialsComplete"])
            for missing_reference, code in [(True, "ObservationMismatch"), (False, "ArtifactUnavailable")]:
                with Journal(journal) as run:
                    captured = result["artifacts"].copy()
                    phase = captured["0"].copy()
                    receipts = phase["observations"]
                    phase["observations"] = [] if missing_reference else [receipts[0] | {"artifactId": str(uuid.uuid4())}]
                    captured["0"] = phase
                    run.save(artifacts=captured)
                self.assertEqual(self.cli("artifacts", journal, ok=False).get("error"), code)
                report = self.cli("report", journal)
                self.assertFalse(report["materialsComplete"])
                self.assertEqual(report["materialsError"], code)

    def test_baseline_capture_recovers_a_lost_page_receipt_without_duplicate_files(self):
        from scripts.experiment_harness.mederium import trial_root
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["setup"]["baselineEvidence"] = 1
            capture = plan["phases"][0]["options"]["capture"]
            plan["phases"] = [{"target": 2, "options": {"capture": capture, "observeAt": [2]}}]
            definition, journal = root / "plan.json", root / "run.sqlite"
            definition.write_text(json.dumps(plan), encoding="utf8")
            args = [str(journal), "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
            trial_id = self.cli("init", definition, journal)["trialId"]
            # Lose the Python process after the worker's atomic rename and before journal acknowledgement.
            crash = """
import os
from scripts.experiment_harness.core import Journal
from scripts.experiment_harness.__main__ import main
finish = Journal.finish
def after_page(self, response):
    row = self.db.execute("SELECT label FROM operations WHERE id=?", (response["operationId"],)).fetchone()
    if row and ":capture:public:" in row[0] and response["status"] == "completed":
        os._exit(74)
    return finish(self, response)
Journal.finish = after_page
raise SystemExit(main())
"""
            lost = subprocess.run([sys.executable, "-B", "-c", crash, "start", *args],
                                  capture_output=True, timeout=60)
            self.assertEqual(lost.returncode, 74, lost.stdout + lost.stderr)
            captures = trial_root(plan["experimentId"]) / trial_id / "captures"
            before = {path.name: path.read_bytes() for path in captures.glob("*.json")}
            self.assertEqual(len(before), 1)
            completed = self.cli("resume", *args)
            self.assertEqual(completed["state"], "Completed")
            self.assertEqual(before, {p.name: p.read_bytes() for p in captures.glob("*.json")})
            self.assertTrue(self.cli("report", journal)["materialsComplete"])

    def test_failed_model_change_preserves_the_first_checkpoint_and_refuses_progress(self):
        import hashlib
        from scripts.experiment_harness.mederium import trial_root
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["setup"]["baselineEvidence"] = 1
            for target, phase in enumerate(plan["phases"], 1):
                phase["target"] = target
                phase["options"]["observeAt"] = [target]
            definition, journal = root / "plan.json", root / "run.sqlite"
            definition.write_text(json.dumps(plan), encoding="utf8")
            args = [str(journal), "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
            trial = self.cli("init", definition, journal)["trialId"]
            paused = self.cli("start", *args, "--through-phase", 1)
            self.assertEqual(paused["stopReason"], "PhaseBoundary")
            checkpoint = paused["artifacts"]["0"]["checkpoint"]["artifactId"]
            path = trial_root(plan["experimentId"]) / trial / "checkpoints" / checkpoint / "state.sqlite"
            checksum = hashlib.sha256(path.read_bytes()).digest()
            # A mismatching preview digest is sent to the real worker before any switch can commit.
            simulation = """
from scripts.experiment_harness.__main__ import main
from scripts.experiment_harness.mederium import Mederium
original = Mederium.call
def wrong_preview(self, label, method, params, revision=None):
    if method == "applyChange":
        params = dict(params, previewDigest="0" * 64)
    return original(self, label, method, params, revision)
Mederium.call = wrong_preview
raise SystemExit(main())
"""
            failed = subprocess.run([sys.executable, "-B", "-c", simulation, "resume", *args],
                                    capture_output=True, timeout=60)
            self.assertNotEqual(failed.returncode, 0)
            current = self.cli("status", journal)
            self.assertEqual((current["trialId"], current["progress"], current["completedPhases"]),
                             (trial, 1, [0]))
            self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), checksum)
            self.assertFalse(self.cli("report", journal)["materialsComplete"])

    def test_baseline_storage_shortfall_blocks_initialization(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["setup"]["baselineEvidence"] = 1
            definition, journal = root / "plan.json", root / "run.sqlite"
            definition.write_text(json.dumps(plan), encoding="utf8")
            self.cli("init", definition, journal)
            simulation = """
from unittest.mock import patch
from types import SimpleNamespace
from scripts.experiment_harness.__main__ import main
with patch("scripts.experiment_harness.mederium.shutil.disk_usage", return_value=SimpleNamespace(free=1)):
    raise SystemExit(main())
"""
            run = subprocess.run([sys.executable, "-B", "-c", simulation, "start", str(journal),
                                  "--worker", os.environ["MEDERIUM_TEST_WORKER"]],
                                 capture_output=True, timeout=60)
            self.assertNotEqual(run.returncode, 0)
            self.assertIn(b"StorageReservationUnavailable", run.stdout)
            self.assertEqual(self.cli("status", journal)["progress"], 0)

    def test_mailbox_pauses_without_a_second_worker(self):
        self._interrupted_campaign(kill=False)

    def test_process_loss_reopens_same_trial_and_reconciles_operation(self):
        self._interrupted_campaign(kill=True)

    def _interrupted_campaign(self, kill):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["phases"] = [{"target": 5, "options": {"observeAt": [2, 5], "checkpoint": True}}]
            plan_path, journal = root / "plan.json", root / "run.sqlite"
            plan_path.write_text(json.dumps(plan), encoding="utf-8")
            binary = os.environ["MEDERIUM_TEST_WORKER"]
            initial = self.cli("init", plan_path, journal)
            command = [sys.executable, "-B", "-m", "scripts.experiment_harness", "start",
                       str(journal), "--worker", binary]
            with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as owner:
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    running = self.cli("status", journal)
                    if running["pendingOperations"] and running["revision"] >= 2:
                        break
                    self.assertIsNone(owner.poll())
                else:
                    owner.kill()
                    self.fail("No durable accepted advance")
                operation = running["pendingOperations"][0]
                if kill:
                    owner.kill()
                else:
                    duplicate = self.cli("resume", journal, "--worker", binary, ok=False)
                    self.assertEqual(duplicate["error"], "AlreadyOwned")
                    self.assertEqual(self.cli("pause", journal)["state"], "ControlRequested")
                try:
                    stdout, stderr = owner.communicate(timeout=12)
                except subprocess.TimeoutExpired:
                    owner.kill()
                    owner.communicate(timeout=5)
                    raise
                if not kill:
                    self.assertEqual(owner.returncode, 0, stdout + stderr)
                    self.assertEqual(json.loads(stdout)["state"], "Paused")
            result = self.cli("resume", journal, "--worker", binary)
            self.assertEqual(result["trialId"], initial["trialId"])
            self.assertEqual(result["state"], "Completed")
            self.assertEqual(result["progress"], 5)
            self.assertNotIn(operation, result["pendingOperations"])
            self.assertEqual([r["completedTurns"] for r in result["artifacts"]["0"]["observations"]],
                             [2, 5])

    def test_fake_budget_stops_before_a_second_dispatch(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            quota = {"cost": 7, "tokens": 2048, "requests": 1}
            grant = {"id": str(uuid.uuid4()), "version": 1, "notBeforeMs": 0,
                     "expiresMs": time.time_ns() // 1_000_000 + 60_000,
                     "experimentLimit": quota, "trialLimit": quota, "ceiling": quota,
                     "maxWireBytes": 65536, "maxOutputTokens": 512,
                     "purposes": ["MemoryTraits", "Stamina", "Decision"],
                     "data": ["system", "soul", "name", "world", "place", "currentActivity",
                              "participants", "experiences", "ownDecision"]}
            grant["pricing"] = {
                "id": str(uuid.uuid4()), "version": 1, "currency": "USD", "minorUnitExponent": 6,
                "inputPerMillion": 0, "outputPerMillion": 0, "countFee": 0, "generationFee": 3,
                "maxInputTokens": 512, "maxRequestCost": 7, "includesReasoningInOutput": True,
                "evidenceSha256": "e" * 64, "exactSettlement": True,
            }
            plan["phases"] = [{"target": 1, "options": {"fakeGrant": grant}}]
            plan_path, journal = root / "plan.json", root / "run.sqlite"
            plan_path.write_text(json.dumps(plan), encoding="utf-8")
            binary = os.environ["MEDERIUM_TEST_WORKER"]
            self.cli("init", plan_path, journal)
            result = self.cli("start", journal, "--worker", binary, ok=False)
            self.assertEqual(result["state"], "Blocked")
            self.assertEqual(result["progress"], 0)
            self.assertEqual(result["budget"]["spent"], {"cost": 3, "tokens": 40, "requests": 1})
            self.assertEqual(result["budget"]["confirmedCost"], 3)
            self.assertEqual(result["budget"]["conservativeCost"], 0)
            self.assertEqual(result["budget"]["held"]["requests"], 0)
