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

    def test_failed_later_save_is_rejected_and_prior_success_is_preserved(self):
        result = self.root / "result.json"
        result.write_text(json.dumps(expected()), encoding="utf-8")
        original = result.read_bytes()
        counts = {"normal": 2, "spoken": 1, "silent": 1}
        self.assertEqual(garden_result.read_result(str(self.root)), counts)

        failed = self.scratch / "failed"
        failed.mkdir()
        pending = failed / "result.pending"
        pending.write_bytes(b"untouched pending")
        # Failure at the pending file's exclusive-create step.
        with self.assertRaises(FileExistsError):
            pending.open("xb").close()
        with self.assertRaisesRegex(HarnessError, "GardenResultUnavailable"):
            garden_result.read_result(str(failed))

        self.assertEqual(list(failed.iterdir()), [pending])
        self.assertEqual(pending.read_bytes(), b"untouched pending")
        self.assertEqual(garden_result.read_result(str(self.root)), counts)
        self.assertEqual(result.read_bytes(), original)
        self.assertEqual(list(self.root.iterdir()), [result])

    def test_link_and_extra_files_preserve_sentinels(self):
        result = self.root / "result.json"
        result.write_text(json.dumps(expected()), encoding="utf-8")
        original = result.read_bytes()
        link = self.scratch / "alias"
        subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(self.root)],
                       check=True, capture_output=True, timeout=10)
        self.addCleanup(os.rmdir, link)
        with self.assertRaises(HarnessError):
            garden_result.read_result(str(link))
        sentinel = self.root / "keep.bin"
        sentinel.write_bytes(b"original")
        with self.assertRaisesRegex(HarnessError, "GardenResultUnavailable"):
            garden_result.read_result(str(self.root))
        self.assertEqual(set(self.root.iterdir()), {sentinel, result})
        self.assertEqual(sentinel.read_bytes(), b"original")
        self.assertEqual(result.read_bytes(), original)

    def test_protected_root_and_hardlinked_result_preserve_existing_files(self):
        protected = self.scratch / "dev.mederium.desktop"
        protected.mkdir()
        existing = protected / "result.json"
        original = json.dumps(expected()).encode()
        existing.write_bytes(original)
        with patch("scripts.evaluation.synthetic_root._app_data_paths", return_value=[self.scratch]):
            with self.assertRaisesRegex(HarnessError, "StorageRootProtected"):
                garden_result.read_result(str(protected))
        linked = self.root / "result.json"
        os.link(existing, linked)
        with self.assertRaisesRegex(HarnessError, "GardenResultInvalid"):
            garden_result.read_result(str(self.root))
        self.assertEqual(list(protected.iterdir()), [existing])
        self.assertEqual(list(self.root.iterdir()), [linked])
        self.assertEqual(existing.read_bytes(), original)

    def test_reader_cli_has_no_write_operation_or_cargo_dependency(self):
        prefix = [sys.executable, "-B", "-m", "scripts.tests.garden_result"]
        rejected = subprocess.run([*prefix, "write", "--storage-root", "relative"],
                                  capture_output=True, timeout=10)
        self.assertEqual(rejected.returncode, 2, rejected.stdout + rejected.stderr)
        result = self.root / "result.json"
        result.write_text(json.dumps(expected()), encoding="utf-8")
        before = result.read_bytes()
        read = subprocess.run([*prefix, "read", "--storage-root", str(self.root)],
                              capture_output=True, timeout=10, env=os.environ | {"PATH": ""})
        self.assertEqual(read.returncode, 0, read.stdout + read.stderr)
        self.assertEqual(json.loads(read.stdout), {"normal": 2, "spoken": 1, "silent": 1})
        self.assertEqual(result.read_bytes(), before)
