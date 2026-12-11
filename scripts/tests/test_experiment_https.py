import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
import uuid
from pathlib import Path

from scripts.experiment_harness.core import HarnessError, digest
from scripts.experiment_harness.__main__ import load_plan


def plan_for(route):
    plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
    plan["mode"] = "https"
    plan["experimentId"] = str(uuid.uuid4())
    fake = plan["setup"].pop("fakeSettings")
    model = {"connectionId": str(uuid.uuid4()), "profileId": str(uuid.uuid4()), "model": "fixture",
             "contextLimit": 32768, "maxOutputTokens": 512, "inputMethod": "Unavailable",
             "route": route, "authMode": "bearer", "routePolicy": {"addresses": [route.split("/")[2]]}}
    plan["setup"]["httpsSettings"] = {"worldTokenLimit": fake["worldTokenLimit"], "models": [model]}
    lease_id = str(uuid.uuid4())
    cap = {"cost": 11, "tokens": 33280, "requests": 1}
    limit = {"cost": 220, "tokens": 665600, "requests": 20}
    grant = {"id": str(uuid.uuid4()), "version": 1, "notBeforeMs": 0, "expiresMs": 4102444800000,
             "experimentLimit": limit, "trialLimit": limit, "ceiling": cap, "maxWireBytes": 65536,
             "maxOutputTokens": 512, "purposes": ["Stamina", "Decision"],
             "data": ["system", "soul", "world", "place", "name", "currentActivity", "memory",
                      "participants", "experiences", "ownDecision"], "credentialRevision": 1, "routeRevision": 1,
             "resource": {"mode": "unrestricted", "lease": lease_id},
             "pricing": {"id": str(uuid.uuid4()), "version": 1, "currency": "USD",
                         "minorUnitExponent": 6, "inputPerMillion": 1, "outputPerMillion": 1,
                         "countFee": 1, "generationFee": 10, "maxInputTokens": 32768,
                         "maxRequestCost": 11, "includesReasoningInOutput": True, "exactSettlement": True,
                         "evidenceSha256": "a" * 64}}
    plan["phases"] = [{"target": 1, "options": {"httpsGrant": grant}}]
    return plan


