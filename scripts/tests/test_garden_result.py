"""Positive and negative contracts for the isolated garden result."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from scripts.experiment_harness.core import HarnessError
from scripts.tests import garden_result


def expected():
    return {
        "formatVersion": 1,
        "fixture": {"name": "庭", "version": 1},
        "producer": {"name": "mederium_engine::resource_turn::Turn", "version": "0.1.0"},
        "turns": [
            {"number": 1, "outcome": "spoken", "speech": "芽が出ました。", "activity": "花壇に水をやる"},
            {"number": 2, "outcome": "silent", "speech": None, "activity": "花壇のそばで休む"},
        ],
        "completion": {"state": "completed", "reason": "FixedTurnLimitReached"},
    }


@unittest.skipUnless(os.name == "nt", "Windows fixed-drive validation")
class GardenResultTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="med230-")
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name).resolve()
        self.root = self.scratch / "out"
        self.root.mkdir()

    def test_reader_counts_only_confirmed_turns(self):
        result = self.root / "result.json"
        result.write_text(json.dumps(expected(), ensure_ascii=False), encoding="utf-8")
        before = result.read_bytes()
        self.assertEqual(garden_result.read_result(str(self.root)), {"normal": 2, "spoken": 1, "silent": 1})
        self.assertEqual(result.read_bytes(), before)
        self.assertEqual(list(self.root.iterdir()), [result])

    def test_incomplete_misordered_and_invalid_results_are_rejected(self):
        def drop_turn(d):
            d["turns"].pop()

        def duplicate_turn(d):
            d["turns"][1]["number"] = 1

        def third_turn(d):
            d["turns"].append(dict(d["turns"][1], number=3))

        def missing_speech(d):
            del d["turns"][1]["speech"]

        def missing_silence(d):
            del d["turns"][1]["outcome"]

        def missing_reason(d):
            del d["completion"]["reason"]

        def wrong_silence(d):
            d["turns"][1]["speech"] = ""

        def boolean_number(d):
            d["turns"][0]["number"] = True

        def wrong_activity(d):
            d["turns"][1]["activity"] = "花壇に水をやる"

        path = self.root / "result.json"
        for change in (drop_turn, lambda d: d["turns"].reverse(), duplicate_turn, third_turn,
                       missing_speech, missing_silence, missing_reason, wrong_silence,
                       boolean_number, wrong_activity):
            with self.subTest(change=change.__name__):
                value = expected()
                change(value)
                data = json.dumps(value).encode()
                path.write_bytes(data)
                with self.assertRaises(HarnessError):
                    garden_result.read_result(str(self.root))
                self.assertEqual(path.read_bytes(), data)
        for data in (b'{"turns":[', b'{"turns": [], "turns": []}', b"\xff"):
            path.write_bytes(data)
            with self.assertRaises(HarnessError):
                garden_result.read_result(str(self.root))

    def test_pending_only_and_failed_producer_are_not_success(self):
        pending = self.root / "result.pending"
        pending.write_text(json.dumps(expected()), encoding="utf-8")
        with self.assertRaises(HarnessError):
            garden_result.read_result(str(self.root))
        pending.unlink()
        with patch.object(garden_result, "_produce", side_effect=HarnessError("GardenProducerFailed")):
            with self.assertRaisesRegex(HarnessError, "GardenProducerFailed"):
                garden_result.write_result(str(self.root))
        self.assertEqual(list(self.root.iterdir()), [])

    def test_nonempty_and_link_roots_preserve_sentinels(self):
        sentinel = self.root / "result.json"
        sentinel.write_bytes(b"sentinel")
        link = self.scratch / "alias"
        subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(self.root)],
                       check=True, capture_output=True, timeout=10)
        self.addCleanup(os.rmdir, link)
        for root in (self.root, link):
            with patch.object(garden_result, "_produce") as produce:
                with self.assertRaises(HarnessError):
                    garden_result.write_result(str(root))
                produce.assert_not_called()
        self.assertEqual(list(self.root.iterdir()), [sentinel])
        self.assertEqual(sentinel.read_bytes(), b"sentinel")

    def test_write_failure_and_existing_final_do_not_replace_data(self):
        data = json.dumps(expected(), ensure_ascii=False).encode()
        with (patch.object(garden_result, "_produce", return_value=data),
              patch.object(garden_result, "_publish", side_effect=OSError("synthetic failure"))):
            with self.assertRaises(OSError):
                garden_result.write_result(str(self.root))
        self.assertEqual(list(self.root.iterdir()), [])
        final = self.root / "result.json"
        final.write_bytes(b"keep me")
        with self.assertRaises(OSError):
            garden_result._publish(self.root, data)
        self.assertEqual(final.read_bytes(), b"keep me")
        self.assertEqual((self.root / "result.pending").read_bytes(), data)


    def test_success_json_from_a_failed_child_is_never_published(self):
        payload = json.dumps(expected()).encode()

        def child(command, *, stdin, **_):
            stdin.write(payload)
            stdin.flush()
            return subprocess.CompletedProcess(command, 1)

        with patch.object(garden_result.subprocess, "run", side_effect=child):
            with self.assertRaisesRegex(HarnessError, "GardenProducerFailed"):
                garden_result.write_result(str(self.root))
        self.assertEqual(list(self.root.iterdir()), [])

    def test_protected_root_and_hardlinked_result_preserve_existing_files(self):
        protected = self.scratch / "dev.mederium.desktop"
        protected.mkdir()
        existing = protected / "ordinary.sqlite"
        original = json.dumps(expected()).encode()
        existing.write_bytes(original)
        with (patch("scripts.evaluation.synthetic_root._app_data_paths", return_value=[self.scratch]),
              patch.object(garden_result, "_produce") as produce):
            with self.assertRaisesRegex(HarnessError, "StorageRootProtected"):
                garden_result.write_result(str(protected))
            produce.assert_not_called()
        linked = self.root / "result.json"
        os.link(existing, linked)
        with self.assertRaisesRegex(HarnessError, "GardenResultInvalid"):
            garden_result.read_result(str(self.root))
        self.assertEqual(list(protected.iterdir()), [existing])
        self.assertEqual(list(self.root.iterdir()), [linked])
        self.assertEqual(existing.read_bytes(), original)



    def test_fixed_cli_repeats_and_reader_runs_with_no_cargo_on_path(self):
        prefix = [sys.executable, "-B", "-m", "scripts.tests.garden_result"]
        documents = []
        sentinel = self.scratch / "untouched.bin"
        sentinel.write_bytes(b"fixture sentinel")
        for root in (self.root, self.scratch / "out-again"):
            root.mkdir(exist_ok=True)
            write = subprocess.run([*prefix, "write", "--storage-root", str(root)],
                                   capture_output=True, timeout=135)
            self.assertEqual(write.returncode, 0, write.stdout + write.stderr)
            self.assertEqual(json.loads(write.stdout), {"state": "Published", "file": "result.json"})
            result = root / "result.json"
            documents.append(result.read_bytes())
            self.assertEqual(json.loads(documents[-1]), expected())
            self.assertEqual(list(root.iterdir()), [result])
            read = subprocess.run([*prefix, "read", "--storage-root", str(root)],
                                  capture_output=True, timeout=10, env=os.environ | {"PATH": ""})
            self.assertEqual(read.returncode, 0, read.stdout + read.stderr)
            self.assertEqual(json.loads(read.stdout), {"normal": 2, "spoken": 1, "silent": 1})
            self.assertEqual(result.read_bytes(), documents[-1])
        self.assertEqual(documents[0], documents[1])
        self.assertEqual(sentinel.read_bytes(), b"fixture sentinel")
        self.assertEqual({path.name for path in self.scratch.iterdir()}, {"out", "out-again", "untouched.bin"})
