"""Windows CLI regression for explicit evaluation storage."""
import base64
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import time
import tempfile
import unittest
import uuid
from contextlib import ExitStack, closing
from pathlib import Path

from scripts.experiment_harness.core import Journal, canonical, digest, validate
from scripts.experiment_harness.mederium import PRODUCT_CONTRACT
from scripts.experiment_harness.protocol import Pipe
from scripts.experiment_harness.storage_root import StorageRoot


@unittest.skipUnless(os.name == "nt", "Windows explicit storage")
class StorageRootTests(unittest.TestCase):
    def test_rejects_relative_root_before_creating_journal(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            journal = root / "run.sqlite"
            result = subprocess.run(
                [sys.executable, "-B", "-m", "scripts.evaluation", "init",
                 "scripts/experiment_harness/examples/fake-600.json", str(journal),
                 "--storage-root", "relative"],
                capture_output=True, timeout=20,
            )
            self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
            self.assertEqual(json.loads(result.stdout), {"error": "StorageRootInvalid"})
            self.assertEqual(list(root.iterdir()), [])


@unittest.skipUnless(os.name == "nt" and os.environ.get("MEDERIUM_TEST_SCOPED_WORKER"),
                     "requires a Windows worker built for the explicit storage tests")
class NativeStorageRootTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.base = Path(directory.name).resolve()
        self.binary = Path(os.environ["MEDERIUM_TEST_SCOPED_WORKER"]).resolve(strict=True)
        contract = json.loads(subprocess.check_output([self.binary, "--storage-root-contract"], timeout=10))
        with self.binary.open("rb") as stream:
            fingerprint = hashlib.file_digest(stream, "sha256").hexdigest()
        self.record = self.base / "synthetic-worker-record.json"
        self.record.write_bytes(canonical(contract | {
            "version": 2, "storageRootContract": 1, "gitSha": "f" * 40,
            "binarySha256": fingerprint,
        }))
        self.plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
        self.plan["experimentId"] = str(uuid.uuid4())
        self.plan["phases"] = [
            {"target": 1, "options": {"observeAt": [1], "checkpoint": True}},
            {"target": 2, "options": {"observeAt": [2], "checkpoint": True}},
        ]
        self.definition = self.base / "definition.json"
        self.env = os.environ | {"MEDERIUM_PROFILE": "1"}
        self.product = self.base / "synthetic-product"
        self.product.mkdir()
        self.sentinel = self.product / "mederium.db"
        self.sentinel.write_bytes(b"synthetic sentinel")

    def command(self, *args):
        return [sys.executable, "-B", "-m", "scripts.evaluation", *map(str, args)]

    def cli(self, *args, code=0):
        process = subprocess.run(self.command(*args), capture_output=True, timeout=45, env=self.env)
        self.assertEqual(process.returncode, code, process.stdout + process.stderr)
        return json.loads(process.stdout)

    def init(self, root, *, code=0):
        self.definition.write_bytes(canonical(self.plan))
        journal = root / "journals" / "run.sqlite"
        init = self.cli("init", self.definition, journal, "--storage-root", root,
                        "--worker", self.binary, "--worker-record", self.record, code=code)
        return journal, init

    def worker_args(self, root):
        return ("--storage-root", root, "--worker", self.binary, "--worker-record", self.record)

    def trial_path(self, root, trial):
        return root / "experiments" / self.plan["experimentId"] / "trials" / trial

    def test_managed_cli_resumes_and_exports_only_with_matching_root(self):
        root = self.base / "A"
        other = self.base / "B"
        other.mkdir()
        capture = {"approvalRef": self.plan["setup"]["approvalRef"], "public": True,
                   "memory": True, "estimatedRows": 16}
        for phase in self.plan["phases"]:
            phase["options"]["capture"] = capture
        journal, init = self.init(root)
        self.init(other)
        paused = self.cli("start", journal, *self.worker_args(root), "--through-phase", 1)
        self.assertEqual((paused["state"], paused["progress"]), ("Paused", 1), paused)
        trial = self.trial_path(root, init["trialId"])
        self.assertTrue((trial / "generation-2" / "mederium.db").is_file())
        self.assertTrue((trial / "owner.lock").is_file())
        self.assertTrue((trial / "storage-plan.json").is_file())
        self.assertTrue(any((trial / "diagnostics").rglob("*.jsonl")))
        self.assertTrue(any((trial / "observations").iterdir()))
        self.assertTrue(any((trial / "checkpoints").iterdir()))
        self.assertTrue(any((trial / "captures").iterdir()))
        self.assertTrue((journal.parent / "run.sqlite.owner").is_file())
        self.assertTrue((journal.parent / "run.sqlite.plan.json").is_file())
        self.assertTrue(journal.with_suffix(".sqlite.native").is_file())
        self.assertEqual(self.cli("fork", journal, journal.with_name("capture-fork.sqlite"),
                                  "--phase", 1, *self.worker_args(root), code=3)["error"],
                         "ForkCaptureUnsupported")

        self.assertEqual(self.cli("status", journal, code=3)["error"], "StorageRootRequired")
        self.assertEqual(self.cli("resume", journal, *self.worker_args(other), code=3)["error"],
                         "StoragePathOutsideNamespace")
        copied = other / "journals" / "copied.sqlite"
        shutil.copyfile(journal, copied)
        shutil.copyfile(journal.with_suffix(".sqlite.plan.json"), copied.with_suffix(".sqlite.plan.json"))
        self.assertEqual(self.cli("status", copied, "--storage-root", other, code=3)["error"],
                         "StorageRootMismatch")
        quarantine = root / "held-trial"
        trial.rename(quarantine)
        self.assertEqual(self.cli("resume", journal, *self.worker_args(root), code=3)["error"],
                         "StorageTrialMissing")
        plan_hash = hashlib.sha256(journal.with_suffix(".sqlite.plan.json").read_bytes()).hexdigest()
        refused = subprocess.run([self.binary, PRODUCT_CONTRACT, self.plan["experimentId"], init["trialId"],
                                  "--storage-root", root, journal.name, plan_hash],
                                 input=b"", capture_output=True, timeout=10)
        self.assertEqual(refused.returncode, 1)
        self.assertFalse(trial.exists())
        quarantine.rename(trial)
        complete = self.cli("resume", journal, *self.worker_args(root))
        self.assertEqual((complete["state"], complete["progress"]), ("Completed", 2), complete)
        self.assertEqual(complete["trialId"], init["trialId"])
        self.assertEqual(list((other / "experiments").iterdir()), [])
        phases = self.cli("artifacts", journal, "--storage-root", root)["verifiedPhases"]
        self.assertEqual([(phase["phase"], phase["verified"]) for phase in phases], [(1, True), (2, True)])
        report = root / "exports" / "report.json"
        events = root / "exports" / "events.jsonl"
        self.assertTrue(self.cli("report", journal, "--storage-root", root, "--output", report)["materialsComplete"])
        self.cli("events", journal, "--storage-root", root, "--phase", 2, "--output", events)
        self.assertGreater(events.stat().st_size, 0)
        self.assertEqual(self.cli("report", journal, "--storage-root", root,
                                  "--output", self.base / "report.json", code=3)["error"],
                         "StoragePathOutsideNamespace")
        self.assertFalse((self.base / "report.json").exists())
        moved = self.base / "moved"
        root.rename(moved)
        moved_journal = moved / "journals" / journal.name
        self.assertEqual(self.cli("status", moved_journal, "--storage-root", moved, code=3)["error"],
                         "StorageRootMismatch")
        self.assertFalse(root.exists())
        self.assertEqual(self.sentinel.read_bytes(), b"synthetic sentinel")

    def test_invalid_storage_and_native_offline_boundary(self):
        root = self.base / "fresh"
        journal, init = self.init(root)
        self.assertEqual(self.init(self.product, code=3)[1]["error"], "StorageRootUnavailable")
        self.assertEqual(self.init(root / "exports" / "nested", code=3)[1]["error"], "StorageRootUnavailable")
        self.assertEqual(self.init(self.base / "missing" / "root", code=3)[1]["error"],
                         "StorageRootUnavailable")
        self.assertEqual(self.init(self.sentinel, code=3)[1]["error"], "StorageRootUnavailable")
        long = self.base / ("long" * 25)
        self.assertEqual(self.init(long, code=3)[1]["error"], "StorageRootInvalid")
        self.assertFalse(long.exists())
        alias = self.base / "alias"
        subprocess.run(["cmd", "/c", "mklink", "/J", str(alias), str(self.product)],
                       check=True, capture_output=True)
        try:
            self.assertEqual(self.init(alias, code=3)[1]["error"], "StorageRootUnavailable")
        finally:
            alias.rmdir()
        self.assertEqual(list(self.product.iterdir()), [self.sentinel])

        trial = init["trialId"]
        plan_hash = hashlib.sha256(journal.with_suffix(".sqlite.plan.json").read_bytes()).hexdigest()
        command = [self.binary, PRODUCT_CONTRACT, self.plan["experimentId"], trial,
                   "--storage-root", root, journal.name, plan_hash]
        rejected = subprocess.run(command[:-1] + ["0" * 64], input=b"", capture_output=True, timeout=10)
        self.assertEqual((rejected.returncode, rejected.stderr.strip()), (1, b"StorageRootMismatch"))
        research = subprocess.run([self.binary, "mederium-research-seed-v1", *command[2:]],
                                  input=b"", capture_output=True, timeout=10)
        self.assertEqual(research.returncode, 1, research.stdout + research.stderr)
        self.assertFalse(self.trial_path(root, trial).exists())
        with Pipe(command) as pipe:
            for method in ("httpsConfiguration", "approveHttpsRoute", "authorizeHttps",
                           "connectionTest", "preflightHttps"):
                pipe.send({"operationId": str(uuid.uuid4()), "trialId": trial, "protocolVersion": 1,
                           "method": method, "params": {}})
                self.assertEqual(pipe.receive()["error"]["code"], "StorageRootOfflineOnly")
            setup = self.plan["setup"]
            setup["definitions"]["world"]["name"] = "A different synthetic world"
            pipe.send({"operationId": str(uuid.uuid4()), "trialId": trial, "protocolVersion": 1,
                       "method": "initialize", "expectedRevision": 0,
                       "params": setup | {"settingsVersion": 1, "definitionsDigest": digest(setup["definitions"])}})
            self.assertEqual(pipe.receive()["error"]["code"], "StorageDefinitionMismatch")
            pipe.send({"operationId": str(uuid.uuid4()), "trialId": trial, "protocolVersion": 1,
                       "method": "shutdown", "params": {}})
            self.assertEqual(pipe.receive()["status"], "completed")
            self.assertEqual(pipe.child.wait(timeout=10), 0)
        self.assertFalse((self.trial_path(root, trial) / "generation-2").exists())


    def test_two_roots_with_identical_ids_and_same_root_fork(self):
        left, right = self.base / "A", self.base / "B"
        journal, initial = self.init(left)
        self.init(right)
        with ExitStack() as pins:
            storage = StorageRoot.open(right, pins)
            twin = right / "journals" / "twin.sqlite"
            with Journal.create(twin, validate(self.plan), trial=initial["trialId"], storage=storage):
                pass
        before = twin.read_bytes()
        parent = self.cli("start", journal, *self.worker_args(left), "--through-phase", 1)
        self.assertEqual(parent["state"], "Paused")
        self.assertEqual(twin.read_bytes(), before)
        self.assertFalse(self.trial_path(right, initial["trialId"]).exists())

        child = left / "journals" / "child.sqlite"
        fork = self.cli("fork", journal, child, "--phase", 1, *self.worker_args(left))
        self.assertEqual(fork["lineage"]["sourceTrialId"], initial["trialId"])
        self.assertNotEqual(fork["trialId"], initial["trialId"])
        self.assertEqual(self.cli("resume", child, *self.worker_args(left))["progress"], 2)
        outside = right / "journals" / "child.sqlite"
        self.assertEqual(self.cli("fork", journal, outside, "--phase", 1,
                                  *self.worker_args(left), code=3)["error"], "StoragePathOutsideNamespace")
        self.assertFalse(outside.exists())

        self.assertEqual(self.cli("start", twin, *self.worker_args(right))["state"], "Completed")
        self.assertTrue((self.trial_path(left, initial["trialId"]) / "generation-2" / "mederium.db").exists())
        self.assertTrue((self.trial_path(right, initial["trialId"]) / "generation-2" / "mederium.db").exists())
        self.assertEqual(self.cli("status", journal, "--storage-root", left)["progress"], 1)

    @staticmethod
    def fake_grant():
        quota = {"cost": 0, "tokens": 2_000_000, "requests": 200}
        now = time.time_ns() // 1_000_000
        return {"id": str(uuid.uuid4()), "version": 1, "notBeforeMs": now - 1_000,
                "expiresMs": now + 120_000,
                 "experimentLimit": quota, "trialLimit": quota,
                 "ceiling": {"cost": 0, "tokens": 4096, "requests": 1},
                 "maxWireBytes": 65536, "maxOutputTokens": 512,
                 "purposes": ["MemoryTraits", "Stamina", "Decision", "Utterance", "Summary"],
                 "data": ["system", "soul", "name", "world", "place", "currentActivity",
                          "participants", "experiences", "ownDecision", "memory", "public"]}
    def test_lost_manager_preserves_settled_fake_budget_during_resume(self):
        root = self.base / "loss"
        self.plan["phases"] = [{"target": 5, "options": {"fakeGrant": self.fake_grant(), "observeAt": [1, 5]}}]
        journal, init = self.init(root)
        ledger = root / "admission" / "budget-v1.sqlite"

        def settled():
            with closing(sqlite3.connect(ledger.as_uri() + "?mode=ro", uri=True)) as db:
                return {execution: values for execution, *values in db.execute(
                    "SELECT execution,usage_revision,cost,tokens,requests FROM reservations "
                    "WHERE trial=? AND usage_revision IS NOT NULL", (init["trialId"],))}

        with subprocess.Popen(self.command("start", journal, *self.worker_args(root)),
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=self.env) as owner:
            try:
                deadline = time.monotonic() + 12
                while time.monotonic() < deadline:
                    running = self.cli("status", journal, "--storage-root", root)
                    prior = settled()
                    if running.get("revision", 0) >= 2 and running["pendingOperations"] and prior:
                        break
                    self.assertIsNone(owner.poll(), owner.communicate(timeout=1) if owner.poll() is not None else "")
                else:
                    self.fail("No durable Fake advance with settled usage")
            finally:
                if owner.poll() is None:
                    owner.kill()
                owner.communicate(timeout=5)
        recovered = self.cli("resume", journal, *self.worker_args(root))
        self.assertEqual((recovered["state"], recovered["progress"]), ("Completed", 5), recovered)
        after = settled()
        self.assertEqual({execution: after[execution] for execution in prior}, prior)
        self.assertEqual(recovered["budget"]["spent"]["requests"], len(after))
        self.assertEqual(recovered["budget"]["held"]["requests"], 0)
        self.assertEqual(recovered["pendingOperations"], [])
        self.assertTrue((root / "admission" / "budget-v1.initialized").is_file())
        self.cli("budget-status", journal, *self.worker_args(root))
        self.assertEqual(self.cli("allocation-status", journal, *self.worker_args(root),
                                  "--lease", str(uuid.uuid4()), code=3)["error"], "ResourceUnavailable")
        holding = root / "held-budget.sqlite"
        ledger.rename(holding)
        self.assertEqual(self.cli("status", journal, "--storage-root", root, code=3)["error"],
                         "StorageArtifactMissing")
        self.assertFalse(ledger.exists())
        holding.rename(ledger)

    def test_independent_monitor_latches_stop_in_the_scoped_ledger_and_mailbox(self):
        root = self.base / "monitor"
        lease = str(uuid.uuid4())
        grant = self.fake_grant()
        grant.update(resource={"mode": "monitored-shared", "lease": lease, "allowMonitoringGap": False},
                     issuerPublicKey=base64.b64encode(bytes(range(32))).decode())
        self.plan["resources"]["mode"] = "monitored-shared"
        self.plan["phases"] = [{"target": 1, "options": {"fakeGrant": grant}}]
        journal, initial = self.init(root)
        scope = {"experiment": self.plan["experimentId"], "trial": initial["trialId"]}
        source = self.base / "synthetic-issuer.txt"
        source.write_bytes(b"Synthetic allocation for the offline monitor")
        terms = {"issuer": "test", "route": "https://worker.invalid/v1", "nonCooperativeExcluded": False,
                 "managed": {"issuerPublicKey": grant["issuerPublicKey"], "startMs": grant["notBeforeMs"],
                             "deadlineMs": grant["expiresMs"], "limit": grant["trialLimit"]},
                 "lease": dict(scope, id=lease, keys=["test:shared"], allocation="shared-authorized",
                               observation=None, validUntilMs=grant["expiresMs"],
                               allocationProofSha256=hashlib.sha256(source.read_bytes()).hexdigest())}
        terms_path = self.base / "terms.json"
        terms_path.write_bytes(canonical(terms))
        self.cli("register-allocation", journal, *self.worker_args(root), "--terms", terms_path,
                 "--source", source, "--approved-digest", digest(terms))
        lease_args = ("--lease", lease)
        status = self.cli("allocation-status", journal, *self.worker_args(root), *lease_args)
        self.assertEqual((status["state"], status["revision"]), ("Active", 1))
        inbox = self.base / "independent-inbox"
        inbox.mkdir()
        operation = str(uuid.uuid5(uuid.UUID(lease), "1:observe"))
        response = inbox / f"{operation}.json"
        original = canonical({"operationId": operation, "terms": dict(scope, lease=lease, action="denied")})
        response.write_bytes(original)
        outbox = root / "exports" / "outbox"
        monitor = ("monitor-allocation", journal, *self.worker_args(root), *lease_args,
                   "--through-phase", 1, "--inbox", inbox, "--outbox")
        self.assertEqual(self.cli(*monitor, self.product, code=3)["error"], "StoragePathOutsideNamespace")
        self.assertEqual(self.cli(*monitor, outbox, code=3)["error"], "IssuerEvidenceMismatch")
        self.assertEqual(response.read_bytes(), original)
        self.assertTrue((outbox / f"{operation}.json").is_file())
        marker = root / "admission" / f"monitor-stop-{scope['experiment']}-{scope['trial']}"
        self.assertEqual(marker.read_bytes(), b"IssuerEvidenceMismatch")
        status = self.cli("allocation-status", journal, *self.worker_args(root), *lease_args)
        self.assertEqual((status["state"], status["revision"], status["monitorStopReason"]),
                         ("Revoked", 2, "IssuerEvidenceMismatch"))
