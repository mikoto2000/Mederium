import os
from pathlib import Path
import tempfile
import unittest

from scripts.evaluation.local_result import read_local_result
from scripts.experiment_harness.core import HarnessError, canonical


@unittest.skipUnless(os.name == "nt", "Windows evaluation file pins")
class LocalEvaluationReaderTests(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        self.root = Path(home.name).resolve()
        self.header = {
            "formatVersion": 1, "trialId": "11111111-1111-4111-8111-111111111111",
            "fixture": {"name": "庭", "version": 1},
            "producer": {"name": "mederium_engine::resource_turn::Turn", "version": "0.1.0"},
            "maxTurns": 2, "cost": 0, "destination": None,
        }
        (self.root / "started.json").write_bytes(canonical(self.header))
        self.turns = [
            {"number": 1, "outcome": "spoken", "speech": "芽が出ました。", "activity": "花壇に水をやる"},
            {"number": 2, "outcome": "silent", "speech": None, "activity": "花壇のそばで休む"},
        ]
        self.result = self.root / "result.json"

    def write_result(self, state, reason, turns):
        self.result.write_bytes(canonical(self.header | {
            "completion": {"state": state, "reason": reason}, "turns": turns,
        }))

    def test_completed_and_stopped_reports_have_distinct_outcomes(self):
        self.write_result("completed", "FixedTurnLimitReached", self.turns)
        result, code = read_local_result(self.root)
        self.assertEqual((code, result["counts"]), (0, {"normal": 2, "spoken": 1, "silent": 1}))
        self.write_result("stopped", "StoppedAtTurnBoundary", self.turns[:1])
        result, code = read_local_result(self.root)
        self.assertEqual((code, result["completion"]["state"], result["counts"]["silent"]), (0, "stopped", 0))

    def test_started_only_and_truncated_reports_are_never_complete(self):
        (self.root / "result.pending").write_bytes(b"{")
        result, code = read_local_result(self.root)
        self.assertEqual((result["state"], code), ("unconfirmed", 3))
        self.result.write_bytes(b"{")
        with self.assertRaisesRegex(HarnessError, "LocalEvaluationResultInvalid"):
            read_local_result(self.root)

    def test_missing_or_reordered_turns_and_missing_speech_are_invalid(self):
        missing_speech = {key: value for key, value in self.turns[0].items() if key != "speech"}
        for turns in (self.turns[:1], self.turns[::-1], [missing_speech, self.turns[1]]):
            with self.subTest(turns=turns):
                self.write_result("completed", "FixedTurnLimitReached", turns)
                with self.assertRaisesRegex(HarnessError, "LocalEvaluationResultInvalid"):
                    read_local_result(self.root)
