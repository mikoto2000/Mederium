"""Run using python -m scripts.experiment_harness from the repository root."""

import argparse
import hashlib
import json
import sqlite3
import sys
from pathlib import Path

from .campaign import run_campaign
from .core import HarnessError, Journal, canonical, digest, identifier, read_json, validate
from .mederium import check_worker_contract, Mederium, collected_events, validate_mederium, verify_collected


def load_plan(path):
    try:
        with Path(path).open("rb") as stream:
            raw = stream.read(1024 * 1024 + 1)
        if len(raw) > 1024 * 1024:
            raise HarnessError("DefinitionTooLarge")
        plan = validate(read_json(raw))
        estimates = validate_mederium(plan.value)
    except (ValueError, RecursionError):
        raise HarnessError("InvalidDefinition") from None
    return plan, estimates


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


def parse_args(argv):
    parser = argparse.ArgumentParser(description="Run isolated Mederium experiments")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("validate").add_argument("definition", type=Path)
    init = commands.add_parser("init")
    init.add_argument("definition", type=Path)
    init.add_argument("journal", type=Path)
    for command in ("start", "resume", "status", "pause", "stop", "artifacts", "events", "report", "fork"):
        subcommand = commands.add_parser(command)
        subcommand.add_argument("journal", type=Path)
        if command in ("start","resume"):
            subcommand.add_argument("--through-phase", type=int)
        if command in ("start", "resume", "fork"):
            subcommand.add_argument("--worker", required=True, type=Path)
        if command == "report":
            subcommand.add_argument("--output", type=Path)
        if command == "events":
            subcommand.add_argument("--phase", required=True, type=int)
            subcommand.add_argument("--output", required=True, type=Path)
        if command == "fork":
            subcommand.add_argument("destination", type=Path)
            subcommand.add_argument("--phase", required=True, type=int)
            subcommand.add_argument("--definition", type=Path)
    for name in ("prepare", "https-configuration", "approve-route", "credential-set", "credential-revoke"):
        cmd = commands.add_parser(name)
        cmd.add_argument("journal", type=Path)
        cmd.add_argument("--worker", required=True, type=Path)
        if name != "prepare":
            cmd.add_argument("--profile", required=True)
        if name.startswith("credential-"):
            cmd.add_argument("--revision", required=True, type=int)
            cmd.add_argument("--operation-id", required=True)
        if name == "credential-set":
            cmd.add_argument("--secret-stdin", action="store_true")
    for name in ("approval-preview", "authorize-https", "preflight", "connection-test", "fixed-summary"):
        cmd = commands.add_parser(name)
        cmd.add_argument("journal", type=Path)
        cmd.add_argument("--phase", required=True, type=int)
        if name != "approval-preview":
            cmd.add_argument("--worker", required=True, type=Path)
        if name in ("connection-test", "fixed-summary"):
            cmd.add_argument("--operation-id", required=True)
        if name in ("approval-preview", "authorize-https"):
            cmd.add_argument("--allocation", required=True, type=Path)
        if name == "authorize-https":
            cmd.add_argument("--approved-digest", required=True)
    budget = commands.add_parser("budget-status")
    budget.add_argument("journal", type=Path)
    budget.add_argument("--worker", required=True, type=Path)
    history = commands.add_parser("usage-history")
    history.add_argument("journal", type=Path)
    history.add_argument("--worker", required=True, type=Path)
    history.add_argument("--execution", required=True)
    history.add_argument("--after", type=int, default=0)
    usage = commands.add_parser("usage-list")
    usage.add_argument("journal", type=Path)
    usage.add_argument("--worker", required=True, type=Path)
    usage.add_argument("--all", action="store_true")
    usage.add_argument("--after")
    monitor = commands.add_parser("monitor-allocation")
    monitor.add_argument("journal", type=Path)
    monitor.add_argument("--worker", required=True, type=Path)
    monitor.add_argument("--lease", required=True)
    monitor.add_argument("--inbox", required=True, type=Path)
    monitor.add_argument("--outbox", required=True, type=Path)
    monitor.add_argument("--through-phase", required=True, type=int)
    status = commands.add_parser("allocation-status")
    status.add_argument("journal", type=Path)
    status.add_argument("--worker", required=True, type=Path)
    status.add_argument("--lease", required=True)
    for name in ("register-pricing", "register-allocation", "allocation-update", "usage-reconcile"):
        pricing = commands.add_parser(name)
        pricing.add_argument("journal", type=Path)
        pricing.add_argument("--worker", required=True, type=Path)
        if name in ("allocation-update", "usage-reconcile"):
            pricing.add_argument("--operation-id", required=True)
        pricing.add_argument("--terms", required=True, type=Path)
        pricing.add_argument("--source", required=True, type=Path)
        pricing.add_argument("--approved-digest", required=True)
    return parser.parse_args(argv)


