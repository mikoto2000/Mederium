import unittest

from preflight import Budget, comparable, disposition, gate, wire_digest


class PreflightTest(unittest.TestCase):
    def test_model_settings_and_platform_scope(self):
        good = {"model": "gpt-6.3-astra", "reasoning": {"effort": "low"}, "max_output_tokens": 8000,
                "store": False, "stream": False, "truncation": "disabled", "service_tier": "default",
                "input": [{"role":"system","content":"s"},{"role":"user","content":"u"}]}
        self.assertEqual(disposition(good), "ready")
        for key, value in (("model","other"), ("max_output_tokens", 5000), ("reasoning", None),
                           ("service_tier","fast"), ("store",True), ("stream",True),
                           ("tools",[]), ("previous_response_id","foreign"), ("background",True)):
            self.assertEqual(disposition(good|{key:value}), "configuration_mismatch")

    def test_fair_input_and_reusable_settings(self):
        x = {"input":[{"role":"user","content":"data"}],"model":"first","max_output_tokens":8000,
             "reasoning":{"effort":"none"},"truncation":"disabled","store":False,"stream":False,"service_tier":"default"}
        self.assertEqual(wire_digest(x), wire_digest(x|{"model":"second","reasoning":{"effort":"low"}}))
        self.assertNotEqual(wire_digest(x), wire_digest(x|{"input":[{"role":"user","content":"other"}]}))
        self.assertTrue(comparable(x, x))
        self.assertFalse(comparable(x, x|{"max_output_tokens":5000}))

    def test_cost_and_unknown_must_fail_closed(self):
        budget=Budget(sent=10, settled_micro_usd=8_000_000, pending_micro_usd=500_000)
        self.assertEqual(budget.next_cost(50_000),820_000)
        self.assertTrue(budget.can_send(50_000))
        self.assertFalse(budget.can_send(None))
        self.assertFalse(Budget(10, 8_800_000, 500_000).can_send(50_000))
        self.assertFalse(Budget(11, 0, 0).can_send(1))

    def test_gate_does_not_replace_missing_or_oversized_attempts(self):
        self.assertFalse(gate([True, True], True, True))
        self.assertFalse(gate([True, False, None], True, True))
        self.assertFalse(gate([True, True, False], False, True))
        self.assertTrue(gate([True, True, False], True, True))
