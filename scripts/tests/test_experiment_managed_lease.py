"""Exercise the isolated native admission ledger with a temporary test issuer."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
import uuid

from scripts.experiment_harness.core import canonical, digest


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "requires native worker")
class SignedAllocationTests(unittest.TestCase):
    def test_monitor_process_publishes_durable_native_refusal_before_owner_runs(self):
        from scripts.tests.test_experiment_https import plan_for
        from scripts.experiment_harness.__main__ import execute, parse_args
        from scripts.experiment_harness.core import HarnessError
        def cli(*args):
            return execute(parse_args(list(map(str,args))))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            plan = plan_for("https://127.0.0.1:9/v1")
            grant = plan["phases"][0]["options"]["httpsGrant"]
            lease = grant["resource"]["lease"]
            grant["resource"] = {"mode":"monitored-shared","lease":lease,"allowMonitoringGap":False}
            grant["issuerPublicKey"] = base64.b64encode(bytes(range(32))).decode()
            plan["resources"]["mode"] = "monitored-shared"
            now = time.time_ns()//1_000_000
            grant.update(notBeforeMs=now-1000,expiresMs=now+3_600_000)
            file, journal = root/"plan.json", root/"run.sqlite"
            file.write_bytes(canonical(plan))
            trial = cli("init",file,journal)["trialId"]
            target = [journal,"--worker",os.environ["MEDERIUM_TEST_WORKER"]]
            scope = {"experiment":plan["experimentId"],"trial":trial}
            proof = root/"authority"
            proof.write_bytes(b"Synthetic monitoring refusal")
            terms = {"issuer":"test","route":plan["setup"]["httpsSettings"]["models"][0]["route"],
                     "managed":{"issuerPublicKey":grant["issuerPublicKey"],"startMs":now-1000,
                                "deadlineMs":grant["expiresMs"],"limit":grant["trialLimit"]},"nonCooperativeExcluded":False,
                     "lease":dict(scope,id=lease,keys=["test:"+lease],allocation="shared-authorized",observation=None,
                                  validUntilMs=grant["expiresMs"],allocationProofSha256=hashlib.sha256(proof.read_bytes()).hexdigest())}
            allocation = root/"terms.json"
            allocation.write_bytes(canonical(terms))
            cli("register-allocation",*target,"--terms",allocation,"--source",proof,"--approved-digest",digest(terms))
            inbox,outbox=root/"in",root/"out"
            inbox.mkdir()
            outbox.mkdir()
            op=str(uuid.uuid5(uuid.UUID(lease),"1:observe"))
            (inbox/(op+".json")).write_bytes(canonical({"operationId":op,"terms":dict(scope,lease=lease,action="denied")}))
            for _ in range(2):
                with self.assertRaisesRegex(HarnessError,"IssuerEvidenceMismatch"):
                    cli("monitor-allocation",*target,"--lease",lease,"--through-phase",1,"--inbox",inbox,"--outbox",outbox)
                status=cli("allocation-status",*target,"--lease",lease)
                self.assertEqual((status["state"],status["revision"],status["monitorStopReason"]),("Revoked",2,"IssuerEvidenceMismatch"))
            self.assertEqual(len(list(outbox.glob("*.json"))),1)

    def test_issuer_binding_replay_and_drain(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            openssl=Path("C:/Program Files/Git/usr/bin/openssl.exe")
            def command(*args):
                return subprocess.run([openssl,*args],cwd=root,check=True,capture_output=True).stdout
            command("genpkey","-algorithm","Ed25519","-out","test.pem")
            key=command("pkey","-in","test.pem","-pubout","-outform","DER")[-32:]
            def cli(*args,ok=True):
                result=subprocess.run([sys.executable,"-B","-m","scripts.experiment_harness",*map(str,args)],
                                      capture_output=True,timeout=60)
                payload=json.loads(result.stdout)
                self.assertEqual(result.returncode==0,ok,payload.get("error"))
                return payload
            plan=json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
            plan["experimentId"]=str(uuid.uuid4())
            definition,journal=root/"plan.json",root/"run.sqlite"
            definition.write_bytes(canonical(plan))
            trial=cli("init",definition,journal)["trialId"]
            target=[journal,"--worker",os.environ["MEDERIUM_TEST_WORKER"]]
            now=time.time_ns()//1_000_000
            lease=str(uuid.uuid4())
            source,terms_file=root/"evidence.json",root/"terms.json"
            source.write_bytes(b"Synthetic authority for isolated monitor tests")
            scope={"experiment":plan["experimentId"],"trial":trial}
            allocation={"issuer":"test","route":"https://example.invalid/v1","nonCooperativeExcluded":False,
                "managed":{"issuerPublicKey":base64.b64encode(key).decode(),"startMs":now-1000,
                           "deadlineMs":now+47*3600000,"limit":{"cost":65000000,"requests":5000,"tokens":90000000}},
                "lease":scope|{"id":lease,"keys":["fixture:"+lease],"allocation":"shared-authorized",
                               "allocationProofSha256":hashlib.sha256(source.read_bytes()).hexdigest(),
                               "validUntilMs":now+3600000,"observation":None}}
            terms_file.write_bytes(canonical(allocation))
            cli("register-allocation",*target,"--terms",terms_file,"--source",source,"--approved-digest",digest(allocation))
            rev=1
            def packet(action, extras, evidence, tamper=None, ok=True):
                nonlocal rev
                operation=str(uuid.uuid4())
                terms=scope|{"lease":lease,"issuer":"test","action":action,"expectedRevision":rev}|extras
                (root/"message").write_bytes(canonical({"terms":terms,"operationId":operation,
                    "evidence":evidence,"allocationDigest":digest(allocation)}))
                signature=command("pkeyutl","-sign","-inkey","test.pem","-rawin","-in","message")
                source.write_bytes(canonical({"evidence":evidence,"signature":base64.b64encode(signature).decode()}))
                terms["sourceSha256"]=hashlib.sha256(source.read_bytes()).hexdigest()
                if tamper: terms.update(tamper)
                terms_file.write_bytes(canonical(terms))
                args=("allocation-update",*target,"--operation-id",operation,"--terms",terms_file,
                      "--source",source,"--approved-digest",digest(terms))
                receipt=cli(*args,ok=ok)
                if ok:
                    self.assertEqual(receipt,cli(*args))
                    rev+=1
                    self.assertEqual(receipt["revision"],rev)
            good={"withinSharedLimits":True,"queue":0,"inFlight":0}
            observation={"status":"current","observed_ms":now,"valid_until_ms":now+180000,"competition":True}
            packet("observe",{"observation":observation},good,tamper={"lease":str(uuid.uuid4())},ok=False)
            packet("observe",{"observation":observation},good,tamper={"observation":observation|{"competition":False}},ok=False)
            packet("observe",{"observation":observation},good)
            packet("renew", {"validUntilMs":now+5*3600000, "limit":{"cost":99999999}}, good, ok=False)
            packet("renew", {"validUntilMs":now+5*3600000, "deadlineMs":now+72*3600000}, good, ok=False)
            packet("renew",{"validUntilMs":now+48*3600000},good,ok=False)
            packet("renew",{"validUntilMs":now+5*3600000},good)
            packet("renew",{"validUntilMs":now+6*3600000},good|{"withinSharedLimits":False},ok=False)
            packet("release",{"externalDrained":True},good|{"inFlight":1},ok=False)
            packet("owner-lost",{},good)
            packet("renew",{"validUntilMs":now+6*3600000},good,ok=False)
            drain=good|{"drainedAtMs":time.time_ns()//1_000_000,"lastExecutionId":None}
            packet("reconcile-release",{"externalDrained":True},drain|{"lastExecutionId":str(uuid.uuid4())},ok=False)
            packet("reconcile-release",{"externalDrained":True},drain)
