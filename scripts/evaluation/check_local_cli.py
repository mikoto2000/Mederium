
"""Verify the actual Windows CLI with newly allocated offline synthetic data."""

import argparse
from contextlib import closing
from copy import deepcopy
from datetime import datetime
import json
import os
from pathlib import Path
from queue import Queue
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Thread
from time import monotonic, sleep
from uuid import uuid4

from .comparison_result import read_comparison_result
from .local_cli_examples import input_plan, write
from .local_result import read_local_result
from .selected_result import read_selected_result


ROOT = Path(__file__).resolve().parents[2]


def command(binary, workspace, *parts):
    return [str(binary), "--workspace", str(workspace), *map(str, parts)]


def invoke(binary, workspace, *parts, code=0):
    process = subprocess.run(
        command(binary, workspace, *parts), capture_output=True,
        cwd=ROOT, encoding="utf-8", timeout=60,
    )
    assert process.returncode == code, (parts, process.stderr)
    output = process.stdout if code == 0 else process.stderr
    return [json.loads(line) for line in output.splitlines() if line]


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def wait_then_stop(binary, workspace, args, index, previous_generation=None):
    with subprocess.Popen(
        command(binary, workspace, *args), stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, cwd=ROOT, encoding="utf-8",
    ) as worker:
        first_line = Queue(maxsize=1)
        reader = Thread(target=lambda: first_line.put(worker.stdout.readline()), daemon=True)
        reader.start()
        try:
            first = json.loads(first_line.get(timeout=45))
            identifier = first["runId"]
            generation = first["generation"]
            if previous_generation is not None:
                assert previous_generation != generation
                # Simulate a stop written after another terminal read the old generation.
                with (workspace / "control" / f"{previous_generation}.stop").open("xb"):
                    pass
            end = monotonic() + 40
            while monotonic() < end:
                status, = invoke(binary, workspace, "status", identifier)
                assert status["generation"] == generation, status
                assert status["state"] == "running", status
                active = status["progress"]["trials"][index]
                if active["state"] == "running" and active["normalTurns"] == 1:
                    stop, = invoke(binary, workspace, "stop", identifier)
                    assert stop["state"] == "stopping" and stop["generation"] == generation, stop
                    stdout, stderr = worker.communicate(timeout=40)
                    assert worker.returncode == 0, stderr
                    terminal = json.loads(stdout.splitlines()[-1])
                    assert terminal["state"] == "stopped", terminal
                    assert terminal["progress"]["trials"][index]["normalTurns"] == 1, terminal
                    return terminal
                sleep(0.08)
            raise AssertionError("comparison did not reach the requested turn boundary")
        finally:
            if worker.poll() is None:
                worker.kill()
                worker.wait(timeout=10)
            reader.join(timeout=2)


def confirm_resume(binary, workspace, identifier, slot, directory, trial_index):
    preview, = invoke(binary, workspace, "resume-preview", "comparison", identifier)
    assert preview["slot"] == slot and preview["decision"]["kind"] == "resume", preview
    assert preview["progress"] == {"normal": 1, "remaining": 1}, preview
    initial = read(directory / "comparison-started.json")
    trial_id = initial["trials"][trial_index]["trialId"]
    assert preview["trialId"] == trial_id, preview
    child = read(directory.parent / trial_id / "selected-started.json")
    deadline = datetime.fromisoformat(preview["remaining"]["deadlineUtc"]).timestamp()
    assert round(deadline * 1000) == child["window"]["deadlineAtUtcMs"], preview
    assert preview["remaining"]["requests"] < initial["plan"]["perTrial"]["requests"], preview
    return ["resume", "comparison", identifier, "--confirm",
            preview["decision"]["confirmationId"], "--confirm-unmetered"]


def synthetic(binary, workspace):
    invoke(binary, workspace, "init")
    final = invoke(binary, workspace, "start", "synthetic")[-1]
    assert final["state"] == "completed", final
    result, code = read_local_result(final["progress"]["directory"])
    assert code == 0 and result["counts"] == {"normal": 2, "spoken": 1, "silent": 1}
    assert result["cost"] == 0 and result["destination"] is None


