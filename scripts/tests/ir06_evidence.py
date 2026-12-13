"""IR-06 evidence from the instrumented Rust test executable and inherited pipes."""
import argparse
import hashlib
import json
import os
import subprocess
import uuid
from collections import Counter
from pathlib import Path

from scripts.experiment_harness.mederium import PRODUCT_CONTRACT, trial_root
from scripts.experiment_harness.research_worker import SCHEMA
from scripts.tests.test_research_worker import DENIED, FIXTURES

CHILD = "experiment::ir06::worker_process"
PREFIX = "IR06 "
TESTS = (
    "experiment::admission_contract::experiment_admission_reserves_once_and_preserves_hold_after_reopen",
    "experiment::admission_contract::experiment_admission_rejects_mismatches_and_limits_and_settles_idempotently",
    "experiment::admission_contract::experiment_admission_owner_loss_revocation_and_drain_order",
    "experiment::monitor_contract::managed_stop_serializes_both_commit_orders_and_preserves_drain",
    "experiment::admission_contract::experiment_usage_release_needs_native_unsent_fact_and_preserves_execution_id",
    "experiment::ir06::credential_fixture",
    "experiment::ir06::ledger_fixture",
    "experiment::integration_contracts::ir06_one_offline_turn",
    "resource_ledger::metadata_count::usage_context_tests::metadata_world_and_period_are_frozen_before_a_generation_exists",
    "network_observation::tests::full_dns_set_is_checked_and_literal_addresses_do_not_call_the_resolver",
    "resource_ledger::metadata_count::usage_context_tests::ir06_metadata_prepare_persists_without_claim",
    "transport::tls_contract::experiment_r10_scoped_https_reserves_before_the_only_loopback_request",
)
REQUIRED = frozenset("""
admission-path ledger-open ledger-create ledger-init ledger-migrate ledger-write ledger-settle
ledger-summary ledger-usage ledger-reconcile
external-reserve grant-register lease-register resource-register resource-change resource-stop resource-status
credential-access credential-read credential-set credential-update credential-delete
g2-open g2-reserve g2-execution g2-intent g2-claim g2-metadata-claim g2-commit
gateway transport-entry fake-send fake-receive socket-send socket-headers
route-resolve g2-metadata-prepare
""".split())


def uid():
    return str(uuid.uuid4())


def run(binary, case, mode, *, args=(), data=b"", timeout=90):
    env = os.environ | {"MEDERIUM_IR06_MODE": mode, "RUST_MIN_STACK": "8388608"}
    if mode == "worker":
        env["MEDERIUM_IR06_WORKER_ARGS"] = json.dumps(args)
    result = subprocess.run(
        [binary, "--exact", case, "--nocapture"], input=data, capture_output=True,
        env=env, timeout=timeout, check=False,
    )
    output = result.stdout.decode("utf8")
    stderr = result.stderr.decode("utf8")
    events = [line[len(PREFIX):] for line in stderr.splitlines() if line.startswith(PREFIX)]
    rows = [json.loads(line) for line in output.splitlines() if line.startswith("{")]
    return result.returncode, events, rows, output + stderr


def frame(trial, method, params=None, revision=0):
    return {"protocolVersion": 1, "operationId": uid(), "trialId": trial,
            "expectedRevision": revision, "method": method, "params": params or {}}


def batch(binary, launch, frames, label, evidence, *, accepted=True, one_shot=False):
    lines = [json.dumps(req, ensure_ascii=False).encode() for req in frames]
    data = b"\n".join(lines) + (b"\n" if lines and not one_shot else b"")
    code, events, rows, raw = run(binary, CHILD, "worker", args=launch, data=data)
    assert (code == 0) == accepted, (label, raw)
    expected = ["process-start"]
    # Normal restore creates a fresh ordinary Worker and binds only UUIDs in memory.
    if label == "normal/restore":
        expected.append("credential-bind")
    if launch[0] == SCHEMA and accepted:
        for req in frames:
            op = req["operationId"]
            expected.extend((f"begin {op}", f"end {op}"))
    expected.append("process-end")
    assert events == expected, (label, len(expected), len(events),
                               [event for event in events if event in REQUIRED], raw[-3000:])
    zeros = {point: events.count(point) for point in sorted(REQUIRED)}
    for req, answer in zip(frames, rows, strict=accepted):
        assert req["operationId"] == answer["operationId"], (req, answer)
        if req["method"] in DENIED and launch[0] == SCHEMA:
            assert answer["error"]["code"] == "ResearchExecutionDisabled", answer
    assert accepted or not rows, raw
    evidence.append({"state": label, "launch": launch, "exit": code, "events": events,
                     "diagnostics": [line for line in raw.splitlines()
                                     if line in {"ResourceUnavailable", "UnsupportedProductDefinitionContract"}],
                     "operations": [{"method": req["method"], "id": req["operationId"],
                                     "reason": row.get("error", {}).get("code"),
                                     "observations": zeros}
                                    for req, row in zip(frames, rows)] if rows else
                                   [{"method": req["method"], "id": req["operationId"],
                                     "reason": "ResourceUnavailable" if one_shot else None,
                                     "observations": zeros} for req in frames],
                     "processObservations": zeros})
    return rows