def execute(args):
    command = args.command
    if command in ("validate", "init"):
        plan, estimates = load_plan(args.definition)
        if command == "validate":
            return {"valid": True, "digest": plan.digest, "capacity": estimates}
        with Journal.create(args.journal, plan) as journal:
            return status(journal)
    with Journal(args.journal) as journal:
        if command == "status":
            return status(journal)
        if command == "artifacts":
            return verify_collected(journal)
        if command == "events":
            events = collected_events(journal, args.phase - 1)
            with args.output.open("xb") as output:
                for event in events.entries:
                    output.write(canonical(event) + b"\n")
            return {"trialId": journal.trial, "eventCursor": events.cursor}
        if command == "report":
            value = report(journal)
            if args.output:
                with args.output.open("xb") as output:
                    output.write(canonical(value) + b"\n")
            return value
        if command in ("pause", "stop"):
            if journal.snapshot()["state"] != "Running":
                raise HarnessError("TrialNotRunning")
            journal.request_control(command)
            return {"state": "ControlRequested", "action": command, "trialId": journal.trial}
        plan = validate(journal.plan)
        validate_mederium(plan.value)
        if getattr(args, "worker", None):
            check_worker_contract(args.worker)
        if command in ("prepare", "https-configuration", "approve-route", "credential-set", "credential-revoke", "approval-preview", "authorize-https", "preflight", "connection-test", "fixed-summary"):
            from .https import configure
            with journal.owner():
                return configure(command, journal, args)
        if command == "budget-status":
            with journal.owner(), Mederium(journal, args.worker) as adapter:
                return adapter.ask("budgetStatus", {})["result"]
        if command == "usage-history":
            with journal.owner(), Mederium(journal, args.worker) as adapter:
                return adapter.ask("usageHistory", {"execution": identifier(args.execution), "after": args.after})["result"]
        if command == "usage-list":
            with journal.owner(), Mederium(journal, args.worker) as adapter:
                return adapter.ask("usageList", {"all": args.all, "after": args.after})["result"]
        if command == "monitor-allocation":
            from .monitor import run
            return run(journal, args)
        if command == "allocation-status":
            from .https import allocation_control
            return allocation_control(journal, args, "allocationStatus", {"lease": identifier(args.lease)})
        if command in ("register-pricing", "register-allocation", "allocation-update", "usage-reconcile"):
            payload = reviewed_evidence(args, plan.value["experimentId"])
            if command == "usage-reconcile":
                with journal.owner(), Mederium(journal, args.worker) as adapter:
                    request = adapter._request("usageReconcile", payload)
                    request["operationId"] = identifier(args.operation_id)
                    adapter.pipe.send(request)
                    return adapter._completed(adapter._receipt())["result"]
            if command == "allocation-update":
                from .https import allocation_control
                return allocation_control(journal, args, "allocationUpdate", payload)
            with journal.owner(), Mederium(journal, args.worker) as adapter:
                adapter.initialize()
                method = "registerPricingEvidence" if command == "register-pricing" else "registerAllocation"
                return adapter.ask(method, payload)["result"]
        if command == "fork":
            return fork(journal, plan, args)
        with journal.owner():
            state = journal.snapshot()["state"]
            if state in ("Completed", "Stopped", "Blocked"):
                raise HarnessError("TrialTerminal")
            if command == "start" and state != "Initialized":
                raise HarnessError("ResumeRequired")
            if command == "resume" and state == "Initialized":
                raise HarnessError("StartRequired")
            with Mederium(journal, args.worker) as adapter:
                run_campaign(journal, adapter, command, args.through_phase)
                return status(journal)


