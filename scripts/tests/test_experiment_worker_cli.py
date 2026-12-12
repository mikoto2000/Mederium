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
            restored = self.cli("fork", journal, branch, "--phase", 1, "--worker", binary)
            self.assertEqual(restored["progress"], 1)
            self.assertEqual(restored["state"], "Paused")
            self.assertTrue(restored["lineage"]["sourceTrialId"])
            finished = self.cli("resume", branch, "--worker", binary)
            self.assertEqual(finished["state"], "Completed")
            self.assertEqual(finished["progress"], 2)

            # Simulate a missing receipt and then a missing observation file in a private journal.
            from scripts.experiment_harness.core import Journal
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
                     "purposes": ["Stamina", "Decision"],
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