def verify_isolation(native, fixture, root):
    native_workspace = root / "native"
    fixture_workspace = root / "fixed"
    for binary, foreign in ((native, fixture_workspace), (fixture, native_workspace)):
        error, = invoke(binary, foreign, "history", code=1)
        assert error["error"] == "EvaluationWorkspaceUnavailable", error

    product = root / "dev.mederium.desktop"
    product.mkdir()
    original = b"synthetic observation sentinel"
    (product / "mederium.db").write_bytes(original)
    managed = root / "managed"
    managed.mkdir()
    marker = write(managed / ".mederium-evaluation-root.json", {"synthetic": True})
    before = marker.read_bytes()
    for parent in (product, managed):
        denied, = invoke(native, parent / "attempt", "init", code=1)
        assert denied["error"] == "EvaluationWorkspaceInitFailed", denied
        assert not (parent / "attempt").exists()
    assert (product / "mederium.db").read_bytes() == original
    assert marker.read_bytes() == before

    legacy = root / "dev.mederium.experiment"
    for namespace in ("experiments", "research-experiments"):
        parent = legacy / namespace
        parent.mkdir(parents=True)
        sentinel = parent / "fixture.txt"
        sentinel.write_bytes(original)
        for binary in (native, fixture):
            denied, = invoke(binary, parent / "attempt", "init", code=1)
            assert denied["error"] == "EvaluationWorkspaceInitFailed", denied
        assert list(parent.iterdir()) == [sentinel]
        assert sentinel.read_bytes() == original

    disabled, = invoke(fixture, fixture_workspace, "config", "apply", "--file", "unused.json", code=1)
    assert disabled["error"] == "OfflineFixtureDisallowsNativeConfiguration", disabled


def verify_settings(binary, root):
    workspace = root / "settings"
    invoke(binary, workspace, "init")
    database = workspace / "catalog" / "generation-2" / "mederium.db"

    def snapshot():
        with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
            return {table: db.execute(f"SELECT * FROM {table} ORDER BY 1, 2").fetchall()
                    for table in ("connections", "model_profiles", "resource_token_model_versions",
                                  "resource_generation_timeouts", "inference_mode",
                                  "inference_mode_commands", "resource_commands")}

    def apply(value, code=0):
        file = write(root / "config.json", value)
        result, = invoke(binary, workspace, "config", "apply", "--file", file, code=code)
        return result

    command_id, connection_id, profile_id = (str(uuid4()) for _ in range(3))
    original = {
        "kind": "localEvaluationSettings", "formatVersion": 1, "commandId": command_id,
        "connection": {"id": connection_id, "name": "Fixture", "authMode": "none",
                       "url": "http://127.0.0.1:18743/v1", "revision": 0},
        "profile": {"id": profile_id, "connectionId": connection_id, "modelId": "fixture",
                    "contextLimit": 4096, "maxOutput": 512, "verification": "Manual",
                    "source": "Synthetic", "confirmedAt": "", "revision": 0},
        "tokenModel": {"profileId": profile_id, "profileRevision": 0, "connectionRevision": 0,
                       "revision": 0, "modelName": "fixture", "adapter": "OpenAIChatCompletions",
                       "inputMethod": "Unavailable", "totalOutputConfirmed": False,
                       "evidenceSource": "Synthetic"},
        "generationTimeoutSeconds": 500,
    }
    empty = snapshot()
    invalid = deepcopy(original)
    invalid["tokenModel"]["adapter"] = "invalid"
    assert apply(invalid, code=1)["error"] == "InvalidInput"
    assert snapshot() == empty, "invalid registration changed the catalog"

    # Seed a prior mode command in this synthetic database. Mode activation
    # then fails after the catalog, model contract and timeout have been staged.
    with closing(sqlite3.connect(database)) as db:
        db.execute("PRAGMA journal_mode=PERSIST").fetchone()
        db.execute("INSERT INTO inference_mode_commands VALUES(?, 0, 'Disabled')", (command_id,))
        db.commit()
    prior_mode = snapshot()
    denied = apply({**original, "generationTimeoutSeconds": 400}, code=1)
    assert denied["error"] == "Conflict", denied
    assert snapshot() == prior_mode, "failed mode activation published part of the configuration"
    with closing(sqlite3.connect(database)) as db:
        db.execute("PRAGMA journal_mode=PERSIST").fetchone()
        db.execute("DELETE FROM inference_mode_commands WHERE command_id=?", (command_id,))
        db.commit()

    receipt = apply(original)
    assert [receipt[key] for key in ("connectionRevision", "profileRevision", "contractRevision")] == [1, 1, 1]
    initial = snapshot()
    assert apply(original) == receipt and snapshot() == initial

    changed = deepcopy(original)
    changed["connection"].update(name="Renamed", revision=1)
    changed["profile"].update(maxOutput=600, revision=1)
    changed["generationTimeoutSeconds"] = 400
    assert apply(changed, code=1)["error"] == "Conflict"
    assert snapshot() == initial, "reused command changed the catalog"
    assert apply({**original, "generationTimeoutSeconds": 420}, code=1)["error"] == "Conflict"
    assert snapshot() == initial, "reused command changed the timeout"

    changed["commandId"] = str(uuid4())
    assert apply(changed, code=1)["error"] == "Conflict"
    assert snapshot() == initial, "stale model contract changed the catalog"
    changed["tokenModel"]["revision"] = 1
    updated = apply(changed)
    assert [updated[key] for key in ("connectionRevision", "profileRevision", "contractRevision")] == [2, 2, 2]
    saved = snapshot()
    assert saved["resource_generation_timeouts"] == [(connection_id, 400)]
    assert apply(changed) == updated and apply(original) == receipt
    assert snapshot() == saved, "replayed command changed the updated catalog"


