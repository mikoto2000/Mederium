"""Consume issuer-signed observations and renewals through the independent ledger CLI."""
import os
import time
import uuid
from types import SimpleNamespace

from .core import HarnessError, canonical, digest, identifier, read_json
from .https import allocation_control

MINUTE = 60000
HOUR = 60 * MINUTE


class MonitorStop(HarnessError):
    pass


def tick(now, state, owner_live, update, clock=None):
    """A single scheduled cycle. The supplied authority performs each mutation."""
    policy = state.get("managed") or {}
    deadline = policy.get("deadlineMs", 0)
    expiry = state["lease"]["validUntilMs"]
    if not owner_live or state["state"] != "Active":
        raise MonitorStop("ResourceOwnerLost")
    if now >= min(deadline, expiry):
        raise MonitorStop("ResourceExpired")
    previous = state["lease"].get("observation")
    if previous and (previous.get("status") != "current" or now >= previous["valid_until_ms"]
                     or now < previous["observed_ms"]):
        raise MonitorStop("MonitoringGap")
    if previous is None or now - previous["observed_ms"] >= MINUTE:
        state = update("observe")
    if clock is not None:
        now = clock()
    if now >= min(deadline, expiry):
        raise MonitorStop("ResourceExpired")
    observation = state["lease"].get("observation") or {}
    if not (observation.get("status") == "current"
            and observation["observed_ms"] <= now < observation["valid_until_ms"]
            <= min(deadline, observation["observed_ms"] + 3 * MINUTE)):
        raise MonitorStop("MonitoringGap")
    if expiry < deadline and expiry - now <= HOUR + MINUTE:
        state = update("renew")
        if clock is not None:
            now = clock()
        renewed = state["lease"]["validUntilMs"]
        if not expiry < renewed <= min(now + 6 * HOUR, deadline):
            raise MonitorStop("RenewalRejected")
    return state


def owner_alive(journal):
    if journal.snapshot()["state"] != "Running":
        return True
    try:
        with journal.owner():
            return False
    except HarnessError as error:
        if error.code != "AlreadyOwned":
            raise
        return True


def run(journal, args):
    lease = identifier(args.lease)
    phase = args.through_phase
    phases = journal.plan["phases"]
    if not 1 <= phase <= len(phases):
        raise MonitorStop("InvalidPhase")
    opts = phases[phase-1]["options"]
    resource = opts.get("httpsGrant", opts.get("fakeGrant", {})).get("resource", {})
    if resource != {"mode":"monitored-shared","allowMonitoringGap":False,"lease":lease}:
        raise MonitorStop("InvalidAllocation")
    inbox, outbox = args.inbox.resolve(strict=True), args.outbox.resolve(strict=True)
    if inbox == outbox or not (inbox.is_dir() and outbox.is_dir()):
        raise MonitorStop("InvalidIssuerMailbox")
    db = journal.db
    db.execute("CREATE TABLE IF NOT EXISTS monitor_stop (lease TEXT PRIMARY KEY, reason TEXT NOT NULL)")
    if db.execute("SELECT 1 FROM monitor_stop WHERE lease=?", (lease,)).fetchone():
        raise MonitorStop("MonitorLatched")
    def status():
        return allocation_control(journal,args,"allocationStatus",{"lease":lease})
    try:
        while True:
            started = time.monotonic()
            snapshot = journal.snapshot()
            if snapshot["phase"] >= phase or snapshot["state"] == "Completed":
                return {"state":"PhaseEnded","lease":lease}
            if snapshot["state"] in ("Stopped","Blocked","Interrupted") or (
                    snapshot["state"] == "Paused" and snapshot.get("stopReason") != "PhaseBoundary"):
                raise MonitorStop("CampaignHalted")
            state = status()
            if (not state.get("managed") or ("httpsGrant" in opts and
                    state["managed"].get("issuerPublicKey") != opts["httpsGrant"].get("issuerPublicKey"))):
                raise MonitorStop("SignedAuthorityRequired")

            def update(action):
                nonlocal state
                revision = state["revision"]
                operation = str(uuid.uuid5(uuid.UUID(lease),f"{revision}:{action}"))
                request = {"operationId":operation,"lease":lease,"experiment":journal.plan["experimentId"],
                           "trial":journal.trial,"expectedRevision":revision,"action":action}
                outgoing = outbox/(operation+".json")
                if not outgoing.exists():
                    staging = outbox/(operation+".tmp-"+str(uuid.uuid4()))
                    with staging.open("xb") as stream:
                        stream.write(canonical(request))
                        stream.flush()
                        os.fsync(stream.fileno())
                    os.replace(staging,outgoing)
                incoming = inbox/(operation+".json")
                cutoff = time.monotonic()+10
                while not incoming.is_file() and time.monotonic()<cutoff:
                    time.sleep(0.2)
                if not incoming.is_file():
                    raise MonitorStop("IssuerUnavailable")
                with incoming.open("rb") as stream:
                    raw=stream.read(16385)
                if len(raw)>16384:
                    raise MonitorStop("IssuerEvidenceInvalid")
                packet=read_json(raw)
                terms=packet["terms"]
                if (packet["operationId"]!=operation or any(terms.get(k)!=v for k,v in request.items()
                        if k!="operationId")):
                    raise MonitorStop("IssuerEvidenceMismatch")
                control=SimpleNamespace(worker=args.worker,operation_id=operation)
                payload={"terms":terms,"approvedTermsSha256":digest(terms),"sourceText":packet["sourceText"]}
                allocation_control(journal,control,"allocationUpdate",payload)
                state=status()
                if state["revision"]!=revision+1 or state["state"]!="Active":
                    raise MonitorStop("LeaseRevisionMismatch")
                return state

            # Read the clock after the issuer responds so evidence collected during the request is valid.
            now = time.time_ns()//1_000_000
            state = tick(now,state,owner_alive(journal),update,lambda: time.time_ns()//1_000_000)
            next_sample = state["lease"]["observation"]["observed_ms"] / 1000 + 60
            time.sleep(max(0.05,min(60,next_sample-time.time(),60-(time.monotonic()-started))))
    except (HarnessError, OSError, ValueError, KeyError, TypeError) as error:
        reason = error.code if isinstance(error,HarnessError) else "IssuerEvidenceUnavailable"
        with db:
            db.execute("INSERT OR IGNORE INTO monitor_stop VALUES(?,?)",(lease,reason))
            db.execute("UPDATE run SET command='pause' WHERE id=1 AND command IS NULL")
        raise MonitorStop(reason) from None
