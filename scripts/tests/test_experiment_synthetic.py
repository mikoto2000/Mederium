"""Exercise the fixed preview through the public evaluation module."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts.experiment_harness.core import HarnessError


@unittest.skipUnless(os.name == "nt", "Windows explicit storage")
class SyntheticPreviewTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="med230-")
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name).resolve()
        self.root = self.scratch / "fresh"
        self.root.mkdir()

    def cli(self, *args, code=0, audit=False):
        command = [sys.executable, "-B"]
        if audit:
            command += ["-c", """
import os, runpy, sys
def guard(event, args):
    if event.startswith(("socket.", "subprocess.", "sqlite3.", "os.exec", "os.spawn")):
        raise RuntimeError(event)
    if event == "open" and args[2] & (os.O_WRONLY | os.O_RDWR | os.O_CREAT):
        raise RuntimeError(event)
    if event in ("os.mkdir", "os.rename", "os.remove", "os.rmdir"):
        raise RuntimeError(event)
sys.addaudithook(guard)
runpy.run_module("scripts.evaluation", run_name="__main__", alter_sys=True)
"""]
        else:
            command += ["-m", "scripts.evaluation"]
        result = subprocess.run(command + ["synthetic", *map(str, args)],
                                capture_output=True, timeout=10)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return json.loads(result.stdout) if code != 2 else None

    def test_empty_root_yields_a_fixed_read_only_review_input(self):
        args = ("--storage-root", self.root)
        preview = self.cli(*args, audit=True)
        self.assertEqual(self.cli(*args), preview)
        self.assertEqual(preview["state"], "PreviewOnly")
        self.assertEqual(preview["startBlockedBy"], ["IndependentWorkerApproval", "OwnerVerification"])
        self.assertEqual(preview["storage"]["path"], str(self.root))
        self.assertRegex(preview["storage"]["directoryId"], r"^[0-9a-f]{8}:[0-9a-f]{16}$")
        self.assertEqual(preview["storage"]["journal"], str(self.root / "journals" / "synthetic.sqlite"))
        self.assertEqual(preview["conditions"]["targetCompletedTurns"], 2)
        self.assertEqual(preview["conditions"]["trials"], 1)
        self.assertEqual(preview["conditions"]["parallelism"], 1)
        self.assertEqual(preview["conditions"]["advanceTimeoutSeconds"], 120)
        self.assertEqual(preview["conditions"]["fakeGrantValiditySeconds"], 900)
        self.assertNotIn("trialExpirySeconds", preview["conditions"])
        self.assertEqual(preview["conditions"]["trialLimit"], {"cost": 0, "tokens": 1048576, "requests": 32})
        self.assertEqual(preview["conditions"]["collection"], ["events", "turns", "accounting", "stop"])
        self.assertRegex(preview["fixture"]["sha256"], r"^[0-9a-f]{64}$")
        self.assertRegex(preview["fixture"]["planDigest"], r"^[0-9a-f]{64}$")
        self.assertIsNone(preview["trialId"])
        self.assertIsNone(preview["finalPlanDigest"])
        self.assertEqual(list(self.root.iterdir()), [])

    def test_nonempty_and_nested_roots_preserve_synthetic_evidence(self):
        sentinel = self.root / "mederium.db"
        sentinel.write_bytes(b"synthetic sentinel")
        self.assertEqual(self.cli("--storage-root", self.root, code=3, audit=True),
                         {"error": "StorageRootNotEmpty"})
        marker = self.scratch / ".mederium-evaluation-root.json"
        marker.write_bytes(b"existing root marker")
        child = self.scratch / "child"
        child.mkdir()
        self.assertEqual(self.cli("--storage-root", child, code=3, audit=True),
                         {"error": "StorageRootNested"})
        self.assertEqual(list(self.root.iterdir()), [sentinel])
        self.assertEqual(sentinel.read_bytes(), b"synthetic sentinel")
        self.assertEqual(marker.read_bytes(), b"existing root marker")
        self.assertEqual(list(child.iterdir()), [])

    def test_rejects_noncanonical_or_missing_root(self):
        bad_roots = ("relative", r"\\invalid.example\share\never-read", self.root / ".." / "fresh",
                     self.root / "NUL", "\\\\?\\" + str(self.root), self.root.anchor,
                     self.scratch / "absent")
        for root in bad_roots:
            with self.subTest(root=root):
                error = self.cli("--storage-root", root, code=3, audit=True)["error"]
                self.assertIn(error, {"StorageRootInvalid", "StorageRootUnavailable"})
        self.assertEqual(list(self.scratch.iterdir()), [self.root])

    def test_rejects_options_for_execution_or_external_inputs(self):
        for option in (("--definition", "outside.json"), ("--worker", "outside.exe"),
                       ("--worker-record", "record.json"), ("--worker-approval", "approval.json"),
                       ("--profile", "https://invalid.example"), ("--yes",), ("--start",),
                       ("--storage-ro", str(self.root)), ("--storage-root", self.scratch)):
            with self.subTest(option=option):
                self.cli("--storage-root", self.root, *option, code=2, audit=True)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_rejects_a_root_junction_and_preserves_its_target(self):
        alias = self.scratch / "alias"
        subprocess.run(["cmd", "/c", "mklink", "/J", str(alias), str(self.root)],
                       check=True, capture_output=True, timeout=10)
        self.addCleanup(os.rmdir, alias)
        self.assertEqual(self.cli("--storage-root", alias, code=3, audit=True),
                         {"error": "StorageRootUnavailable"})
        self.assertEqual(list(self.root.iterdir()), [])

    def test_rejects_synthetic_protected_area_before_enumerating_it(self):
        protected = self.root / "dev.mederium.desktop"
        protected.mkdir()
        sentinel = protected / "product.db"
        sentinel.write_bytes(b"synthetic sentinel")
        from scripts.evaluation.synthetic_root import inspect_empty_root

        with patch("scripts.evaluation.synthetic_root._app_data_paths", return_value=[self.root]):
            with self.assertRaisesRegex(HarnessError, "^StorageRootProtected$"):
                inspect_empty_root(str(protected))
            with self.assertRaisesRegex(HarnessError, "^StorageRootProtected$"):
                inspect_empty_root(str(self.root))
        self.assertEqual(list(protected.iterdir()), [sentinel])
        self.assertEqual(sentinel.read_bytes(), b"synthetic sentinel")

    def test_refuses_a_remote_protection_base_before_accessing_it(self):
        from scripts.evaluation.synthetic_root import inspect_empty_root

        base = Path(r"\\invalid.example\share\appdata")
        with (patch("scripts.evaluation.synthetic_root._app_data_paths", return_value=[base]),
              patch("scripts.evaluation.synthetic_root.pin_directory",
                    side_effect=AssertionError("remote path must never reach pinning")) as pin):
            with self.assertRaisesRegex(HarnessError, "^StorageProtectionUnavailable$"):
                inspect_empty_root(str(self.root))
            pin.assert_not_called()

    def test_does_not_accept_a_valid_but_changed_fixture(self):
        from scripts.evaluation import synthetic

        fixture = self.scratch / synthetic.FIXTURE.name
        data = json.loads(synthetic.FIXTURE.read_bytes())
        data["phases"][0]["target"] = 3
        fixture.write_text(json.dumps(data), encoding="utf-8")
        with patch.object(synthetic, "__file__", str(self.scratch / "synthetic.py")):
            with self.assertRaisesRegex(HarnessError, "^SyntheticFixtureMismatch$"):
                synthetic.preview(str(self.root))
        self.assertEqual(list(self.root.iterdir()), [])
