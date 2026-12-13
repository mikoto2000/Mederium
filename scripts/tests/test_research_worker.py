import os
import shutil
import subprocess
import unittest
import uuid
from pathlib import Path

from scripts.experiment_harness.core import HarnessError, read_json
from scripts.experiment_harness.protocol import Pipe
from scripts.experiment_harness.research_worker import call, command

FIXTURES = Path("scripts/experiment_harness/fixtures")
DENIED = (
    "start", "advance", "resume", "autoAdvance", "previewChange", "applyChange", "prepare",
    "httpsConfiguration", "approveHttpsRoute", "approvalPreview", "credential-set",
    "credential-revoke", "authorizeFake", "authorizeHttps", "registerAllocation",
    "registerPricingEvidence", "allocation-update", "allocationUpdate", "allocationStatus",
    "allocationStop", "monitor-allocation", "connectionTest", "preflightHttps", "budgetStatus",
    "usageList", "usageHistory", "usageReconcile", "modelList", "countInput", "diagnostic",
    "checkpoint", "restore", "fork", "initialize", "fake", "capturePage",
)


def request(pipe, trial, method):
    pipe.send({"protocolVersion": 1, "trialId": trial, "operationId": str(uuid.uuid4()),
               "expectedRevision": 0, "method": method, "params": {}})
    return pipe.receive()


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER") and os.name == "nt", "requires Windows DEV worker")
class ResearchWorkerTests(unittest.TestCase):
    def test_native_pipe_install_replay_reopen_and_closed_routes(self):
        binary = os.environ["MEDERIUM_TEST_WORKER"]
        experiment, trial, operation = (str(uuid.uuid4()) for _ in range(3))
        manifest = read_json((FIXTURES / "research-envelope-v1.json").read_bytes())
        experiment_dir = None
        try:
            with Pipe(command(binary, experiment, trial)) as pipe:
                hello = call(pipe, trial, str(uuid.uuid4()), "hello")
                self.assertFalse(hello["realApi"])
                inbox = Path(call(pipe, trial, str(uuid.uuid4()), "researchPrepare")["inputDirectory"])
                self.assertEqual(inbox.parent.name, trial)
                self.assertEqual(inbox.parents[2].name, experiment)
                self.assertEqual(inbox.parents[3].name, "research-experiments")
                experiment_dir = inbox.parents[2]
                artifact = inbox / (manifest["artifact"]["id"] + ".json")
                raw = (FIXTURES / "research-seed-v1.json").read_bytes()
                artifact.write_bytes(raw + b" ")
                with self.assertRaisesRegex(HarnessError, "InvalidResearchSeed"):
                    call(pipe, trial, operation, "researchInitialize", manifest)
                artifact.write_bytes(raw)
                receipt = call(pipe, trial, operation, "researchInitialize", manifest)
                self.assertEqual(receipt["artifactSha256"], manifest["artifact"]["sha256"])
                self.assertEqual(receipt["observation"]["startCoordinate"], 386)
                self.assertEqual(receipt["observation"]["completedTurns"], 0)
                self.assertEqual(receipt["observation"]["executions"], 0)
                self.assertEqual(receipt["observation"]["accountingEntries"], 0)
                self.assertFalse(receipt["executable"])
                self.assertEqual(call(pipe, trial, operation, "researchInitialize", manifest), receipt)
                before = {p.relative_to(experiment_dir): p.read_bytes()
                          for p in experiment_dir.rglob("*") if p.is_file() and p.name != "owner.lock"}
                for method in DENIED:
                    with self.subTest(method=method):
                        denied = request(pipe, trial, method)
                        self.assertEqual(denied["error"]["code"], "ResearchExecutionDisabled")
                unchanged = {p.relative_to(experiment_dir): p.read_bytes()
                             for p in experiment_dir.rglob("*") if p.is_file() and p.name != "owner.lock"}
                self.assertEqual(before, unchanged)
                self.assertFalse(any("sqlite" in p.suffix for p in unchanged))
            with Pipe(command(binary, experiment, trial, True)) as pipe:
                self.assertEqual(call(pipe, trial, str(uuid.uuid4()), "researchObserve")["receipt"], receipt)
                self.assertEqual(request(pipe, trial, "advance")["status"], "rejected")
            for worker in filter(None, (binary, os.environ.get("MEDERIUM_B1_LEGACY_WORKER"))):
                for flag in ("--allocation-control", "--reopen"):
                    args = [worker, "mederium-resident-memory-v2", experiment, trial, flag]
                    denied = subprocess.run(args, input=b"", capture_output=True, timeout=15)
                    self.assertNotEqual(denied.returncode, 0)
                    self.assertEqual(denied.stdout, b"")
                if worker != binary:
                    denied = subprocess.run(command(worker, experiment, trial, True), input=b"",
                                            capture_output=True, timeout=15)
                    self.assertNotEqual(denied.returncode, 0)
                    self.assertEqual(denied.stdout, b"")
        finally:
            if experiment_dir and experiment_dir.name == experiment and experiment_dir.parent.name == "research-experiments":
                # The worker attested this new UUID directory; never remove its parent.
                shutil.rmtree(experiment_dir)