def verify_single_publication(binary, workspace, finished):
    directory = Path(finished["progress"]["directory"])
    identifier = finished["runId"]
    report, code = read_selected_result(directory)
    assert code == 0 and report["formatVersion"] == 4
    assert report["result"]["completion"]["normal"] == 2
    assert report["result"]["usage"]["settled"] is True

    result_path = directory / "selected-result.json"
    saved = result_path.with_name("fixture-preserved.json")
    original = result_path.read_bytes()
    result_path.rename(saved)
    preview, = invoke(binary, workspace, "resume-preview", "single", identifier)
    assert preview["decision"]["kind"] == "publish", preview
    preview_id = preview["decision"]["confirmationId"]
    published = invoke(binary, workspace, "publish", "single", identifier,
                       "--confirm", preview_id)[-1]
    assert published["runId"] == identifier and published["state"] == "completed", published
    assert published["generation"] != finished["generation"], published
    recovered, code = read_selected_result(directory)
    assert code == 0 and recovered["formatVersion"] == 4
    assert recovered["result"]["turns"] == report["result"]["turns"]
    assert recovered["result"]["usage"] == report["result"]["usage"]
    assert saved.read_bytes() == original
    history, = invoke(binary, workspace, "history")
    assert any(entry["id"] == identifier for entry in history["entries"]), history


def verify(binary, root):
    synthetic(binary, root / "fixed")
    workspace = root / "fresh"
    invoke(binary, workspace, "init")
    model, = invoke(binary, workspace, "fixture", "setup")

    single = write(root / "single.json", input_plan(root, model, "single", interval=1))
    invoke(binary, workspace, "prepare-single", "--plan", single)
    preview, = invoke(binary, workspace, "preview", "--plan", single)
    single_final = invoke(binary, workspace, "start", "--plan", single,
                          "--confirm", preview["confirmation"], "--confirm-unmetered")[-1]
    verify_single_publication(binary, workspace, single_final)

    plan = input_plan(root, model, "comparison")
    large = write(root / "reference-shape.json",
                  input_plan(root, model, "comparison", turns=100, repetitions=1, interval=60))
    reference, = invoke(binary, workspace, "preview", "--plan", large)
    assert reference["confirmation"] and reference["mismatches"] == [], reference

    plan_path = write(root / "comparison.json", plan)
    review, = invoke(binary, workspace, "preview", "--plan", plan_path)
    assert review["confirmation"] and review["mismatches"] == [], review
    changed = {**plan, "expectedLimits": {**plan["expectedLimits"], "totalRequests": 1}}
    write(plan_path, changed)
    wrong, = invoke(binary, workspace, "preview", "--plan", plan_path)
    assert wrong["confirmation"] is None and wrong["mismatches"], wrong
    args = ["start", "--plan", plan_path, "--confirm", review["confirmation"], "--confirm-unmetered"]
    refused, = invoke(binary, workspace, *args, code=1)
    assert refused["error"] == "EvaluationConfirmationChanged", refused
    write(plan_path, plan)
    a = wait_then_stop(binary, workspace, args, 0)
    identifier = a["runId"]
    directory = Path(a["progress"]["directory"])
    started = directory / "comparison-started.json"
    initial_bytes = started.read_bytes()
    initial_ids = [trial["trialId"] for trial in read(started)["trials"]]
    partial, code = read_comparison_result(directory)
    assert code == 0 and partial["manifest"]["result"]["state"] == "stopped", partial
    a1 = directory.parent / initial_ids[0]
    first_a = partial["public"][0]["report"]["result"]["turns"][0]
    preserved = {path: path.read_bytes() for path in
                 (a1 / "selected-started.json", a1 / "selected-result.json", a1 / "public-events.jsonl")}

    resume_a = confirm_resume(binary, workspace, identifier, "A1", directory, 0)
    b = wait_then_stop(binary, workspace, resume_a, 1, a["generation"])
    assert b["runId"] == identifier and b["generation"] != a["generation"], b
    assert b["progress"]["trials"][0]["state"] == "completed", b
    partial_b, code = read_comparison_result(directory)
    assert code == 0 and partial_b["manifest"]["result"]["state"] == "stopped", partial_b
    first_b = partial_b["public"][1]["report"]["result"]["turns"][0]
    resume_b = confirm_resume(binary, workspace, identifier, "B1", directory, 1)
    final = invoke(binary, workspace, *resume_b)[-1]
    assert final["runId"] == identifier and final["generation"] != b["generation"], final
    assert started.read_bytes() == initial_bytes
    report, code = read_comparison_result(directory)
    assert code == 0 and report["manifest"]["formatVersion"] == 4
    assert report["manifest"]["result"]["state"] == "completed"
    trials = report["manifest"]["result"]["trials"]
    assert [(x["condition"], x["repetition"], x["normalTurns"]) for x in trials] == [
        ("A", 1, 2), ("B", 1, 2), ("A", 2, 2), ("B", 2, 2),
    ]
    assert [trial["trialId"] for trial in trials] == initial_ids
    assert all(path.read_bytes() == original for path, original in preserved.items())
    assert report["public"][0]["report"]["result"]["turns"][0] == first_a
    assert report["public"][1]["report"]["result"]["turns"][0] == first_b
    turn_ids = set()
    for trial in report["public"]:
        result = trial["report"]["result"]
        assert result["completion"]["databaseReleased"]
        assert result["usage"]["settled"]
        assert [turn["number"] for turn in result["turns"]] == [1, 2]
        ids = {turn["turnId"] for turn in result["turns"]}
        assert len(ids) == 2 and ids.isdisjoint(turn_ids)
        turn_ids.update(ids)
        assert len(trial["report"]["residentKeys"]) == 3
    score(root, directory, report["manifest"], trials)
    return {
        "comparisonId": identifier,
        "generations": [a["generation"], b["generation"], final["generation"]],
        "trialOrder": [f'{trial["condition"]}{trial["repetition"]}' for trial in trials],
        "trialIds": initial_ids,
        "formatVersion": 4,
        "normalTurns": len(turn_ids),
        "databaseReleased": True,
        "singlePublicationRecovered": True,
    }


