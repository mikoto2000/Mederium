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
