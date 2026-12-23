"""Run using python -m scripts.experiment_harness from the repository root."""

import argparse
import hashlib
import os
import sqlite3
import sys
from contextlib import ExitStack
from pathlib import Path

from scripts.evaluation.reporting import export_events, export_report, report as report, status

from .campaign import run_campaign
from .core import HarnessError, Journal, canonical, digest, identifier, plan_record_path, read_json, validate
from .file_pin import sqlite_sidecars
from .storage_root import StorageRoot, root_argument, scoped_file
from .mederium import check_worker_contract, collected_events, Mederium, validate_mederium, verify_collected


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


def worker_argument(command, *, required=True):
    command.add_argument("--worker", required=required, type=Path)
    command.add_argument("--worker-approval", type=Path)
    command.add_argument("--worker-record", type=Path, default=os.environ.get("MEDERIUM_WORKER_RECORD"))


def parse_args(argv):
    parser = argparse.ArgumentParser(description="Run isolated Mederium experiments")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("validate").add_argument("definition", type=Path)
    init = commands.add_parser("init")
    init.add_argument("definition", type=Path)
    init.add_argument("journal", type=Path)
    worker_argument(init, required=False)
    init.add_argument("--managed", action="store_true", default=bool(os.environ.get("MEDERIUM_WORKER_RECORD")))
    for command in ("start", "resume", "status", "pause", "stop", "artifacts", "events", "report", "fork"):
        subcommand = commands.add_parser(command)
        subcommand.add_argument("journal", type=Path)
        if command in ("start","resume"):
            subcommand.add_argument("--through-phase", type=int)
        if command in ("start", "resume", "fork"):
            worker_argument(subcommand)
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
        worker_argument(cmd)
        if name != "prepare":
            cmd.add_argument("--profile", required=True)
        if name.startswith("credential-"):
            cmd.add_argument("--revision", required=True, type=int)
            cmd.add_argument("--operation-id", required=True)
        if name == "credential-set":
            cmd.add_argument("--secret-stdin", action="store_true")
    for name in ("approval-preview", "authorize-https", "preflight", "connection-test"):
        cmd = commands.add_parser(name)
        cmd.add_argument("journal", type=Path)
        cmd.add_argument("--phase", required=True, type=int)
        if name != "approval-preview":
            worker_argument(cmd)
        if name == "connection-test":
            cmd.add_argument("--operation-id", required=True)
        if name in ("approval-preview", "authorize-https"):
            cmd.add_argument("--allocation", required=True, type=Path)
        if name == "authorize-https":
            cmd.add_argument("--approved-digest", required=True)
    budget = commands.add_parser("budget-status")
    budget.add_argument("journal", type=Path)
    worker_argument(budget)
    history = commands.add_parser("usage-history")
    history.add_argument("journal", type=Path)
    worker_argument(history)
    history.add_argument("--execution", required=True)
    history.add_argument("--after", type=int, default=0)
    usage = commands.add_parser("usage-list")
    usage.add_argument("journal", type=Path)
    worker_argument(usage)
    usage.add_argument("--all", action="store_true")
    usage.add_argument("--after")
    monitor = commands.add_parser("monitor-allocation")
    monitor.add_argument("journal", type=Path)
    worker_argument(monitor)
    monitor.add_argument("--lease", required=True)
    monitor.add_argument("--inbox", required=True, type=Path)
    monitor.add_argument("--outbox", required=True, type=Path)
    monitor.add_argument("--through-phase", required=True, type=int)
    status = commands.add_parser("allocation-status")
    status.add_argument("journal", type=Path)
    worker_argument(status)
    status.add_argument("--lease", required=True)
    for name in ("register-pricing", "register-allocation", "allocation-update", "usage-reconcile"):
        pricing = commands.add_parser(name)
        pricing.add_argument("journal", type=Path)
        worker_argument(pricing)
        if name in ("allocation-update", "usage-reconcile"):
            pricing.add_argument("--operation-id", required=True)
        pricing.add_argument("--terms", required=True, type=Path)
        pricing.add_argument("--source", required=True, type=Path)
        pricing.add_argument("--approved-digest", required=True)
    for name, subcommand in commands.choices.items():
        if name != "validate":
            subcommand.add_argument("--storage-root", type=Path)
    return parser.parse_args(argv)


