"""Preflight and restore a finalized, capture-free Native checkpoint."""

import hashlib
import sqlite3
from contextlib import ExitStack, contextmanager

from scripts.experiment_harness.artifacts import check, checkpoint
from scripts.experiment_harness.core import HarnessError, Journal, canonical, identifier, read_json, validate
from scripts.experiment_harness.file_pin import pin_file, readonly_database
from scripts.experiment_harness.https import frozen_plan
from scripts.experiment_harness.mederium import Mederium, match_artifact_receipt, trial_root, validate_mederium


def reject_capture(plan):
    check("baselineEvidence" not in plan["setup"] and all(
        "capture" not in phase.get("options", {}) for phase in plan["phases"]),
        "ForkCaptureUnsupported")


def comparable_plan(plan):
    value = plan.value
    for phase in value["phases"]:
        options = phase.get("options", {})
        fake = options.pop("fakeGrant", {})
        options.pop("httpsGrant", None)
        if (value["mode"] == "https" or "resource" in fake) and "change" in phase:
            phase["change"].pop("approvalRef", None)
    return value


def check_grants(parent, child, index):
    key = "httpsGrant" if parent["mode"] == "https" else "fakeGrant"
    old = [phase.get("options", {}).get(key) for phase in parent["phases"]]
    new = [phase.get("options", {}).get(key) for phase in child["phases"]]
    check(old[:index + 1] == new[:index + 1], "ForkDefinitionMismatch")
    parent_ids = {grant["id"] for grant in old if grant}
    parent_leases = {grant.get("resource", {}).get("lease") for grant in old if grant}
    for prior, renewed in zip(old[index + 1:], new[index + 1:], strict=True):
        check(bool(prior) == bool(renewed), "ForkDefinitionMismatch")
        if prior:
            check(renewed["id"] not in parent_ids, "NewBudgetApprovalRequired")
            resource = prior.get("resource", {})
            replacement = renewed.get("resource", {})
            check(resource.keys() == replacement.keys()
                  and all(value == replacement[name] for name, value in resource.items() if name != "lease"),
                  "ForkDefinitionMismatch")
            if "lease" in resource:
                check(replacement["lease"] not in parent_leases,
                      "NewBudgetApprovalRequired")


def verify_native_source(source, root, receipt, manifest, pins):
    database = root / "generation-2" / "mederium.db"
    checkpoint_db = root / "checkpoints" / receipt["artifactId"] / "state.sqlite"
    try:
        pins.enter_context(pin_file(database))
        with readonly_database(database) as db:
            row = db.execute(
                "SELECT revision,completed_turns,receipt FROM experiment_checkpoints WHERE operation_id=?",
                (receipt["artifactId"],)).fetchone()
            check(row is not None and row[:2] == (receipt["journalWatermark"], receipt["completedTurns"])
                  and read_json(row[2].encode()) == receipt, "SourceReceiptMismatch")
            origin = db.execute("SELECT digest,receipt FROM experiment_initialization "
                                "WHERE singleton=1 AND complete=1").fetchone()
        with readonly_database(checkpoint_db) as db:
            saved = db.execute("SELECT digest,receipt FROM experiment_initialization "
                               "WHERE singleton=1 AND complete=1").fetchone()
            completed, last = db.execute("SELECT count(CASE WHEN outcome IN ('spoken','silent') THEN 1 END), "
                                         "max(number) FROM simulation_turns").fetchone()
            event_watermark = db.execute("SELECT coalesce(max(seq),0) FROM experiment_events").fetchone()[0]
            schema = db.execute("SELECT count(*) FROM resource_schema WHERE generation=2").fetchone()[0]
            if source.plan["mode"] == "https":
                frozen = db.execute("SELECT body FROM experiment_https_plan WHERE trial=?",
                                    (source.trial,)).fetchone()
                check(frozen is not None and read_json(frozen[0].encode()).get("plan") == frozen_plan(source),
                      "DefinitionDigestMismatch")
        check(origin is not None and saved is not None
              and origin[0] == saved[0] == manifest["planDigest"]
              and read_json(origin[1].encode()).get("trialId") == source.trial
              and read_json(saved[1].encode()).get("trialId") == source.trial
              and completed == manifest["completedTurns"] and last == manifest["lastTurnNumber"]
              and event_watermark == manifest["eventWatermark"] and schema == manifest["schema"],
              "CheckpointMismatch")
    except (OSError, sqlite3.Error, ValueError, TypeError, KeyError, RecursionError):
        raise HarnessError("SourceReceiptMismatch") from None


