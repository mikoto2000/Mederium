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
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, nullcontext
from pathlib import Path
from threading import Event
from unittest.mock import patch

from scripts.experiment_harness.__main__ import execute, parse_args
from scripts.experiment_harness import artifacts
from scripts.experiment_harness.core import HarnessError, Journal, canonical, digest, read_json, validate
from scripts.experiment_harness.file_pin import require_settled
from scripts.evaluation.managed_worker import Worker, verified_worker
from scripts.experiment_harness.mederium import trial_root


FIXTURE = Path("scripts/experiment_harness/examples/fake-600.json")


class ForkPreflightTests(unittest.TestCase):
    def interrupted_sqlite(self, parent, mode):
        fixture = """
import os
import sqlite3
import sys

db = sqlite3.connect(sys.argv[1])
mode = sys.argv[2]
db.execute("PRAGMA journal_mode=" + mode)
db.execute("PRAGMA cache_size=1")
db.execute("BEGIN IMMEDIATE")
db.execute("UPDATE recovery_probe SET body=zeroblob(4096)")
if mode == "wal":
    db.commit()
os._exit(0)
"""
        with sqlite3.connect(parent) as db:
            db.execute("CREATE TABLE recovery_probe(body BLOB)")
            db.executemany("INSERT INTO recovery_probe VALUES(?)", [(b"x" * 4096,)] * 32)
        db.close()
        subprocess.run([sys.executable, "-B", "-c", fixture, str(parent), mode],
                       check=True, capture_output=True, timeout=15)

    def test_refusal_preserves_database_and_recovery_files(self):
        plan = validate(read_json(FIXTURE.read_bytes()))
        for mode, managed in (("delete", True), ("wal", True), ("delete", False), ("wal", False)):
            with self.subTest(mode=mode, managed=managed), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                parent = root / "parent.sqlite"
                with Journal.create(parent, plan, managed=managed):
                    pass
                self.interrupted_sqlite(parent, mode)
                sidecar = parent.with_suffix(".sqlite-journal" if mode == "delete" else ".sqlite-wal")
                self.assertGreater(sidecar.stat().st_size, 512)
                self.assertNotEqual(sidecar.read_bytes()[:8], bytes(8))
                before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir()}
                args = parse_args(["resume", str(parent), "--worker", str(root / "mederium-experiment-dev.exe")])
                args.worker_record = None
                with (patch("scripts.experiment_harness.__main__.check_worker_contract",
                            side_effect=AssertionError("Static query reached")) as static,
                      patch.object(Journal, "owner", side_effect=AssertionError("Owner lock reached")) as owner,
                      patch("scripts.experiment_harness.core.sqlite3.connect", wraps=sqlite3.connect) as connect):
                    with self.assertRaisesRegex(HarnessError,
                                                "SourceJournalUnsettled" if managed else "ManagedPlanRequired"):
                        execute(args, managed=True)
                    static.assert_not_called()
                    owner.assert_not_called()
                    self.assertTrue(all("mode=ro" in call.args[0] for call in connect.call_args_list))
                self.assertEqual(before, {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir()})
                if not managed:
                    execute(parse_args(["status", str(parent)]))
                    with sqlite3.connect(parent) as db:
                        first = db.execute("SELECT substr(body,1,1) FROM recovery_probe LIMIT 1").fetchone()
                    db.close()
                    self.assertEqual(first, (b"x" if mode == "delete" else bytes(1),))
                    self.assertFalse(sidecar.exists())

    def test_managed_status_waits_for_a_live_rollback_writer(self):
        plan = validate(read_json(FIXTURE.read_bytes()))
        with tempfile.TemporaryDirectory() as temp:
            parent = Path(temp) / "running.sqlite"
            with Journal.create(parent, plan, managed=True):
                pass
            ready, commit = Event(), Event()

            def writer():
                with closing(sqlite3.connect(parent)) as db, db:
                    db.execute("UPDATE run SET command='pause' WHERE id=1")
                    ready.set()
                    if not commit.wait(5):
                        raise RuntimeError("Read did not reach the active rollback journal")

            def observe(path):
                try:
                    require_settled(path)
                except HarnessError:
                    commit.set()
                    raise

            with ThreadPoolExecutor(max_workers=1) as pool:
                writing = pool.submit(writer)
                try:
                    self.assertTrue(ready.wait(5))
                    with patch("scripts.experiment_harness.file_pin.require_settled", side_effect=observe):
                        result = execute(parse_args(["status", str(parent)]), managed=True)
                    self.assertTrue(commit.is_set())
                finally:
                    commit.set()
                writing.result()
            self.assertEqual(result["requestedControl"], "pause")

    def reference_trial(self, root):
        parent = root / "parent.sqlite"
        value = read_json(FIXTURE.read_bytes())
        value["setup"].pop("baselineEvidence", None)
        value["phases"] = [{"target": 1}]
        with Journal.create(parent, validate(value), managed=True) as journal:
            event = {"seq": 1, "schemaVersion": 1, "trialId": journal.trial,
                     "eventId": f"{journal.trial}:1", "experimentId": value["experimentId"],
                     "kind": "synthetic", "payload": {"value": 1}}
            event["digest"] = digest(event)
            request = journal.intent("0:events:0", "events", {}, None)
            journal.finish({"operationId": request["operationId"], "status": "completed",
                            "result": {"events": [event], "nextCursor": 1, "watermark": 1, "complete": True}})
            journal.save(state="Completed", phase=1, progress=1, completedPhases=[0],
                         artifacts={"0": {"observations": [], "eventCursor": 1}})
        return parent

    def reference_checkpoint(self, root, *, active=False):
        parent = self.reference_trial(root)
        value = read_json(FIXTURE.read_bytes())
        value["setup"].pop("baselineEvidence", None)
        value["phases"] = [{"target": 1, "options": {"checkpoint": True}}]
        if active:
            value["phases"].append({"target": 2})
        frozen = validate(value)
        native = root / "native"
        with Journal(parent) as journal:
            with journal.db:
                journal.db.execute("UPDATE run SET definition=?,digest=?", (frozen.encoded, frozen.digest))
            plan_path = parent.with_suffix(".sqlite.plan.json")
            plan_record = read_json(plan_path.read_bytes())
            plan_record["definitionDigest"] = frozen.digest
            plan_path.write_bytes(canonical(plan_record))
            request = journal.intent("0:checkpoint", "checkpoint", {"completedTurns": 1}, 2)
            artifact = request["operationId"]
            checkpoint = native / journal.trial / "checkpoints" / artifact
            checkpoint.mkdir(parents=True)
            database = checkpoint / "state.sqlite"
            # This fixture exercises file verification, not Native restore.
            payload = b"synthetic state"
            database.write_bytes(payload)
            manifest = {"kind": "checkpoint", "artifactId": artifact, "experimentId": value["experimentId"],
                        "originTrialId": journal.trial, "completedTurns": 1, "eventWatermark": 1,
                        "journalWatermark": 2, "version": 1, "generation": 2, "compatibleBuild": "fixture",
                        "files": [{"name": "state.sqlite", "digest": hashlib.sha256(payload).hexdigest(),
                                   "bytes": len(payload)}]}
            body = canonical(manifest)
            (checkpoint / "manifest.json").write_bytes(body)
            receipt = {key: manifest[key] for key in ("kind", "artifactId", "completedTurns", "eventWatermark",
                                                     "journalWatermark")}
            receipt["digest"] = hashlib.sha256(body).hexdigest()
            journal.finish({"status": "completed", "operationId": artifact, "result": receipt})
            phase = journal.snapshot()["artifacts"]["0"] | {"checkpoint": receipt}
            journal.save(state="Running" if active else "Completed", artifacts={"0": phase})
        return parent, native, database

    def test_slow_artifact_verification_does_not_hold_the_journal(self):
        for command in ("artifacts", "report"):
            with self.subTest(command=command), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                parent, native, database = self.reference_checkpoint(root, active=command == "artifacts")
                checking = Event()
                read_verified = artifacts.read_verified

                def save_progress():
                    if not checking.wait(5):
                        raise AssertionError("Artifact verification did not start")
                    with closing(sqlite3.connect(parent, timeout=0)) as writer, writer:
                        state = read_json(writer.execute("SELECT snapshot FROM run").fetchone()[0])
                        state["progress"] = 2
                        writer.execute("UPDATE run SET snapshot=?", (canonical(state),))
                        # Change the synthetic receipt too, to require a fixed
                        # snapshot for both progress and operation lookups.
                        writer.execute("UPDATE operations SET response=NULL WHERE label='0:events:0'")

                with ThreadPoolExecutor(max_workers=1) as pool:
                    save = pool.submit(save_progress)

                    def verify_slowly(path, parts, *args, **kwargs):
                        if parts[-1] == database.name:
                            checking.set()
                            try:
                                save.result(timeout=5)
                            except sqlite3.OperationalError as error:
                                raise AssertionError("Artifact I/O held a journal read lock") from error
                        return read_verified(path, parts, *args, **kwargs)

                    output = root / "export"
                    with (patch("scripts.experiment_harness.mederium.trial_root", return_value=native),
                          patch.object(artifacts, "read_verified", side_effect=verify_slowly)):
                        result = execute(self.reference_args(command, parent, str(output)))

                if command == "artifacts":
                    self.assertEqual(result["verifiedPhases"], [{"phase": 1, "verified": True, "eventCursor": 1}])
                else:
                    self.assertEqual(result["progress"], 1)
                    self.assertTrue(result["materialsComplete"])
                    self.assertEqual(read_json(output.read_bytes()), result)
                self.assertEqual(execute(self.reference_args("status", parent, str(output)))["progress"], 2)

    def test_missing_or_changed_artifact_keeps_managed_journal_unchanged(self):
        for missing in (True, False):
            with self.subTest(missing=missing), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                parent, native, database = self.reference_checkpoint(root)
                if missing:
                    database.unlink()
                    expected = "ArtifactUnavailable"
                else:
                    database.write_bytes(b"Changed checkpoint")
                    expected = "ArtifactDigestMismatch"
                before = {p.name: p.read_bytes() for p in root.iterdir() if p.is_file()}
                output = root / "export"

                with patch("scripts.experiment_harness.mederium.trial_root", return_value=native):
                    with self.assertRaises(HarnessError) as rejected:
                        execute(self.reference_args("artifacts", parent, str(output)))
                    self.assertEqual(rejected.exception.code, expected)
                    self.assertFalse(output.exists())
                    result = execute(self.reference_args("report", parent, str(output)))
                self.assertFalse(result["materialsComplete"])
                self.assertEqual(result["materialsError"], expected)
                self.assertEqual(read_json(output.read_bytes()), result)
                self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()
                                          if p.is_file() and p != output})

    def reference_args(self, command, parent, output):
        flags = ["--phase", "1", "--output", output] if command == "events" else []
        if command == "report":
            flags = ["--output", output]
        return parse_args([command, str(parent), *flags])

    def test_managed_references_use_only_readonly_connections(self):
        for command in ("status", "artifacts", "events", "report"):
            with self.subTest(command=command), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                parent = self.reference_trial(root)
                output = root / "export"
                before = {p.name: p.read_bytes() for p in root.iterdir()}
                with patch("scripts.experiment_harness.core.sqlite3.connect", wraps=sqlite3.connect) as connect:
                    execute(self.reference_args(command, parent, str(output)))
                    self.assertTrue(connect.call_args_list)
                    self.assertTrue(all("mode=ro&cache=private" in call.args[0] for call in connect.call_args_list))
                self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir() if p != output})
                if command == "events":
                    self.assertEqual(read_json(output.read_bytes())["payload"], {"value": 1})
                if command == "report":
                    existing = {p.name: p.read_bytes() for p in root.iterdir()}
                    with patch("scripts.experiment_harness.core.sqlite3.connect", wraps=sqlite3.connect) as connect:
                        with self.assertRaises(FileExistsError):
                            execute(self.reference_args(command, parent, str(output)))
                        self.assertTrue(all("mode=ro&cache=private" in call.args[0] for call in connect.call_args_list))
                    self.assertEqual(existing, {p.name: p.read_bytes() for p in root.iterdir()})
                    with self.assertRaisesRegex(HarnessError, "OutputPathConflictsWithJournal"):
                        execute(self.reference_args(command, parent, str(parent) + "-wal"))
                    self.assertEqual(existing, {p.name: p.read_bytes() for p in root.iterdir()})

    def test_managed_references_preserve_recovery_files(self):
        for mode in ("delete", "wal"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                parent = self.reference_trial(root)
                self.interrupted_sqlite(parent, mode)
                output = root / "export"
                output.write_bytes(b"Existing output")
                before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir()}
                self.assertIn(parent.name + ("-journal" if mode == "delete" else "-wal"), before)
                for command in ("status", "artifacts", "events", "report"):
                    with (
                        self.subTest(command=command),
                        patch("scripts.experiment_harness.core.sqlite3.connect", wraps=sqlite3.connect) as connect,
                        patch("scripts.experiment_harness.__main__.check_worker_contract",
                              side_effect=AssertionError("Static query reached")) as static,
                        patch.object(Journal, "owner", side_effect=AssertionError("Owner lock reached")) as owner,
                    ):
                        with self.assertRaisesRegex(HarnessError, "SourceJournalUnsettled"):
                            execute(self.reference_args(command, parent, str(output)))
                        self.assertTrue(all("mode=ro&cache=private" in call.args[0] for call in connect.call_args_list))
                        static.assert_not_called()
                        owner.assert_not_called()
                    after = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir()}
                    self.assertEqual(before, after)

    def test_status_does_not_return_a_spilled_value_that_rolls_back(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            parent = self.reference_trial(root)
            connect = sqlite3.connect
            with closing(connect(parent)) as setup, setup:
                setup.execute("CREATE TABLE spill_probe(body BLOB)")
                setup.executemany("INSERT INTO spill_probe VALUES(?)", [(b"x" * 4096,)] * 32)
            before = {p.name: p.read_bytes() for p in root.iterdir()}
            reads = 0

            with closing(connect(parent, timeout=0)) as writer:
                def connect_during_read(*args, **kwargs):
                    nonlocal reads
                    reads += 1
                    if reads == 2:
                        writer.execute("PRAGMA cache_size=1")
                        writer.execute("BEGIN IMMEDIATE")
                        writer.execute("UPDATE run SET command='stop' WHERE id=1")
                        try:
                            writer.execute("UPDATE spill_probe SET body=zeroblob(4096)")
                        except sqlite3.OperationalError as error:
                            self.assertIn("locked", str(error))
                    return connect(*args, **kwargs)

                try:
                    with patch("scripts.experiment_harness.core.sqlite3.connect", side_effect=connect_during_read):
                        result = execute(self.reference_args("status", parent, str(root / "unused")))
                except HarnessError as error:
                    self.assertEqual(error.code, "SourceJournalUnsettled")
                else:
                    self.assertIsNone(result["requestedControl"])
                finally:
                    writer.rollback()
                self.assertGreaterEqual(reads, 2)
            self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()})

    def test_managed_read_blocks_wal_transition_at_admission(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            parent = self.reference_trial(root)
            before = {p.name: p.read_bytes() for p in root.iterdir()}
            connect = sqlite3.connect
            attempted = []

            def probe(*args, **kwargs):
                if "mode=ro" in args[0] and not attempted:
                    with closing(connect(parent, timeout=0)) as writer:
                        with self.assertRaisesRegex(sqlite3.OperationalError, "locked"):
                            writer.execute("PRAGMA journal_mode=WAL").fetchone()
                    attempted.append(True)
                return connect(*args, **kwargs)

            with patch("scripts.experiment_harness.core.sqlite3.connect", side_effect=probe):
                result = execute(self.reference_args("status", parent, str(root / "unused")))
            self.assertEqual(attempted, [True])
            self.assertEqual(result["state"], "Completed")
            self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()})

    def test_existing_report_output_does_not_recover_a_legacy_journal(self):
        plan = validate(read_json(FIXTURE.read_bytes()))
        for mode in ("delete", "wal"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                parent, output = root / "legacy.sqlite", root / "existing.json"
                with Journal.create(parent, plan):
                    pass
                self.interrupted_sqlite(parent, mode)
                output.write_bytes(b"Existing output")
                before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir()}
                with patch("scripts.experiment_harness.core.sqlite3.connect", wraps=sqlite3.connect) as connect:
                    with self.assertRaises(FileExistsError):
                        execute(self.reference_args("report", parent, str(output)))
                    connect.assert_not_called()
                after = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir()}
                self.assertEqual(before, after)

    def test_managed_references_keep_a_committed_view_during_commit_or_rollback(self):
        cases = [(name, False) for name in ("status", "artifacts", "events", "report")] + [("report", True)]
        for command, collision in cases:
            for will_commit in (True, False):
                with self.subTest(command=command, collision=collision, commit=will_commit), tempfile.TemporaryDirectory() as temp:
                    root = Path(temp)
                    parent = self.reference_trial(root)
                    output = root / "export"
                    if collision:
                        output.write_bytes(b"Existing output")
                    capture = Journal._capture_snapshot
                    calls = []
                    pending = {}
                    original = {p.name: p.read_bytes() for p in root.iterdir()}

                    def query_while_writing(journal, view, command, phase):
                        calls.append(view.in_transaction)
                        writer.execute("UPDATE run SET command='pause' WHERE id=1")
                        if will_commit:
                            with self.assertRaisesRegex(sqlite3.OperationalError, "locked"):
                                writer.commit()
                        pending.update((p.name, p.read_bytes()) for p in root.iterdir())
                        snapshot = capture(journal, view, command, phase)
                        self.assertIsNone(snapshot.control())
                        return snapshot

                    args = self.reference_args(command, parent, str(output))
                    with closing(sqlite3.connect(parent, timeout=0)) as writer:
                        with patch.object(Journal, "_capture_snapshot", query_while_writing):
                            if collision:
                                with self.assertRaises(FileExistsError):
                                    execute(args)
                            else:
                                value = execute(args)
                                if command in ("status", "report"):
                                    self.assertIsNone(value["requestedControl"])
                        self.assertTrue(calls and all(calls))
                        after = {p.name: p.read_bytes() for p in root.iterdir() if p != output or collision}
                        self.assertEqual(pending, after)
                        if will_commit:
                            writer.commit()
                        else:
                            writer.rollback()
                    if not will_commit:
                        after = {p.name: p.read_bytes() for p in root.iterdir() if p != output or collision}
                        self.assertEqual(original, after)
                    self.assertEqual(execute(self.reference_args("status", parent, str(output)))["requestedControl"],
                                     "pause" if will_commit else None)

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

    def test_checked_journal_path_is_pinned_until_worker_admission(self):
        plan = validate(read_json(FIXTURE.read_bytes()))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            journal, replacement = root / "legacy.sqlite", root / "replacement.sqlite"
            with Journal.create(journal, plan):
                pass
            replacement.write_bytes(b"replacement")
            worker = os.environ["MEDERIUM_TEST_WORKER"]
            args = parse_args(["start", str(journal), "--worker", worker])
            args.worker_record = None

            def refuse(_worker):
                with self.assertRaises(PermissionError):
                    os.replace(replacement, journal)
                raise HarnessError("UnsupportedProductDefinitionContract")

            before = {p.name: p.read_bytes() for p in root.iterdir()}
            with (patch("scripts.experiment_harness.__main__.check_worker_contract", side_effect=refuse),
                  patch.object(Journal, "owner", side_effect=AssertionError("Owner lock reached")) as owner):
                with self.assertRaisesRegex(HarnessError, "UnsupportedProductDefinitionContract"):
                    execute(args)
                owner.assert_not_called()
            self.assertEqual(before, {p.name: p.read_bytes() for p in root.iterdir()})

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
