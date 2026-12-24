"""Fixed, isolated v3 evidence for the offline CLI."""

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from uuid import UUID, uuid5

from scripts.evaluation.comparison_result import KINDS
from scripts.experiment_harness.core import canonical, digest

NS = UUID("c8db4906-5df2-45de-8597-9311be7a6a51")
SILENCE = {"id": "silence", "version": 1}
AXES = ["world-fit", "place-fit", "world-use", "place-use", "overadaptation"]
KINDS_BY_ROW = {"s": "UtterancePublished", "a": "ActivityChanged", "j": "AgentJoined", "-": "SilenceRecorded"}
SETTINGS = (
    ("ここの各家では白い札で読書会の開始を知らせる。\n町の時計は止まっており、鐘は鳴らない。",
     "閲覧室には返却棚と卓がある。返却は棚へ置けば完了。\n奥の書庫には入れない。"),
    ("夕刻の合図は空色の石だけと皆が知っている。\n石は水に浮かない。",
     "展示室に札付きの三つの引き出しがある。全部を確認すれば引き出し調べは終わる。椅子でも休める。\n中庭へ出られない。"),
)
RESIDENTS = {"suzu": ("鈴", "鈴は観察を楽しむ。"), "akari": ("灯", "灯は細部を確かめる。"),
             "nagi": ("凪", "凪は話を広げる。")}


def write_json(path, value):
    path.write_bytes(canonical(value) + b"\n")


def fixture(root, streams=None, *, variant="normal", repetitions=1, rules=None):
    def ident(name):
        return str(uuid5(NS, f"{variant}/{repetitions}/{name}"))

    source = root / "source"
    collection = source / ident("collection")
    collection.mkdir(parents=True)
    if streams is None:
        streams = {"A": [[("s", "nagi", "合成発話")]], "B": [[("-", None, "沈黙")]]}
    target = len(streams["A"])
    model = ident("model")
    definition = {
        "formatVersion": 1, "profileId": model, "maxTurns": target, "repetitions": repetitions,
        "turnIntervalSeconds": 1, "differences": ["world", "place"],
        "conditions": [{"world": {"name": f"World {c}", "markdown": world},
                        "place": {"name": f"Place {c}", "markdown": place}}
                       for c, (world, place) in zip("AB", SETTINGS)],
        "residents": [{"residentKey": key, "soul": {"name": name, "markdown": soul}}
                      for key, (name, soul) in RESIDENTS.items()],
    }
    requests = 6 + 7 * target + 128
    bounds = {"requests": requests, "tokens": 4096 * requests,
              "deadlineSeconds": target + 180 * requests + 120}
    order = [{"condition": condition, "repetition": n}
             for n in range(1, repetitions + 1) for condition in ("A", "B")]
    plan = {
        "definition": definition, "definitionId": digest(definition),
        "model": {"id": model, "revision": 1, "name": "synthetic", "connectionId": ident("connection"),
                  "connectionRevision": 1, "contractRevision": 1, "destination": "http://127.0.0.1:12345/v1",
                  "contextLimit": 4096, "maxOutput": 512, "adapter": "OpenAIChatCompletions",
                  "generationTimeoutSeconds": 180},
        "reasoning": dict.fromkeys(["decision", "utterance", "summary"], "default"),
        "promptVersions": dict.fromkeys(["decision", "utterance", "decisionCorrection", "memoryTraits",
                                         "memoryAssessment", "summary"], "fixture-v1"),
        "measurementMethod": "LocalApproximation", "order": order, "costCeiling": 0,
        "perTrial": {"preparationRequests": 6, "turnRequests": target * 7,
                     "memoryRequests": 128, **bounds},
        "total": {"trials": len(order), **{key: len(order) * n for key, n in bounds.items()}},
        "publicScope": sorted(KINDS),
    }
    started, terminal, grants, references = [], [], [], {}
    partial = variant in ("stop", "unknown", "storage")
    for slot in order:
        condition, repetition = slot["condition"], slot["repetition"]
        key = f"{condition}{repetition}"
        trial_id = ident(key)
        header = {"kind": "selectedFreshEvaluation", "formatVersion": 3, **slot,
                  "trialId": trial_id, "comparisonId": collection.name, "planSha256": digest(plan),
                  "worldId": ident(f"{key}/world"), "placeId": ident(f"{key}/place"),
                  "residentKeys": {ident(f"{key}/{r}"): r for r in RESIDENTS}}
        initial = {**slot, "trialId": trial_id, "state": "unstarted", "normalTurns": 0,
                   "maxTurns": target, "resultSha256": None}
        started.append(initial)
        grants.append({"trialId": trial_id, "first": 1, "last": target})
        if partial and key != "A1":
            terminal.append(initial)
            continue
        if variant == "storage":
            terminal.append({**initial, "state": "storageFailed", "normalTurns": 5})
            continue
        directory = source / trial_id
        directory.mkdir()
        turns, events = [], []
        for number, row in enumerate(streams[condition][:5] if partial else streams[condition], 1):
            turn_id = ident(f"{key}/turn/{number}")
            turns.append({"turnId": turn_id, "number": number, "outcome":
                          "spoken" if any(kind == "s" for kind, _, _ in row) else "silent"})
            for index, (kind, subject, body) in enumerate(row, 1):
                event_id = ident(f"{key}/{number}/{index}")
                references[key, number, index] = event_id
                events.append({"eventId": event_id, "turnId": turn_id,
                               "sequence": len(events) + 1 + len(events) // 127,
                               "kind": KINDS_BY_ROW[kind], "subjectResidentKey": subject, "text": body})
        if variant == "missing":
            events.pop()
        elif variant == "duplicate":
            events[-1]["eventId"] = events[0]["eventId"]
        elif variant == "sequence":
            events[-1]["sequence"] = events[-2]["sequence"] - 1
        state = {"stop": "stopped", "unknown": "anomaly"}.get(variant, "completed")
        raw = b"".join(canonical(event) + b"\n" for event in events)
        (directory / "public-events.jsonl").write_bytes(raw)
        payload = {**header, "result": {
            "turns": turns, "completion": {"state": state, "normal": len(turns),
                                          "missing": target - len(turns), "databaseReleased": True},
            "events": {"count": len(events), "bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest(),
                       "sequenceBoundary": max((e["sequence"] for e in events), default=0),
                       "firstSequence": events[0]["sequence"] if events else None,
                       "lastSequence": events[-1]["sequence"] if events else None},
            "usage": {"requests": 12, "knownTokens": 120, "unknown": int(variant == "unknown"),
                      "unconfirmedReportedUsage": 0, "settled": variant != "unknown"},
        }}
        write_json(directory / "selected-started.json", header)
        write_json(directory / "selected-result.json", payload)
        terminal.append({**initial, "state": state, "normalTurns": len(turns),
                         "resultSha256": digest(payload)})
    manifest = {"kind": "selectedFreshComparison", "formatVersion": 1, "comparisonId": collection.name,
                "producer": {"name": "mederium-native", "version": "0.1.0", "os": "windows",
                             "architecture": "x86_64", "appShell": True, "schema": 52,
                             "sourceSha": "a" * 40},
                "plan": plan, "planSha256": digest(plan), "trials": started}
    write_json(collection / "comparison-started.json", manifest)
    if variant != "pending":
        write_json(collection / "comparison-result.json", {**manifest, "result": {
            "state": {"stop": "stopped", "unknown": "anomaly", "storage": "storageFailed"}.get(variant, "completed"),
            "resolved": variant not in ("unknown", "storage"), "trials": terminal,
        }})
    request = {"formatVersion": 1, "comparisonId": collection.name, "planSha256": digest(plan),
               "material": "synthetic", "approvalRef": "issue-222-synthetic", "publicScope": sorted(KINDS),
               "trials": grants, "rules": rules if rules is not None else [SILENCE]}
    write_json(root / "request.json", request)
    return collection, request, definition, references


