"""Cross-check domain events against immutable ranges and committed revision chains."""
from collections import defaultdict
import hashlib
import sqlite3
from contextlib import closing

from . import artifacts
from .core import canonical


def reserve_page(db, label):
    """Reserve one 512 KiB page against the trial's 256 MiB capture allowance."""
    with db:
        db.execute("BEGIN IMMEDIATE")
        exists = db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='capture_reservations'").fetchone()
        if not exists:
            db.execute("CREATE TABLE capture_reservations(label TEXT PRIMARY KEY) STRICT")
            # Include pending and rejected captures from journals created before the explicit reservation table.
            db.execute("""INSERT INTO capture_reservations SELECT label FROM operations
                          WHERE json_extract(CAST(request AS TEXT), '$.method')='capturePage'""")
        if db.execute("SELECT 1 FROM capture_reservations WHERE label=?", (label,)).fetchone():
            return
        used = db.execute("SELECT count(*) FROM capture_reservations").fetchone()[0]
        artifacts.check(used < 512, "CaptureReservationExhausted")
        db.execute("INSERT INTO capture_reservations VALUES(?)", (label,))


# Sealed Phase 3a worker predating memorySourceManifest events.
LEGACY_BUILD = "581b2c9992dc480d5eefcfa45b0042ce4e7ff114ed7b71f919bfada154b49171"


def legacy_anchors(root, receipt, experiment, trial):
    manifest = artifacts.checkpoint(root, receipt, experiment, trial, receipt["completedTurns"])
    artifacts.check(manifest["compatibleBuild"] == LEGACY_BUILD, "FrozenMemorySourceMissing")
    path = root / "checkpoints" / receipt["artifactId"] / "state.sqlite"
    anchors = {}
    try:
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
            db.execute("PRAGMA query_only=ON")
            for job, context, original, rev, through, adopted, body in db.execute("""
                SELECT j.id,j.context_json,j.snapshot_hash,c.revision,c.through_turn,c.source_id,s.text
                FROM memory_jobs j JOIN experiment_committed_memory c ON c.job_id=j.id
                LEFT JOIN memory_sources s ON s.id=c.source_id WHERE j.status='Committed'
                AND c.agent_id=j.agent_id AND c.revision=j.expected_head_revision+1"""):
                turns = list(db.execute("SELECT turn_id,turn_number FROM memory_job_turns WHERE job_id=? ORDER BY turn_number", (job,)))
                snapshot = hashlib.sha256(b"[" + canonical(context) + b"," + canonical(turns) + b",[")
                group = hashlib.sha256()
                count = 0
                for key,kind,ordinal,event,turn,text in db.execute("""
                    SELECT id,kind,ordinal,event_id,turn_number,text FROM memory_sources
                    WHERE job_id=? AND kind IN ('PreviousSummary','Experience') ORDER BY ordinal,id""", (job,)):
                    artifacts.check(ordinal == count, "MemoryRevisionGap")
                    if count:
                        snapshot.update(b",")
                    snapshot.update(canonical([kind,event,turn,text]))
                    group.update(canonical([key,kind,ordinal,event,turn,hashlib.sha256(text.encode()).hexdigest()])+b"\n")
                    count += 1
                snapshot.update(b"]]")
                artifacts.check(snapshot.hexdigest()==original and (adopted is None or body is not None), "FrozenMemorySourceMismatch")
                group.update(canonical([job+":after","AfterSummary",2147483647,None,through,
                                         hashlib.sha256((body or "").encode()).hexdigest()])+b"\n")
                anchors[job] = dict(memoryJobId=job, snapshotDigest=original, revision=rev, adoptedSourceId=adopted,
                                    sourceCount=count+1, sourceDigest=group.hexdigest())
    except sqlite3.Error:
        raise artifacts.HarnessError("LegacyCheckpointUnreadable") from None
    return anchors


