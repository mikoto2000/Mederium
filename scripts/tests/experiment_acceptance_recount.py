"""Read-only recount of a completed three-resident Fake trial, with one in-memory fault."""
import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory
import time
import uuid
from unittest.mock import patch

from scripts.experiment_harness import artifacts
from scripts.experiment_harness.__main__ import report
from scripts.experiment_harness.baseline_evidence import LEGACY_BUILD
from scripts.experiment_harness.core import Journal, canonical, digest
from scripts.experiment_harness.mederium import trial_root


def readonly(path):
    return closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True))


def audit(directory, trial):
    journal = Journal(directory / "run.sqlite")
    with readonly(journal.path) as db:
        db.execute("PRAGMA query_only=ON")
        journal.db = db
        definition, journal.plan_digest, journal.trial = db.execute("SELECT definition,digest,trial FROM run").fetchone()
        journal.plan = json.loads(definition)
        assert journal.plan["mode"] == "fake" and journal.trial == trial
        assert digest(json.loads((directory/"plan.json").read_bytes())) == journal.plan_digest
        complete = report(journal)
        assert complete["materialsComplete"], complete.get("materialsError")
        root = trial_root(journal.plan["experimentId"]) / trial
        phases = complete["artifacts"]
        captures = {r["artifactId"]:r for p in phases.values() for c in
                    [p["public"], *(j["capture"] for j in p["memory"].values())] for r in c["pages"]}
        checkpoints = []
        observations = {complete["initialObservation"]["artifactId"]}
        observations.update(r["artifactId"] for p in phases.values() for r in p["observations"])
        observations.update(phases["2"]["conditionChange"][k]["artifactId"] for k in ("before-change","after-change"))
        assert len(observations) == 27
        for index in ("1","2"):
            r = phases[index]["checkpoint"]
            manifest = artifacts.checkpoint(root,r,journal.plan["experimentId"],trial,r["completedTurns"])
            checkpoints.append(dict(turn=r["completedTurns"], **manifest["files"][0],
                                    compatibleBuild=manifest["compatibleBuild"]))
        final = phases["2"]
        with readonly(root/"checkpoints"/final["checkpoint"]["artifactId"]/"state.sqlite") as cp, readonly(
                root.parents[3]/"admission"/"budget-v1.sqlite") as ledger:
            expected = dict(cp.execute("SELECT execution_id,total FROM resource_usage_facts"))
            assert expected == dict(ledger.execute("SELECT execution,tokens FROM reservations WHERE trial=?",(trial,)))
            source_kinds = dict(cp.execute("SELECT kind,count(*) FROM memory_sources WHERE kind IN ('Experience','PreviousSummary') GROUP BY kind"))
            assert cp.execute("SELECT count(*) FROM experiment_committed_memory").fetchone()[0] == len(final["memory"]) == 75
            public = cp.execute("""SELECT count(*) FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
                                 WHERE e.visibility='Place' AND t.outcome IN ('silent','spoken')""").fetchone()[0]
            assert public == sum(p["public"]["rows"] for p in phases.values())
            leases = {p["options"]["fakeGrant"]["resource"]["lease"] for p in journal.plan["phases"]}
            assert len(leases)==2 and all(ledger.execute("SELECT state FROM lease_states WHERE id=?",(key,)).fetchone()==("Released",) for key in leases)
            manifests = cp.execute("SELECT count(*) FROM experiment_events WHERE kind='mederium.memorySourceManifest'").fetchone()[0]
            assert manifests == (0 if checkpoints[-1]["compatibleBuild"] == LEGACY_BUILD else 75)
        # Omit an internal experience; reseal page, receipt and both cursor/count summaries.
        # The original job/event anchors, approval and checkpoint remain untouched.
        state = journal.snapshot()
        job = next(iter(state["artifacts"]["0"]["memory"]))
        original = state["artifacts"]["0"]["memory"][job]["capture"]["pages"]
        assert len(original)==1
        receipt = original[0]
        page = artifacts.capture(root,receipt)
        del page["entries"][next(i for i,row in enumerate(page["entries"]) if i>0 and row["kind"]=="Experience")]
        for i,row in enumerate(page["entries"],1):
            row["cursor"] = i
        page["sourceCount"] -= 1
        page["nextCursor"] -= 1
        group = artifacts.CaptureSet(page["scope"])
        group.add(page)
        assert group.complete
        raw = canonical(page)
        substituted = {k:(hashlib.sha256(raw).hexdigest() if k=="digest" else page[k]) for k in receipt}
        for phase in state["artifacts"].values():
            capture = phase["memory"][job]["capture"]
            capture["pages"] = [substituted]
            capture["rows"] -= 1
        read = artifacts.capture
        with TemporaryDirectory() as temp:
            copied = Path(temp)
            (copied/"captures").mkdir()
            (copied/"captures"/(receipt["artifactId"]+".json")).write_bytes(raw)
            def read_page(directory, ref):
                return read(copied if ref==substituted else directory, ref)
            with patch.object(journal,"snapshot",return_value=state), patch.object(artifacts,"capture",side_effect=read_page):
                rejected = report(journal)
        assert not rejected["materialsComplete"] and rejected["materialsError"]=="FrozenMemorySourceMismatch"
        return dict(trial=trial, definitionDigest=journal.plan_digest, checkpoints=checkpoints,
                    observations=len(observations), jobs=[len(p["memory"]) for p in phases.values()],
                    pages=len(captures), pageBytes=sum((root/"captures"/(k+".json")).stat().st_size for k in captures),
                    public=public, sources=source_kinds, nativeManifests=manifests,
                    usageReconciled=len(expected), tokens=sum(expected.values()), budget=complete["budget"],
                    released=len(leases), resealedPageRejection=rejected["materialsError"])


