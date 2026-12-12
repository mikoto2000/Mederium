import hashlib
import copy
import json
import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path

from scripts.experiment_harness.core import HarnessError, Journal, Policy, canonical, digest, validate


def definition():
    return {
        "version": 1, "experimentId": "00000000-0000-4000-8000-000000000001",
        "adapter": "synthetic", "unit": "completed_issue", "mode": "fake",
        "setup": {"source": "fixture"}, "policy": {"kind": "stop-first"},
        "phases": [{"target": 50}, {"target": 100}],
        "evaluation": [], "retention": "local-private",
        "resources": {"mode": "unrestricted"},
    }


class DefinitionTests(unittest.TestCase):
    def test_portable_canonical_json_vector(self):
        path = Path('scripts/experiment_harness/examples/canonical-json-v1.json')
        vector = json.loads(path.read_bytes())
        self.assertEqual(canonical(vector['input']).decode('utf-8'), vector['canonical'])
        self.assertEqual(digest(vector['input']), vector['sha256'])

    def test_admission_v8_fixture_preserves_operator_evidence(self):
        vector = json.loads(Path("scripts/experiment_harness/examples/admission-v8-contract.json").read_bytes())
        expected = hashlib.sha256(vector["sourceText"].encode("utf8")).hexdigest()
        for operation in vector["examples"]:
            self.assertEqual(operation["terms"]["sourceSha256"], expected)
            self.assertEqual(digest(operation["terms"]), operation["approvedTermsSha256"])

    def test_independent_progress_units_and_frozen_plan(self):
        original = definition()
        checked = validate(original)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "trial.sqlite"
            with Journal.create(path, checked) as journal:
                original["phases"][0]["target"] = 150
                self.assertEqual(journal.plan, definition())
                self.assertEqual(journal.plan_digest, checked.digest)
            with closing(sqlite3.connect(path)) as connection, connection:
                connection.execute("UPDATE run SET definition = '{}'")
            with self.assertRaisesRegex(HarnessError, "DefinitionDigestMismatch"):
                with Journal(path):
                    pass

    def test_rejects_unknown_unsafe_and_non_monotonic_conditions(self):
        for key, value in [
            ("version", 2), ("disableSafety", True), ("mode", "real"),
            ("phases", [{"target": 50}, {"target": 50}]),
            ("phases", [{"target": True}]),
            ("resources", {"mode": "exclusive"}),
        ]:
            plan = definition() | {key: value}
            with self.subTest(key=key), self.assertRaises(HarnessError):
                validate(plan)

    def test_pending_operation_survives_reopen_with_identical_id_and_input(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "trial.sqlite"
            params = {"target": 50}
            with Journal.create(path, validate(definition())) as journal:
                old = journal.intent("phase:0", "advance", params, 7)
                journal.accepted(old["operationId"])
            with Journal(path) as journal:
                self.assertEqual(journal.intent("phase:0", "advance", params, 81), old)
                self.assertEqual(journal.pending(), [old])
                changed = copy.deepcopy(params)
                changed["target"] = 100
                with self.assertRaisesRegex(HarnessError, "OperationConflict"):
                    journal.intent("phase:0", "advance", changed, 7)

    def test_counts_distinct_committed_anomalies_and_does_not_override_blocking(self):
        policy = Policy({"kind": "stop-after-consecutive", "threshold": 2})
        self.assertTrue(policy.record("a", "continuable", 1))
        self.assertTrue(policy.record("a", "continuable", 1))
        self.assertFalse(policy.record("b", "continuable", 1))
        self.assertTrue(policy.record("c", "continuable", 2))
        self.assertFalse(policy.record("d", "blocking", 3))
        self.assertFalse(policy.record(None, None, 4))
        self.assertEqual((policy.consecutive, policy.total), (0, 4))


if __name__ == "__main__":
    unittest.main()
