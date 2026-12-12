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
            committed = {job for job, in cp.execute("SELECT job_id FROM experiment_committed_memory")}
            assert committed and committed == {job for job, facts in final["memory"].items() if facts["status"] == "Committed"}
            public = cp.execute("""SELECT count(*) FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
                                 WHERE e.visibility='Place' AND t.outcome IN ('silent','spoken')""").fetchone()[0]
            assert public == sum(p["public"]["rows"] for p in phases.values())
            leases = {p["options"]["fakeGrant"]["resource"]["lease"] for p in journal.plan["phases"]}
            assert len(leases)==2 and all(ledger.execute("SELECT state FROM lease_states WHERE id=?",(key,)).fetchone()==("Released",) for key in leases)
            manifests = [job for job, in cp.execute(
                "SELECT json_extract(payload,'$.memoryJobId') FROM experiment_events WHERE kind='mederium.memorySourceManifest'")]
            expected_manifests = set() if checkpoints[-1]["compatibleBuild"] == LEGACY_BUILD else committed
            assert len(manifests) == len(expected_manifests) and set(manifests) == expected_manifests
        # Reseal the entire cursor chain after removing one internal source from the synthetic capture.
        state = journal.snapshot()
        job, original = next((job, facts["capture"]["pages"]) for job, facts in phases["0"]["memory"].items()
                             if facts["status"] == "Committed" and facts["capture"]["kinds"].get("Experience", 0) > 1)
        pages = [artifacts.capture(root, receipt) for receipt in original]
        page, index = next((page, i) for page in reversed(pages) for i, entry in enumerate(page["entries"])
                           if entry["cursor"] > 1 and entry["kind"] == "Experience" and len(page["entries"]) > 1)
        del page["entries"][index]
        group = artifacts.CaptureSet(pages[0]["scope"])
        replacements = []
        read = artifacts.capture
        with TemporaryDirectory() as temp:
            copied = Path(temp)
            (copied/"captures").mkdir()
            for page, receipt in zip(pages, original, strict=True):
                page["sourceCount"] -= 1
                page["after"] = group.cursor
                for cursor, entry in enumerate(page["entries"], group.cursor + 1):
                    entry["cursor"] = cursor
                page["nextCursor"] = group.cursor + len(page["entries"])
                group.add(page)
                raw = canonical(page)
                replacements.append({k: hashlib.sha256(raw).hexdigest() if k == "digest" else page[k] for k in receipt})
                (copied/"captures"/(receipt["artifactId"]+".json")).write_bytes(raw)
            assert group.complete
            for phase in state["artifacts"].values():
                capture = phase["memory"][job]["capture"]
                capture["pages"] = replacements
                capture["rows"] -= 1
            def read_page(directory, ref):
                return read(copied if ref in replacements else directory, ref)
            with patch.object(journal,"snapshot",return_value=state), patch.object(artifacts,"capture",side_effect=read_page):
                rejected = report(journal)
        assert not rejected["materialsComplete"] and rejected["materialsError"]=="FrozenMemorySourceMismatch"
        return dict(trial=trial, definitionDigest=journal.plan_digest, checkpoints=checkpoints,
                    observations=len(observations), jobs=[len(p["memory"]) for p in phases.values()],
                    pages=len(captures), pageBytes=sum((root/"captures"/(k+".json")).stat().st_size for k in captures),
                    public=public, sources=source_kinds, nativeManifests=len(manifests),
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
        with readonly(directory/"run.sqlite") as db:
            snapshot = json.loads(db.execute("SELECT snapshot FROM run").fetchone()[0])
        parent = {job for job, facts in snapshot["artifacts"]["1"]["memory"].items() if facts["status"] == "Committed"}
        assert parent and len(jobs) == len(parent) and {m["memoryJobId"] for m in jobs} == parent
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