def verify(root, collected, events, legacy=None):
    check = artifacts.check
    payloads = [(e["kind"],e["payload"]) for e in events]
    normal = {p["turnId"]: p["completedTurns"] for kind,p in payloads if kind=="mederium.turnCommitted"}
    if "public" in collected:
        receipts=collected["public"]["pages"]
        scope=receipts[0]["scope"]
        wanted={p["eventId"] for kind,p in payloads if kind=="mederium.timelineEvent" and p["visibility"]=="Place"
                and scope["fromCompletedTurns"] < normal.get(p["turnId"],0) <= scope["completedTurns"]}
        actual=set()
        for receipt in receipts:
            page=artifacts.capture(root,receipt)
            for row in page["entries"]:
                if row["part"]==1:
                    check(row["sourceId"] not in actual,"DuplicatePublicEvent")
                    actual.add(row["sourceId"])
        check(actual==wanted,"PublicCoverageMismatch")
    if "memory" not in collected:
        return
    jobs={p["memoryJobId"]:p for kind,p in payloads if kind=="mederium.memoryStatus"}
    check(jobs.keys()==collected["memory"].keys(),"MemoryCoverageMismatch")
    anchors = {p["memoryJobId"]:p for kind,p in payloads if kind=="mederium.memorySourceManifest"}
    old_format = not anchors and legacy is not None and any(j["status"]=="Committed" for j in jobs.values())
    if old_format:
        anchors = legacy()
    chains=defaultdict(list)
    empty=hashlib.sha256(b"").hexdigest()
    for job,stored in collected["memory"].items():
        expected=jobs[job]
        facts=None
        before,after=[],[]
        source_count = 0
        source_set = hashlib.sha256()
        chunk_identity = None
        whole = None
        for receipt in stored["capture"]["pages"]:
            page=artifacts.capture(root,receipt)
            current=page["jobFacts"]
            check(facts is None or facts==current,"MemoryEvidenceChanged")
            facts=current
            for row in page["entries"]:
                identity = [row[k] for k in ("sourceId", "kind", "sourceSequence", "eventId", "turn")]
                if row["part"] == 1:
                    whole = hashlib.sha256()
                    chunk_identity = identity
                check(whole is not None and identity == chunk_identity and isinstance(row["text"],str),
                      "MemoryFragmentMismatch")
                whole.update(row["text"].encode("utf-8"))
                if row["part"] == row["parts"]:
                    source_set.update(canonical(identity + [whole.hexdigest()]) + b"\n")
                    source_count += 1
                    whole = None
                if row["kind"]=="Experience":
                    check(bool(row["eventId"]) and facts["firstTurn"]<=row["turn"]<=facts["lastTurn"],
                          "MemorySourceOutsideRange")
                if row["part"]==1 and row["kind"] in ("PreviousSummary","AfterSummary"):
                    (before if row["kind"]=="PreviousSummary" else after).append(row["sourceDigest"] or empty)
        check(facts is not None and facts["agentId"]==expected["agentId"] and facts["status"]==expected["status"]
              and facts["priorRevision"]==expected["sourceRevision"] and facts["through"]==expected["targetThroughTurn"]
              and facts["snapshotDigest"]==expected["snapshotDigest"], "MemoryEvidenceMismatch")
        if expected["status"]=="Committed":
            anchor = anchors.get(job)
            check(anchor is not None and whole is None and anchor["snapshotDigest"] == facts["snapshotDigest"]
                  and (old_format or ("adoptedSourceId" in facts and facts["adoptedSourceId"] == anchor.get("adoptedSourceId")))
                  and anchor["revision"] == facts["revision"] and anchor["sourceCount"] == source_count
                  and anchor["sourceDigest"] == source_set.hexdigest(), "FrozenMemorySourceMismatch")
            check(len(before)<=1 and len(after)==1 and facts["revision"]==facts["priorRevision"]+1,
                  "MemoryCommitMismatch")
            chains[facts["agentId"]].append((facts["revision"],before[0] if before else empty,after[0]))
        else:
            check(not after and facts["revision"] is None,"UncommittedSummary")
    for revisions in chains.values():
        previous=empty
        for n,(revision,before,after) in enumerate(sorted(revisions),1):
            check(n==revision and previous==before,"MemoryRevisionGap")
            previous=after
