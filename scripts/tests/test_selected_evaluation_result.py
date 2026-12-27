from pathlib import Path
from copy import deepcopy
import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
import uuid

from scripts.evaluation import retry_contract
from scripts.experiment_harness.core import HarnessError, canonical


class SelectedResultTests(unittest.TestCase):
    def test_reader_rejects_tampering_and_fixed_reader_refuses_selected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / str(uuid.uuid4())
            root.mkdir()
            digest = lambda value: hashlib.sha256(canonical(value)).hexdigest()
            plan = {
                "definitions": {kind: {"id": str(uuid.uuid4()), "revision": 0,
                                       "name": kind, "markdown": kind}
                                for kind in ("world", "place", "resident")},
                "model": {"id": str(uuid.uuid4()), "revision": 1, "name": "fixture",
                          "connectionId": str(uuid.uuid4()), "connectionRevision": 1,
                          "contractRevision": 1, "destination": "http://127.0.0.1:9000/v1",
                          "contextLimit": 32768, "maxOutput": 512, "adapter": "OpenAIResponses",
                          "generationTimeoutSeconds": 500},
                "maxTurns": 1, "requestLimit": 12, "tokenLimit": 393216,
                "costCeiling": {"currency": None, "amountMicros": 0},
            }
            header = {"kind": "selectedFreshEvaluation", "formatVersion": 1,
                      "trialId": root.name, "producer": {"name": "mederium-native", "version": "0.1.0"},
                      "plan": plan, "planSha256": digest(plan)}
            payload = {"turns": [{"number": 1, "outcome": "silent", "speech": None, "activity": None}],
                       "completion": {"state": "completed", "normal": 1, "missing": 0},
                       "usage": {"requests": 3, "knownTokens": 120, "unknown": 0}}
            (root / "selected-started.json").write_bytes(canonical(header))
            (root / "selected-result.json").write_bytes(canonical(
                header | {"result": payload, "resultSha256": digest(payload)}))
            def read(module):
                return subprocess.run([sys.executable, "-B", "-m", module, str(root)],
                                      capture_output=True, check=False, timeout=10)
            result = read("scripts.evaluation.selected_result")
            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            self.assertEqual(json.loads(result.stdout)["result"], payload)
            self.assertEqual(read("scripts.evaluation.local_result").returncode, 3)
            plan.update(turnIntervalSeconds=180, deadlineSeconds=6300)
            header.update(formatVersion=2, planSha256=digest(plan))

            def publish():
                (root / "selected-started.json").write_bytes(canonical(header))
                (root / "selected-result.json").write_bytes(canonical(
                    header | {"result": payload, "resultSha256": digest(payload)}))

            publish()
            self.assertEqual(read("scripts.evaluation.selected_result").returncode, 0)
            plan["deadlineSeconds"] = 900
            header["planSha256"] = digest(plan)
            publish()
            self.assertEqual(read("scripts.evaluation.selected_result").returncode, 3)
            plan["deadlineSeconds"] = 6300
            header["planSha256"] = digest(plan)
            publish()
            payload["turns"][0]["speech"] = "uncommitted body"
            (root / "selected-result.json").write_bytes(canonical(
                header | {"result": payload, "resultSha256": digest(payload)}))
            self.assertEqual(read("scripts.evaluation.selected_result").returncode, 3)

    def test_corrupt_resumed_result_returns_a_structured_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / str(uuid.uuid4())
            root.mkdir()
            limits = retry_contract.policy(1)
            seconds = retry_contract.deadline_seconds(limits, 1, 1, 180)
            plan = {
                "definitions": {kind: {"id": str(uuid.uuid4()), "revision": 1,
                                       "name": kind, "markdown": kind}
                                for kind in ("world", "place", "resident")},
                "model": {"id": str(uuid.uuid4()), "revision": 1, "name": "fixture",
                          "connectionId": str(uuid.uuid4()), "connectionRevision": 1,
                          "contractRevision": 1, "destination": "http://127.0.0.1:9000/v1",
                          "contextLimit": 4096, "maxOutput": 512, "adapter": "OpenAIResponses",
                          "generationTimeoutSeconds": 180},
                "maxTurns": 1, "requestLimit": limits["requestLimit"],
                "tokenLimit": limits["requestLimit"] * 4096, "retryPolicy": limits,
                "turnIntervalSeconds": 1, "deadlineSeconds": seconds,
                "costCeiling": {"currency": None, "amountMicros": 0},
            }
            start = 1_800_000_000_000
            header = {"kind": "selectedFreshEvaluation", "formatVersion": 4,
                      "trialId": root.name, "producer": {"name": "mederium-native", "version": "0.1.0"},
                      "plan": plan, "planSha256": hashlib.sha256(canonical(plan)).hexdigest(),
                      "window": {"startedAtUtcMs": start, "deadlineAtUtcMs": start + seconds * 1000}}
            (root / "selected-started.json").write_bytes(canonical(header))
            out_of_range = root / "resume-g0065.json"
            out_of_range.write_bytes(b"{}")
            rejected = subprocess.run([sys.executable, "-B", "-m", "scripts.evaluation.selected_result", str(root)],
                                      capture_output=True, check=False, timeout=10)
            self.assertEqual(rejected.returncode, 3, rejected.stderr)
            self.assertEqual(json.loads(rejected.stdout), {"error": "SelectedEvaluationResultInvalid"})
            self.assertEqual(out_of_range.read_bytes(), b"{}")
            out_of_range.unlink()
            (root / "resume-g0002.json").write_bytes(canonical({
                "number": 2, "generation": 2, "previousResultSha256": None,
                "atUtcMs": start + 1000, "normalBefore": 0, "action": "resume",
            }))
            def read():
                return subprocess.run([sys.executable, "-B", "-m", "scripts.evaluation.selected_result", str(root)],
                                      capture_output=True, check=False, timeout=10)
            pending = read()
            self.assertEqual(pending.returncode, 3)
            self.assertEqual(json.loads(pending.stdout)["reason"], "ResumeResultNotPublished")
            intent = root / "resume-g0002.json"
            original = intent.read_bytes()
            ambiguous = original.replace(b'"generation":2', b'"generation":2,"generation":2')
            self.assertNotEqual(ambiguous, original)
            intent.write_bytes(ambiguous)
            rejected = read()
            self.assertEqual(rejected.returncode, 3, rejected.stderr)
            self.assertEqual(json.loads(rejected.stdout), {"error": "SelectedEvaluationResultInvalid"})
            intent.write_bytes(original)
            for bad in ({}, {"result": None}, {"result": {"segment": []}}, []):
                with self.subTest(bad=bad):
                    (root / "selected-result-g0002.json").write_bytes(canonical(bad))
                    result = read()
                    self.assertEqual(result.returncode, 3, result.stderr)
                    self.assertEqual(json.loads(result.stdout), {"error": "SelectedEvaluationResultInvalid"})

    def test_v4_single_result_physical_limit_and_evidence_limit(self):
        from scripts.evaluation.selected_result import read_selected_result
        from scripts.experiment_harness.core import digest
        from scripts.tests.test_comparison_evaluation_result import SIZES

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / str(uuid.uuid4())
            root.mkdir()
            limits = retry_contract.policy(1)
            seconds = retry_contract.deadline_seconds(limits, 1, 1, 180)
            definitions = {
                kind: {"id": str(uuid.uuid4()), "revision": 1, "name": kind, "markdown": "界" * 48000}
                for kind in ("world", "place", "resident")
            }
            plan = {
                "definitions": definitions,
                "model": {"id": str(uuid.uuid4()), "revision": 1, "name": "fixture",
                          "connectionId": str(uuid.uuid4()), "connectionRevision": 1,
                          "contractRevision": 1, "destination": "http://127.0.0.1:9000/v1",
                          "contextLimit": 4096, "maxOutput": 512, "adapter": "OpenAIResponses",
                          "generationTimeoutSeconds": 180},
                "retryPolicy": limits, "maxTurns": 1, "requestLimit": limits["requestLimit"],
                "tokenLimit": limits["requestLimit"] * 4096, "turnIntervalSeconds": 1,
                "deadlineSeconds": seconds, "costCeiling": {"currency": None, "amountMicros": 0},
            }
            start = 1_800_000_000_000
            header = {"kind": "selectedFreshEvaluation", "formatVersion": 4,
                      "trialId": root.name, "producer": {"name": "mederium-native", "version": "0.1.0"},
                      "plan": plan, "planSha256": digest(plan),
                      "window": {"startedAtUtcMs": start, "deadlineAtUtcMs": start + seconds * 1000}}
            result = {
                "turns": [], "normalBoundary": [],
                "completion": {"state": "stopped", "normal": 0, "missing": 1},
                "usage": {"requests": 0, "unknown": 0, "knownTokens": 0,
                          "unconfirmedReportedUsage": 0, "settled": True},
                "stopReason": "stopped",
                "segment": {"number": 1, "generation": 1, "previousResultSha256": None},
                "retryEvidence": {"admittedByPurpose": {
                    purpose: {"requests": 0, "primary": 0} for purpose in retry_contract.PURPOSES
                }, "chains": []},
            }
            (root / "selected-started.json").write_bytes(canonical(header) + b"\n")
            path = root / "selected-result.json"
            raw = canonical(header | {"result": result, "resultSha256": digest(result)})
            for size in SIZES["singleResult"]:
                with self.subTest(result_bytes=size):
                    path.write_bytes(raw + b" " * (size - len(raw) - 1) + b"\n")
                    if size > SIZES["singleResult"][1]:
                        with self.assertRaises(HarnessError):
                            read_selected_result(root)
                    else:
                        report, status = read_selected_result(root)
                        self.assertEqual(status, 0)
                        self.assertEqual(report["plan"]["definitions"], definitions)
            result["stopReason"] = "x" * (2 * 1024 * 1024)
            path.write_bytes(canonical(header | {"result": result, "resultSha256": digest(result)}) + b"\n")
            with self.assertRaises(HarnessError):
                read_selected_result(root)

    def test_v4_checks_usage_material_bounds_and_normal_ordinals(self):
        limits = retry_contract.policy(100, comparison=True)
        self.assertEqual(limits["primaryLimit"], 534)
        self.assertEqual(limits["requestLimit"], 2136)
        self.assertEqual(retry_contract.deadline_seconds(limits, 100, 60, 120), 315840)
        single = retry_contract.policy(1)
        turn_id = str(uuid.uuid4())
        first = {"requestId": 3, "ordinal": 0, "admitted": True, "primary": True,
                 "claimed": True, "resolved": True, "waitSeconds": 0, "elapsedMs": 0,
                 "terminal": "format", "usage": "reported", "tokens": 10}
        second = dict(first, requestId=4, ordinal=1, primary=False, waitSeconds=10,
                      elapsedMs=10000, terminal="valid", tokens=20)
        admitted = {purpose: {"requests": 0, "primary": 0}
                    for purpose in retry_contract.PURPOSES}
        admitted["Decision"] = {"requests": 2, "primary": 1}
        for purpose in ("Stamina", "MemoryTraits"):
            admitted[purpose] = {"requests": 1, "primary": 1}
        prep = [
            {"rootId": number, "purpose": purpose, "normalTurn": None, "attempts": [
                dict(first, requestId=number, terminal="valid")]}
            for number, purpose in enumerate(("Stamina", "MemoryTraits"), 1)
        ]
        result = {
            "turns": [{"number": 1, "outcome": "silent", "speech": None, "activity": None}],
            "normalBoundary": [{"number": 1, "nativeNumber": 2, "turnId": turn_id}],
            "completion": {"state": "completed", "normal": 1, "missing": 0},
            "usage": {"requests": 4, "unknown": 0, "knownTokens": 50,
                      "unconfirmedReportedUsage": 0, "settled": True},
            "stopReason": "completed",
            "segment": {"number": 1, "generation": 1, "previousResultSha256": None},
            "retryEvidence": {"admittedByPurpose": admitted, "chains": prep + [
                {"rootId": 3, "purpose": "Decision", "normalTurn": 1, "attempts": [first, second]}]},
        }
        retry_contract.verify_evidence(result, single)
        for change in ({"normalTurn": None}, {"normalTurn": 2}):
            with self.subTest(change=change), self.assertRaises(HarnessError):
                tampered = deepcopy(result)
                tampered["retryEvidence"]["chains"][-1].update(change)
                retry_contract.verify_evidence(tampered, single)
        for bad in [
            {"elapsedMs": 9999}, {"requestId": 3}, {"knownTokens": 100},
            {"waitSeconds": 0}, {"payload": "PRIVATE_SENTINEL"}, {"primary": True},
        ]:
            with self.subTest(bad=bad), self.assertRaises(HarnessError):
                tampered = deepcopy(result)
                tampered["retryEvidence"]["chains"][-1]["attempts"][1].update(bad)
                retry_contract.verify_evidence(tampered, single)
        with self.assertRaises(HarnessError):
            tampered = deepcopy(result)
            tampered["normalBoundary"][0]["nativeNumber"] = 0
            retry_contract.verify_evidence(tampered, single)
        with self.assertRaises(HarnessError):
            tampered = deepcopy(result)
            tampered["retryEvidence"]["chains"][-1]["attempts"][0].update(
                terminal="unconfirmed", usage="unknown", tokens=None, resolved=False)
            retry_contract.verify_evidence(tampered, single)

    def test_v4_capacity_correction_is_summary_only_and_once_per_chain(self):
        limits = retry_contract.policy(1)
        attempts = [
            {"requestId": 3 + i, "ordinal": i, "admitted": True, "primary": i == 0,
             "claimed": True, "resolved": True, "waitSeconds": wait, "elapsedMs": wait * 1000,
             "terminal": terminal, "usage": "reported", "tokens": 10}
            for i, (wait, terminal) in enumerate(
                zip(retry_contract.WAITS, ("format", "capacityExceeded", "format", "valid")))
        ]
        admitted = {purpose: {"requests": 0, "primary": 0}
                    for purpose in retry_contract.PURPOSES}
        admitted["Summary"] = {"requests": 4, "primary": 1}
        result = {
            "turns": [], "normalBoundary": [],
            "completion": {"state": "anomaly", "normal": 0, "missing": 1},
            "usage": {"requests": 4, "unknown": 0, "knownTokens": 40,
                      "unconfirmedReportedUsage": 0, "settled": True},
            "stopReason": "generationFailed",
            "segment": {"number": 1, "generation": 1, "previousResultSha256": None},
            "retryEvidence": {"admittedByPurpose": admitted, "chains": [
                {"rootId": 3, "purpose": "Summary", "normalTurn": None, "attempts": attempts}]},
        }
        retry_contract.verify_evidence(result, limits)
        exhausted = deepcopy(result)
        exhausted["retryEvidence"]["chains"][-1]["attempts"][-1]["terminal"] = "capacityExceeded"
        exhausted["stopReason"] = "retryExhausted"
        retry_contract.verify_evidence(exhausted, limits)

        for change in (
            {"terminal": "capacityExceeded"}, {"elapsedMs": 29999},
        ):
            with self.subTest(change=change), self.assertRaises(HarnessError):
                invalid = deepcopy(result)
                invalid["retryEvidence"]["chains"][-1]["attempts"][2].update(change)
                retry_contract.verify_evidence(invalid, limits)

        unresolved = deepcopy(result)
        unresolved["retryEvidence"]["chains"][-1]["attempts"][1].update(
            resolved=False, usage="unknown", tokens=None)
        unresolved["usage"].update(unknown=1, knownTokens=30,
                                   unconfirmedReportedUsage=1, settled=False)
        with self.assertRaises(HarnessError):
            retry_contract.verify_evidence(unresolved, limits)

        wrong_purpose = deepcopy(result)
        evidence = wrong_purpose["retryEvidence"]
        evidence["chains"][-1]["purpose"] = "Decision"
        evidence["admittedByPurpose"]["Decision"], evidence["admittedByPurpose"]["Summary"] = (
            evidence["admittedByPurpose"]["Summary"], evidence["admittedByPurpose"]["Decision"])
        with self.assertRaises(HarnessError):
            retry_contract.verify_evidence(wrong_purpose, limits)

    def test_v4_distinguishes_retryable_unsent_exhaustion_from_other_stops(self):
        limits = retry_contract.policy(1)
        attempts = [
            {"requestId": i + 1, "ordinal": i, "admitted": True, "primary": i == 0,
             "claimed": True, "resolved": True, "waitSeconds": wait, "elapsedMs": 1000 * wait,
             "terminal": "retryableUnsent", "usage": "unsent", "tokens": None}
            for i, wait in enumerate(retry_contract.WAITS)
        ]
        counts = {purpose: {"requests": 0, "primary": 0} for purpose in retry_contract.PURPOSES}
        counts["Stamina"] = {"requests": len(attempts), "primary": 1}
        result = {
            "turns": [], "normalBoundary": [],
            "completion": {"state": "interrupted", "normal": 0, "missing": 1},
            "usage": {"requests": len(attempts), "unknown": 0, "knownTokens": 0,
                      "unconfirmedReportedUsage": 0, "settled": True},
            "stopReason": "retryExhausted",
            "segment": {"number": 1, "generation": 1, "previousResultSha256": None},
            "retryEvidence": {"admittedByPurpose": counts, "chains": [
                {"rootId": 1, "purpose": "Stamina", "normalTurn": None, "attempts": attempts}]},
        }
        retry_contract.verify_evidence(result, limits)
        for index in (1, 3):
            with self.subTest(index=index), self.assertRaises(HarnessError):
                tampered = deepcopy(result)
                tampered["retryEvidence"]["chains"][0]["attempts"][index]["terminal"] = "unsent"
                retry_contract.verify_evidence(tampered, limits)
        for state, reason in (("stopped", "stopped"), ("budget", "limitOrDeadline")):
            result["completion"]["state"] = state
            result["stopReason"] = reason
            retry_contract.verify_evidence(result, limits)

    def test_v4_counts_tokens_only_with_a_confirmed_response(self):
        limits = retry_contract.policy(1)
        attempt = {"requestId": 1, "ordinal": 0, "admitted": True, "primary": True,
                   "claimed": True, "resolved": False, "waitSeconds": 0, "elapsedMs": 0,
                   "terminal": "unconfirmed", "usage": "unknown", "tokens": None}
        counts = {purpose: {"requests": 0, "primary": 0} for purpose in retry_contract.PURPOSES}
        counts["Stamina"] = {"requests": 1, "primary": 1}
        result = {
            "turns": [], "normalBoundary": [],
            "completion": {"state": "interrupted", "normal": 0, "missing": 1},
            "usage": {"requests": 1, "unknown": 1, "knownTokens": 0,
                      "unconfirmedReportedUsage": 0, "settled": False},
            "stopReason": "unconfirmedExecution",
            "segment": {"number": 1, "generation": 1, "previousResultSha256": None},
            "retryEvidence": {"admittedByPurpose": counts, "chains": [
                {"rootId": 1, "purpose": "Stamina", "normalTurn": None, "attempts": [attempt]}]},
        }
        retry_contract.verify_evidence(result, limits)
        attempt.update(usage="reported", tokens=40)
        result["usage"]["knownTokens"] = 40
        with self.assertRaises(HarnessError):
            retry_contract.verify_evidence(result, limits)
        # A complete response with settlement pending still carries its report.
        attempt["terminal"] = "valid"
        retry_contract.verify_evidence(result, limits)
        result["completion"]["state"] = "stopped"
        result["stopReason"] = "stopped"
        retry_contract.verify_evidence(result, limits)

    def test_v4_rejects_complete_turns_without_generation_evidence(self):
        limits = retry_contract.policy(1)
        result = {
            "turns": [{"number": 1, "outcome": "silent", "speech": None, "activity": None}],
            "normalBoundary": [{"number": 1, "nativeNumber": 1, "turnId": str(uuid.uuid4())}],
            "completion": {"state": "completed", "normal": 1, "missing": 0},
            "usage": {"requests": 0, "unknown": 0, "knownTokens": 0,
                      "unconfirmedReportedUsage": 0, "settled": True},
            "stopReason": "completed",
            "segment": {"number": 1, "generation": 1, "previousResultSha256": None},
            "retryEvidence": {"admittedByPurpose": {
                purpose: {"requests": 0, "primary": 0} for purpose in retry_contract.PURPOSES
            }, "chains": []},
        }
        with self.assertRaises(HarnessError):
            retry_contract.verify_evidence(result, limits)