def score(root, directory, manifest, trials):
    request = write(root / "score-request.json", {
        "formatVersion": 1,
        "comparisonId": manifest["comparisonId"],
        "planSha256": manifest["planSha256"],
        "material": "synthetic",
        "approvalRef": "issue-283-offline-cli",
        "publicScope": manifest["plan"]["publicScope"],
        "trials": [{"trialId": trial["trialId"], "first": 1, "last": 2} for trial in trials],
        "rules": [{"id": "silence", "version": 1}],
    })
    output = root / "score"
    process = subprocess.run(
        [sys.executable, "-B", "-m", "scripts.evaluation.experience", str(directory),
         "--request", str(request), "--output", str(output)],
        cwd=ROOT, capture_output=True, encoding="utf-8", timeout=30,
    )
    assert process.returncode == 0, process.stderr
    report = read(output / "report.json")
    assert report["state"] == "completed" and report["comparisonEligible"], report
    for trial in report["trials"]:
        assert trial["coverage"]["observed"] == 2 and trial["coverage"]["missing"] == 0, trial
        silent = trial["rules"]["silence"]["rates"]["silent"]
        assert silent["numerator"] == 1 and silent["denominator"] == 2, silent
    assert report["comparison"]["silence"]["status"] == "descriptive", report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixture-bin", type=Path, required=True)
    parser.add_argument("--native-bin", type=Path, required=True)
    parser.add_argument("--scratch-parent", type=Path)
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("Windows is required")
    fixture, native = args.fixture_bin.resolve(strict=True), args.native_bin.resolve(strict=True)
    for binary, expected in ((fixture, True), (native, False)):
        version = subprocess.run([str(binary), "--version"], capture_output=True,
                                 encoding="utf-8", timeout=10, check=True)
        assert json.loads(version.stdout)["offlineFixture"] is expected
    parent = args.scratch_parent.resolve(strict=True) if args.scratch_parent else None
    with TemporaryDirectory(prefix="mederium-283-", dir=parent) as tmp:
        root = Path(tmp)
        synthetic(native, root / "native")
        verify_settings(native, root)
        evidence = verify(fixture, root)
        verify_isolation(native, fixture, root)
        evidence["isolatedWorkspaces"] = True
        evidence["atomicSettings"] = True
    print(json.dumps(evidence, ensure_ascii=False))
    print("Standalone CLI synthetic and Fresh comparison checks passed.")


if __name__ == "__main__":
    sys.exit(main())
