from pathlib import Path
import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
import uuid

from scripts.experiment_harness.core import canonical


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
