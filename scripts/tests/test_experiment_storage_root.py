"""Windows CLI regression for explicit evaluation storage."""
import base64
import copy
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
        candidate = contract | {
            "version": 2, "storageRootContract": contract["version"], "gitSha": "f" * 40,
            "binarySha256": fingerprint,
        }
        self.record.write_bytes(canonical(candidate))
        # Test-only inputs. Real approvals are managed independently.
        self.approval = self.base / "synthetic-review-approval.json"
        self.approval.write_bytes(canonical({
            "version": 1, "kind": "reviewedExperimentStorageWorker", "worker": candidate,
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
        init = self.cli("init", self.definition, journal, *self.worker_args(root), code=code)
        return journal, init

    def worker_args(self, root):
        return ("--storage-root", root, "--worker", self.binary, "--worker-record", self.record,
                "--worker-approval", self.approval)

    def trial_path(self, root, trial):
        return root / "experiments" / self.plan["experimentId"] / "trials" / trial

    def native(self, root, journal, trial, *, reopen=False):
        fingerprint = hashlib.sha256(journal.with_suffix(".sqlite.plan.json").read_bytes()).hexdigest()
        command = [self.binary, PRODUCT_CONTRACT, self.plan["experimentId"], trial,
                   "--storage-root", root, journal.name, fingerprint]
        return command + (["--reopen"] if reopen else [])

    @staticmethod
    def request(trial, method, params=None, revision=None):
        frame = {"operationId": str(uuid.uuid4()), "trialId": trial, "protocolVersion": 1,
                 "method": method, "params": params or {}}
        if revision is not None:
            frame["expectedRevision"] = revision
        return frame

    def shutdown(self, pipe, trial):
        pipe.send(self.request(trial, "shutdown"))
        self.assertEqual(pipe.receive()["status"], "completed")
        self.assertEqual(pipe.child.wait(timeout=10), 0)

    def fork_journal(self, root, filename, plan, lineage):
        path = root / "journals" / filename
        with ExitStack() as pins:
            storage = StorageRoot.open(root, pins)
            with Journal.create(path, validate(plan), lineage=lineage, storage=storage) as child:
                if lineage:
                    child.save(state="Paused", phase=lineage["phase"],
                               progress=lineage["checkpoint"]["completedTurns"])
                return path, child.trial

    def test_native_scoped_restore_checks_lineage_and_source_before_creating_db(self):
        root = self.base / "fork"
        parent, init = self.init(root)
        paused = self.cli("start", parent, "--through-phase", 1, *self.worker_args(root))
        lineage = {"sourceTrialId": init["trialId"], "sourceDefinitionDigest": init["definitionDigest"],
                   "checkpoint": paused["artifacts"]["0"]["checkpoint"], "phase": 1}
        checkpoint = lineage["checkpoint"]
        approved = {"sourceTrialId": init["trialId"], "checkpointId": checkpoint["artifactId"],
                    "manifestDigest": checkpoint["digest"]}
        another = copy.deepcopy(self.plan)
        another["setup"]["definitions"]["world"]["name"] = "Different synthetic world"
        another["setup"]["definitionsDigest"] = digest(another["setup"]["definitions"])
        collecting = copy.deepcopy(self.plan)
        collecting["phases"][0]["options"]["capture"] = {
            "public": True, "memory": False, "estimatedRows": 16,
            "approvalRef": self.plan["setup"]["approvalRef"],
        }

        def refuses(name, plan, frozen, params, error):
            path, trial = self.fork_journal(root, name + ".sqlite", plan, frozen)
            with Pipe(self.native(root, path, trial)) as worker:
                worker.send(self.request(trial, "restore", params, revision=0))
                self.assertEqual(worker.receive()["error"]["code"], error)
                self.shutdown(worker, trial)
            self.assertFalse((self.trial_path(root, trial) / "generation-2").exists())

        refuses("fresh", self.plan, None, approved, "ForkLineageMismatch")
        refuses("no-digest", self.plan, lineage,
                {key: value for key, value in approved.items() if key != "manifestDigest"},
                "ForkLineageMismatch")
        refuses("different-checkpoint", self.plan, lineage, approved | {"checkpointId": str(uuid.uuid4())},
                "ForkLineageMismatch")
        refuses("different-source", self.plan, lineage, approved | {"sourceTrialId": str(uuid.uuid4())},
                "ForkLineageMismatch")
        refuses("different-phase", self.plan, lineage | {"phase": 2}, approved, "IncompatibleSnapshot")
        refuses("source-plan", self.plan, lineage | {"sourceDefinitionDigest": "a" * 64},
                approved, "IncompatibleSnapshot")
        refuses("child-plan", another, lineage, approved, "IncompatibleSnapshot")
        refuses("collecting", collecting, lineage, approved, "IncompatibleSnapshot")

        source_db = self.trial_path(root, init["trialId"]) / "generation-2" / "mederium.db"
        saved = source_db.read_bytes()
        with closing(sqlite3.connect(source_db)) as db, db:
            db.execute("UPDATE experiment_checkpoints SET receipt='null' WHERE operation_id=?",
                       (checkpoint["artifactId"],))
        try:
            refuses("unsettled-native-receipt", self.plan, lineage, approved, "IncompatibleSnapshot")
        finally:
            source_db.write_bytes(saved)

        saved = parent.read_bytes()
        with closing(sqlite3.connect(parent)) as db, db:
            db.execute("UPDATE operations SET status='pending' WHERE id=?", (checkpoint["artifactId"],))
        try:
            refuses("unsettled-source-journal", self.plan, lineage, approved, "IncompatibleSnapshot")
        finally:
            parent.write_bytes(saved)

        path, child = self.fork_journal(root, "changed-lineage.sqlite", self.plan, lineage)
        with closing(sqlite3.connect(path)) as db, db:
            raw = db.execute("SELECT snapshot FROM run WHERE id=1").fetchone()[0]
            snapshot = json.loads(raw)
            snapshot["lineage"]["phase"] = 2
            db.execute("UPDATE run SET snapshot=? WHERE id=1", (canonical(snapshot),))
        self.assertEqual(self.cli("status", path, "--storage-root", root, code=3)["error"],
                         "StorageRootMismatch")
        native = subprocess.run(self.native(root, path, child), input=b"", capture_output=True, timeout=10)
        self.assertEqual((native.returncode, native.stderr.strip()), (1, b"StorageRootMismatch"))
        self.assertFalse(self.trial_path(root, child).exists())

        path, child = self.fork_journal(root, "approved.sqlite", self.plan, lineage)
        with Pipe(self.native(root, path, child)) as worker:
            init_params = self.plan["setup"] | {"settingsVersion": 1}
            worker.send(self.request(child, "initialize", init_params, revision=0))
            self.assertEqual(worker.receive()["error"]["code"], "ForkLineageMismatch")
            restore = self.request(child, "restore", approved, revision=0)
            worker.send(restore)
            restored = worker.receive()
            self.assertEqual(restored["status"], "completed")
            self.assertEqual(restored["result"]["completedTurns"], 1)
            self.shutdown(worker, child)
        with Pipe(self.native(root, path, child, reopen=True)) as worker:
            worker.send(restore)
            self.assertEqual(worker.receive()["result"], restored["result"])
            self.shutdown(worker, child)
        self.assertEqual(parent.read_bytes(), saved)

    def test_native_scoped_restore_refuses_a_capture_source(self):
        root = self.base / "capturing"
        self.plan["phases"][0]["options"]["capture"] = {
            "public": True, "memory": False, "estimatedRows": 16,
            "approvalRef": self.plan["setup"]["approvalRef"],
        }
        parent, init = self.init(root)
        paused = self.cli("start", parent, "--through-phase", 1, *self.worker_args(root))
        receipt = paused["artifacts"]["0"]["checkpoint"]
        lineage = {"sourceTrialId": init["trialId"], "sourceDefinitionDigest": init["definitionDigest"],
                   "checkpoint": receipt, "phase": 1}
        path, child = self.fork_journal(root, "child.sqlite", self.plan, lineage)
        with Pipe(self.native(root, path, child)) as worker:
            worker.send(self.request(child, "restore", {"sourceTrialId": init["trialId"],
                                                        "checkpointId": receipt["artifactId"],
                                                        "manifestDigest": receipt["digest"]}, revision=0))
            self.assertEqual(worker.receive()["error"]["code"], "IncompatibleSnapshot")
            self.shutdown(worker, child)
        self.assertFalse((self.trial_path(root, child) / "generation-2").exists())

    def test_independent_approval_refuses_before_root_creation(self):
        root = self.base / "approval"
        self.definition.write_bytes(canonical(self.plan))
        target = ("init", self.definition, root / "journals" / "run.sqlite", *self.worker_args(root))
        self.assertEqual(self.cli(*target[:-2], code=3)["error"], "WorkerApprovalRequired")
        review = json.loads(self.approval.read_bytes())
        for field, replacement in (("gitSha", "e" * 40), ("compatibleBuild", "2" * 64),
                                   ("binarySha256", "1" * 64)):
            changed = review | {"worker": review["worker"] | {field: replacement}}
            self.approval.write_bytes(canonical(changed))
            self.assertEqual(self.cli(*target, code=3)["error"], "WorkerApprovalMismatch")
            self.assertFalse(root.exists())
        self.approval.write_bytes(canonical(review))
        self.init(root)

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
        root_id = json.loads((root / ".mederium-evaluation-root.json").read_bytes())["rootId"]
        with closing(sqlite3.connect((trial / "generation-2" / "mederium.db").as_uri() + "?mode=ro", uri=True)) as db:
            self.assertEqual(db.execute("SELECT root_id, trial_id, plan_digest FROM experiment_storage_binding").fetchone(),
                             (root_id, init["trialId"], init["definitionDigest"]))
        with closing(sqlite3.connect((root / "admission" / "budget-v1.sqlite").as_uri() + "?mode=ro", uri=True)) as db:
            self.assertEqual(db.execute("SELECT root_id FROM experiment_admission_storage").fetchone(),
                             (root_id,))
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
            approved_setup = self.plan["setup"] | {"settingsVersion": 1}
            for params in (
                approved_setup | {"fakeSettings": approved_setup["fakeSettings"] | {"model": "other-fake"}},
                approved_setup | {"approvalRef": str(uuid.uuid4())},
                approved_setup | {"capturePolicy": []},
            ):
                pipe.send(self.request(trial, "initialize", params, revision=0))
                self.assertEqual(pipe.receive()["error"]["code"], "StorageInitializationMismatch")
            setup = copy.deepcopy(self.plan["setup"])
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
        child_record = json.loads(child.with_suffix(".sqlite.plan.json").read_bytes())
        self.assertEqual(child_record["lineageDigest"], digest(fork["lineage"]))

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
        child_db = self.trial_path(left, fork["trialId"]) / "generation-2" / "mederium.db"
        with closing(sqlite3.connect(child_db.as_uri() + "?mode=ro", uri=True)) as db:
            self.assertEqual(db.execute("SELECT trial_id,plan_digest FROM experiment_storage_binding").fetchone(),
                             (fork["trialId"], fork["definitionDigest"]))

        left_db = self.trial_path(left, initial["trialId"]) / "generation-2" / "mederium.db"
        right_db = self.trial_path(right, initial["trialId"]) / "generation-2" / "mederium.db"
        saved = left_db.read_bytes()
        foreign_db = right_db.read_bytes()
        left_db.write_bytes(foreign_db)
        try:
            self.assertEqual(self.cli("resume", journal, *self.worker_args(left), code=3)["error"],
                             "StorageTrialUnavailable")
            self.assertEqual(left_db.read_bytes(), foreign_db)
            self.assertEqual(right_db.read_bytes(), foreign_db)
        finally:
            left_db.write_bytes(saved)
        alias = self.base / "additional-link.sqlite"
        alias.hardlink_to(left_db)
        try:
            self.assertEqual(self.cli("resume", journal, *self.worker_args(left), code=3)["error"],
                             "StorageTrialUnavailable")
            self.assertEqual(left_db.read_bytes(), saved)
        finally:
            alias.unlink()

        ledger = left / "admission" / "budget-v1.sqlite"
        foreign_ledger = (right / "admission" / ledger.name).read_bytes()
        saved = ledger.read_bytes()
        ledger.write_bytes(foreign_ledger)
        try:
            self.assertEqual(self.cli("status", journal, "--storage-root", left, code=3)["error"],
                             "StorageAdmissionMismatch")
            native = subprocess.run(self.native(left, journal, initial["trialId"], reopen=True),
                                    input=b"", capture_output=True, timeout=10)
            self.assertEqual((native.returncode, native.stderr.strip()), (1, b"StorageRootMismatch"))
            self.assertEqual(ledger.read_bytes(), foreign_ledger)
        finally:
            ledger.write_bytes(saved)
        self.assertEqual(self.cli("resume", journal, *self.worker_args(left))["progress"], 2)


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

    def test_unknown_response_keeps_the_original_fake_execution_on_reopen(self):
        root = self.base / "unknown"
        self.plan["setup"]["fakeSettings"]["model"] = "offline-unknown-failure"
        self.plan["phases"] = [{"target": 1, "options": {"fakeGrant": self.fake_grant()}}]
        journal, init = self.init(root)
        trial = init["trialId"]
        stopped = self.cli("start", journal, *self.worker_args(root), code=5)
        self.assertEqual((stopped["state"], stopped["progress"]), ("Blocked", 0))
        self.assertGreater(stopped["budget"]["held"]["requests"], 0)
        ledger = root / "admission" / "budget-v1.sqlite"
        product = self.trial_path(root, trial) / "generation-2" / "mederium.db"
        with closing(sqlite3.connect(journal.as_uri() + "?mode=ro", uri=True)) as db:
            request, response = db.execute(
                "SELECT request,response FROM operations WHERE id=?", (stopped["lastAdvance"],)
            ).fetchone()
        previous = json.loads(response)
        self.assertEqual(previous["result"]["anomalyClass"], "blocking")

        def evidence():
            with closing(sqlite3.connect(ledger.as_uri() + "?mode=ro", uri=True)) as db:
                reservations = db.execute(
                    "SELECT execution,usage_revision,cost,tokens,requests FROM reservations ORDER BY execution"
                ).fetchall()
            with closing(sqlite3.connect(product.as_uri() + "?mode=ro", uri=True)) as db:
                executions = db.execute("SELECT execution_id FROM resource_dispatch_claims ORDER BY execution_id").fetchall()
            return reservations, executions

        # The dispatch and reservation are durable, while the response had no usable usage.
        before = evidence()
        held = {row[0] for row in before[0] if row[1] is None}
        self.assertTrue(held)
        self.assertTrue(held <= {execution[0] for execution in before[1]})
        self.assertEqual(self.cli("resume", journal, *self.worker_args(root), code=3)["error"], "TrialTerminal")
        with Pipe(self.native(root, journal, trial, reopen=True)) as pipe:
            wrong_budget = json.loads(request)
            wrong_budget["operationId"] = str(uuid.uuid4())
            wrong_budget["params"]["fakeBudget"]["id"] = str(uuid.uuid4())
            pipe.send(wrong_budget)
            self.assertEqual(pipe.receive()["error"]["code"], "StorageApprovalMismatch")
            pipe.send(json.loads(request))
            self.assertEqual(pipe.receive()["result"], previous["result"])
            self.shutdown(pipe, trial)
        self.assertEqual(evidence(), before)

    def test_interrupted_checkpoint_and_sqlite_sidecars_stay_in_root(self):
        root = self.base / "recover"
        journal, init = self.init(root)
        trial = init["trialId"]
        paused = self.cli("start", journal, "--through-phase", 1, *self.worker_args(root))
        checkpoint = self.request(trial, "checkpoint", {"completedTurns": 1}, paused["revision"])
        destination = self.trial_path(root, trial) / "checkpoints" / checkpoint["operationId"]
        native = self.native(root, journal, trial, reopen=True)
        with Pipe(native) as pipe:
            pipe.send(self.request(trial, "capturePage", {"completedTurns": 1, "after": 0, "limit": 128,
                       "approvalRef": self.plan["setup"]["approvalRef"]}, revision=paused["revision"]))
            self.assertEqual(pipe.receive()["status"], "rejected")
            self.assertFalse((destination.parent.parent / "captures").exists())
            pipe.send(checkpoint)
            published = pipe.receive()["result"]
            self.shutdown(pipe, trial)
        staging = destination.with_suffix(".staging")
        destination.rename(staging)
        before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in staging.iterdir()}
        with Pipe(native) as pipe:
            pipe.send(checkpoint)
            self.assertEqual(pipe.receive()["error"]["code"], "ArtifactIncomplete")
            self.shutdown(pipe, trial)
        self.assertFalse(destination.exists())
        self.assertEqual(before, {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in staging.iterdir()})
        staging.rename(destination)
        with Pipe(native) as pipe:
            pipe.send(checkpoint)
            self.assertEqual(pipe.receive()["result"], published)
            self.shutdown(pipe, trial)
        self.assertFalse(staging.exists())

        # Leave a genuine SQLite WAL and index by ending only the synthetic writer.
        writer = """import os, sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute("PRAGMA journal_mode=WAL")
db.execute("CREATE TABLE interrupted_write (value INTEGER)")
db.execute("INSERT INTO interrupted_write VALUES(1)")
db.commit()
os._exit(0)
"""
        subprocess.run([sys.executable, "-B", "-c", writer, str(journal)],
                       capture_output=True, check=True, timeout=10)
        before = {p.name: p.read_bytes() for p in journal.parent.iterdir()}
        self.assertIn(journal.name + "-wal", before)
        self.assertIn(journal.name + "-shm", before)
        self.assertEqual(self.cli("status", journal, "--storage-root", root, code=3)["error"],
                         "SourceJournalUnsettled")
        self.assertEqual(before, {p.name: p.read_bytes() for p in journal.parent.iterdir()})
        rollback = journal.with_name("rollback.sqlite")
        with ExitStack() as pins:
            storage = StorageRoot.open(root, pins)
            with Journal.create(rollback, validate(self.plan), storage=storage) as fixture:
                with fixture.db:
                    fixture.db.execute("CREATE TABLE crash_fixture (body BLOB)")
                    fixture.db.executemany("INSERT INTO crash_fixture VALUES (?)", [(b"x" * 4096,)] * 32)
        writer = """import os, sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute("PRAGMA cache_size=1")
db.execute("BEGIN IMMEDIATE")
db.execute("UPDATE crash_fixture SET body=zeroblob(4096)")
os._exit(0)
"""
        subprocess.run([sys.executable, "-B", "-c", writer, str(rollback)], capture_output=True,
                       check=True, timeout=10)
        sidecar = Path(str(rollback) + "-journal")
        saved = rollback.read_bytes(), sidecar.read_bytes()
        report = root / "exports" / "interrupted.json"
        self.assertEqual(self.cli("report", rollback, "--storage-root", root, "--output", report,
                                  code=3)["error"], "SourceJournalUnsettled")
        self.assertFalse(report.exists())
        self.assertEqual((rollback.read_bytes(), sidecar.read_bytes()), saved)
        self.assertEqual(list(self.product.iterdir()), [self.sentinel])

    def init_synthetic_fixture(self, root, *, expired=False, cap=None, interval=None, timeout=None):
        root.mkdir()
        preview = self.cli("synthetic", "--storage-root", root)
        raw = Path(preview["fixture"]["path"]).read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(), preview["fixture"]["sha256"])
        self.plan = json.loads(raw)
        self.assertEqual(digest(self.plan), preview["fixture"]["planDigest"])
        self.assertEqual(self.plan["phases"][0]["options"].get("observeAt", []), [])
        # Only these isolated Native tests materialize a fresh timed grant.
        self.plan["experimentId"] = str(uuid.uuid4())
        grant = self.plan["phases"][0]["options"]["fakeGrant"]
        starts = time.time_ns() // 1_000_000 - 1000
        duration = grant["expiresMs"] - grant["notBeforeMs"]
        if expired:
            starts -= duration
        grant.update(id=str(uuid.uuid4()), notBeforeMs=starts, expiresMs=starts + duration)
        if cap is not None:
            grant["experimentLimit"][cap] = grant["trialLimit"][cap] = grant["ceiling"][cap]
        if interval is not None:
            definitions = self.plan["setup"]["definitions"]
            definitions["world"]["intervalSeconds"] = interval
            self.plan["setup"]["definitionsDigest"] = digest(definitions)
        if timeout is not None:
            self.plan["phases"][0]["options"]["timeoutSeconds"] = timeout
        return self.init(root)

    def test_synthetic_fixture_stops_at_two_turns_and_settles_usage(self):
        root = self.base / "synthetic"
        journal, init = self.init_synthetic_fixture(root)
        worker_args = self.worker_args(root)
        completed = self.cli("start", journal, *worker_args)
        self.assertEqual((completed["state"], completed["progress"]), ("Completed", 2), completed)
        self.assertEqual(completed["pendingOperations"], [])
        ledger = root / "admission" / "budget-v1.sqlite"
        with closing(sqlite3.connect(ledger.as_uri() + "?mode=ro", uri=True)) as db:
            settlement = db.execute(
                "SELECT execution,usage_revision,cost,tokens,requests FROM reservations WHERE trial=?",
                (init["trialId"],),
            ).fetchall()
        self.assertTrue(settlement)
        self.assertTrue(all(revision is not None for _, revision, *_ in settlement))
        self.assertEqual(completed["budget"]["held"], {"cost": 0, "tokens": 0, "requests": 0})
        spent = {key: sum(row[index] for row in settlement)
                 for index, key in enumerate(("cost", "tokens", "requests"), 2)}
        self.assertEqual(completed["budget"]["spent"], spent)
        self.assertEqual(spent["cost"], 0)
        self.assertLessEqual(spent["requests"], 32)
        self.assertLessEqual(spent["tokens"], 1048576)

        report = self.cli("report", journal, "--storage-root", root)
        self.assertTrue(report["materialsComplete"])
        self.assertEqual(report["evaluation"]["turns"]["normal"], 2)
        events = root / "exports" / "synthetic.jsonl"
        self.cli("events", journal, "--storage-root", root, "--phase", 1, "--output", events)
        entries = [json.loads(line) for line in events.read_bytes().splitlines()]
        self.assertEqual([entry["payload"]["turnNumber"] for entry in entries
                          if entry["kind"] == "mederium.turnStarted"], [1, 2])
        finished, = [entry["payload"] for entry in entries if entry["kind"] == "mederium.advanceFinished"]
        self.assertEqual((finished["target"], finished["stopReason"]), (2, "TargetReached"))
        usage = self.cli("usage-list", journal, *worker_args, "--all")
        self.assertIsNone(usage["next"])
        rows = {row["execution"]: row for row in usage["executions"]}
        self.assertEqual(set(rows), {item[0] for item in settlement})
        for execution, revision, cost, tokens, requests in settlement:
            entry = rows[execution]
            self.assertEqual((entry["g2Revision"], entry["settledRevision"]), (revision, revision))
            self.assertEqual(entry["spent"], {"cost": cost, "tokens": tokens, "requests": requests})
            self.assertLessEqual(entry["reserved"]["tokens"], 32768)
        self.assertEqual(self.cli("resume", journal, *worker_args, code=3)["error"], "TrialTerminal")
        trial = self.trial_path(root, init["trialId"])
        for namespace in ("captures", "checkpoints", "observations"):
            path = trial / namespace
            self.assertFalse(path.exists() and any(path.iterdir()), namespace)
        self.assertEqual(self.sentinel.read_bytes(), b"synthetic sentinel")
        self.assertEqual(list(self.product.iterdir()), [self.sentinel])

    def test_synthetic_expired_grant_and_finite_caps_stop_the_fixture(self):
        for label, variant in (("expired", {"expired": True}), ("requests", {"cap": "requests"}),
                               ("tokens", {"cap": "tokens"})):
            with self.subTest(variant=label):
                root = self.base / label
                journal, _ = self.init_synthetic_fixture(root, **variant)
                worker_args = self.worker_args(root)
                result = self.cli("start", journal, *worker_args, code=5)
                self.assertEqual((result["state"], result["progress"]), ("Blocked", 0), result)
                self.assertEqual(result["budget"]["spent"]["requests"], 0 if label == "expired" else 1)
                self.assertEqual(result["budget"]["held"]["requests"], 0)
                before = journal.read_bytes()
                self.assertEqual(self.cli("resume", journal, *worker_args, code=3)["error"], "TrialTerminal")
                self.assertEqual(journal.read_bytes(), before)

    def test_synthetic_stop_records_acceptance_and_drain(self):
        root = self.base / "user-stop"
        journal, _ = self.init_synthetic_fixture(root, interval=5)
        with subprocess.Popen(self.command("start", journal, *self.worker_args(root)),
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=self.env) as owner:
            try:
                with closing(sqlite3.connect(journal.as_uri() + "?mode=ro", uri=True)) as db:
                    deadline = time.monotonic() + 12
                    while time.monotonic() < deadline:
                        active = db.execute(
                            "SELECT 1 FROM operations WHERE status='accepted' "
                            "AND json_extract(request,'$.method')='advance'"
                        ).fetchone()
                        if active:
                            break
                        self.assertIsNone(owner.poll())
                        time.sleep(0.05)
                    else:
                        self.fail("No accepted advance to stop")
                accepted = self.cli("stop", journal, "--storage-root", root)
                self.assertEqual(accepted["state"], "ControlRequested")
                output, errors = owner.communicate(timeout=15)
                self.assertEqual(owner.returncode, 0, output + errors)
            finally:
                if owner.poll() is None:
                    owner.kill()
                    owner.communicate(timeout=5)

        stopped = json.loads(output)
        self.assertEqual((stopped["state"], stopped["stopReason"]), ("Stopped", "stop"))
        self.assertLess(stopped["progress"], 2)
        self.assertEqual(stopped["pendingOperations"], [])
        self.assertEqual(stopped["budget"]["held"]["requests"], 0)
        with closing(sqlite3.connect(journal.as_uri() + "?mode=ro", uri=True)) as db:
            receipt, = db.execute("SELECT response FROM operations "
                                  "WHERE json_extract(request,'$.method')='stop'").fetchone()
        self.assertTrue(json.loads(receipt)["result"]["readyStopped"])
        before = journal.read_bytes()
        self.assertEqual(self.cli("resume", journal, *self.worker_args(root), code=3)["error"], "TrialTerminal")
        self.assertEqual(journal.read_bytes(), before)


    def test_synthetic_advance_timeout_preserves_the_original_operation(self):
        root = self.base / "advance-timeout"
        journal, _ = self.init_synthetic_fixture(root, interval=5, timeout=1)
        self.assertEqual(self.cli("start", journal, *self.worker_args(root), code=3),
                         {"error": "ResponseTimeout"})
        snapshot = self.cli("status", journal, "--storage-root", root)
        self.assertEqual((snapshot["state"], snapshot["stopReason"]), ("Interrupted", "ResponseTimeout"))
        with closing(sqlite3.connect(journal.as_uri() + "?mode=ro", uri=True)) as db:
            operation, = db.execute("SELECT id FROM operations "
                                    "WHERE json_extract(request,'$.method')='advance'").fetchone()
        self.assertEqual(snapshot["pendingOperations"], [operation])
        before = journal.read_bytes()
        self.assertEqual(self.cli("status", journal, "--storage-root", root), snapshot)
        self.assertEqual(journal.read_bytes(), before)


    def test_frozen_baseline_capture_collects_the_approved_range(self):
        root = self.base / "baseline"
        self.plan["setup"]["baselineEvidence"] = 1
        self.plan["phases"] = [{
            "target": 1,
            "options": {"observeAt": [1], "capture": {
                "approvalRef": self.plan["setup"]["approvalRef"], "public": True,
                "memory": False, "estimatedRows": 16,
            }},
        }]
        journal, init = self.init(root)
        completed = self.cli("start", journal, *self.worker_args(root))
        self.assertEqual((completed["state"], completed["progress"]), ("Completed", 1))
        page = completed["artifacts"]["0"]["public"]["pages"][0]
        self.assertEqual(page["scope"]["formatVersion"], 2)
        self.assertEqual(page["scope"]["fromCompletedTurns"], 0)
        self.assertTrue((self.trial_path(root, init["trialId"]) / "captures").is_dir())
