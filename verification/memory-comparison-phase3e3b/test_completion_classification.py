import unittest

from recovery_monitor import classify_completion
from test_recovery_monitor import A, B, C, KNOWN, START, obs

LENGTH = {**C, "finish": "length"}
BEFORE = [83] * 4

class CompletionClassification(unittest.TestCase):
    def classify(self, rows, *, counters=None, send_intents=1, start=START):
        observed = {**rows, "completed": [84]*4 if counters is None else counters}
        return classify_completion(observed, KNOWN, "new-execution", start,
                                   3100, 500, BEFORE, send_intents)

    def test_normal_completion_with_multiple_known_rows(self):
        category, completion = self.classify(obs(A, B, C))
        self.assertEqual((category, completion), ("confirmed_eligible", C))

    def test_correlated_length_is_terminal_and_stops(self):
        category, completion = self.classify(obs(A, LENGTH))
        self.assertEqual((category, completion), ("confirmed_ineligible", LENGTH))
        self.assertNotEqual(category, "confirmed_eligible")

    def test_uncorrelated_length_not_admissible(self):
        for changed in ({**LENGTH, "input": 1}, {**LENGTH, "t": A["t"]}):
            self.assertEqual(self.classify(obs(changed)), ("uncorrelated", None))
        self.assertEqual(self.classify(obs(LENGTH), send_intents=0), ("uncorrelated", None))

    def test_unknown_extra_request_and_counter(self):
        unknown = {**C, "t": "2026-12-12T11:20:42Z"}
        self.assertEqual(self.classify(obs(LENGTH, unknown)), ("competing_requests", None))
        self.assertEqual(self.classify(obs(LENGTH), counters=[85]*4), ("competing_requests", None))
        self.assertEqual(self.classify(obs(LENGTH, active=1)), ("competing_requests", None))

    def test_unobservable_does_not_admit_result(self):
        self.assertEqual(self.classify(obs(LENGTH, active=None)), ("unconfirmed", None))
        self.assertEqual(self.classify(obs(LENGTH), counters=[]), ("unconfirmed", None))
        self.assertEqual(self.classify({**obs(LENGTH), "gpu":[]}), ("unconfirmed", None))

    def test_missing_post_or_repeated_proof_does_not_admit_result(self):
        self.assertEqual(self.classify(obs(LENGTH, posts=2)), ("competing_requests", None))
        self.assertEqual(self.classify(obs(LENGTH, LENGTH)), ("uncorrelated", None))
        self.assertEqual(self.classify(obs(A, B), counters=BEFORE), ("unconfirmed", None))