def preflight(source, candidate, phase, worker, pins):
    source.check_plan_record(pins, required=True)
    plan = validate(source.plan)
    check(plan.digest == source.plan_digest, "DefinitionDigestMismatch")
    validate_mederium(plan.value)
    reject_capture(plan.value)
    candidate = candidate or plan
    reject_capture(candidate.value)
    check(comparable_plan(plan) == comparable_plan(candidate), "ForkDefinitionMismatch")
    index = phase - 1
    state = source.snapshot()
    check(state["state"] in ("Paused", "Stopped", "Completed") and not source.control()
          and not source.pending(), "SourceJournalUnsettled")
    collected = state["artifacts"].get(str(index), {})
    check(0 <= index < len(source.plan["phases"]) and index in state["completedPhases"]
          and isinstance(collected.get("checkpoint"), dict), "CheckpointRequired")
    target = source.plan["phases"][index]["target"]
    receipt = collected["checkpoint"]
    operation, response = match_artifact_receipt(
        source, f"{index}:checkpoint", receipt, "SourceReceiptMismatch")
    saved = source.db.execute(
        "SELECT request,digest,status FROM operations WHERE id=?", (operation,)).fetchone()
    check(saved is not None, "SourceReceiptMismatch")
    raw, fingerprint, operation_status = saved
    expected = {"protocolVersion": 1, "trialId": source.trial, "operationId": operation,
                "method": "checkpoint", "params": {"completedTurns": target},
                "expectedRevision": receipt.get("journalWatermark")}
    check(operation_status == "completed" and isinstance(raw, bytes)
          and hashlib.sha256(raw).hexdigest() == fingerprint and raw == canonical(expected) and response.get("stateRevision") == expected["expectedRevision"]
          and operation == receipt.get("artifactId") and state["progress"] >= target, "SourceReceiptMismatch")
    check_grants(plan.value, candidate.value, index)
    experiment = source.plan["experimentId"]
    root = trial_root(experiment, source.storage) / source.trial
    artifact = identifier(receipt["artifactId"])
    directory = root / "checkpoints" / artifact
    try:
        for name in ("manifest.json", "state.sqlite"):
            pins.enter_context(pin_file(directory / name))
        check({path.name for path in directory.iterdir()} == {"manifest.json", "state.sqlite"},
              "CheckpointMismatch")
    except OSError:
        raise HarnessError("ArtifactUnavailable") from None
    manifest = checkpoint(root, receipt, experiment, source.trial, target)
    check((manifest.get("compatibleBuild"), manifest.get("productVersion"), manifest.get("schema"))
          == (worker.build, worker.product_version, worker.schema), "CheckpointWorkerMismatch")
    verify_native_source(source, root, receipt, manifest, pins)
    lineage = {"sourceTrialId": source.trial, "checkpoint": receipt, "phase": phase,
               "sourceDefinitionDigest": source.plan_digest}
    return candidate, lineage


@contextmanager
def restore_child(destination, plan, lineage, worker, *, storage=None):
    with Journal.create(destination, plan, lineage=lineage, managed=True, storage=storage) as journal, ExitStack() as resources:
        journal.check_plan_record(resources, required=True)
        resources.enter_context(journal.owner())
        journal.save(state="Paused", phase=lineage["phase"],
                     progress=lineage["checkpoint"]["completedTurns"])
        with Mederium(journal, worker) as adapter:
            adapter.initialize()
        yield journal
