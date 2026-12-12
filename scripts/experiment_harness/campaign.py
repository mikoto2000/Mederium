"""Drive a frozen, serial plan through a product adapter."""

import time

from .core import HarnessError, Policy


def run_campaign(journal, adapter, action, through_phase=None):
    snapshot = journal.snapshot()
    if through_phase is not None and not snapshot["phase"] < through_phase <= len(journal.plan["phases"]):
        raise HarnessError("InvalidPhase")
    pending_boundary = snapshot.get("throughPhase")
    if pending_boundary is not None:
        through_phase = min(pending_boundary, through_phase) if through_phase is not None else pending_boundary
    state = snapshot["state"]
    if state in ("Completed", "Stopped", "Blocked"):
        raise HarnessError("TrialTerminal")
    if action == "start" and state != "Initialized":
        raise HarnessError("ResumeRequired")
    if action == "resume" and state == "Initialized":
        raise HarnessError("StartRequired")
    if journal.plan.get("setup", {}).get("baselineEvidence"):
        from .monitor import stop_marker
        if stop_marker(journal).exists():
            raise HarnessError("MonitorLatched")
        if journal.db.execute("SELECT 1 FROM sqlite_master WHERE name='monitor_stop'").fetchone() and journal.db.execute("SELECT 1 FROM monitor_stop LIMIT 1").fetchone():
            raise HarnessError("MonitorLatched")
    now = time.time_ns() // 1_000_000
    history = snapshot["history"] + [{"action": action, "utcMs": now}]
    snapshot = journal.save(state="Running", history=history, stopReason=None, throughPhase=through_phase)
    try:
        adapter.initialize()
        return _drive(journal, adapter, snapshot, action == "resume", through_phase)
    except HarnessError as error:
        interrupted = error.code in ("TransportClosed", "ResponseTimeout", "WriteTimeout",
                                     "WorkerLaunchFailed", "WorkerExitFailed")
        missing = {}
        if journal.plan.get("setup", {}).get("baselineEvidence"):
            saved=journal.snapshot()
            last=saved.get("initialObservation")
            for phase in saved.get("completedPhases", []):
                receipts=saved["artifacts"][str(phase)].get("observations", [])
                if receipts:
                    last=receipts[-1]
            missing["interruptedEvidence"]={"missingReason":error.code, "lastVerifiedObservation":last,
                                            "recoverability":"InspectDurableWorkerReceiptsBeforeExplicitResume"}
        journal.save(state="Interrupted" if interrupted else "Blocked", stopReason=error.code, **missing)
        raise


def _drive(journal, adapter, snapshot, recover_interruption, through_phase):
    policy = Policy(journal.plan["policy"], snapshot["anomalies"])
    phases = journal.plan["phases"]
    for index in range(snapshot["phase"], len(phases)):
        phase = phases[index]
        attempt = snapshot.get("attempt", 0)
        method = snapshot.get("advanceMethod", "advance")
        registered = snapshot.get("registered", False)
        if "change" in phase:
            adapter.change(index, phase["change"])
        while True:
            outcome = adapter.advance(index, attempt, phase, method, registered)
            progress = outcome["progress"]
            if type(progress) is not int or progress < snapshot["progress"] or progress > phase["target"]:
                raise HarnessError("ProgressMismatch")
            reason = outcome["reason"]
            if not outcome["ready"]:
                policy.record(outcome.get("anomaly"), outcome.get("classification"), progress)
                return journal.save(state="Blocked", progress=progress, stopReason=reason,
                                    anomalies=policy.records)
            if reason == "target" and progress == phase["target"]:
                break
            attempt += 1
            registered = True
            if reason in ("interrupted", "pause", "stop"):
                state = {"interrupted": "Interrupted", "pause": "Paused", "stop": "Stopped"}[reason]
                snapshot = journal.save(state=state, attempt=attempt, advanceMethod="resume",
                                        registered=True, progress=progress, stopReason=reason,
                                        clear_control=True)
                if reason == "interrupted" and recover_interruption:
                    recover_interruption = False
                    method = "resume"
                    journal.save(state="Running", stopReason=None)
                    continue
                return snapshot
            if reason != "anomaly" or not policy.record(outcome.get("anomaly"),
                                                        outcome.get("classification"), progress):
                return journal.save(state="Blocked", progress=progress,
                                    stopReason=outcome.get("stopCode", reason),
                                    anomalies=policy.records)
            method = "advance"
            snapshot = journal.save(attempt=attempt, advanceMethod=method, registered=True,
                                    progress=progress, anomalies=policy.records)
        artifacts = adapter.collect(index, phase)
        at_boundary = through_phase == index + 1 < len(phases)
        boundary = {"state": "Paused", "stopReason": "PhaseBoundary", "throughPhase": None} if at_boundary else {}
        snapshot = journal.save(**boundary, phase=index + 1, progress=progress, attempt=0, registered=False,
                                advanceMethod="advance",
                                completedPhases=snapshot["completedPhases"] + [index],
                                artifacts=snapshot["artifacts"] | {str(index): artifacts})
        command = journal.control()
        if command is not None:
            snapshot = journal.save(state="Stopped" if command == "stop" else "Paused",
                                    stopReason=command, clear_control=True)
            return snapshot
        if at_boundary:
            return snapshot
    return journal.save(state="Completed", throughPhase=None, finishedUtcMs=time.time_ns() // 1_000_000)
