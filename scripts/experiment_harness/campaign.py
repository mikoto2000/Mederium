"""Drive a frozen, serial plan through a product adapter."""

import time

from .core import HarnessError, Policy


def run_campaign(journal, adapter, action):
    snapshot = journal.snapshot()
    state = snapshot["state"]
    if state in ("Completed", "Stopped", "Blocked"):
        raise HarnessError("TrialTerminal")
    if action == "start" and state != "Initialized":
        raise HarnessError("ResumeRequired")
    if action == "resume" and state == "Initialized":
        raise HarnessError("StartRequired")
    now = time.time_ns() // 1_000_000
    history = snapshot["history"] + [{"action": action, "utcMs": now}]
    snapshot = journal.save(state="Running", history=history, stopReason=None)
    try:
        adapter.initialize()
        return _drive(journal, adapter, snapshot, action == "resume")
    except HarnessError as error:
        interrupted = error.code in ("TransportClosed", "ResponseTimeout", "WriteTimeout",
                                     "WorkerLaunchFailed", "WorkerExitFailed")
        journal.save(state="Interrupted" if interrupted else "Blocked", stopReason=error.code)
        raise


def _drive(journal, adapter, snapshot, recover_interruption):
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
        snapshot = journal.save(phase=index + 1, progress=progress, attempt=0, registered=False,
                                advanceMethod="advance",
                                completedPhases=snapshot["completedPhases"] + [index],
                                artifacts=snapshot["artifacts"] | {str(index): artifacts})
        command = journal.control()
        if command is not None:
            snapshot = journal.save(state="Stopped" if command == "stop" else "Paused",
                                    stopReason=command, clear_control=True)
            return snapshot
    return journal.save(state="Completed", finishedUtcMs=time.time_ns() // 1_000_000)
