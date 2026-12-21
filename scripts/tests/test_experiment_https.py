import copy
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
import uuid
from contextlib import nullcontext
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
             "maxOutputTokens": 512, "purposes": ["MemoryTraits", "Stamina", "Decision", "ConnectionTest"],
             "data": ["system", "soul", "world", "place", "name", "currentActivity", "memory",
                      "participants", "experiences", "ownDecision", "fixedConnectionTest"], "credentialRevision": 1, "routeRevision": 1,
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
    def checked_worker(self, path):
        from scripts.evaluation.managed_worker import verified_worker

        record = os.environ.get("MEDERIUM_WORKER_RECORD")
        return verified_worker(path, record) if record else nullcontext(path)

    def cli(self, *args, input_bytes=None, success=True):
        run = subprocess.run([sys.executable, "-B", "-m", "scripts.experiment_harness", *map(str,args)],
                             input=input_bytes, capture_output=True, timeout=60)
        self.assertNotIn(b"DUMMY-HTTPS-ONLY", run.stdout + run.stderr)
        if success:
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        else:
            self.assertNotEqual(run.returncode, 0, {k:json.loads(run.stdout).get(k) for k in ("state","budget","stopReason","progress")})
        return json.loads(run.stdout)

    def provision(self, root, plan, index, init, journal, *, verify_binding=False):
        model = plan["setup"]["httpsSettings"]["models"][index]
        grant = plan["phases"][index]["options"]["httpsGrant"]
        target = [journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
        profile = [*target, "--profile", model["profileId"]]
        self.cli("approve-route", *profile)
        self.cli("credential-set", *profile, "--revision", 0, "--operation-id", str(uuid.uuid4()),
                 "--secret-stdin", input_bytes=b"DUMMY-HTTPS-ONLY")
        self.addCleanup(self.cli, "credential-revoke", *profile, "--revision", 1, "--operation-id", str(uuid.uuid4()))
        terms = {"issuer": "loopback test", "adapter": model.get("capability", {}).get("api","OpenAIResponses"), "experiment": plan["experimentId"],
                 "route": model["route"], "model": model["model"], "inputLimitEnforced": True,
                 "totalOutputLimitEnforced": True, "allChargesIncluded": True,
                 "maxOutputTokens": 512, "pricing": grant["pricing"]}
        terms_path = root / "terms.json"
        sensitive = terms | {"issuer": "Bearer synthetic-fixture"}
        terms_path.write_text(json.dumps(sensitive))
        self.cli("register-pricing", *target, "--terms", terms_path, "--source", root / "source.txt",
                 "--approved-digest", digest(sensitive), success=False)
        terms_path.write_text(json.dumps(terms))
        self.cli("register-pricing", *target, "--terms", terms_path, "--source", root / "source.txt",
                 "--approved-digest", digest(terms))
        lease = {"id": grant["resource"]["lease"], "experiment": plan["experimentId"],
                 "trial": init["trialId"], "keys": ["test:" + model["connectionId"]],
                 "allocation": "unrestricted-authorized", "allocationProofSha256": "b"*64,
                 "validUntilMs": grant["expiresMs"], "observation": None}
        allocation = root / "lease.json"
        allocation.write_text(json.dumps(lease))
        scope = ["--phase", index + 1, "--allocation", allocation]
        self.cli("preflight", *target, "--phase", index + 1, success=False)
        preview = self.cli("approval-preview", journal, *scope)
        self.cli("authorize-https", *target, *scope, "--approved-digest", preview["digest"], success=False)
        proof = root / "allocation-source.txt"
        proof.write_bytes(b"Isolated loopback allocation issued to this synthetic trial.")
        lease["allocationProofSha256"] = hashlib.sha256(proof.read_bytes()).hexdigest()
        allocation.write_text(json.dumps(lease))
        allocation_terms = {"issuer": "test operator", "lease": lease, "route": model["route"],
                            "nonCooperativeExcluded": False}
        allocation_terms_path = root / "allocation-terms.json"
        sensitive = allocation_terms | {"issuer": "Bearer synthetic-fixture"}
        allocation_terms_path.write_text(json.dumps(sensitive))
        self.cli("register-allocation", *target, "--terms", allocation_terms_path, "--source", proof,
                 "--approved-digest", digest(sensitive), success=False)
        allocation_terms_path.write_text(json.dumps(allocation_terms))
        self.cli("register-allocation", *target, "--terms", allocation_terms_path, "--source", proof,
                 "--approved-digest", digest(allocation_terms))
        preview = self.cli("approval-preview", journal, *scope)
        if verify_binding:
            self.check_direct_approval(journal, target[-1], preview, scope)
        self.cli("authorize-https", *target, *scope, "--approved-digest", preview["digest"])
        self.assertEqual(preview["terms"]["planDigest"], digest(plan))
        self.assertEqual(preview["terms"]["definition"], {
            "contractVersion": plan["setup"]["definitions"]["contractVersion"],
            "definitionsDigest": plan["setup"]["definitionsDigest"],
            "approvalRef": plan["setup"]["approvalRef"],
        })
        self.assertTrue(self.cli("preflight", *target, "--phase", index + 1)["ready"])

    def check_direct_approval(self, journal, worker, preview, scope):
        from scripts.experiment_harness.core import Journal
        from scripts.experiment_harness.mederium import Mederium

        terms = preview["terms"]
        legacy = {key: terms[key] for key in ("grant", "lease")}
        before = self.cli("budget-status", journal, "--worker", worker)["totals"]
        stale = self.cli("authorize-https", journal, "--worker", worker, *scope,
                         "--approved-digest", digest(legacy), success=False)
        self.assertEqual(stale["error"], "ApprovalDigestMismatch")
        changes = (
            (("definition", "definitionsDigest"), "0" * 64),
            (("definition", "contractVersion"), "old"),
            (("definition", "approvalRef"), str(uuid.uuid4())),
            (("planDigest",), "1" * 64),
            (("grant", "trial"), str(uuid.uuid4())),
            (("grant", "phase"), terms["grant"]["phase"] + 1),
            (("grant", "maxWireBytes"), terms["grant"]["maxWireBytes"] - 1),
        )
        with (self.checked_worker(worker) as checked, Journal(journal) as run,
              run.owner(), Mederium(run, checked) as adapter):
            with self.assertRaisesRegex(HarnessError, "ApprovalMismatch"):
                adapter.ask("authorizeHttps", legacy)
            for path, value in changes:
                with self.subTest(path=path):
                    changed = copy.deepcopy(terms)
                    owner = changed
                    for key in path[:-1]:
                        owner = owner[key]
                    owner[path[-1]] = value
                    for evidence in (preview["digest"], digest(changed)):
                        with self.assertRaisesRegex(HarnessError, "ApprovalMismatch|ReadinessBlocked"):
                            adapter.ask("authorizeHttps", changed | {"approvedDigest": evidence})
            request = adapter._request("authorizeHttps", terms | {"approvedDigest": preview["digest"]})
            adapter.pipe.send(request)
            approved = adapter._completed(adapter._receipt())
            replay = copy.deepcopy(request)
            adapter.pipe.send(replay)
            self.assertEqual(adapter._completed(adapter._receipt()), approved)
            changed = copy.deepcopy(request)
            changed["params"]["approvedDigest"] = "a" * 64
            adapter.pipe.send(changed)
            with self.assertRaisesRegex(HarnessError, "ApprovalMismatch"):
                adapter._completed(adapter._receipt())
        with (self.checked_worker(worker) as checked, Journal(journal) as run,
              run.owner(), Mederium(run, checked) as adapter):
            adapter.pipe.send(request)
            self.assertEqual(adapter._completed(adapter._receipt())["result"], approved["result"])
            self.assertEqual(adapter.status()["completedTurns"], 0)
            grant = terms["grant"]
            different_target = run.plan["phases"][grant["phase"]]["target"] + 1
            wrong_phase = adapter._request("advance", {"unit": "completed_turn", "target": different_target,
                "httpsBudget": {"id": grant["id"], "version": grant["version"]}}, adapter.rev)
            adapter.pipe.send(wrong_phase)
            with self.assertRaisesRegex(HarnessError, "ApprovalMismatch"):
                adapter._completed(adapter._receipt())
        self.assertEqual(self.cli("budget-status", journal, "--worker", worker)["totals"], before)

    def prepare_assessment(self, mode, purposes=None, extra_resident=None, *, verify_binding=False):
        from scripts.tests.experiment_loopback import responses_server
        from scripts.experiment_harness.mederium import trial_root
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        route, ca, calls = self.enterContext(responses_server(root, usage_mode=mode, purpose_log=purposes))
        plan = plan_for(route)
        definitions = plan["setup"]["definitions"]
        if extra_resident:
            definitions["agents"].append(definitions["agents"][0] | extra_resident)
            plan["setup"]["definitionsDigest"] = digest(definitions)
        plan["setup"]["httpsSettings"]["models"][0]["routePolicy"]["caPem"] = ca
        proof = root / "source.txt"
        proof.write_bytes(b"Synthetic local price evidence")
        plan["phases"][0]["options"]["httpsGrant"]["pricing"]["evidenceSha256"] = hashlib.sha256(proof.read_bytes()).hexdigest()
        path, journal = root/"plan.json", root/"run.sqlite"
        path.write_text(json.dumps(plan), encoding="utf8")
        init = self.cli("init", path, journal)
        args = [journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
        self.cli("prepare", *args)
        self.provision(root, plan, 0, init, journal, verify_binding=verify_binding)
        if verify_binding:
            self.assertEqual(calls, [], "approval and rejected advance must not contact the TLS server")
        dbfile = trial_root(plan["experimentId"]) / init["trialId"] / "generation-2" / "mederium.db"
        return args, dbfile, definitions["agents"][0]["id"]

    def test_distinct_memory_axes_are_assessed_for_each_synthetic_resident(self):
        import sqlite3
        from contextlib import closing
        extra = {"id": str(uuid.uuid4()), "name":"合成記録係", "markdown":"合成・短期4長期2"}
        args, dbfile, first = self.prepare_assessment("distinct-memory-traits", extra_resident=extra, verify_binding=True)
        result = self.cli("start", *args)
        self.assertEqual(result["progress"], 1)
        with closing(sqlite3.connect(dbfile.as_uri() + "?mode=ro", uri=True)) as db:
            traits = db.execute("SELECT agent_id,short_capacity,long_capacity,origin,execution_id FROM resident_memory_traits").fetchall()
        self.assertEqual({agent:(short,long,origin) for agent,short,long,origin,_ in traits},
                         {first:(8000,4000,"Assessed"), extra["id"]:(14000,5000,"Assessed")})
        self.assertEqual(len({execution for *_,execution in traits if execution}), 2)

    def test_rejected_memory_assessment_preserves_usage_and_empty_capacity(self):
        import sqlite3
        from contextlib import closing
        purposes = []
        args, dbfile, _ = self.prepare_assessment("invalid-memory-traits", purposes)
        self.cli("start", *args, success=False)
        self.assertEqual([purpose for purpose, _ in purposes], ["Stamina", "MemoryTraits"])
        with closing(sqlite3.connect(dbfile.as_uri() + "?mode=ro", uri=True)) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM resident_memory_traits").fetchone()[0], 0)
            self.assertEqual(db.execute("SELECT count(*) FROM simulation_turns").fetchone()[0], 0)
        self.assertEqual(self.cli("budget-status", *args)["totals"]["spent"], {"requests":2,"cost":22,"tokens":80})

    def test_summary_only_reasoning_contract_over_tls(self):
        self.check_summary_reasoning("complete")

    def test_summary_reasoning_violation_preserves_usage_and_previous_memory(self):
        self.check_summary_reasoning("violates-summary-none")

    def check_summary_reasoning(self, usage_mode):
        from scripts.tests.experiment_loopback import responses_server
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        purposes = []
        route, ca, _ = self.enterContext(responses_server(root, usage_mode=usage_mode, purpose_log=purposes))
        plan = plan_for(route)
        model = plan["setup"]["httpsSettings"]["models"][0]
        model["routePolicy"]["caPem"] = ca
        model["capability"] = {"api":"CompatibleResponses","revision":1,"evidenceSha256":"1"*64,
            "support":"responsesNone","decision":"default","utterance":"default","summary":"nonReasoning"}
        definitions = plan["setup"]["definitions"]
        definitions["world"]["intervalSeconds"] = 1
        plan["setup"]["definitionsDigest"] = digest(definitions)
        phase = plan["phases"][0]
        phase["target"] = 38
        grant = phase["options"]["httpsGrant"]
        grant["purposes"] += ["Utterance","Summary"]
        for key in ("experimentLimit","trialLimit"):
            grant[key] = {"requests": 100, "cost": 1100, "tokens": 3328000}
        grant["data"].append("ownMemorySource")
        proof = root/"source.txt"
        proof.write_bytes(b"Finite synthetic compatible Responses service")
        grant["pricing"]["evidenceSha256"] = hashlib.sha256(proof.read_bytes()).hexdigest()
        path,journal=root/"plan.json",root/"run.sqlite"
        path.write_text(json.dumps(plan),encoding="utf8")
        init=self.cli("init",path,journal)
        target=[journal,"--worker",os.environ["MEDERIUM_TEST_WORKER"]]
        self.cli("prepare",*target)
        self.provision(root,plan,0,init,journal)
        violation = usage_mode == "violates-summary-none"
        result=self.cli("start", *target, success=not violation)
        if violation:
            from scripts.experiment_harness.mederium import trial_root
            from contextlib import closing
            import sqlite3
            self.assertNotEqual(result["state"], "Completed")
            dbfile = trial_root(plan["experimentId"]) / init["trialId"] / "generation-2" / "mederium.db"
            with closing(sqlite3.connect(dbfile.as_uri() + "?mode=ro", uri=True)) as db:
                self.assertEqual(db.execute("SELECT count(*) FROM memory_jobs WHERE status='Committed'").fetchone()[0], 0)
                self.assertEqual(db.execute("SELECT count(*) FROM memory_heads WHERE revision>0").fetchone()[0], 0)
        else:
            self.assertEqual(result["state"],"Completed")
        self.assertEqual({p for p,_ in purposes},{"MemoryTraits","Stamina","Decision","Utterance","Summary"})
        for purpose,reasoning in purposes:
            self.assertEqual(reasoning,{"effort":"none"} if purpose=="Summary" else None)
        self.assertEqual(result["budget"]["spent"]["requests"],len(purposes))

    def test_real_cli_tls_dispatch_and_confirmed_settlement(self):
        import copy
        from scripts.tests.experiment_loopback import responses_server
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        fixtures = []
        for name in ("first", "second"):
            directory = root / name
            directory.mkdir()
            fixtures.append(self.enterContext(responses_server(directory)))
        plan = plan_for(fixtures[0][0])
        source = root / "source.txt"
        source.write_bytes(b"Operator synthetic Responses pricing; input and total output caps enforced.")
        previous_model = plan["setup"]["httpsSettings"]["models"][0]
        previous_model["routePolicy"]["caPem"] = fixtures[0][1]
        previous_grant = plan["phases"][0]["options"]["httpsGrant"]
        previous_grant["pricing"]["evidenceSha256"] = hashlib.sha256(source.read_bytes()).hexdigest()
        model = plan_for(fixtures[1][0])["setup"]["httpsSettings"]["models"][0]
        model["routePolicy"]["caPem"] = fixtures[1][1]
        model["model"] = "fixture-b"
        model["capability"] = {"api": "CompatibleResponses", "revision": 1, "evidenceSha256": "b" * 64,
                               "support": "responsesNone", "decision": "default", "utterance": "default",
                               "summary": "nonReasoning"}
        plan["setup"]["httpsSettings"]["models"].append(model)
        grant = copy.deepcopy(previous_grant)
        grant["id"], grant["resource"]["lease"], grant["pricing"]["id"] = (str(uuid.uuid4()) for _ in range(3))
        plan["phases"].append({"target": 2, "options": {"httpsGrant": grant},
                              "change": {"agentIds": [a["id"] for a in plan["setup"]["definitions"]["agents"]],
                                         "connectionId": model["connectionId"], "profileId": model["profileId"],
                                         "approvalRef": grant["id"]}})
        plan["phases"][0]["options"]["checkpoint"] = True
        definition, journal = root / "plan.json", root / "run.sqlite"
        definition.write_text(json.dumps(plan), encoding="utf8")
        init = self.cli("init", definition, journal)
        target = [journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
        self.cli("prepare", *target)
        for index in range(2):
            self.provision(root, plan, index, init, journal)
            self.assertEqual(fixtures[index][2], [])
        probe = ["connection-test", *target, "--phase", 1, "--operation-id", str(uuid.uuid4())]
        self.cli(*probe)
        self.cli(*probe)
        self.assertEqual(len(fixtures[0][2]), 1)
        # Terminate the actual CLI after the worker committed applyChange, before its journal receipt.
        crash = """
import os
from scripts.experiment_harness.core import Journal
from scripts.experiment_harness.__main__ import main
finish = Journal.finish
def lose_receipt(self, response):
    row = self.db.execute('SELECT label FROM operations WHERE id=?', (response['operationId'],)).fetchone()
    if row and row[0] == '1:apply' and response['status'] == 'completed':
        os._exit(73)
    return finish(self, response)
Journal.finish = lose_receipt
raise SystemExit(main())
"""
        lost = subprocess.run([sys.executable,"-B","-c",crash,"start",*map(str,target)],capture_output=True,timeout=60)
        self.assertEqual(lost.returncode,73,lost.stdout + lost.stderr)
        self.assertEqual(fixtures[1][2], [])
        result = self.cli("resume", *target)
        self.assertEqual(result["progress"], 2)
        self.assertEqual(fixtures[0][2], [("/v1/responses", True, "fixture")]*4)
        self.assertEqual(fixtures[1][2], [("/v1/responses", True, "fixture-b")])
        self.assertEqual(result["budget"]["spent"], {"requests": 5, "tokens": 200, "cost": 55})
        self.assertEqual(result["budget"]["confirmedCost"], 55)
        self.assertEqual(len(self.cli("artifacts", journal)["verifiedPhases"]), 2)
        # Lost owners retain exclusivity until an explicit attestation of external drain.
        lease = grant["resource"]["lease"]
        self.assertEqual(self.cli("allocation-status", *target, "--lease", lease)["state"], "Active")
        proof = root / "lifecycle.txt"
        proof.write_bytes(b"Test authority certifies the transition of the isolated loopback fixture.")
        for revision, (action, state) in enumerate([("renew","Active"),("owner-lost","OwnerLost"),
                                                    ("reconcile-release","Released")], 1):
            event = {"experiment": plan["experimentId"], "trial": init["trialId"], "lease":lease,
                     "issuer":"test operator","expectedRevision":revision,"action":action,
                     "sourceSha256":hashlib.sha256(proof.read_bytes()).hexdigest()}
            if action == "renew":
                event["validUntilMs"] = grant["expiresMs"] + 1000
            if action == "reconcile-release":
                event["externalDrained"] = True
            terms_path = root / "event.json"
            terms_path.write_text(json.dumps(event))
            op = ["allocation-update", *target, "--terms",terms_path,"--source",proof,"--approved-digest",digest(event),
                  "--operation-id",str(uuid.uuid4())]
            self.assertEqual(self.cli(*op)["state"], state)
            self.assertEqual(self.cli(*op)["revision"], revision + 1)
        self.cli("preflight", *target, "--phase", 2, success=False)

        if not os.environ.get("MEDERIUM_WORKER_RECORD"):
            return

        # An old checkpoint identifies A. B needs a child-specific grant, lease and secret.
        childplan = copy.deepcopy(plan)
        childphase = childplan["phases"][1]
        childgrant = childphase["options"]["httpsGrant"]
        childgrant["id"], childgrant["resource"]["lease"] = str(uuid.uuid4()), str(uuid.uuid4())
        childphase["change"]["approvalRef"] = childgrant["id"]
        childgrant["credentialRevision"] = 1
        newdef, childjournal = root / "child.json", root / "child.sqlite"
        newdef.write_text(json.dumps(childplan), encoding="utf8")
        child = self.cli("fork", *target, childjournal, "--definition", newdef, "--phase", 1)
        childargs = [childjournal, "--worker", target[-1]]
        from scripts.experiment_harness.mederium import trial_root
        from contextlib import closing
        import sqlite3
        # A restored trial retains the reviewed inference contract, while admission and credentials are fresh.
        trial_dir = trial_root(plan["experimentId"])
        for trial_id in (init["trialId"], child["trialId"]):
            dbfile = trial_dir / trial_id / "generation-2" / "mederium.db"
            with closing(sqlite3.connect(dbfile.as_uri() + "?mode=ro", uri=True)) as db:
                record = db.execute("SELECT data FROM resource_token_model_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1",
                                    (model["profileId"],)).fetchone()
            token_model = json.loads(record[0])
            self.assertEqual(token_model["reasoning"], {key: model["capability"][key]
                             for key in ("support", "decision", "utterance", "summary")})
            self.assertIn(model["capability"]["evidenceSha256"], token_model["evidenceSource"])
        childprofile = [*childargs, "--profile", model["profileId"]]
        self.assertEqual(self.cli("https-configuration", *childprofile)["credential"]["state"], "Empty")
        self.cli("preflight", *childargs, "--phase", 2, success=False)
        self.cli("credential-set", *childprofile, "--revision", 0, "--operation-id", str(uuid.uuid4()),
                 "--secret-stdin", input_bytes=b"DUMMY-HTTPS-ONLY")
        self.addCleanup(self.cli, "credential-revoke", *childprofile, "--revision", 1, "--operation-id", str(uuid.uuid4()))
        evidence = root / "allocation-source.txt"
        lease = {"id": childgrant["resource"]["lease"], "experiment": plan["experimentId"], "trial": child["trialId"],
                 "keys": ["test:" + model["connectionId"]], "allocation": "unrestricted-authorized",
                 "allocationProofSha256": hashlib.sha256(evidence.read_bytes()).hexdigest(),
                 "validUntilMs": childgrant["expiresMs"], "observation": None}
        terms = {"issuer":"test operator","lease":lease,"route":model["route"],"nonCooperativeExcluded":False}
        terms_path.write_text(json.dumps(terms))
        self.cli("register-allocation", *childargs, "--terms", terms_path, "--source", evidence, "--approved-digest", digest(terms))
        terms_path.write_text(json.dumps(lease))
        scope = ["--phase",2,"--allocation",terms_path]
        preview = self.cli("approval-preview", childjournal, *scope)
        self.cli("authorize-https", *childargs, *scope, "--approved-digest", preview["digest"])
        self.assertEqual(len(fixtures[1][2]),1)
        child_result = self.cli("resume", *childargs)
        self.assertEqual(child_result["budget"]["spent"],{"tokens":40,"cost":11,"requests":1})
        self.assertEqual(len(fixtures[1][2]),2)
        self.assertEqual(self.cli("budget-status", *target)["totals"]["spent"], result["budget"]["spent"])
        print("PASS managed HTTPS child: profile credential empty after restore, one child-only settlement, parent totals unchanged",
              flush=True)

    def test_missing_socket_usage_keeps_full_hold_after_reopen(self):
        self.check_usage_hold("missing")

    def test_partial_provider_usage_requires_a_statement_before_releasing_tokens(self):
        self.check_usage_hold("output-only")

    def check_usage_hold(self, usage_mode):
        from scripts.tests.experiment_loopback import responses_server
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        route, ca, calls = self.enterContext(responses_server(root, usage_mode=usage_mode))
        plan = plan_for(route)
        model = plan["setup"]["httpsSettings"]["models"][0]
        model["routePolicy"]["caPem"] = ca
        grant = plan["phases"][0]["options"]["httpsGrant"]
        source = root / "source.txt"
        source.write_bytes(b"Reviewed synthetic rates and enforced caps.")
        grant["pricing"]["evidenceSha256"] = hashlib.sha256(source.read_bytes()).hexdigest()
        definition, journal = root / "plan.json", root / "run.sqlite"
        definition.write_text(json.dumps(plan), encoding="utf8")
        init = self.cli("init", definition, journal)
        target = [journal, "--worker", os.environ["MEDERIUM_TEST_WORKER"]]
        self.cli("prepare", *target)
        self.provision(root, plan, 0, init, journal)
        result = self.cli("start", *target, success=False)
        self.assertEqual(result["budget"]["held"], grant["ceiling"])
        self.assertEqual(result["budget"]["spent"]["requests"], 0)
        self.cli("preflight", *target, "--phase", 1, success=False)
        self.assertEqual(len(calls), 1)
        listing = self.cli("usage-list", *target)
        row, = listing["executions"]
        self.assertEqual(row["held"], grant["ceiling"])
        self.assertEqual(row["communication"], "Response")
        self.assertIsNone(row["settledRevision"])
        self.assertGreaterEqual(row["g2Revision"], 1)
        for value in [20, 21]:
            source.write_bytes(f"Provider statement {value} input and 10 output tokens for {row['execution']}".encode())
            terms = {"experiment": plan["experimentId"], "trial": init["trialId"], "execution": row["execution"],
                     "expectedG2Revision": row["g2Revision"], "action":"provider-statement",
                     "input":str(value),"output":"10","reason":"corrected-statement",
                     "sourceSha256":hashlib.sha256(source.read_bytes()).hexdigest()}
            terms_path=root/"usage.json"
            sensitive = terms | {"reason": "Bearer synthetic-fixture"}
            terms_path.write_text(json.dumps(sensitive))
            self.cli("usage-reconcile", *target, "--terms", terms_path, "--source", source,
                     "--approved-digest", digest(sensitive), "--operation-id", str(uuid.uuid4()), success=False)
            terms_path.write_text(json.dumps(terms))
            options=["usage-reconcile",*target,"--terms",terms_path,"--source",source,
                     "--approved-digest",digest(terms),"--operation-id",str(uuid.uuid4())]
            receipt=self.cli(*options)
            self.assertEqual(self.cli(*options),receipt)
            row,=self.cli("usage-list",*target,"--all")["executions"]
            self.assertEqual(row["spent"]["tokens"],value+10)
            self.assertEqual(row["settledRevision"],row["g2Revision"])
            self.assertEqual(row["held"]["requests"],0)
        self.assertEqual(len(calls),1)
        self.assertEqual(len(row["history"]),2)
        history=self.cli("usage-history",*target,"--execution",row["execution"])["history"]
        self.assertEqual([entry["receipt"]["current"]["spent"]["tokens"] for entry in history],[30,31])
        self.assertEqual(history[1]["receipt"]["prior"],history[0]["receipt"]["current"])
        bad=terms | {"action":"g2-unsent","expectedG2Revision":row["g2Revision"]}
        del bad["input"],bad["output"]
        terms_path.write_text(json.dumps(bad))
        self.cli("usage-reconcile",*target,"--terms",terms_path,"--source",source,
                 "--approved-digest",digest(bad),"--operation-id",str(uuid.uuid4()),success=False)
        self.assertEqual(self.cli("usage-list",*target)["executions"],[])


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
