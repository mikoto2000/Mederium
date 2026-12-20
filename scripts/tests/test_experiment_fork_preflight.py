import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
import uuid
from contextlib import nullcontext
from pathlib import Path
from unittest.mock import patch

from scripts.experiment_harness.__main__ import execute, parse_args
from scripts.experiment_harness.core import HarnessError, Journal, digest, read_json, validate
from scripts.evaluation.managed_worker import Worker, verified_worker
from scripts.experiment_harness.mederium import trial_root


FIXTURE = Path("scripts/experiment_harness/examples/fake-600.json")


class ForkPreflightTests(unittest.TestCase):
    def test_managed_trial_requires_record_at_every_worker_command(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            parent = root / "parent.sqlite"
            execute(parse_args(["init", str(FIXTURE), str(parent)]), managed=True)
            before = {p.name: p.read_bytes() for p in root.iterdir()}
            worker = str(root / "mederium-experiment-dev.exe")
            commands = [
                ["start"], ["resume"], ["prepare"], ["budget-status"],
                ["credential-revoke", "--profile", str(uuid.uuid4()), "--revision", "0",
                 "--operation-id", str(uuid.uuid4())],
                ["monitor-allocation", "--lease", str(uuid.uuid4()), "--inbox", str(root / "inbox"),
                 "--outbox", str(root / "outbox"), "--through-phase", "1"],
            ]
            for command, *options in commands:
                with (
                    self.subTest(command=command),
                    patch("scripts.experiment_harness.__main__.check_worker_contract",
                          side_effect=HarnessError("StaticQueryReached")) as static,
                    patch.object(Journal, "owner", side_effect=AssertionError("Owner lock reached")) as owner,
                ):
                    args = parse_args([command, str(parent), "--worker", worker, *options])
                    args.worker_record = None
                    with self.assertRaisesRegex(HarnessError, "WorkerRecordRequired"):
                        execute(args)
                    static.assert_not_called()
                    owner.assert_not_called()
            self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()})

    def test_fork_refuses_self_consistent_but_unrecorded_plan(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            parent, child = root / "parent.sqlite", root / "child.sqlite"
            definition = root / "plan.json"
            source = read_json(FIXTURE.read_bytes())
            for phase in source["phases"]:
                phase["options"].pop("capture")
            definition.write_text(json.dumps(source), encoding="utf-8")
            execute(parse_args(["init", str(definition), str(parent)]), managed=True)
            source["setup"]["definitions"]["world"]["name"] = "Changed synthetic world"
            source["setup"]["definitionsDigest"] = digest(source["setup"]["definitions"])
            rewritten = validate(source)
            with Journal(parent) as journal, journal.db:
                journal.db.execute("UPDATE run SET definition=?,digest=? WHERE id=1",
                                   (rewritten.encoded, rewritten.digest))
            before = {p.name: p.read_bytes() for p in root.iterdir()}
            worker = Worker(root / "mederium-experiment-dev.exe", "a" * 64, "0.1.0", 52)
            args = parse_args(["fork", str(parent), str(child), "--phase", "1",
                               "--worker", str(worker.path)])
            with (patch("scripts.evaluation.managed_worker.verified_worker",
                        return_value=nullcontext(worker)),
                  patch("scripts.experiment_harness.__main__.check_worker_contract") as static,
                  patch.object(Journal, "owner", side_effect=AssertionError("Owner lock reached")) as owner):
                with self.assertRaisesRegex(HarnessError, "ManagedPlanMismatch"):
                    execute(args)
                static.assert_not_called()
                owner.assert_not_called()
            self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()})

    def test_capture_rejected_before_static_query_or_child_creation(self):
        plan = validate(read_json(FIXTURE.read_bytes()))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            parent, child = root / "parent.sqlite", root / "child.sqlite"
            with Journal.create(parent, plan, managed=True):
                pass
            before = {p.name: p.read_bytes() for p in root.iterdir()}
            worker = Worker(root / "mederium-experiment-dev.exe", "a" * 64, "0.1.0", 52)
            args = parse_args(["fork", str(parent), str(child), "--phase", "1",
                               "--worker", str(worker.path)])
            with (patch("scripts.evaluation.managed_worker.verified_worker",
                        return_value=nullcontext(worker)),
                  patch("scripts.experiment_harness.__main__.check_worker_contract") as static):
                with self.assertRaisesRegex(HarnessError, "ForkCaptureUnsupported"):
                    execute(args)
                static.assert_not_called()
            self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()})


@unittest.skipUnless(os.name == "nt" and os.environ.get("MEDERIUM_TEST_WORKER")
                     and os.environ.get("MEDERIUM_WORKER_RECORD"), "requires approved Windows worker")