def execute(args, *, managed=False):
    from scripts.evaluation.fork import preflight, restore_child
    from scripts.evaluation.managed_worker import verified_worker

    command = args.command
    root = getattr(args, "storage_root", None)
    path = root_argument(root) if root is not None else None
    approval = getattr(args, "worker_approval", None)
    if path is not None and approval is not None and approval.resolve().is_relative_to(path):
        raise HarnessError("WorkerApprovalInvalid")
    if path is not None and command in (
            "prepare", "https-configuration", "approve-route", "credential-set", "credential-revoke",
            "approval-preview", "authorize-https", "preflight", "connection-test"):
        raise HarnessError("StorageRootOfflineOnly")
    if command in ("validate", "init"):
        plan, estimates = load_plan(args.definition)
        if command == "validate":
            return {"valid": True, "digest": plan.digest, "capacity": estimates}
        with ExitStack() as resources:
            storage = None
            if path is not None:
                if plan.value["mode"] != "fake":
                    raise HarnessError("StorageRootOfflineOnly")
                scoped_file(path / "journals", args.journal, journal=True)
                verified = resources.enter_context(verified_worker(args.worker, args.worker_record, explicit=True, approval=approval))
                StorageRoot.prepare(path, verified)
                storage = StorageRoot.open(path, resources)
            with Journal.create(args.journal, plan, managed=managed or args.managed, storage=storage) as journal:
                return status(journal)

    with ExitStack() as resources:
        worker = getattr(args, "worker", None)
        record = getattr(args, "worker_record", None)
        storage = StorageRoot.open(path, resources) if path is not None else None
        if storage:
            if getattr(args, "output", None) is not None:
                args.output = storage.output(args.output)
            if command == "fork":
                storage.journal(args.destination)
            if command == "monitor-allocation":
                args.outbox = storage.outbox(args.outbox, resources)
        if command == "fork":
            source = resources.enter_context(Journal(args.journal, readonly=True, storage=storage))
            verified = resources.enter_context(verified_worker(worker, record, explicit=True, approval=approval)
                         if storage else verified_worker(worker, record))
            candidate = load_plan(args.definition)[0] if args.definition else None
            plan, lineage = preflight(source, candidate, args.phase, verified, resources)
            check_worker_contract(verified.launch_path())
            with restore_child(args.destination, plan, lineage, verified, storage=storage) as child:
                return status(child)
        journal = Journal(args.journal, storage=storage)
        journal.inspect(resources, required=worker is not None and (managed or record is not None))
        if command in ("status", "artifacts", "events", "report"):
            output = getattr(args, "output", None)
            if journal.managed:
                if output is not None:
                    protected = (journal.path, *sqlite_sidecars(journal.path), plan_record_path(journal.path),
                                 journal.path.with_suffix(journal.path.suffix + ".owner"))
                    if output.resolve() in protected:
                        raise HarnessError("OutputPathConflictsWithJournal")
                phase = args.phase - 1 if command == "events" else None
                snapshot = journal.read_current(command, phase)
                if not storage:
                    resources.close()
                return _reference(args, snapshot)
            if output is not None and os.path.lexists(output):
                raise FileExistsError(output)
            with journal:
                return _reference(args, journal)
        if worker is not None:
            if journal.managed:
                validate_mederium(validate(journal.plan).value)
                verified = resources.enter_context(verified_worker(worker, record, explicit=True, approval=approval)
                         if storage else verified_worker(worker, record))
                args = argparse.Namespace(**(vars(args) | {"worker": verified}))
                worker = verified.launch_path()
            check_worker_contract(worker)
        with journal:
            return _execute(args, journal)


def _reference(args, journal):
    output = getattr(args, "output", None)
    if args.command == "status":
        return status(journal)
    if args.command == "artifacts":
        return verify_collected(journal)
    if args.command == "events":
        return export_events(collected_events(journal, args.phase - 1), journal.trial, output)
    return export_report(report(journal), output)


def _execute(args, journal):
    command = args.command
    if command in ("pause", "stop"):
        if journal.snapshot()["state"] != "Running":
            raise HarnessError("TrialNotRunning")
        journal.request_control(command)
        return {"state": "ControlRequested", "action": command, "trialId": journal.trial}
    plan = validate(journal.plan)
    validate_mederium(plan.value)
    if command in ("prepare", "https-configuration", "approve-route", "credential-set", "credential-revoke", "approval-preview", "authorize-https", "preflight", "connection-test"):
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


def main(argv=None, *, managed=False):
    args = parse_args(argv)
    try:
        value = execute(args, managed=managed)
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
