import unittest
from copy import deepcopy
from scripts.experiment_harness.core import HarnessError
from scripts.experiment_harness.mederium import validate_https_model
from scripts.tests.test_experiment_https import plan_for


class CapabilityTests(unittest.TestCase):
    def test_scoped_capability(self):
        model = plan_for("https://127.0.0.1:4443/v1")["setup"]["httpsSettings"]["models"][0]
        model["capability"] = {"api": "CompatibleResponses", "revision": 1, "evidenceSha256": "1"*64,
                               "support": "responsesNone", "summary": "nonReasoning",
                               "decision": "default", "utterance": "default"}
        validate_https_model(model)
        for changes in ({"revision": 2}, {"api": "OpenAIResponses"}, {"support": "unknown"}):
            other = deepcopy(model)
            other["capability"].update(changes)
            with self.assertRaises(HarnessError):
                validate_https_model(other)
        model["inputMethod"] = "OpenAIExactInputTokens"
        with self.assertRaises(HarnessError):
            validate_https_model(model)

    def test_official_explicit_effort_uses_typed_scoped_evidence(self):
        model = plan_for("https://127.0.0.1:443/v1")["setup"]["httpsSettings"]["models"][0]
        model["route"] = "https://api.openai.com/v1"
        model["capability"] = {
            "api":"OpenAIResponses", "revision":1, "evidenceSha256":"1"*64,
            "support":"unknown", "summary":"low", "decision":"default", "utterance":"default",
            "confirmed":{"source":"officialSpecification", "efforts":["low", "medium"]},
        }
        validate_https_model(model)
        for changes in ({"decision":"max"}, {"confirmed":{"source":"unknown", "efforts":["low"]}},
                        {"confirmed":{"source":"userConfirmed", "efforts":["automatic"]}},
                        {"support":"unsupported"}, {"confirmed":None},
                        {"support":"responsesNone", "summary":"nonReasoning"}):
            other = deepcopy(model)
            other["capability"].update(changes)
            with self.assertRaises(HarnessError):
                validate_https_model(other)

    def test_existing_deepseek_http_route_cannot_enter_strict_worker(self):
        model = plan_for("https://127.0.0.1:4443/v1")["setup"]["httpsSettings"]["models"][0]
        model.update(model="DeepSeek-V4.1-Flash-1017", route="http://gx10-707e.local:8888",
                     inputMethod="Unavailable", maxOutputTokens=8000, contextLimit=1_000_000)
        model["capability"] = {
            "api": "CompatibleResponses", "revision": 1, "evidenceSha256": "1" * 64,
            "support": "responsesNone", "summary": "nonReasoning",
            "decision": "default", "utterance": "default",
        }
        with self.assertRaisesRegex(HarnessError, "InvalidDefinition"):
            validate_https_model(model)