class WindowsForkTests(unittest.TestCase):
    def cli(self, *args, code=0, entry="scripts.evaluation", use_record=True):
        environment = dict(os.environ)
        if not use_record:
            environment.pop("MEDERIUM_WORKER_RECORD", None)
        result = subprocess.run([sys.executable, "-B", "-m", entry, *map(str, args)],
                                capture_output=True, timeout=75, env=environment)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return json.loads(result.stdout)

    def test_verified_executable_cannot_be_replaced_or_opened_for_write(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            candidate = root / "mederium-experiment-dev.exe"
            replacement = root / "replacement.exe"
            shutil.copyfile(os.environ["MEDERIUM_TEST_WORKER"], candidate)
            replacement.write_bytes(b"unapproved executable")
            with verified_worker(candidate, os.environ["MEDERIUM_WORKER_RECORD"]):
                with self.assertRaises(PermissionError):
                    os.replace(replacement, candidate)
                with self.assertRaises(PermissionError):
                    candidate.open("r+b").close()
            os.replace(replacement, candidate)
            with self.assertRaisesRegex(HarnessError, "WorkerBinaryDigestMismatch"):
                with verified_worker(candidate, os.environ["MEDERIUM_WORKER_RECORD"]):
                    self.fail("unapproved executable")

    def test_reparse_alias_is_not_an_approved_launch_path(self):
        target = Path(os.environ["MEDERIUM_TEST_WORKER"])
        record = os.environ["MEDERIUM_WORKER_RECORD"]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                            "New-Item -ItemType Junction -Path alias -Target $env:MEDERIUM_TEST_PIN_TARGET"],
                           cwd=root, env=os.environ | {"MEDERIUM_TEST_PIN_TARGET": str(target.parent)},
                           capture_output=True, check=True, timeout=15)
            with self.assertRaisesRegex(HarnessError, "WorkerBinaryInvalid"):
                with verified_worker(root / "alias" / target.name, record):
                    self.fail("reparse path to an approved executable")

    def assert_no_start(self, parent, child, worker, expected, trial_directory, *, static=False,
                        options=()):
        before = parent.read_bytes()
        trials = set(trial_directory.iterdir())
        args = parse_args(["fork", str(parent), str(child), "--phase", "1", *worker, *options])
        with patch("scripts.experiment_harness.__main__.check_worker_contract",
                   side_effect=HarnessError("UnsupportedProductDefinitionContract")) as query:
            with self.assertRaisesRegex(HarnessError, expected):
                execute(args, managed=True)
            self.assertEqual(query.call_count, int(static))
        self.assertEqual(parent.read_bytes(), before)
        self.assertEqual(trials, set(trial_directory.iterdir()))
        self.assertFalse(child.exists())
        self.assertFalse(child.with_suffix(".sqlite.owner").exists())

    def test_capture_free_fixed_plan_through_both_entrypoints(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            plan = read_json(FIXTURE.read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            plan["setup"].pop("baselineEvidence", None)
            plan["phases"].append({"options": {"checkpoint": True, "observeAt": [3]}})
            for target, phase in enumerate(plan["phases"], 1):
                phase["target"] = target
                phase["options"].pop("capture", None)
                phase["options"]["observeAt"] = [target]
            definition, parent, child = (root / name for name in ("plan.json", "parent.sqlite", "child.sqlite"))
            definition.write_text(json.dumps(plan), encoding="utf-8")
            worker = ("--worker", os.environ["MEDERIUM_TEST_WORKER"])
            self.assertEqual(self.cli("validate", definition),
                             self.cli("validate", definition, entry="scripts.experiment_harness"))
            self.cli("init", definition, parent)
            paused = self.cli("start", parent, "--through-phase", "1", *worker)
            self.assertEqual((paused["state"], paused["progress"]), ("Paused", 1))
            run = trial_root(plan["experimentId"]) / paused["trialId"]
            parent_files = [parent, run / "generation-2" / "mederium.db"]
            before = [p.read_bytes() for p in parent_files]
            for record_key, code in (("binarySha256", "WorkerBinaryDigestMismatch"),
                                     ("compatibleBuild", "CheckpointWorkerMismatch"),
                                     ("gitSha", "WorkerRecordInvalid")):
                wrong = root / "wrong-record.json"
                facts = read_json(Path(os.environ["MEDERIUM_WORKER_RECORD"]).read_bytes())
                facts[record_key] = "0" * len(facts[record_key])
                wrong.write_text(json.dumps(facts), encoding="utf-8")
                self.assert_no_start(parent, child, worker, code, run.parent,
                                     options=("--worker-record", str(wrong)))

            changed = root / "capture.json"
            capture_plan = read_json(FIXTURE.read_bytes())
            changed.write_text(json.dumps(capture_plan), encoding="utf-8")
            self.assert_no_start(parent, child, worker, "ForkCaptureUnsupported", run.parent,
                                 options=("--definition", str(changed)))
            other = root / "changed-world.json"
            changed_plan = read_json(definition.read_bytes())
            changed_plan["setup"]["definitions"]["world"]["markdown"] += "合成差分"
            changed_plan["setup"]["definitionsDigest"] = digest(changed_plan["setup"]["definitions"])
            other.write_text(json.dumps(changed_plan), encoding="utf-8")
            self.assert_no_start(parent, child, worker, "ForkDefinitionMismatch", run.parent,
                                 options=("--definition", str(other)))

            unverifiable = root / "unverifiable.sqlite"
            shutil.copyfile(parent, unverifiable)
            shutil.copyfile(parent.with_suffix(".sqlite.plan.json"),
                            unverifiable.with_suffix(".sqlite.plan.json"))
            with Journal(unverifiable) as copy:
                with copy.db:
                    copy.db.execute("UPDATE operations SET response=NULL WHERE label='0:checkpoint'")
            self.assert_no_start(unverifiable, child, worker, "SourceReceiptMismatch", run.parent)

            missing = root / "missing.sqlite"
            shutil.copyfile(parent, missing)
            self.assert_no_start(missing, child, worker, "ManagedPlanRequired", run.parent)
            legacy = root / "legacy.sqlite"
            self.cli("init", definition, legacy, entry="scripts.experiment_harness", use_record=False)
            self.assert_no_start(legacy, child, worker, "ManagedPlanRequired", run.parent)

            unsettled = root / "unsettled.sqlite"
            shutil.copyfile(parent, unsettled)
            shutil.copyfile(parent.with_suffix(".sqlite.plan.json"),
                            unsettled.with_suffix(".sqlite.plan.json"))
            with sqlite3.connect(unsettled) as db:
                db.execute("PRAGMA journal_mode=WAL")
            db.close()
            self.assert_no_start(unsettled, child, worker, "SourceJournalUnsettled", run.parent)
            self.assertFalse(unsettled.with_suffix(".sqlite-wal").exists())
            self.assertFalse(unsettled.with_suffix(".sqlite-shm").exists())

            artifact = paused["artifacts"]["0"]["checkpoint"]["artifactId"]
            database = run / "checkpoints" / artifact / "state.sqlite"
            intact = database.read_bytes()
            database.write_bytes(intact + b"unexpected extra bytes")
            try:
                self.assert_no_start(parent, child, worker, "ArtifactDigestMismatch", run.parent)
            finally:
                database.write_bytes(intact)

            self.assert_no_start(parent, child, worker, "UnsupportedProductDefinitionContract",
                                 run.parent, static=True)
            self.assertEqual(self.cli("fork", parent, child, "--phase", "1", *worker)["progress"], 1)
            stored = [child, child.with_suffix(".sqlite.plan.json"), child.with_suffix(".sqlite.owner")]
            child_before = [path.read_bytes() for path in stored]
            for managed_entry in (True, False):
                args = parse_args(["resume", str(child), *worker])
                args.worker_record = None
                with (patch("scripts.experiment_harness.__main__.check_worker_contract",
                            side_effect=AssertionError("Static query reached")) as static,
                      patch.object(Journal, "owner", side_effect=AssertionError("Owner lock reached")) as owner):
                    with self.assertRaisesRegex(HarnessError, "WorkerRecordRequired"):
                        execute(args, managed=managed_entry)
                    static.assert_not_called()
                    owner.assert_not_called()
            self.assertEqual(child_before, [path.read_bytes() for path in stored])
            at_two = self.cli("resume", child, "--through-phase", "2", *worker)
            self.assertEqual((at_two["state"], at_two["progress"]), ("Paused", 2))
            done = self.cli("resume", child, *worker, entry="scripts.experiment_harness")
            self.assertEqual((done["state"], done["progress"]), ("Completed", 3))
            self.assertTrue(self.cli("report", child)["materialsComplete"])
            verified = self.cli("artifacts", child)["verifiedPhases"]
            self.assertEqual([phase["phase"] for phase in verified if phase["verified"]], [2, 3])
            events = root / "events.jsonl"
            exported = self.cli("events", child, "--phase", 3, "--output", events)
            self.assertTrue(events.read_bytes())
            self.assertGreater(exported["eventCursor"], 0)
            self.assertEqual(before, [p.read_bytes() for p in parent_files])
            self.assertEqual(self.cli("resume", parent, *worker)["state"], "Completed")
