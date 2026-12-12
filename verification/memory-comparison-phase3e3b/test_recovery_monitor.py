import unittest

from recovery_monitor import idle_window, match_new, one_new_completion

A = {"t": "2026-12-12T11:18:57.529830145Z", "input": 2982, "output": 421, "finish": "stop"}
B = {"t": "2026-12-12T11:19:21.152681615Z", "input": 2984, "output": 421, "finish": "stop"}
C = {"t": "2026-12-12T11:20:41.000000000Z", "input": 3100, "output": 500, "finish": "stop"}
START = "2026-12-12T11:20:29.000000000Z"
KNOWN = {"execution-a": A, "execution-b": B}


def obs(*rows, active=0, posts=None):
    return {"gpu": [[0], [0], [0], [0]], "active": active,
            "posts": len(rows) if posts is None else posts, "finishes": list(rows)}


class MonitorTest(unittest.TestCase):
    def test_one_known(self):
        self.assertTrue(idle_window(obs(A), KNOWN))

    def test_two_known_original_false_positive(self):
        self.assertTrue(idle_window(obs(A, B), KNOWN))

    def test_mixed_known_and_unknown_completion(self):
        self.assertFalse(idle_window(obs(A, C), KNOWN))

    def test_reappearance_of_consumed_evidence(self):
        self.assertTrue(idle_window(obs(B, A), KNOWN))
        self.assertIsNone(match_new(obs(B), KNOWN, "execution-c", START, 2984, 421))

    def test_duplicate_event_or_ledger_assignment(self):
        self.assertFalse(idle_window(obs(B, B), KNOWN))
        self.assertFalse(idle_window(obs(A), {"execution-a": A, "execution-b": A}))

    def test_missing_identity_or_usage(self):
        self.assertFalse(idle_window(obs({**A, "t": ""}), KNOWN))
        self.assertFalse(idle_window(obs({**A, "finish": None}), KNOWN))
        self.assertIsNone(match_new(obs({**C, "output": None}), KNOWN, "execution-c", START, 3100, 500))

    def test_other_active_request_or_unmatched_post(self):
        self.assertFalse(idle_window(obs(A, active=1), KNOWN))
        self.assertFalse(idle_window(obs(A, posts=2), KNOWN))

    def test_unobservable_residual(self):
        self.assertFalse(idle_window(obs(A, active=None), KNOWN))
        self.assertFalse(idle_window({**obs(A), "gpu": []}, KNOWN))

    def test_one_new_completion_with_time_counts_and_terminal_reason(self):
        self.assertEqual(match_new(obs(A, B, C), KNOWN, "execution-c", START, 3100, 500), C)
        self.assertIsNone(match_new(obs(C), KNOWN, "execution-a", START, 3100, 500))
        self.assertIsNone(match_new(obs(C), KNOWN, "execution-c", START, 3101, 500))
        self.assertIsNone(match_new(obs(C, {**C, "t": "2026-12-12T11:20:42Z"}), KNOWN, "execution-c", START, 3100, 500))

    def test_new_event_must_follow_dispatch(self):
        self.assertIsNone(match_new(obs(C), KNOWN, "execution-c", "2026-12-12T11:20:42Z", 3100, 500))

    def test_extension_recovery_never_reuses_same_execution(self):
        self.assertIsNone(match_new(obs(C), {**KNOWN, "execution-c": C}, "execution-d", START, 3100, 500))


class ServerCounters(unittest.TestCase):
    def test_counter_cross_check(self):
        self.assertTrue(one_new_completion([83,83,83,83], [84,84,84,84]))
        self.assertFalse(one_new_completion([83,83,83,83], [85,85,85,85]))
        self.assertFalse(one_new_completion([83,83,83,83], [83,84,84,84]))
        self.assertFalse(one_new_completion([83,83,83,83], [2,2,2,2]))
        self.assertFalse(one_new_completion([83,83,83,83], None))
