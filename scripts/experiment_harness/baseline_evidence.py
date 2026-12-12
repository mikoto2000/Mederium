"""Cross-check domain events against immutable ranges and committed revision chains."""
from collections import defaultdict
import hashlib

from . import artifacts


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


def verify(root, collected, events):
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
    chains=defaultdict(list)
    empty=hashlib.sha256(b"").hexdigest()
    for job,stored in collected["memory"].items():
        expected=jobs[job]
        facts=None
        before,after=[],[]
        for receipt in stored["capture"]["pages"]:
            page=artifacts.capture(root,receipt)
            current=page["jobFacts"]
            check(facts is None or facts==current,"MemoryEvidenceChanged")
            facts=current
            for row in page["entries"]:
                if row["kind"]=="Experience":
                    check(bool(row["eventId"]) and facts["firstTurn"]<=row["turn"]<=facts["lastTurn"],
                          "MemorySourceOutsideRange")
                if row["part"]==1 and row["kind"] in ("PreviousSummary","AfterSummary"):
                    (before if row["kind"]=="PreviousSummary" else after).append(row["sourceDigest"] or empty)
        check(facts is not None and facts["agentId"]==expected["agentId"] and facts["status"]==expected["status"]
              and facts["priorRevision"]==expected["sourceRevision"] and facts["through"]==expected["targetThroughTurn"]
              and facts["snapshotDigest"]==expected["snapshotDigest"], "MemoryEvidenceMismatch")
        if expected["status"]=="Committed":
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