def run_cli(path, root, out=None, *args):
    out = root / "report" if out is None else out
    return subprocess.run([sys.executable, "-B", "-m", "scripts.evaluation.experience",
                           str(path), "--request", str(root / "request.json"), "--output", str(out),
                           *map(str, args)], capture_output=True, check=False)


def snapshot(path):
    return {str(file.relative_to(path)): hashlib.sha256(file.read_bytes()).hexdigest()
            for file in path.rglob("*") if file.is_file()}


@unittest.skipUnless(sys.platform == "win32", "Windows file pin contract")
class IntakeTests(unittest.TestCase):
    def test_cli_is_deterministic_and_keeps_all_input_bytes(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            comparison, _, _, refs = fixture(root)
            original = snapshot(comparison.parent)
            for name in ("report", "replay"):
                result = run_cli(comparison, root, root / name)
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(snapshot(root / "report"), snapshot(root / "replay"))
            self.assertEqual(snapshot(comparison.parent), original)
            report = json.loads((root / "report" / "report.json").read_bytes())
            self.assertTrue(report["comparisonEligible"])
            self.assertEqual([trial["coverage"]["observed"] for trial in report["trials"]], [1, 1])
            self.assertEqual(report["trials"][1]["events"][0]["eventId"], refs["B1", 1, 1])
            self.assertNotIn("127.0.0.1", (root / "report" / "report.json").read_text(encoding="utf-8"))

    def test_unconfirmed_status_does_not_score_anything(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            comparison, _, _, _ = fixture(root, variant="pending")
            result = run_cli(comparison, root)
            self.assertEqual(result.returncode, 0, result.stderr)
            report = json.loads((root / "report" / "report.json").read_bytes())
            self.assertEqual(report["state"], "unconfirmed")
            self.assertFalse(report["comparisonEligible"])
            self.assertNotIn("trials", report)

    def test_wrong_scope_and_unsafe_destinations_do_not_publish(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            comparison, request, _, _ = fixture(root)
            original = snapshot(comparison.parent)
            for out in (comparison / "evaluation", comparison.parent / "evaluation", root / "request.json"):
                result = run_cli(comparison, root, out)
                self.assertEqual(result.returncode, 3, result.stderr)
            request["planSha256"] = "1" * 64
            write_json(root / "request.json", request)
            result = run_cli(comparison, root)
            self.assertEqual(result.returncode, 3, result.stderr)
            self.assertFalse((root / "report").exists())
            self.assertEqual(snapshot(comparison.parent), original)
