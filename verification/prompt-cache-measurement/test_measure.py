"""Test the actual offline Python -> Rust entry point with synthetic frames."""
import json
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
BINARY = Path(sys.argv.pop(1)).resolve()
MARKER = "PRIVATE_SYNTHETIC_ECHO_SENTINEL"
CURRENT = {"text": MARKER, "kind": "NORMAL"}
DECISION = {
    "wantsToSpeak": True, "speakingDesire": 30, "reason": MARKER,
    "currentActivity": MARKER, "activityKind": "NORMAL",
}


def encoded(obj):
    return json.dumps(obj, ensure_ascii=False).encode()


def assistant(text):
    return {"type": "message", "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": text}]}


def envelope(text=None, **overrides):
    return {"status": "completed", "output": [assistant(text or encoded(DECISION).decode())],
            **overrides}


def usage(cache):
    report = {"input_tokens": 10, "output_tokens": 3, "total_tokens": 13}
    if cache is not None:
        report["input_tokens_details"] = {"cached_tokens": cache}
    return report


class Measurement(unittest.TestCase):
    def measure(self, response, status=200, metadata=None, exit_code=0):
        meta = {"http_status": status, "max_output_tokens": 3, "current_activity": CURRENT}
        if metadata:
            meta.update(metadata)
        frame = encoded(meta) + b"\n" + (response if isinstance(response, bytes) else encoded(response))
        run = subprocess.run([sys.executable, str(HERE / "measure.py"), str(BINARY)],
                             input=frame, capture_output=True, timeout=10)
        self.assertFalse(MARKER.encode() in run.stdout + run.stderr, "private fixture marker leaked")
        self.assertFalse(run.stderr, "validator emitted standard error")
        self.assertEqual(run.returncode, exit_code)
        return json.loads(run.stdout)

    def test_decision_uses_product_rules(self):
        cases = [
            (DECISION, "accepted", None),
            ({**DECISION, "currentActivity": None, "activityKind": None}, "accepted", None),
            ({**DECISION, "currentActivity": "look at a leaf"}, "accepted", None),
            ({**DECISION, "activityKind": "REST"}, "decision_contract", "ActivityKindOnlyChange"),
            ({**DECISION, "speakingDesire": "30"}, "decision_contract", "TypeMismatch"),
            (list(DECISION.values()), "accepted", None),
        ]
        for decision, expected, detail in cases:
            with self.subTest(expected=expected, detail=detail):
                result = self.measure(envelope(encoded(decision).decode()))
                self.assertEqual(result["extraction"], "accepted")
                self.assertEqual(result["decision"]["result"], expected)
                self.assertEqual(result["decision"].get("detail", {}).get("code"), detail)
        for text, code in [(MARKER+"{", "InvalidJson"),
                           (encoded(DECISION).decode()[:-1]+',"reason":"duplicate"}', "DuplicateKey")]:
            result = self.measure(envelope(text))
            self.assertEqual(result["decision"]["detail"]["code"], code)

    def test_extracts_only_one_complete_text_before_decision(self):
        one = assistant(MARKER)
        multiple_parts = {**one, "content": one["content"] * 2}
        known_limit = {"status": "incomplete", "output": [{"type": "reasoning"}],
                       "incomplete_details": {"reason": "max_output_tokens"}, "usage": usage(0)}
        cases = [
            (envelope(output=[]), 200, "malformed"),
            (envelope(output=[assistant(" ")]), 200, "empty"),
            (envelope(output=[one, one]), 200, "unsupported"),
            (envelope(output=[multiple_parts]), 200, "unsupported"),
            (envelope(output=[{**one, "content": [{"type": "output_text", "text": 1}]}]),
             200, "malformed"),
            (b"{", 200, "malformed"),
            (envelope(status="incomplete"), 200, "truncated"),
            (known_limit, 200, "output_token_limit_reached"),
            (envelope(usage=usage(0)), 429, "http_status"),
            ({"error": {"code": "context_length_exceeded", "message": MARKER}},
             400, "context_length_exceeded"),
        ]
        for response, status, expected in cases:
            with self.subTest(status=status, expected=expected):
                result = self.measure(response, status)
                self.assertEqual(result["http_status"], status)
                self.assertEqual(result["extraction"], expected)
                self.assertIsNone(result["decision"])
        result = self.measure(known_limit)
        self.assertEqual(result["response_status"], "incomplete")
        self.assertEqual(result["incomplete_reason"], "max_output_tokens")

    def test_usage_is_independent_and_never_estimated(self):
        for text in (encoded(DECISION).decode(), MARKER):
            for extras, expected, cache in [
                ({}, "missing", None),
                ({"usage": usage(None)}, "reported", None),
                ({"usage": usage(0)}, "reported", 0),
                ({"usage": usage(8)}, "reported", 8),
                ({"usage": usage(11)}, "invalid", None),
            ]:
                with self.subTest(expected=expected, cache=cache):
                    result = self.measure(envelope(text, **extras))
                    self.assertEqual(result["usage"]["state"], expected)
                    self.assertEqual(result["usage"].get("cached_input"), cache)
                    if expected == "reported":
                        self.assertEqual(result["usage"]["reported_total"], 13)
        self.assertEqual(self.measure(envelope(), metadata={"model": MARKER}, exit_code=2),
                         {"input": "invalid"})

    def test_input_is_bounded_and_activity_must_be_explicit(self):
        self.assertEqual(self.measure(b" " * (2 * 1024 * 1024 + 1), exit_code=2),
                         {"input": "invalid"})
        self.assertEqual(self.measure(envelope(), metadata={"current_activity": {
            "text": MARKER, "kind": "UNKNOWN"
        }}, exit_code=2), {"input": "invalid"})
        frame = encoded({"http_status": 200, "max_output_tokens": 3}) + b"\n" + encoded(envelope())
        run = subprocess.run([sys.executable, str(HERE / "measure.py"), str(BINARY)],
                             input=frame, capture_output=True, timeout=10)
        self.assertFalse(MARKER.encode() in run.stdout + run.stderr, "private fixture marker leaked")
        self.assertEqual(run.returncode, 2)
        self.assertEqual(json.loads(run.stdout), {"input": "invalid"})

if __name__ == "__main__":
    unittest.main()
