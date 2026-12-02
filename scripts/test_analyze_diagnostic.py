"""DEV trace analysis: retain loss, unknowns and revisions, never echo payloads."""
import json
import tempfile
import unittest
from pathlib import Path
from analyze_diagnostic import analyze

RUN = "11111111-1111-4111-8111-111111111111"
EXEC = "22222222-2222-4222-8222-222222222222"
TURN = "33333333-3333-4333-8333-333333333333"

def row(sequence, kind, **extra):
    return dict(schemaVersion=1, runId=RUN, recordSequence=sequence,
                droppedRecords=0, kind=kind, **extra)

class Analysis(unittest.TestCase):
    def call(self, rows, tail=""):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"diagnostic-0.jsonl"
            p.write_text("".join(json.dumps(r)+"\n" for r in rows)+tail, encoding="utf-8")
            return analyze([p])
    def test_exact_trace_and_zero_lottery(self):
        result=self.call([row(1,"runStart"),row(2,"turnEnd",turnId=TURN,outcome="silent"),row(3,"lottery",turnId=TURN,total="0",draw=None,winner=None),row(4,"runEnd",complete=True)])
        self.assertTrue(result["runs"][0]["complete"])
        self.assertEqual(result["runs"][0]["normalTurns"],1)
    def test_rotation_prefix_and_missing_end_remain_incomplete(self):
        for rows in [[row(5,"turnEnd",turnId=TURN,outcome="silent"),row(6,"runEnd",complete=True)],[row(1,"runStart")]]:
            self.assertFalse(self.call(rows)["runs"][0]["complete"])
    def test_gap_duplicate_sequence_and_loss(self):
        for middle in [row(3,"lifecycle"),row(1,"lifecycle"),dict(row(2,"lifecycle"),droppedRecords=1)]:
            self.assertFalse(self.call([row(1,"runStart"),middle,row(4,"runEnd",complete=True)])["runs"][0]["complete"])
    def test_partial_last_line_and_payload_are_not_echoed(self):
        result=self.call([row(1,"runStart"),row(2,"runEnd",complete=True)],'{"secret":"DO_NOT_ECHO')
        self.assertEqual(result["invalidLines"],1)
        self.assertNotIn("DO_NOT_ECHO",json.dumps(result))
        self.assertFalse(result["runs"][0]["complete"])
    def test_repeated_snapshots_do_not_multiply_usage_unknown_is_not_zero(self):
        known=dict(executionId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=40)
        unknown=dict(executionId=TURN,purpose="Summary",usageRevision=1,usage="Unknown",total=None)
        result=self.call([row(1,"runStart"),row(2,"execution",**known),row(3,"execution",**known),row(4,"execution",**unknown),row(5,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(result["usage"]["Decision"],dict(executions=1,knownTokens=40,unknownExecutions=0))
        self.assertEqual(result["usage"]["Summary"]["unknownExecutions"],1)
    def test_latest_revision_replaces_quantity_but_preserves_history_count(self):
        a=dict(executionId=EXEC,purpose="Decision",usageRevision=1,usage="Unknown",total=None)
        b=dict(a,usageRevision=2,usage="Known",total=48)
        result=self.call([row(1,"runStart"),row(2,"execution",**a),row(3,"execution",**b),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(result["usage"]["Decision"]["knownTokens"],48)
        self.assertEqual(result["unknownObserved"],1)
    def test_failed_turn_and_tentative_lottery_are_not_normal_speech(self):
        r=self.call([row(1,"runStart"),row(2,"lottery",turnId=TURN,total="100",draw="2",winner=EXEC),row(3,"turnEnd",turnId=TURN,outcome="failed"),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(r["normalTurns"],0)
        self.assertEqual(r["turnOutcomes"]["failed"],1)
    def test_resident_skip_usage_and_committed_speaker_are_separate(self):
        result=self.call([row(1,"runStart"),row(2,"residentStart",decisionSelected=False,fatigue="VeryTired"),row(3,"execution",executionId=EXEC,agentId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=40),row(4,"lottery",turnId=TURN,total="120",draw="3",winner=EXEC),row(5,"turnEnd",turnId=TURN,outcome="spoken"),row(6,"residentEnd",activityKind="Rest"),row(7,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(result["decisionAdmissions"],dict(energySkipped=1))
        self.assertEqual(result["usageByAgent"][EXEC]["Decision"]["knownTokens"],40)
        self.assertEqual(result["committedSpeechesByAgent"],{EXEC:1})
        self.assertEqual(result["activityKindsAtEnd"],dict(Rest=1))
    def test_invalid_utf8_is_loss_without_raw_output(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"diagnostic-0.jsonl"
            p.write_bytes(b"\xff\xfe\n")
            self.assertEqual(analyze([p]),dict(invalidLines=1,runs=[]))
    def test_conflicting_receipt_and_replayed_turn_are_not_double_counted(self):
        r=self.call([row(1,"runStart"),row(2,"turnEnd",turnId=TURN,outcome="silent"),row(3,"turnEnd",turnId=TURN,outcome="silent"),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(r["normalTurns"],1)
        r=self.call([row(1,"runStart"),row(2,"execution",executionId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=40),row(3,"execution",executionId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=41),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertFalse(r["complete"])
    def test_unsupported_schema_is_rejected_without_payload_output(self):
        result=self.call([dict(row(1,"runStart"),schemaVersion=999,secret="DO_NOT_ECHO")])
        self.assertEqual(result["invalidLines"],1)
        self.assertEqual(result["runs"],[])

if __name__=="__main__":unittest.main()
