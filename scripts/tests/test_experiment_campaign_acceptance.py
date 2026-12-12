"""Opt-in end-to-end admission, handoff and artifact acceptance. Uses no sockets."""
import copy
import hashlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import unittest
import uuid
from pathlib import Path
from contextlib import closing

from scripts.experiment_harness.core import digest
from scripts.experiment_harness import artifacts as files
from scripts.experiment_harness.mederium import trial_root


def uid():
    return str(uuid.uuid4())


@unittest.skipUnless(os.environ.get("MEDERIUM_TEST_WORKER"), "requires isolated native worker")
class CampaignAcceptance(unittest.TestCase):
    def cli(self, *args, ok=True):
        run = subprocess.run([sys.executable, "-B", "-m", "scripts.experiment_harness", *map(str, args)],
                             capture_output=True, timeout=2400)
        payload = json.loads(run.stdout)
        if ok:
            self.assertEqual(run.returncode, 0, {key: payload.get(key) for key in
                                                 ("error", "state", "stopReason", "progress", "budget")})
        else:
            self.assertNotEqual(run.returncode, 0)
        return payload

    def test_short_handoff(self):
        self.handoff(2, 4)

    @unittest.skipUnless(os.environ.get("MEDERIUM_TEST_600") == "1", "explicit full 500+100 run")
    def test_full_handoff(self):
        self.handoff(500, 600)

    def check_sources(self, experiment, trial, artifacts):
        """Compare verified pages against the closed checkpoint's immutable source records."""
        root = trial_root(experiment) / trial
        for phase in artifacts.values():
            checkpoint = phase["checkpoint"]
            database = root / "checkpoints" / checkpoint["artifactId"] / "state.sqlite"
            with closing(sqlite3.connect(database.as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
                for job_id, job in phase["memory"].items():
                    actual = {}
                    for page in job["capture"]["pages"]:
                        for entry in files.capture(root, page)["entries"]:
                            actual[entry["id"]] = (entry["kind"], entry["text"])
                    after = actual.pop(job_id + ":after", None)
                    expected = {key: (kind, text) for key, kind, text in db.execute(
                        "SELECT id,kind,text FROM memory_sources WHERE job_id=? "
                        "AND kind IN ('PreviousSummary','Experience')", (job_id,))}
                    self.assertEqual(actual, expected)
                    if job["status"] == "Committed":
                        self.assertIsNotNone(after)
                        self.assertEqual(after[0], "AfterSummary")
                        staged = db.execute(
                            "SELECT text FROM memory_sources WHERE job_id=? AND kind='Staging'",
                            (job_id,)).fetchall()
                        self.assertEqual(staged, [(after[1],)])

    def handoff(self, boundary, target):
        plan = json.loads(Path("scripts/experiment_harness/examples/fake-600.json").read_bytes())
        plan["experimentId"] = uid()
        plan["resources"]["mode"] = "exclusive"
        expiry = 4102444800000
        limits = {"cost": 8192, "requests": 8192, "tokens": 8000000}
        for i, phase in enumerate(plan["phases"]):
            phase["target"] = (boundary, target)[i]
            grant = {"id": uid(), "version": 1, "notBeforeMs": 0, "expiresMs": expiry,
                     "experimentLimit": limits, "trialLimit": limits,
                     "ceiling": {"cost": 1, "requests": 1, "tokens": 32768},
                     "maxWireBytes": 1048576, "maxOutputTokens": 512,
                     "purposes": ["Stamina", "Decision", "Utterance", "Summary"],
                     "data": ["system", "soul", "name", "world", "place", "currentActivity",
                              "participants", "experiences", "ownDecision", "ownMemorySource"],
                     "resource": {"mode": "exclusive", "lease": uid()}}
            phase["options"]["fakeGrant"] = grant
            if i:
                phase["change"]["approvalRef"] = grant["id"]
            if target < 25:
                phase["options"]["observeAt"] = [phase["target"]]
        Path("target").mkdir(exist_ok=True)
        root = Path(tempfile.mkdtemp(prefix="phase2-r14-", dir="target")).resolve()
        definition, journal = root/"plan.json", root/"run.sqlite"
        definition.write_text(json.dumps(plan), encoding="utf8")
        frozen = self.cli("validate", definition)
        init = self.cli("init", definition, journal)
        self.assertEqual(frozen["digest"], init["definitionDigest"])
        trial = init["trialId"]
        args = [journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
        models = [plan["setup"]["fakeSettings"], *plan["setup"]["fakeSettings"]["alternateModels"]]
        proof = root/"authority.txt"
        proof.write_bytes(b"Synthetic operator has sole control of this private simulated accelerator.")
        evidence = hashlib.sha256(proof.read_bytes()).hexdigest()
        def register(index, ok=True, owner=trial, run_args=args, definition=plan):
            grant = definition["phases"][index]["options"]["fakeGrant"]
            lease = {"id": grant["resource"]["lease"], "experiment": plan["experimentId"], "trial": owner,
                     "keys": ["fixture:" + plan["experimentId"]], "allocation": "dedicated-enforced",
                     "allocationProofSha256": evidence, "validUntilMs": expiry, "observation": None}
            connection = models[index]["connectionId"].replace("-", "")
            terms = {"issuer": "synthetic allocator", "route": f"https://{connection}.invalid/v1",
                     "nonCooperativeExcluded": True, "lease": lease}
            path = root/f"acquire-{index}.json"
            path.write_text(json.dumps(terms))
            self.cli("register-allocation", *run_args, "--terms", path, "--source", proof,
                     "--approved-digest", digest(terms), ok=ok)
        def release(index, owner=trial, run_args=args, definition=plan):
            lease = definition["phases"][index]["options"]["fakeGrant"]["resource"]["lease"]
            terms = {"experiment": plan["experimentId"], "trial": owner, "lease": lease,
                     "issuer": "synthetic allocator", "expectedRevision": 1, "action": "release",
                     "sourceSha256": evidence, "externalDrained": True}
            path = root/f"release-{index}.json"
            path.write_text(json.dumps(terms))
            command = ["allocation-update", *run_args, "--terms", path, "--source", proof, "--approved-digest",
                       digest(terms), "--operation-id", uid()]
            receipt = self.cli(*command)
            self.assertEqual(receipt["state"], "Released")
            self.assertEqual(receipt,self.cli(*command))

        register(0)
        first = self.cli("start", *args, "--through-phase", 1)
        self.assertEqual((first["state"],first["progress"]), ("Paused",boundary))
        register(1, ok=False)
        release(0)
        register(1)
        final = self.cli("resume", *args)
        self.assertEqual((final["state"],final["progress"]), ("Completed",target))
        release(1)
        report = self.cli("report", journal, "--output", root/"report.json")
        self.assertTrue(report["materialsComplete"])
        self.assertEqual(len(self.cli("artifacts", journal)["verifiedPhases"]),2)
        artifacts=report["artifacts"]
        observations=[o["completedTurns"] for capture in artifacts.values() for o in capture["observations"]]
        self.assertEqual(observations,list(range(25,target+1,25)) if target>=25 else [boundary,target])
        self.check_sources(plan["experimentId"], trial, artifacts)
        for i,state in enumerate([first,final]):
            ev = artifacts[str(i)]["evaluation"]["usage"]
            spent = state["budget"]["spent"]
            self.assertEqual((spent["tokens"],spent["requests"]),(ev["knownTokens"],ev["executions"]))
            self.assertEqual(state["budget"]["held"]["requests"],0)
            self.assertEqual(artifacts[str(i)]["checkpoint"]["completedTurns"],(boundary,target)[i])
        if target>=25:
            self.assertGreater(artifacts["1"]["public"]["kinds"].get("UtterancePublished",0),0)
            self.assertGreater(artifacts["1"]["public"]["kinds"].get("ActivityChanged",0),0)
            self.assertGreater(report["evaluation"]["turns"]["silent"],0)
            self.assertTrue(any(job["capture"]["kinds"].get("Experience") and job["capture"]["kinds"].get("AfterSummary")
                                for job in artifacts["1"]["memory"].values()))
        renewed=copy.deepcopy(plan)
        new=renewed["phases"][1]["options"]["fakeGrant"]
        new["id"],new["resource"]["lease"]=uid(),uid()
        renewed["phases"][1]["change"]["approvalRef"]=new["id"]
        fork_plan=root/"fork.json"
        fork_plan.write_text(json.dumps(renewed),encoding="utf8")
        fork=self.cli("fork",*args,root/"fork.sqlite","--definition",fork_plan,"--phase",1)
        self.assertEqual(fork["progress"],boundary)
        self.assertNotEqual(fork["trialId"],trial)
        self.assertEqual(self.cli("usage-list",root/"fork.sqlite","--worker",args[-1],"--all")["executions"],[])
        self.assertEqual(self.cli("budget-status",*args)["totals"],final["budget"])
        if target < 25:
            fork_args = [root / "fork.sqlite", "--worker", args[-1]]
            register(1, owner=fork["trialId"], run_args=fork_args, definition=renewed)
            continued = self.cli("resume", *fork_args)
            self.assertEqual(continued["progress"], target)
            self.assertEqual(self.cli("budget-status", *args)["totals"], final["budget"])
            self.assertGreater(continued["budget"]["spent"]["requests"], 0)
            release(1, owner=fork["trialId"], run_args=fork_args, definition=renewed)
        result={"trial":trial,"observations":observations,"checkpoints":[boundary,target],
                "turns":report["evaluation"]["turns"],"budget":final["budget"],"jobs":len(artifacts["1"]["memory"]),
                "public":artifacts["1"]["public"]["kinds"],"fork":fork["trialId"]}
        (root/"result.json").write_text(json.dumps(result,indent=2),encoding="utf8")
        print("R14",root, json.dumps(result),flush=True)
