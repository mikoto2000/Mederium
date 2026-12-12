import json
import tempfile
import unittest
from pathlib import Path

from astra_direct import (ASTRA, BUDGET, Cohort, HOST, ENDPOINTS, MAX_COST, Stop,
                          candidate, now, usage_of, write_new)
from preflight import compact, digest


def reply(text="あいうえお"):
    return {"status":"completed", "model": ASTRA, "service_tier":"default",
            "output":[{"type":"reasoning"}, {"type":"message", "role":"assistant", "status":"completed",
                                         "content":[{"type":"output_text", "text":text}]}],
            "usage":{"input_tokens":100, "output_tokens":20, "total_tokens":120}}


class AstraDirectTest(unittest.TestCase):
    def test_product_result_contract(self):
        self.assertEqual(candidate(reply()), ("accepted", "あいうえお"))
        self.assertEqual(candidate(reply("  "))[0], "empty")
        self.assertEqual(candidate(reply() | {"status":"incomplete"})[0], "truncated")
        self.assertEqual(candidate(reply() | {"output":[{"type":"function_call"}]})[0], "tool_requested")
        self.assertEqual(candidate(reply() | {"output":[{"type":"reasoning"}]})[0], "missing")
        self.assertEqual(usage_of(reply(), 100)["reasoning"], None)
        self.assertIsNone(usage_of(reply(), 101))

    def test_journal_before_generation_and_unknown_cost_held(self):
        with tempfile.TemporaryDirectory() as path:
            output = Path(path)
            calls = []
            def send(kind, body, _):
                calls.append(kind)
                if kind == "count":
                    return {"object":"response.input_tokens", "input_tokens":100}
                self.assertTrue((output / "P1-1-intent.json").is_file())
                return reply() | {"usage":None}
            cohort = Cohort(output, send)
            with self.assertRaisesRegex(Stop, "usage_or_tier_unconfirmed"):
                cohort.attempt("P1-1", "P1", {"input":[], "truncation":"disabled"})
            self.assertEqual(calls, ["count", "generate"])
            self.assertEqual(cohort.held, MAX_COST)
            self.assertIsNone(json.loads((output/"P1-1-result.json").read_bytes())["usage"])

    def test_budget_blocks_generation(self):
        with tempfile.TemporaryDirectory() as path:
            def send(kind, _body, _remaining):
                self.assertEqual(kind, "count")
                return {"object":"response.input_tokens", "input_tokens":100}
            cohort = Cohort(Path(path), send)
            cohort.held = BUDGET - MAX_COST + 1
            with self.assertRaisesRegex(Stop, "budget"):
                cohort.attempt("P1-1", "P1", {"input":[]})
            self.assertEqual(cohort.generation_count, 0)

    def test_successful_candidate_uses_count_and_preserves_body(self):
        with tempfile.TemporaryDirectory() as path:
            calls = []
            def send(kind, body, _):
                calls.append(kind)
                return reply() if kind == "generate" else {
                    "object":"response.input_tokens", "input_tokens":100}
            cohort = Cohort(Path(path), send)
            cohort.attempt("P1-1", "P1", {"input":[{"role":"system","content":"fixed"}],
                                          "truncation":"disabled"})
            result = json.loads((Path(path)/"P1-1-result.json").read_bytes())
            self.assertEqual((result["capacityUnits"], result["candidateMeterTokens"]), (4, 100))
            self.assertEqual(calls, ["count", "generate", "count"])
            self.assertEqual(cohort.held, 0)
            self.assertEqual(HOST, "api.openai.com")
            self.assertEqual(ENDPOINTS["generate"], "/v1/responses")

    def test_quota_continuation_preserves_holds_and_never_sends_old_slots(self):
        with tempfile.TemporaryDirectory() as path:
            output = Path(path)
            wires = {case: {"fixture": case} for case in ("P1", "P2", "P3")}
            stamp = now()
            write_new(output / "model.json", {"id": ASTRA, "observedAtUtc": stamp})
            write_new(output / "resume-intent.json", {"firstNewSlot": "P2-1"})
            write_new(output / "cohort-resume.json", {"status": "http_429", "generations": 2,
                      "counts": 2, "heldMicroUsd": 2 * MAX_COST, "knownCostUpperMicroUsd": 0})
            write_new(output / "P2-1-generate-error.json",
                      {"http_status": 429, "error_type": "insufficient_quota"})
            for case in ("P1", "P2"):
                slot = f"{case}-1"
                write_new(output / f"{slot}-intent.json", {"slot": slot, "fixture": case,
                          "heldMicroUsd": MAX_COST, "wireSha256": digest(compact(wires[case]))})
            cohort = Cohort(output)
            calls = []

            def attempt(slot, case, wire):
                calls.append((slot, case))
                self.assertEqual(cohort.held, 2 * MAX_COST)
                self.assertEqual(cohort.generation_count, 2)

            cohort.attempt = attempt
            self.assertTrue(cohort.run(wires, quota_resume=True))
            self.assertEqual(calls, [("P3-1", "P3")] + [
                (f"{case}-{number}", case) for number in (2, 3)
                for case in ("P1", "P2", "P3")])
            with self.assertRaisesRegex(Stop, "resume_evidence_mismatch"):
                Cohort(output).resume_quota_stop(wires)
