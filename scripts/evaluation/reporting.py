"""Read saved trial evidence and export evaluation reports."""

from scripts.experiment_harness.core import HarnessError, canonical
from scripts.experiment_harness.mederium import collected_events, verify_collected


def status(journal):
    state = journal.snapshot()
    return {"trialId": journal.trial, "experimentId": journal.plan["experimentId"],
            "definitionDigest": journal.plan_digest, "requestedControl": journal.control(),
            "pendingOperations": [request["operationId"] for request in journal.pending()]} | state


def report(journal):
    state = status(journal)
    phases = state["artifacts"]
    latest = phases.get(str(state["phase"] - 1), {})
    history = state["history"]
    elapsed = (state["finishedUtcMs"] - history[0]["utcMs"]) if history and "finishedUtcMs" in state else None
    complete = state["state"] == "Completed"
    verification = {}
    if complete:
        try:
            verify_collected(journal)
        except HarnessError as error:
            complete = False
            verification["materialsError"] = error.code
    for captured in phases.values():
        complete &= captured.get("public", {}).get("complete", True)
        for job in captured.get("memory", {}).values():
            complete &= job.get("capture", {}).get("complete", False)
    return state | verification | {"elapsedWallMs": elapsed, "evaluation": latest.get("evaluation"),
                    "resources": journal.plan["resources"], "materialsComplete": complete,
                    "plan": {"unit": journal.plan["unit"],
                             "targets": [phase["target"] for phase in journal.plan["phases"]],
                             "policy": journal.plan["policy"], "mode": journal.plan["mode"]}}

def export_events(journal, phase, destination):
    events = collected_events(journal, phase)
    with destination.open("xb") as output:
        for event in events.entries:
            output.write(canonical(event) + b"\n")
    return {"trialId": journal.trial, "eventCursor": events.cursor}


def export_report(journal, destination):
    value = report(journal)
    if destination:
        with destination.open("xb") as output:
            output.write(canonical(value) + b"\n")
    return value
