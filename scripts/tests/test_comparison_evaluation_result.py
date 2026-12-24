"""Synthetic v3 files with internally consistent checksums."""

import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from uuid import uuid4

from scripts.experiment_harness.core import canonical, digest


KINDS = ["UtterancePublished", "ActivityChanged", "AgentJoined", "AgentLeft", "SilenceRecorded"]


def write_json(path, data):
    path.write_bytes(canonical(data) + b"\n")


def fixture(root, fault):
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
        payload = {**trial, "result": result}
        write_json(directory / "selected-started.json", trial)
        write_json(directory / "selected-result.json", payload)
        started.append({**slot, "state": "unstarted", "normalTurns": 0, "maxTurns": 2, "resultSha256": None})
        completed.append({**slot, "state": "completed", "normalTurns": 2, "maxTurns": 2,
                          "resultSha256": digest(payload)})
    manifest = {"kind": "selectedFreshComparison", "formatVersion": 1, "comparisonId": comparison_id,
                "producer": producer, "plan": plan, "planSha256": digest(plan), "trials": started}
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


if __name__ == "__main__":
    unittest.main()