def verify_fork(directory, worker, destination):
    """Check Native restore and re-capture one inherited job, without acquiring any lease."""
    from scripts.experiment_harness.__main__ import execute, parse_args
    from scripts.experiment_harness.mederium import Mederium
    from scripts.experiment_harness import baseline_evidence
    candidate = json.loads((directory/"plan.json").read_bytes())
    assert candidate["mode"]=="fake"
    destination.mkdir()
    grant = candidate["phases"][2]["options"]["fakeGrant"]
    grant["id"], grant["resource"]["lease"] = str(uuid.uuid4()), str(uuid.uuid4())
    candidate["phases"][2]["change"]["approvalRef"] = grant["id"]
    plan = destination/"plan.json"
    plan.write_bytes(canonical(candidate))
    journal_path = destination/"fork.sqlite"
    result = execute(parse_args(["fork",str(directory/"run.sqlite"),str(journal_path),"--worker",str(worker),
                                 "--definition",str(plan),"--phase","2"]))
    assert result["progress"]==500 and result["state"]=="Paused"
    with Journal(journal_path) as journal, journal.owner(), Mederium(journal,worker) as adapter:
        state=adapter.status()
        assert state["readyStopped"] and not state["runIntent"] and state["completedTurns"]==500
        events=adapter._events(2).entries
        jobs=[e["payload"] for e in events if e["kind"]=="mederium.memorySourceManifest"]
        assert len(jobs)==60
        job=next(j["memoryJobId"] for j in jobs if j["revision"]==1)
        scope={"kind":"memory","jobId":job,"formatVersion":2}
        adapter.collection_deadline=time.monotonic()+900
        collected=adapter._capture(2,scope,candidate["phases"][2]["options"]["capture"]["approvalRef"])
        related=[e for e in events if e["payload"].get("memoryJobId")==job]
        baseline_evidence.verify(adapter.root,{"memory":{job:{"capture":collected}}},related)
    return dict(trial=result["trialId"], restored=500, inheritedManifests=len(jobs), recapturedJob=job)


if __name__=="__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",type=Path)
    parser.add_argument("trial")
    parser.add_argument("--fork-worker",type=Path)
    parser.add_argument("--fork-directory",type=Path)
    args = parser.parse_args()
    if bool(args.fork_worker)!=bool(args.fork_directory):
        parser.error("supply both fork options")
    directory=args.directory.resolve()
    result=audit(directory,args.trial)
    if args.fork_worker:
        result["fork"]=verify_fork(directory,args.fork_worker.resolve(),args.fork_directory.resolve())
    print(json.dumps(result,indent=2))
