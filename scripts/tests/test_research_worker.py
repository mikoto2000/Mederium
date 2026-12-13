import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
import uuid
from contextlib import closing
from pathlib import Path
from unittest.mock import Mock

from scripts.experiment_harness.core import HarnessError, read_json
from scripts.experiment_harness.mederium import PRODUCT_CONTRACT, trial_root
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
    "events", "observe", "observeCurrent",
    "init", "validate", "artifacts", "report", "https-configuration", "approve-route",
    "approval-preview", "authorize-https", "preflight", "connection-test", "budget-status",
    "usage-list", "usage-history", "usage-reconcile", "register-pricing", "register-allocation",
    "allocation-status",
)


def request(pipe, trial, method, params=None):
    pipe.send({"protocolVersion": 1, "trialId": trial, "operationId": str(uuid.uuid4()),
               "expectedRevision": 0, "method": method, "params": params or {}})
    return pipe.receive()


class ResearchClientTests(unittest.TestCase):
    def test_rejects_before_sending_and_checks_the_worker_contract(self):
        pipe = Mock()
        trial, operation = (str(uuid.uuid4()) for _ in range(2))
        for method in DENIED:
            with self.assertRaisesRegex(HarnessError, "ResearchExecutionDisabled"):
                call(pipe, trial, operation, method)
        pipe.send.assert_not_called()

        from scripts.experiment_harness.research_worker import CAPABILITY, FORMAT, SAFE, SCHEMA
        hello = {"researchCapability": CAPABILITY, "format": FORMAT, "schema": SCHEMA,
                 "protocolVersion": 1, "canAdvance": False, "realApi": False, "capabilities": list(SAFE)}
        for field, invalid in (("protocolVersion", 0), ("schema", "unknown"), ("format", "unknown"),
                               ("researchCapability", "unknown"), ("canAdvance", True),
                               ("protocolVersion", True), ("capabilities", None),
                               ("capabilities", [{}]), ("capabilities", list(SAFE) + ["hello"])):
            pipe.receive.return_value = {"operationId": operation, "status": "completed",
                                         "result": hello | {field: invalid}}
            with self.assertRaisesRegex(HarnessError, "UnsupportedResearchSeed"):
                call(pipe, trial, operation, "hello")


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER") and os.name == "nt", "requires Windows DEV worker")
class ResearchWorkerTests(unittest.TestCase):
    def test_native_restore_rejects_research_container_after_manifest_file_checks(self):
        workers = [os.environ["MEDERIUM_TEST_WORKER"]]
        if legacy := os.environ.get("MEDERIUM_B1_LEGACY_WORKER"):
            workers.append(legacy)
        experiment, trial = (str(uuid.uuid4()) for _ in range(2))
        envelope = read_json((FIXTURES / "research-envelope-v1.json").read_bytes())
        with Pipe(command(workers[0], experiment, trial)) as pipe:
            inbox = Path(call(pipe, trial, str(uuid.uuid4()), "researchPrepare")["inputDirectory"])
            artifact = inbox / (envelope["artifact"]["id"] + ".json")
            artifact.write_bytes((FIXTURES / "research-seed-v1.json").read_bytes())
            call(pipe, trial, str(uuid.uuid4()), "researchInitialize", envelope)
            container = (inbox.parent / "research-state" / "state.seed").read_bytes()
        for index, worker in enumerate(workers):
            with self.subTest(worker="current" if index == 0 else "legacy"):
                self.check_restore_boundary(worker, container)

    def check_restore_boundary(self, worker, container):
        plan = read_json(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
        experiment = plan["experimentId"] = str(uuid.uuid4())
        plan["setup"]["baselineEvidence"] = 1
        plan["phases"] = plan["phases"][:1]
        plan["phases"][0]["target"] = 1
        plan["phases"][0]["options"]["observeAt"] = [1]

        def cli(*args, succeed=True):
            result = subprocess.run(
                [sys.executable, "-E", "-B", "-m", "scripts.experiment_harness", *map(str, args)],
                capture_output=True, timeout=60,
            )
            self.assertEqual(result.returncode == 0, succeed, result.stdout + result.stderr)
            return read_json(result.stdout)

        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            definition = path / "plan.json"
            journal = path / "journal.sqlite"
            definition.write_text(json.dumps(plan), encoding="utf8")
            source = cli("init", definition, journal)["trialId"]
            result = cli("start", journal, "--worker", worker)
            self.assertEqual(result["state"], "Completed")
            artifact = result["artifacts"]["0"]["checkpoint"]["artifactId"]
            checkpoint = trial_root(experiment) / source / "checkpoints" / artifact
            manifest_path = checkpoint / "manifest.json"
            manifest = read_json(manifest_path.read_bytes())
            params = {"sourceTrialId": source, "checkpointId": artifact,
                      "manifestDigest": None, "httpsPlan": None}
            control = str(uuid.uuid4())
            with Pipe([worker, PRODUCT_CONTRACT, experiment, control]) as pipe:
                self.assertEqual(request(pipe, control, "restore", params)["status"], "completed")
            for name, payload in (("sealed", container), ("empty-staging", b"")):
                with self.subTest(form=name):
                    (checkpoint / "state.sqlite").write_bytes(payload)
                    manifest["files"][0].update(bytes=len(payload), digest=hashlib.sha256(payload).hexdigest())
                    manifest_path.write_text(json.dumps(manifest), encoding="utf8")
                    snapshot = {p.name: p.read_bytes() for p in checkpoint.iterdir()}
                    target = str(uuid.uuid4())
                    with Pipe([worker, PRODUCT_CONTRACT, experiment, target]) as pipe:
                        denial = request(pipe, target, "restore", params)
                        self.assertEqual(denial["error"]["code"], "IncompatibleSnapshot")
                    fork = path / f"{name}.sqlite"
                    failed = cli("fork", journal, fork, "--phase", 1, "--worker", worker, succeed=False)
                    self.assertEqual(failed["error"], "ArtifactDigestMismatch")
                    # The local CLI journal can exist without a restored product DB.
                    with closing(sqlite3.connect(fork.as_uri() + "?mode=ro", uri=True)) as local:
                        fork_trial = local.execute("SELECT trial FROM run WHERE id=1").fetchone()[0]
                    self.assertEqual({p.name: p.read_bytes() for p in checkpoint.iterdir()}, snapshot)
                    for destination in (target, fork_trial):
                        self.assertFalse(any((trial_root(experiment) / destination).rglob("*.sqlite*")))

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
                alias = inbox / "hardlink-test.json"
                os.link(artifact, alias)
                with self.assertRaises(HarnessError):
                    call(pipe, trial, operation, "researchInitialize", manifest)
                alias.unlink()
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
                normal = [worker, PRODUCT_CONTRACT, experiment, trial]
                control = {"protocolVersion": 1, "trialId": trial, "operationId": str(uuid.uuid4()),
                           "method": "allocationStatus", "params": {"lease": str(uuid.uuid4())}}
                for args, payload in (
                    (["--reopen"], b""),
                    (["--allocation-control"], json.dumps(control).encode()),
                    (["--credential-set", str(uuid.uuid4()), str(uuid.uuid4()), "0"], b""),
                    (["--credential-revoke", str(uuid.uuid4()), str(uuid.uuid4()), "0"], b""),
                ):
                    denied = subprocess.run(normal + args, input=payload, capture_output=True, timeout=15)
                    self.assertNotEqual(denied.returncode, 0)
                    self.assertEqual(denied.stdout, b"")
                    self.assertIn(b"ResourceUnavailable", denied.stderr)
                destination = str(uuid.uuid4())
                with Pipe([worker, PRODUCT_CONTRACT, experiment, destination]) as pipe:
                    rejection = request(pipe, destination, "restore", {
                        "sourceTrialId": trial,
                        "checkpointId": str(uuid.uuid4()),
                        "manifestDigest": None,
                        "httpsPlan": None,
                    })
                    self.assertEqual(rejection["status"], "rejected")
                destination_root = trial_root(experiment) / destination
                self.assertFalse(any(destination_root.rglob("*.sqlite*")))
                self.assertFalse((trial_root(experiment) / trial).exists())
                if worker != binary:
                    denied = subprocess.run(command(worker, experiment, trial, True), input=b"",
                                            capture_output=True, timeout=15)
                    self.assertNotEqual(denied.returncode, 0)
                    self.assertEqual(denied.stdout, b"")
        finally:
            if experiment_dir and experiment_dir.name == experiment and experiment_dir.parent.name == "research-experiments":
                # The worker attested this new UUID directory; never remove its parent.
                shutil.rmtree(experiment_dir)