def reviewed_evidence(args, experiment):
    pricing = args.command == "register-pricing"
    error = "PricingEvidenceRejected" if pricing else "EvidenceMismatch"
    with args.terms.open("rb") as stream:
        encoded = stream.read(32769)
    with args.source.open("rb") as stream:
        source = stream.read(262145)
    if len(encoded) > 32768 or len(source) > 262144:
        raise HarnessError(error)
    try:
        terms = read_json(encoded)
        text = source.decode("utf-8")
        if args.command == "register-allocation":
            facts = terms["lease"]
            primary = facts["allocationProofSha256"]
        else:
            facts = terms
            primary = terms["pricing"]["evidenceSha256"] if pricing else terms["sourceSha256"]
        if (digest(terms) != args.approved_digest or facts["experiment"] != experiment
                or primary != hashlib.sha256(source).hexdigest()):
            raise HarnessError(error)
    except (ValueError, KeyError, TypeError, RecursionError):
        raise HarnessError(error) from None
    return {"terms": terms, "sourceText": text, "approvedTermsSha256": args.approved_digest}


def fork(source, plan, args):
    index = args.phase - 1
    state = source.snapshot()
    phase = state["artifacts"].get(str(index), {})
    if index < 0 or index not in state["completedPhases"] or "checkpoint" not in phase:
        raise HarnessError("CheckpointRequired")
    receipt = phase["checkpoint"]
    lineage = {"sourceTrialId": source.trial, "checkpoint": receipt, "phase": args.phase,
               "sourceDefinitionDigest": source.plan_digest}
    if args.definition:
        candidate, _ = load_plan(args.definition)
        old, new = plan.value, candidate.value
        for definition in (old, new):
            for marked in definition["phases"]:
                managed = "resource" in marked.get("options", {}).get("fakeGrant", {})
                marked.get("options", {}).pop("fakeGrant", None)
                marked.get("options", {}).pop("httpsGrant", None)
                if (definition["mode"] == "https" or managed) and "change" in marked:
                    marked["change"].pop("approvalRef", None)
        if old != new:
            raise HarnessError("ForkDefinitionMismatch")
        for before, after in zip(plan.value["phases"][args.phase:],
                                 candidate.value["phases"][args.phase:], strict=True):
            key = "httpsGrant" if plan.value["mode"] == "https" else "fakeGrant"
            prior = before.get("options", {}).get(key)
            renewed = after.get("options", {}).get(key)
            if prior and (not renewed or renewed["id"] == prior["id"]):
                raise HarnessError("NewBudgetApprovalRequired")
        plan = candidate
    elif any({"fakeGrant", "httpsGrant"} & phase.get("options", {}).keys() for phase in plan.value["phases"][args.phase:]):
        raise HarnessError("NewBudgetApprovalRequired")
    with Journal.create(args.destination, plan, lineage=lineage) as journal, journal.owner():
        journal.save(state="Paused", phase=args.phase, progress=receipt["completedTurns"])
        with Mederium(journal, args.worker) as adapter:
            adapter.initialize()
        return status(journal)


def main(argv=None):
    args = parse_args(argv)
    try:
        value = execute(args)
    except HarnessError as error:
        sys.stdout.buffer.write(canonical({"error": error.code}) + b"\n")
        return 3
    except (OSError, sqlite3.Error):
        sys.stdout.buffer.write(b'{"error":"LocalIO"}\n')
        return 4
    sys.stdout.buffer.write(canonical(value) + b"\n")
    if args.command in ("start", "resume") and value["state"] in ("Blocked", "Interrupted"):
        return 5
    return 0


if __name__ == "__main__":
    sys.exit(main())
