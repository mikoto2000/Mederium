"""DEV trace analysis: retain loss, unknowns and revisions, never echo payloads."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from analyze_diagnostic import analyze

RUN = "11111111-1111-4111-8111-111111111111"
EXEC = "22222222-2222-4222-8222-222222222222"
TURN = "33333333-3333-4333-8333-333333333333"
OTHER_RUN = "44444444-4444-4444-8444-444444444444"
OTHER_TURN = "55555555-5555-4555-8555-555555555555"

def row(sequence, kind, **extra):
    return dict(schemaVersion=1, runId=RUN, recordSequence=sequence,
                droppedRecords=0, kind=kind, **extra)

class Analysis(unittest.TestCase):
    def call(self, rows, tail="", **options):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"diagnostic-0.jsonl"
            p.write_text("".join(json.dumps(r)+"\n" for r in rows)+tail, encoding="utf-8")
            return analyze([p], **options)
    def test_exact_trace_and_zero_lottery(self):
        result=self.call([row(1,"runStart"),row(2,"turnEnd",turnId=TURN,number=1,outcome="silent"),row(3,"lottery",turnId=TURN,total="0",draw=None,winner=None),row(4,"runEnd",complete=True)])
        self.assertTrue(result["runs"][0]["complete"])
        self.assertEqual(result["runs"][0]["normalTurns"],1)
    def test_rotation_prefix_and_missing_end_remain_incomplete(self):
        for rows in [[row(5,"turnEnd",turnId=TURN,number=1,outcome="silent"),row(6,"runEnd",complete=True)],[row(1,"runStart")]]:
            self.assertFalse(self.call(rows)["runs"][0]["complete"])
    def test_gap_duplicate_sequence_and_loss(self):
        cases = {
            "gap": [row(3, "lifecycle")],
            "duplicate": [row(2, "lifecycle"), row(2, "lifecycle")],
            "dropped": [dict(row(2, "lifecycle"), droppedRecords=1)],
        }
        for cause, middle in cases.items():
            with self.subTest(cause=cause):
                rows = [row(1, "runStart"), *middle, row(middle[-1]["recordSequence"] + 1, "runEnd", complete=True)]
                self.assertFalse(self.call(rows)["runs"][0]["complete"])
    def test_partial_last_line_and_payload_are_not_echoed(self):
        result=self.call([row(1,"runStart"),row(2,"runEnd",complete=True)],'{"secret":"DO_NOT_ECHO')
        self.assertEqual(result["invalidLines"],1)
        self.assertNotIn("DO_NOT_ECHO",json.dumps(result))
        self.assertFalse(result["runs"][0]["complete"])
    def test_oversized_line_does_not_make_its_suffix_a_record(self):
        suffix = row(2, "execution", executionId=EXEC, purpose="Decision")
        tail = "x" * 16386 + json.dumps(suffix) + "\n" + json.dumps(row(3, "runEnd", complete=True)) + "\n"
        result = self.call([row(1, "runStart")], tail, show_executions=True)
        self.assertEqual(result["invalidLines"], 1)
        self.assertEqual(result["runs"][0]["retainedRecords"], 2)
        self.assertFalse(result["runs"][0]["complete"])
        self.assertEqual(result["runs"][0]["executionDetails"], [])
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
        r=self.call([row(1,"runStart"),row(2,"lottery",turnId=TURN,total="100",draw="2",winner=EXEC),row(3,"turnEnd",turnId=TURN,number=1,outcome="failed"),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(r["normalTurns"],0)
        self.assertEqual(r["turnOutcomes"]["failed"],1)
    def test_resident_skip_usage_and_committed_speaker_are_separate(self):
        result=self.call([row(1,"runStart"),row(2,"residentStart",decisionSelected=False,fatigue="VeryTired"),row(3,"execution",executionId=EXEC,agentId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=40),row(4,"lottery",turnId=TURN,total="120",draw="3",winner=EXEC),row(5,"turnEnd",turnId=TURN,number=1,outcome="spoken"),row(6,"residentEnd",activityKind="Rest"),row(7,"runEnd",complete=True)])["runs"][0]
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
        r=self.call([row(1,"runStart"),row(2,"turnEnd",turnId=TURN,number=1,outcome="silent"),row(3,"turnEnd",turnId=TURN,number=1,outcome="silent"),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertEqual(r["normalTurns"],1)
        r=self.call([row(1,"runStart"),row(2,"execution",executionId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=40),row(3,"execution",executionId=EXEC,purpose="Decision",usageRevision=1,usage="Known",total=41),row(4,"runEnd",complete=True)])["runs"][0]
        self.assertFalse(r["complete"])
    def test_unsupported_schema_is_rejected_without_payload_output(self):
        result=self.call([dict(row(1,"runStart"),schemaVersion=999,secret="DO_NOT_ECHO")])
        self.assertEqual(result["invalidLines"],1)
        self.assertEqual(result["runs"],[])

    def test_details_join_same_run_and_use_latest_usage_revision(self):
        execution = dict(executionId=EXEC, purpose="Utterance", turnId=TURN)
        rows = [row(1, "runStart"), row(2, "turnStart", turnId=TURN, number=9),
                row(3, "execution", **execution),
                row(4, "execution", **execution, usageRevision=2, usage="Known", total=0),
                row(5, "execution", **execution, usageRevision=1, usage="Unknown"),
                row(6, "execution", **execution, usageRevision=2, usage="Known", total=0),
                row(7, "turnEnd", turnId=TURN, number=9, outcome="spoken"),
                row(8, "runEnd", complete=True)]
        other = [row(1, "runStart"), row(2, "execution", **execution),
                 row(3, "runEnd", complete=True)]
        result = self.call(rows + [dict(r, runId=OTHER_RUN) for r in other], show_executions=True)
        first, second = result["runs"]
        self.assertEqual(first["executionDetails"], [dict(
            executionId=EXEC, purpose="Utterance", turnId=TURN, turnLink="confirmed",
            turnNumber=9, turnOutcome="spoken", usageRevision=2, usageStatus="Known", total=0)])
        self.assertEqual(second["executionDetails"][0]["turnLink"], "unknown")
        self.assertIsNone(second["executionDetails"][0]["turnOutcome"])
        self.assertEqual(first["usage"]["Utterance"]["executions"], 1)

    def test_details_distinguish_absent_turn_and_usage_states(self):
        for purpose, facts, link, usage in [
            ("Summary", {}, "notRecorded", "NotReceived"),
            ("ConnectionTest", dict(usageRevision=1, usage="Unknown"), "notApplicable", "Unknown"),
            ("Stamina", dict(usageRevision=1, usage="Invalid"), "notApplicable", "Invalid"),
            ("Decision", dict(turnId="DO_NOT_ECHO", usageRevision=1, usage="Known"), "unknown", "Unclear"),
        ]:
            with self.subTest(purpose=purpose):
                result = self.call([row(1, "runStart"),
                                    row(2, "execution", executionId=EXEC, purpose=purpose, **facts),
                                    row(3, "runEnd", complete=True)], show_executions=True)
                detail = result["runs"][0]["executionDetails"][0]
                self.assertEqual(detail["turnLink"], link)
                self.assertIsNone(detail["turnId"])
                self.assertEqual(detail["usageStatus"], usage)
                self.assertIsNone(detail["total"])
                self.assertNotIn("DO_NOT_ECHO", json.dumps(result))

    def test_details_do_not_resolve_conflicting_turn_links_or_usage(self):
        execution = dict(executionId=EXEC, purpose="Decision", usageRevision=1, usage="Known")
        result = self.call([row(1, "runStart"), row(2, "turnStart", turnId=TURN, number=1),
                            row(3, "execution", **execution, turnId=TURN, total=1),
                            row(4, "execution", **execution, turnId=OTHER_TURN, total=2),
                            row(5, "turnEnd", turnId=TURN, number=1, outcome="silent"),
                            row(6, "runEnd", complete=True)], show_executions=True)
        detail = result["runs"][0]["executionDetails"][0]
        self.assertEqual(detail["turnLink"], "unknown")
        self.assertIsNone(detail["turnId"])
        self.assertEqual(detail["usageStatus"], "Unclear")
        self.assertIsNone(detail["total"])
        self.assertEqual(result["runs"][0]["usage"], {})

    def test_details_require_unambiguous_turn_start_and_end(self):
        anchors = [row(3, "turnStart", turnId=TURN, number=1),
                   row(4, "turnEnd", turnId=TURN, number=1, outcome="silent")]
        for case in [anchors[:1], anchors[1:], anchors + [row(5, "turnEnd", turnId=TURN, number=1, outcome="failed")]]:
            with self.subTest(anchors=case):
                result = self.call([row(1, "runStart"), row(2, "execution", executionId=EXEC, purpose="Decision",
                                                           turnId=TURN), *case], show_executions=True)
                detail = result["runs"][0]["executionDetails"][0]
                self.assertEqual(detail["turnId"], TURN)
                self.assertEqual(detail["turnLink"], "unknown")
                self.assertIsNone(detail["turnOutcome"])

    def test_turn_number_is_required_and_consistent_for_confirmed_details(self):
        for start, end in [
            ({}, {"number": 9}), ({"number": 9}, {}),
            ({"number": "9"}, {"number": "9"}), ({"number": 1}, {"number": True}),
            ({"number": 0}, {"number": 0}),
            ({"number": 2**63}, {"number": 2**63}),
            ({"number": 9}, {"number": 10}),
        ]:
            with self.subTest(start=start, end=end):
                rows = [row(1, "runStart"), row(2, "turnStart", turnId=TURN, **start),
                        row(3, "execution", executionId=EXEC, purpose="Decision", turnId=TURN),
                        row(4, "turnEnd", turnId=TURN, outcome="spoken", **end),
                        row(5, "runEnd", complete=True)]
                self.assertFalse(self.call(rows)["runs"][0]["complete"])
                run = self.call(rows, show_executions=True)["runs"][0]
                self.assertFalse(run["complete"])
                detail, = run["executionDetails"]
                self.assertEqual(detail["turnId"], TURN)
                self.assertEqual(detail["turnLink"], "unknown")
                self.assertIsNone(detail["turnNumber"])
                self.assertIsNone(detail["turnOutcome"])

    def test_ambiguous_usage_attribution_is_unclear_in_details_and_excluded_from_totals(self):
        known = dict(executionId=EXEC, purpose="Decision", agentId=TURN,
                     usageRevision=2, usage="Known", total=40)
        for changes in [dict(purpose="Utterance"), dict(agentId=OTHER_TURN), dict(agentId=None),
                        dict(agentId="DO_NOT_ECHO")]:
            with self.subTest(changes=changes):
                rows = [row(1, "runStart"), row(2, "execution", **known),
                        row(3, "execution", **dict(known, **changes)), row(4, "runEnd", complete=True)]
                run = self.call(rows, show_executions=True)["runs"][0]
                self.assertFalse(run["complete"])
                self.assertEqual(run["usage"], {})
                self.assertEqual(run["usageByAgent"], {})
                detail, = run["executionDetails"]
                self.assertEqual(detail["usageStatus"], "Unclear")
                self.assertIsNone(detail["total"])
                self.assertNotIn("DO_NOT_ECHO", json.dumps(run))

    def test_malformed_usage_snapshot_is_not_replaced_by_an_older_amount(self):
        execution = dict(executionId=EXEC, purpose="Decision", usage="Known")
        rows = [row(1, "runStart"), row(2, "execution", **execution, usageRevision=1, total=7),
                row(3, "execution", **execution), row(4, "runEnd", complete=True)]
        run = self.call(rows, show_executions=True)["runs"][0]
        self.assertFalse(run["complete"])
        self.assertEqual(run["usage"], {})
        self.assertEqual(run["executionDetails"][0]["usageStatus"], "Unclear")
        self.assertIsNone(run["executionDetails"][0]["total"])

    def test_cli_filters_only_details_and_leaves_default_output_compatible(self):
        rows = [row(1, "runStart"), row(2, "turnStart", turnId=TURN, number=1),
                row(3, "execution", executionId=EXEC, purpose="Decision", turnId=TURN),
                row(4, "execution", executionId=TURN, purpose="Summary"),
                row(5, "turnEnd", turnId=TURN, number=1, outcome="silent"), row(6, "runEnd", complete=True)]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "diagnostic.jsonl"
            path.write_text("".join(json.dumps(record) + "\n" for record in rows), encoding="utf-8")
            command = [sys.executable, "-B", str(Path(__file__).with_name("analyze_diagnostic.py")), str(path)]
            default = json.loads(subprocess.check_output(command))
            for filters, expected in [([], [EXEC, TURN]),
                                      (["--run-id", RUN, "--turn-id", TURN, "--purpose", "Decision"], [EXEC]),
                                      (["--run-id", OTHER_RUN], []),
                                      (["--turn-id", OTHER_TURN], []),
                                      (["--purpose", "Utterance"], [])]:
                with self.subTest(filters=filters):
                    result = json.loads(subprocess.check_output(command + ["--executions", *filters]))
                    details = result["runs"][0].pop("executionDetails")
                    self.assertEqual([detail["executionId"] for detail in details], expected)
                    self.assertEqual(result, default)

    def test_cli_unreadable_input_has_no_path_or_partial_result(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "DO_NOT_ECHO.jsonl"
            command = [sys.executable, "-B", str(Path(__file__).with_name("analyze_diagnostic.py")), str(path)]
            result = subprocess.run(command + ["--executions"], capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(result.stdout)
        self.assertIn(b"could not read", result.stderr)
        self.assertNotIn(b"DO_NOT_ECHO", result.stderr)

if __name__=="__main__":unittest.main()
