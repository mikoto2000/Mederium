import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
import uuid
from pathlib import Path

from scripts.experiment_harness.core import digest


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "set MEDERIUM_TEST_WORKER")
class PricingRegistrationTests(unittest.TestCase):
    def test_operator_pin_primary_document_and_immutable_terms(self):
        def cli(*args):
            result = subprocess.run([sys.executable, "-B", "-m", "scripts.experiment_harness",
                                     *map(str, args)], capture_output=True, timeout=30)
            self.assertTrue(result.stdout, result.stderr)
            return result.returncode, json.loads(result.stdout)

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"] = str(uuid.uuid4())
            definition, journal = root / "plan.json", root / "trial.sqlite"
            definition.write_text(json.dumps(plan), encoding="utf8")
            self.assertEqual(cli("init", definition, journal)[0], 0)
            source = root / "source.txt"
            source.write_bytes("合成料金根拠\r\n".encode())
            card = {"id": str(uuid.uuid4()), "version": 1, "currency": "USD",
                    "minorUnitExponent": 6, "inputPerMillion": 1, "outputPerMillion": 2,
                    "countFee": 1, "generationFee": 1, "maxInputTokens": 100,
                    "maxRequestCost": 2, "includesReasoningInOutput": True, "exactSettlement": True,
                    "evidenceSha256": hashlib.sha256(source.read_bytes()).hexdigest()}
            terms = {"experiment": plan["experimentId"], "issuer": "synthetic operator",
                     "route": "https://127.0.0.1:4443/v1", "model": "fixture",
                     "adapter": "OpenAIResponses", "maxOutputTokens": 20, "inputLimitEnforced": True,
                     "totalOutputLimitEnforced": True, "allChargesIncluded": True, "pricing": card}
            path = root / "terms.json"
            path.write_text(json.dumps(terms), encoding="utf8")
            args = ("register-pricing", journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"],
                    "--terms", path, "--source", source, "--approved-digest")
            self.assertNotEqual(cli(*args, "0" * 64)[0], 0)
            for _ in range(2):
                code, receipt = cli(*args, digest(terms))
                self.assertEqual(code, 0, receipt)
                self.assertEqual(receipt["termsDigest"], digest(terms))
            source.write_bytes(b"changed")
            self.assertNotEqual(cli(*args, digest(terms))[0], 0)
            self.assertEqual(cli("status", journal)[1]["progress"], 0)
