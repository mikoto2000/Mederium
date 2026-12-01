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


if __name__ == "__main__":
    unittest.main()
