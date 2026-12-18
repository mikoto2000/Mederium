import json
import tempfile
import unittest
from pathlib import Path
from analyze_profile import analyze


class ProfileAnalysisTests(unittest.TestCase):
    def test_rotation_cancellation_and_partial_line_are_visible(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "profile-2.jsonl"
            common = {"schemaVersion": 1, "runId": "00000000-0000-4000-8000-000000000001",
                      "recordSequence": 5, "droppedRecords": 3, "spanId": 7}
            rows = [{**common, "event": "spanStart"},
                    {**common, "event": "spanEnd", "spanId": 8,
                     "operation": "turn", "durationUs": 12}]
            path.write_text("\n".join(json.dumps(row) for row in rows) + '\n{"unfinished', encoding="utf-8")
            report = analyze([path])
            run = report["runs"][0]
            self.assertEqual(report["invalidLines"], 1)
            self.assertFalse(run["runEnded"])
            self.assertTrue(run["prefixMissing"])
            self.assertEqual(run["droppedRecords"], 3)
            self.assertEqual(run["unmatchedStarts"], 1)
            self.assertEqual(run["unmatchedEnds"], 1)
            self.assertEqual(run["operations"]["turn"]["p50Us"], 12)


    def test_generation_wait_uses_only_wire_spans_and_preserves_unknowns(self):
        run = "00000000-0000-4000-8000-000000000001"
        execution = "00000000-0000-4000-8000-000000000002"
        incomplete = "00000000-0000-4000-8000-000000000003"
        legacy = "00000000-0000-4000-8000-000000000004"
        common = {"schemaVersion": 2, "runId": run, "event": "spanEnd",
                  "startOffsetUs": 10, "endOffsetUs": 50, "durationUs": 40}
        wire = {**common, "executionId": execution, "operation": "generationWait",
                "spanId": 3, "timeoutMs": 120000, "outcome": "totalTimeout"}
        rows = [
            {**common, "operation": "turn", "spanId": 1, "startOffsetUs": 0,
             "endOffsetUs": 100, "durationUs": 100},
            {**common, "operation": "llmRequest", "spanId": 2, "executionId": execution},
            wire, wire,
            {**common, "operation": "httpHeaders", "spanId": 4, "executionId": execution},
            {**common, "operation": "httpBody", "spanId": 5, "executionId": execution},
            {**wire, "event": "spanStart", "spanId": 6, "executionId": incomplete,
             "endOffsetUs": None, "durationUs": None, "outcome": None},
            {**common, "schemaVersion": 1, "operation": "llmRequest",
             "spanId": 7, "executionId": legacy, "outcome": "ok"},
            {**common, "schemaVersion": 1, "operation": "llmRequest",
             "spanId": 8, "executionId": legacy, "outcome": "ok"},
        ]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "profile-0.jsonl"
            path.write_text("\n".join(json.dumps(row) for row in rows), encoding="utf-8")
            generation = analyze([path])["runs"][0]["generation"]
        self.assertEqual(generation["requests"], [
            {"executionId": execution, "waitUs": 40, "timeoutMs": 120000, "outcome": "totalTimeout"},
            {"executionId": incomplete, "waitUs": None, "timeoutMs": 120000, "outcome": "unknown"},
            {"executionId": legacy, "waitUs": None, "timeoutMs": None, "outcome": "unknown"},
        ])
        self.assertEqual(generation["outcomeCounts"], {"totalTimeout": 1, "unknown": 2})
        self.assertEqual(generation["unknownWaitCount"], 2)
        self.assertEqual(generation["unknownTimeoutCount"], 1)
        self.assertEqual(generation["observedWaitUs"], 40)
        self.assertEqual(generation["observedTurnUs"], 100)
        self.assertEqual(generation["inTurnWaitUs"], 40)


if __name__ == "__main__":
    unittest.main()
