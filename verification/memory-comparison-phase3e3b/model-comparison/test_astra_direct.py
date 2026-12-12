import json
import tempfile
import unittest
from pathlib import Path

from astra_direct import ASTRA, BUDGET, Cohort, HOST, ENDPOINTS, MAX_COST, Stop, candidate, usage_of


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
