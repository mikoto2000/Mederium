"""Regression tests for selecting the exact isolated Native icon proof."""

import contextlib
import io
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import run_private_desktop as runner


class PrivateDesktopRunnerTests(unittest.TestCase):
    def setUp(self):
        paths = tempfile.TemporaryDirectory()
        self.addCleanup(paths.cleanup)
        self.exe = Path(paths.name) / "mederium_desktop-0123456789abcdef.exe"
        self.exe.touch()

    def invoke(self, *responses, test_name=runner.TEST, expected_error=None):
        with (
            patch.object(sys, "argv", ["runner", str(self.exe)]),
            patch.object(runner, "TEST", test_name),
            patch.object(runner.subprocess, "run", side_effect=responses) as run,
            contextlib.redirect_stdout(io.StringIO()),
        ):
            if expected_error is None:
                runner.main()
            else:
                with self.assertRaises(SystemExit) as stopped:
                    runner.main()
                self.assertIn(expected_error, str(stopped.exception.code))
        return [call.args[0] for call in run.call_args_list]

    def test_missing_name_is_rejected_before_running_the_fixture(self):
        nonexistent = runner.TEST + "_missing"
        calls = self.invoke(
            subprocess.CompletedProcess([], 0, "0 tests, 0 benchmarks\n", ""),
            test_name=nonexistent,
            expected_error=nonexistent,
        )
        self.assertEqual(len(calls), 1)
        self.assertIn("--list", calls[0])
        self.assertIn("--exact", calls[0])

    def test_zero_passed_is_rejected_even_when_process_exits_successfully(self):
        self.invoke(
            subprocess.CompletedProcess([], 0, f"{runner.TEST}: test\n", ""),
            subprocess.CompletedProcess(
                [],
                0,
                "running 0 tests\n"
                "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; "
                "546 filtered out; finished in 0.00s\n",
            ),
            expected_error="exactly one passing test",
        )

    def test_the_exact_selected_test_can_pass(self):
        calls = self.invoke(
            subprocess.CompletedProcess([], 0, f"{runner.TEST}: test\n", ""),
            subprocess.CompletedProcess(
                [],
                0,
                "running 1 test\n"
                "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; "
                "545 filtered out; finished in 0.08s\n",
            ),
        )
        self.assertEqual(len(calls), 2)
        self.assertIn(runner.TEST, calls[1])
        self.assertIn("--exact", calls[1])
        self.assertNotIn("--list", calls[1])


if __name__ == "__main__":
    unittest.main()
