"""Synthetic v3 files with internally consistent checksums."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from uuid import uuid4

from scripts.evaluation import retry_contract
from scripts.experiment_harness.core import canonical, digest, read_json


SIZES = json.loads(Path(__file__).with_name("evaluation_size_cases.json").read_text(encoding="utf-8"))
KINDS = ["UtterancePublished", "ActivityChanged", "AgentJoined", "AgentLeft", "SilenceRecorded"]


def write_json(path, data):
    path.write_bytes(canonical(data) + b"\n")


def fixture(root, fault, *, v4=False, soul=None, plan_bytes=None):
    comparison_id = str(uuid4())
    collection = root / comparison_id
    collection.mkdir()
    producer = {
        "name": "mederium-native", "version": "0.1.0", "os": "windows",
        "architecture": "x86_64", "appShell": True, "schema": 52,
        "sourceSha": "a" * 40,
    }
    world = {"name": "Fixture", "markdown": "Shared world"}
    model = str(uuid4())
    resident_keys = ["one", "two", "three"]
    definition = {
        "formatVersion": 1, "profileId": model, "maxTurns": 2, "repetitions": 1,
        "turnIntervalSeconds": 1, "differences": ["place"],
        "conditions": [{"world": dict(world), "place": {"name": c, "markdown": c}} for c in ("A", "B")],
        "residents": [{"residentKey": key, "soul": {"name": key, "markdown": key}} for key in resident_keys],
    }
    if soul is not None:
        definition["residents"][0]["soul"]["markdown"] = soul
    if fault == "undeclared":
        definition["conditions"][1]["world"]["markdown"] = "Undeclared world"
    per_trial = {
        "preparationRequests": 6, "turnRequests": 14, "memoryRequests": 128,
        "requests": 148, "tokens": 148 * 4096, "deadlineSeconds": 122 + 148 * 180,
    }
    plan = {
        "definition": definition, "definitionId": digest(definition),
        "model": {
            "id": model, "revision": 1, "name": "fixture", "connectionId": str(uuid4()),
            "connectionRevision": 2, "contractRevision": 3, "destination": "http://127.0.0.1:12345/v1",
            "contextLimit": 4096, "maxOutput": 512, "adapter": "OpenAIChatCompletions",
            "generationTimeoutSeconds": 180,
        },
        "reasoning": {"decision": "default", "utterance": "default", "summary": "default"},
        "promptVersions": {key: "fixture-v1" for key in (
            "decision", "utterance", "decisionCorrection", "memoryTraits", "memoryAssessment", "summary")},
        "measurementMethod": "LocalApproximation", "order": [
            {"condition": c, "repetition": 1} for c in ("A", "B")],
        "costCeiling": 0, "perTrial": per_trial, "total": {
            "trials": 2, **{key: 2 * per_trial[key] for key in ("requests", "tokens", "deadlineSeconds")}},
        "publicScope": list(KINDS),
    }
    if fault in ("scope", "scopeOnly"):
        plan["publicScope"].remove("ActivityChanged")
    if fault in ("scope", "producerExtra"):
        producer["extraProvenance"] = "Unapproved provenance"
    if fault == "extraModel":
        plan["model"]["unexpected"] = "Unapproved provenance"
    if fault == "modelNameTooLong":
        plan["model"]["name"] = "é" * 101
    if fault == "contextFullyReserved":
        plan["model"]["maxOutput"] = plan["model"]["contextLimit"]
    if fault == "chatReasoning":
        plan["reasoning"]["decision"] = "low"
    if fault == "validBoundaryModel":
        plan["model"]["name"] = "é" * 100
        plan["model"]["maxOutput"] = plan["model"]["contextLimit"] - 1
    if v4:
        policy = retry_contract.policy(2, comparison=True)
        seconds = retry_contract.deadline_seconds(policy, 2, 1, 180)
        requests = policy["requestLimit"]
        per_trial.update(preparationRequests=24, turnRequests=32, memoryRequests=512,
                         requests=requests, tokens=requests * 4096, deadlineSeconds=seconds)
        plan["retryPolicy"] = policy
        plan["total"].update({key: 2 * per_trial[key] for key in ("requests", "tokens", "deadlineSeconds")})
    if plan_bytes is not None:
        for condition in definition["conditions"]:
            condition["world"]["markdown"] = "w" * 1048576
            condition["place"]["markdown"] = "p" * 1048576
        for resident in definition["residents"]:
            resident["soul"]["markdown"] = "x" * 1048576
        escaped = plan_bytes - len(canonical(plan))
        definition["residents"][0]["soul"]["markdown"] = '"' * escaped + "x" * (1048576 - escaped)
        plan["definitionId"] = digest(definition)
        assert len(canonical(plan)) == plan_bytes
    start = 1_800_000_000_000
    started = []
    completed = []
    for condition in ("A", "B"):
        trial_id = str(uuid4())
        directory = root / trial_id
        directory.mkdir()
        slot = {"trialId": trial_id, "condition": condition, "repetition": 1}
        trial = {"kind": "selectedFreshEvaluation", "formatVersion": 3,
                 "comparisonId": comparison_id, **slot, "planSha256": digest(plan),
                 "worldId": str(uuid4()), "placeId": str(uuid4()),
                 "residentKeys": {str(uuid4()): key for key in resident_keys}}
        turns = [{"turnId": str(uuid4()), "number": n, "outcome": "silent"} for n in (1, 2)]
        events = [{"eventId": str(uuid4()), "sequence": 1, "turnId": turns[0]["turnId"],
                   "kind": "ActivityChanged", "subjectResidentKey": "one", "text": "Activity"}]
        ordered = list(reversed(turns)) if fault == "order" else turns
        events.extend({"eventId": str(uuid4()), "sequence": seq, "turnId": turn["turnId"],
                       "kind": "SilenceRecorded", "subjectResidentKey": None, "text": "Silence"}
                      for seq, turn in enumerate(ordered, 2))
        raw = b"".join(canonical(event) + b"\n" for event in events)
        (directory / "public-events.jsonl").write_bytes(raw)
        result = {
            "turns": turns, "completion": {"state": "completed", "normal": 2, "missing": 0, "databaseReleased": True},
            "events": {"count": len(events), "bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest(),
                       "sequenceBoundary": 3, "firstSequence": 1, "lastSequence": 3},
            "usage": {"requests": 12, "knownTokens": 120, "unknown": 0,
                      "unconfirmedReportedUsage": 0, "settled": True},
        }
        if v4:
            trial.update(kind="selectedFreshComparisonTrial", formatVersion=4,
                         window={"startedAtUtcMs": start, "deadlineAtUtcMs": start + seconds * 1000})
            purposes = ["Stamina"] * 3 + ["MemoryTraits"] * 3 + ["Decision"] * 6
            links = [None] * 6 + [1] * 3 + [2] * 3
            counts = {purpose: {"requests": purposes.count(purpose), "primary": purposes.count(purpose)}
                      for purpose in retry_contract.PURPOSES}
            chains = [
                {"rootId": i, "purpose": purpose, "normalTurn": turn, "attempts": [
                    {"requestId": i, "ordinal": 0, "admitted": True, "claimed": True, "resolved": True,
                     "primary": True, "waitSeconds": 0, "elapsedMs": 0,
                     "terminal": "valid", "usage": "reported", "tokens": 10}]}
                for i, (purpose, turn) in enumerate(zip(purposes, links), 1)
            ]
            result.update(stopReason="completed",
                          segment={"number": 1, "generation": 1, "previousResultSha256": None},
                          normalBoundary=[{"number": turn["number"], "turnId": turn["turnId"],
                                           "nativeNumber": turn["number"]} for turn in turns],
                          retryEvidence={"admittedByPurpose": counts, "chains": chains})
            if fault == "wrongTurn":
                chains[-1]["normalTurn"] = 1
            elif fault == "fabricatedClaim":
                chains[-1]["attempts"][0]["claimed"] = False
            elif fault == "falseSettlement":
                chains[-1]["attempts"][0]["resolved"] = False
            elif fault == "unboundTurn":
                chains[-1]["normalTurn"] = None
            elif fault in {"rejected", "format", "capacityExceeded", "retryableUnsent", "cancelled"}:
                admitted = fault != "cancelled"
                reported = fault in {"rejected", "format", "capacityExceeded"}
                counts["Summary"] = {"requests": int(admitted), "primary": int(admitted)}
                chains.append({"rootId": 13, "purpose": "Summary", "normalTurn": None,
                               "attempts": [dict(chains[-1]["attempts"][0], requestId=13,
                                                 admitted=admitted, primary=admitted, claimed=admitted,
                                                 terminal=fault if admitted else "unsent",
                                                 usage="reported" if reported else "unsent",
                                                 tokens=10 if reported else None)]})
                result["usage"].update(requests=12 + int(admitted), knownTokens=120 + 10 * reported)
        payload = {**trial, "result": result}
        write_json(directory / "selected-started.json", trial)
        write_json(directory / "selected-result.json", payload)
        started.append({**slot, "state": "unstarted", "normalTurns": 0, "maxTurns": 2, "resultSha256": None})
        completed.append({**slot, "state": "completed", "normalTurns": 2, "maxTurns": 2,
                          "resultSha256": digest(payload)})
    manifest = {"kind": "selectedFreshComparison", "formatVersion": 1, "comparisonId": comparison_id,
                "producer": producer, "plan": plan, "planSha256": digest(plan), "trials": started}
    if v4:
        manifest.update(formatVersion=4, window={
            "startedAtUtcMs": start, "deadlineAtUtcMs": start + 2 * seconds * 1000})
    write_json(collection / "comparison-started.json", manifest)
    write_json(collection / "comparison-result.json",
               {**manifest, "result": {"state": "completed", "resolved": True, "trials": completed}})
    return collection


@unittest.skipUnless(sys.platform == "win32", "Windows file pin contract")
class ComparisonReaderTests(unittest.TestCase):
    def test_reader_enforces_the_public_contract_even_with_matching_checksums(self):
        cases = [
            (None, 0), ("validBoundaryModel", 0),
            ("undeclared", 3), ("scope", 3), ("scopeOnly", 3),
            ("producerExtra", 3), ("order", 3), ("extraModel", 3),
            ("modelNameTooLong", 3), ("contextFullyReserved", 3), ("chatReasoning", 3),
        ]
        for fault, expected in cases:
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as scratch:
                path = fixture(Path(scratch), fault)
                result = subprocess.run(
                    [sys.executable, "-B", "-m", "scripts.evaluation.comparison_result", str(path)],
                    capture_output=True, check=False,
                )
                self.assertEqual(result.returncode, expected, result.stdout[:300])

    def test_long_soul_reaches_the_v4_cli_unchanged(self):
        for length in (37142, 180002, *SIZES["definition"]):
            with self.subTest(length=length), tempfile.TemporaryDirectory() as scratch:
                suffix = "😀e\u0301\r\n\r \\"
                remaining = length - len(suffix.encode("utf-8"))
                soul = "あ" * (remaining // 3) + "x" * (remaining % 3) + suffix
                path = fixture(Path(scratch), None, v4=True, soul=soul)
                result = subprocess.run(
                    [sys.executable, "-B", "-m", "scripts.evaluation.comparison_result", str(path)],
                    capture_output=True, check=False, timeout=30,
                )
                self.assertEqual(result.returncode, 3 if length > 1048576 else 0, result.stdout[:100])
                if result.returncode == 0:
                    actual = read_json(result.stdout)["manifest"]["plan"]["definition"]["residents"][0]["soul"]["markdown"]
                    self.assertEqual(actual.encode("utf-8"), soul.encode("utf-8"))

    def test_plan_and_parent_document_byte_boundaries(self):
        from scripts.evaluation.comparison_result import read_comparison_result
        from scripts.experiment_harness.core import HarnessError

        for size in SIZES["plan"]:
            with self.subTest(plan_bytes=size), tempfile.TemporaryDirectory() as scratch:
                path = fixture(Path(scratch), None, v4=True, plan_bytes=size)
                if size > SIZES["plan"][1]:
                    with self.assertRaises(HarnessError):
                        read_comparison_result(path)
                else:
                    report, status = read_comparison_result(path)
                    self.assertEqual(status, 0)
                    self.assertEqual(len(canonical(report["manifest"]["plan"])), size)
        with tempfile.TemporaryDirectory() as scratch:
            path = fixture(Path(scratch), None, v4=True, plan_bytes=SIZES["plan"][1])
            result = path / "comparison-result.json"
            initial = result.read_bytes()
            for size in SIZES["parent"]:
                with self.subTest(document_bytes=size):
                    result.write_bytes(initial + b" " * (size - len(initial)))
                    if size > SIZES["parent"][1]:
                        with self.assertRaises(HarnessError):
                            read_comparison_result(path)
                    else:
                        _, status = read_comparison_result(path)
                        self.assertEqual(status, 0)

    def test_long_v4_parent_is_read_by_the_experience_entry_point(self):
        from scripts.tests.test_experience_evaluation import run_cli

        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            output = root / "output"
            output.mkdir()
            source = root / "source"
            source.mkdir()
            path = fixture(source, None, v4=True, soul="あ" * 60000)
            initial = (path / "comparison-started.json").read_bytes()
            header = read_json(initial)
            self.assertGreater(len(initial), 128 * 1024)
            write_json(root / "request.json", {
                "formatVersion": 1, "comparisonId": path.name,
                "planSha256": header["planSha256"], "material": "synthetic",
                "approvalRef": "issue-268-synthetic", "publicScope": sorted(KINDS),
                "trials": [{"trialId": row["trialId"], "first": 1, "last": 2}
                           for row in header["trials"]],
                "rules": [{"id": "silence", "version": 1}],
            })
            result = run_cli(path, root, output / "report")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((path / "comparison-started.json").read_bytes(), initial)

    def test_long_parent_rejects_one_byte_tampering_and_invalid_unicode(self):
        with tempfile.TemporaryDirectory() as scratch:
            path = fixture(Path(scratch), None, v4=True, soul="あ" * 60000 + "end")
            initial = path / "comparison-started.json"
            raw = initial.read_bytes()
            faults = (
                raw.replace(b"end\"", b"ena\"", 1),
                raw.replace("あ".encode(), b"\xff", 1),
                raw.replace("あ".encode(), rb"\ud800", 1),
            )
            for fault in faults:
                self.assertNotEqual(fault, raw)
                initial.write_bytes(fault)
                result = subprocess.run(
                    [sys.executable, "-B", "-m", "scripts.evaluation.comparison_result", str(path)],
                    capture_output=True, check=False, timeout=10,
                )
                self.assertEqual(result.returncode, 3)
                self.assertEqual(initial.read_bytes(), fault)

    def test_v4_parent_cannot_complete_with_an_unrecovered_failure(self):
        for terminal in ("rejected", "format", "capacityExceeded", "retryableUnsent", "cancelled"):
            with self.subTest(terminal=terminal), tempfile.TemporaryDirectory() as scratch:
                path = fixture(Path(scratch), terminal, v4=True)
                result = subprocess.run(
                    [sys.executable, "-B", "-m", "scripts.evaluation.comparison_result", str(path)],
                    capture_output=True, check=False, timeout=10,
                )
                self.assertEqual(result.returncode, 0 if terminal == "cancelled" else 3, result.stdout[:300])

    def test_v4_requires_each_normal_turns_settled_claims(self):
        for fault in (None, "wrongTurn", "fabricatedClaim", "falseSettlement", "unboundTurn"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as scratch:
                path = fixture(Path(scratch), fault, v4=True)
                result = subprocess.run(
                    [sys.executable, "-B", "-m", "scripts.evaluation.comparison_result", str(path)],
                    capture_output=True, check=False, timeout=10,
                )
                self.assertEqual(result.returncode, 0 if fault is None else 3, result.stdout[:300])


    def test_resumed_child_validates_delta_and_preserves_preceding_result(self):
        from scripts.evaluation.comparison_result import read_comparison_result
        from scripts.experiment_harness.core import HarnessError, read_json

        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            collection = fixture(root, None, v4=True)
            parent_path = collection / "comparison-result.json"
            parent = read_json(parent_path.read_bytes())
            a, b = parent["result"]["trials"]
            directory = root / b["trialId"]
            child_path = directory / "selected-result.json"
            final = read_json(child_path.read_bytes())
            result = final["result"]
            prefix = deepcopy(final)
            old = prefix["result"]
            old["turns"] = old["turns"][:1]
            old["normalBoundary"] = old["normalBoundary"][:1]
            old["completion"].update(state="stopped", normal=1, missing=1)
            old["stopReason"] = "stopped"
            old["usage"].update(requests=9, knownTokens=90)
            old["retryEvidence"]["chains"] = old["retryEvidence"]["chains"][:9]
            old["retryEvidence"]["admittedByPurpose"]["Decision"] = {"requests": 3, "primary": 3}
            events_path = directory / "public-events.jsonl"
            lines = events_path.read_bytes().splitlines(keepends=True)
            original, addition = b"".join(lines[:2]), lines[2]
            old["events"].update(count=2, bytes=len(original), sha256=hashlib.sha256(original).hexdigest(),
                                 sequenceBoundary=2, lastSequence=2)
            events_path.write_bytes(original)
            write_json(child_path, prefix)
            parent["result"].update(state="stopped", trials=[a, dict(b, state="stopped", normalTurns=1,
                                                                    resultSha256=digest(prefix))])
            write_json(parent_path, parent)

            at = final["window"]["startedAtUtcMs"] + 1000
            result["segment"] = {"number": 2, "generation": 2, "previousResultSha256": digest(prefix),
                                 "action": "resume", "normalBefore": 1, "atUtcMs": at}
            result["normalBoundary"][1]["nativeNumber"] = 3
            result["discardedNativeNumbers"] = [2]
            result["events"]["delta"] = {"count": 1, "bytes": len(addition),
                                        "sha256": hashlib.sha256(addition).hexdigest(),
                                        "sequenceBoundary": 3, "firstSequence": 3, "lastSequence": 3}
            write_json(directory / "resume-g0002.json", result["segment"])
            write_json(directory / "selected-result-g0002.json", final)
            delta = directory / "public-events-g0002.jsonl"
            delta.write_bytes(addition)
            parent_segment = {"generation": 2, "previousResultSha256": digest(parent), "atUtcMs": at}
            write_json(collection / "comparison-resume-g0002.json", parent_segment)
            self.assertEqual(read_comparison_result(collection)[1], 3)
            write_json(collection / "comparison-result-g0002.json", {
                **parent, "result": {"state": "completed", "resolved": True, "segment": parent_segment,
                                     "trials": [a, dict(b, resultSha256=digest(final))]},
            })
            verified, code = read_comparison_result(collection)
            self.assertEqual(code, 0)
            self.assertEqual(verified["public"][1]["report"]["result"]["normalBoundary"][1]["nativeNumber"], 3)
            self.assertEqual(len(verified["public"][1]["events"]), 3)
            self.assertEqual(verified["manifest"]["result"]["trials"][0], a)
            delta.write_bytes(addition + b"\n")
            with self.assertRaises(HarnessError):
                read_comparison_result(collection)
            delta.write_bytes(addition)
            write_json(directory / "resume-g0004.json", result["segment"])
            with self.assertRaises(HarnessError):
                read_comparison_result(collection)


if __name__ == "__main__":
    unittest.main()