class HttpsPlanTests(unittest.TestCase):
    def test_frozen_https_definition_includes_complete_scoped_grant(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "plan.json"
            plan = plan_for("https://127.0.0.1:4443/v1")
            path.write_text(json.dumps(plan), encoding="utf8")
            self.assertEqual(load_plan(path)[0].digest, digest(plan))
            plan["phases"][0]["options"]["fakeGrant"] = plan["phases"][0]["options"].pop("httpsGrant")
            path.write_text(json.dumps(plan), encoding="utf8")
            with self.assertRaisesRegex(HarnessError, "Grant|Definition"):
                load_plan(path)


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "set MEDERIUM_TEST_WORKER")
class HttpsWorkerTests(unittest.TestCase):
    def cli(self, *args, input_bytes=None, success=True):
        run = subprocess.run([sys.executable, "-B", "-m", "scripts.experiment_harness", *map(str,args)],
                             input=input_bytes, capture_output=True, timeout=60)
        self.assertNotIn(b"DUMMY-HTTPS-ONLY", run.stdout + run.stderr)
        if success:
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        else:
            self.assertNotEqual(run.returncode, 0)
        return json.loads(run.stdout)

    def test_real_cli_tls_dispatch_and_confirmed_settlement(self):
        from scripts.tests.experiment_loopback import responses_server
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with responses_server(root) as (route, ca, calls):
                plan = plan_for(route)
                model = plan["setup"]["httpsSettings"]["models"][0]
                model["routePolicy"]["caPem"] = ca
                grant = plan["phases"][0]["options"]["httpsGrant"]
                source = root / "source.txt"
                source.write_bytes(b"Operator synthetic Responses pricing; input and total output caps enforced.")
                grant["pricing"]["evidenceSha256"] = hashlib.sha256(source.read_bytes()).hexdigest()
                terms = {"issuer": "loopback test", "adapter": "OpenAIResponses", "experiment": plan["experimentId"],
                         "route": route, "model": model["model"], "inputLimitEnforced": True,
                         "totalOutputLimitEnforced": True, "allChargesIncluded": True,
                         "maxOutputTokens": 512, "pricing": grant["pricing"]}
                terms_path = root / "terms.json"
                terms_path.write_text(json.dumps(terms))
                definition, journal = root / "plan.json", root / "run.sqlite"
                definition.write_text(json.dumps(plan), encoding="utf8")
                init = self.cli("init", definition, journal)
                target = [journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
                profile = [*target, "--profile", model["profileId"]]
                self.cli("prepare", *target)
                self.cli("approve-route", *profile)
                self.cli("credential-set", *profile, "--revision", 0, "--operation-id", str(uuid.uuid4()),
                         "--secret-stdin", input_bytes=b"DUMMY-HTTPS-ONLY")
                try:
                    self.cli("register-pricing", *target, "--terms", terms_path, "--source", source,
                             "--approved-digest", digest(terms))
                    lease = {"id": grant["resource"]["lease"], "experiment": plan["experimentId"],
                             "trial": init["trialId"], "keys": ["test:" + model["connectionId"]],
                             "allocation": "unrestricted-authorized", "allocationProofSha256": "b"*64,
                             "validUntilMs": grant["expiresMs"]}
                    allocation = root / "lease.json"
                    allocation.write_text(json.dumps(lease))
                    scope = ["--phase", 1, "--allocation", allocation]
                    self.cli("preflight", *target, "--phase", 1, success=False)
                    preview = self.cli("approval-preview", journal, *scope)
                    self.cli("authorize-https", *target, *scope, "--approved-digest", preview["digest"])
                    self.assertTrue(self.cli("preflight", *target, "--phase", 1)["ready"])
                    self.assertEqual(calls, [])
                    result = self.cli("start", *target)
                    self.assertEqual(result["progress"], 1)
                    self.assertEqual(calls, [("/v1/responses", True, "fixture")]*2)
                    self.assertEqual(result["budget"]["spent"], {"requests": 2, "tokens": 80, "cost": 22})
                    self.assertEqual(result["budget"]["confirmedCost"], 22)
                finally:
                    self.cli("credential-revoke", *profile, "--revision", 1, "--operation-id", str(uuid.uuid4()))

    def test_no_network_credential_rotation_and_revocation(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plan = plan_for("https://127.0.0.1:4443/v1")
            definition, journal = root / "config.json", root / "journal.sqlite"
            definition.write_text(json.dumps(plan), encoding="utf-8")
            self.cli("init", definition, journal)
            target = [journal,"--worker",os.environ["MEDERIUM_TEST_WORKER"]]
            self.assertTrue(self.cli("prepare", *target)["readyStopped"])
            args = [*target,"--profile",plan["setup"]["httpsSettings"]["models"][0]["profileId"]]
            operation = str(uuid.uuid4())
            try:
                for revision in (0,1):
                    command = ["credential-set", *args, "--revision", revision, "--operation-id", operation,
                               "--secret-stdin"]
                    self.assertEqual(self.cli(*command, input_bytes=b"DUMMY-HTTPS-ONLY")["revision"], revision+1)
                    self.assertTrue(self.cli(*command, input_bytes=b"DUMMY-HTTPS-ONLY")["replayed"])
                    operation = str(uuid.uuid4())
                self.assertEqual(self.cli("https-configuration", *args)["credential"]["revision"], 2)
                self.cli("preflight", *target, "--phase", 1, success=False)
            finally:
                current = self.cli("https-configuration", *args)["credential"]
                if current["state"] == "Stored":
                    self.cli("credential-revoke", *args, "--revision", current["revision"],
                             "--operation-id", str(uuid.uuid4()))
            self.assertEqual(self.cli("https-configuration", *args)["credential"]["state"], "Empty")
            self.assertNotIn(b"DUMMY-HTTPS-ONLY", journal.read_bytes())