def snapshot(directory):
    return {str(path.relative_to(directory)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in directory.rglob("*") if path.is_file() and path.name != "owner.lock"}


def negative(binary):
    experiment, trial = uid(), uid()
    research = [SCHEMA, experiment, trial]
    reopened = research + ["--reopen"]
    normal = [PRODUCT_CONTRACT, experiment, trial]
    def blocked():
        params = {
            "advance": {"unit": "completed_turn", "target": 1},
            "resume": {"unit": "completed_turn", "target": 1},
            "restore": {"sourceTrialId": uid(), "checkpointId": uid()},
            "usageHistory": {"execution": uid(), "after": 0},
            "allocationStatus": {"lease": uid()},
        }
        return [frame(trial, method, params.get(method)) for method in DENIED]

    closed = blocked()
    evidence = []
    prepare = frame(trial, "researchPrepare")
    rows = batch(binary, research, [frame(trial, "status"), *closed, prepare, *blocked()],
                 "uninitialized/prepare", evidence)
    assert rows[0]["result"]["state"] == "Uninitialized"
    inbox = Path(rows[1 + len(closed)]["result"]["inputDirectory"])
    root = inbox.parent
    state = root / "research-state"
    envelope = json.loads((FIXTURES / "research-envelope-v1.json").read_bytes())
    (inbox / (envelope["artifact"]["id"] + ".json")).write_bytes(
        (FIXTURES / "research-seed-v1.json").read_bytes())
    initialized = frame(trial, "researchInitialize", envelope)
    rows = batch(binary, reopened, [*blocked(), initialized, *blocked(), frame(trial, "shutdown")],
                 "install/ready/stop", evidence)
    receipt = rows[len(closed)]["result"]
    observation = receipt["observation"]
    assert all(observation[k] == 0 for k in
               ("completedTurns", "physicalTurns", "executions", "compactions", "accountingEntries"))
    before = snapshot(root)
    repeated = batch(binary, reopened, [*blocked(), frame(trial, "researchObserve")],
                     "reopen/ready", evidence)
    assert repeated[-1]["result"]["receipt"] == receipt
    after_reopen = snapshot(root)
    assert after_reopen == before

    for name in ("allocationStatus", "allocationStop", "allocationUpdate"):
        lease = uid()
        params = {"lease": lease}
        if name == "allocationStop":
            params["reason"] = "Synthetic"
        elif name == "allocationUpdate":
            source = "Synthetic IR-06."
            terms = {"experiment": experiment, "trial": trial, "lease": lease,
                     "issuer": "fixture", "expectedRevision": 0, "action": "renew",
                     "sourceSha256": hashlib.sha256(source.encode()).hexdigest()}
            approval = json.dumps(terms, sort_keys=True, separators=(",", ":")).encode()
            params = {"terms": terms, "sourceText": source,
                      "approvedTermsSha256": hashlib.sha256(approval).hexdigest()}
        batch(binary, normal + ["--allocation-control"], [frame(trial, name, params, None)],
              "normal/monitor/" + name, evidence, accepted=False, one_shot=True)
        assert evidence[-1]["diagnostics"] == ["ResourceUnavailable"], evidence[-1]
    for flag in ("--reopen", "--credential-set", "--credential-revoke"):
        extra = [uid(), uid(), "0"] if flag.startswith("--credential") else []
        batch(binary, normal + [flag, *extra], [], "normal/" + flag, evidence, accepted=False)
        assert evidence[-1]["diagnostics"] == ["ResourceUnavailable"], evidence[-1]
    for flag in ("--allocation-control", "--credential-set", "--credential-revoke", "--bad"):
        batch(binary, research + [flag], [], "research/" + flag, evidence, accepted=False)
    destination = uid()
    restored = batch(binary, [PRODUCT_CONTRACT, experiment, destination],
                     [frame(destination, "restore", {"sourceTrialId": trial, "checkpointId": uid()})],
                     "normal/restore", evidence)
    assert restored[0]["error"]["code"] == "IncompatibleSnapshot"
    assert not (trial_root(experiment) / trial).exists()
    assert not list((trial_root(experiment) / destination).rglob("*.sqlite*"))
    assert snapshot(root) == before

    # Every mutation below is to the newly created test trial.
    (state / "state.seed").write_bytes(b"broken")
    rows = batch(binary, reopened, [frame(trial, "status"), *blocked()], "corrupt", evidence)
    assert rows[0]["status"] == "rejected"
    (state / "state.seed").unlink()
    (state / "state.pending").touch()
    partial = snapshot(root)
    rows = batch(binary, reopened, [frame(trial, "status"), initialized, *blocked()],
                 "quarantined-empty-staging", evidence)
    assert rows[0]["result"]["state"] == "Quarantined"
    assert rows[1]["error"]["code"] == "IdConflict"
    assert not (state / "state.seed").exists()
    assert snapshot(root) == partial
    assert not list(root.rglob("*.sqlite*")) and not list(root.rglob("mederium.db*"))

    pending_trial = uid()
    pending_launch = [SCHEMA, experiment, pending_trial]
    fresh = batch(binary, pending_launch, [frame(pending_trial, "status")],
                  "staging-only/before-interruption", evidence)
    assert fresh[0]["result"]["state"] == "Uninitialized"
    pending_root = root.parent / pending_trial
    pending_state = pending_root / "research-state"
    (pending_state / "state.pending").touch()
    pending_before = snapshot(pending_root)
    assert not (pending_root / "research-input").exists()
    rejected = batch(
        binary, pending_launch + ["--reopen"],
        [frame(pending_trial, "status"), frame(pending_trial, "researchPrepare"),
         frame(pending_trial, "researchInitialize", envelope),
         frame(pending_trial, "researchPrepare"), frame(pending_trial, "researchObserve")],
        "staging-only/reopen-and-retry", evidence,
    )
    assert rejected[0]["result"] == rejected[-1]["result"] == {
        "state": "Quarantined", "canAdvance": False,
    }
    assert all(row["error"]["code"] == "IdConflict" for row in rejected[1:-1])
    assert not (pending_root / "research-input").exists()
    assert not (pending_state / "state.seed").exists()
    pending_after = snapshot(pending_root)
    assert pending_before == pending_after
    assert not (trial_root(experiment) / pending_trial).exists()
    return {"runs": evidence, "publishedBeforeReopen": before, "publishedAfterReopen": after_reopen,
            "quarantined": partial, "observation": observation,
            "stagingOnlyBefore": pending_before, "stagingOnlyAfter": pending_after}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("binary", type=Path)
    p.add_argument("evidence", type=Path)
    p.add_argument("--negative-only", action="store_true")
    opt = p.parse_args()
    binary = str(opt.binary.resolve(strict=True))
    result = {"testWorkerSha256": hashlib.sha256(Path(binary).read_bytes()).hexdigest()}
    if not opt.negative_only:
        positives = {}
        for case in TESTS:
            code, events, _, raw = run(binary, case, "positive", timeout=180)
            assert code == 0 and "1 passed" in raw and events, (case, raw)
            positives[case] = dict(Counter(events))
            if case.endswith("::ir06_metadata_prepare_persists_without_claim"):
                assert events.count("g2-metadata-prepare") == 1 and "g2-metadata-claim" not in events
            if case.endswith("::ledger_fixture"):
                (fingerprints,) = [json.loads(line.removeprefix("IR06-DATA "))
                                  for line in raw.splitlines() if line.startswith("IR06-DATA ")]
                assert fingerprints["ledgerBefore"] != fingerprints["ledgerAfter"]
                result["syntheticLedger"] = fingerprints
        observed = set().union(*(counts.keys() for counts in positives.values()))
        assert REQUIRED | {"credential-bind"} <= observed, sorted((REQUIRED | {"credential-bind"}) - observed)
        result["positive"] = positives
    result["negative"] = negative(binary)
    with opt.evidence.open("x", encoding="utf8") as file:
        json.dump(result, file, ensure_ascii=False, indent=2)
    print(f"IR-06: {len(result['negative']['runs'])} instrumented processes")


if __name__ == "__main__":
    main()
