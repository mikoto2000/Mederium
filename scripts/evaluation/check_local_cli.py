
"""Verify the actual Windows CLI with newly allocated offline synthetic data."""

import argparse
import hashlib
import json
import os
from pathlib import Path
from queue import Queue
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Thread
from time import monotonic, sleep
from datetime import datetime, timedelta, timezone

from .comparison_result import read_comparison_result
from .local_result import read_local_result
from .selected_result import read_selected_result


ROOT = Path(__file__).resolve().parents[2]
INTERVAL = 4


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


def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False) + "\n", encoding="utf-8")
    return path


def input_plan(directory, model, kind, turns=2, repetitions=2, interval=INTERVAL):
    def ref(name, body):
        path = directory / (name + ".txt")
        raw = body.encode("utf-8")
        path.write_bytes(raw)
        return {"name": name, "path": path.name, "formatVersion": 1,
                "sha256": hashlib.sha256(raw).hexdigest()}

    world = ref("world", "静かな庭。")
    place = ref("place-a", "石のベンチ。")
    soul = ref("resident-a", "ミナは花を観察する。")
    if kind == "single":
        definitions = {"world": world, "place": place, "soul": soul}
        primary = 4 * turns + 8
        trials = 1
    else:
        definitions = {
            "conditions": [{"world": world, "place": place},
                           {"world": world, "place": ref("place-b", "木の机。")}],
            "differences": ["place"],
            "residents": [
                {"residentKey": "a", "soul": soul},
                {"residentKey": "b", "soul": ref("resident-b", "リナは石を見つける。")},
                {"residentKey": "c", "soul": ref("resident-c", "サナは庭を歩く。")},
            ],
            "repetitions": repetitions,
        }
        primary = 6 + 4 * turns + 128
        trials = 2 * repetitions
    requests = 4 * primary
    seconds = turns * interval + requests * model["generationTimeoutSeconds"] + 100 * primary + 120
    return {
        "kind": ("selectedFreshSingleImport" if kind == "single"
                 else "selectedFreshComparisonImport"),
        "formatVersion": 1, "model": model, **definitions,
        "maxTurns": turns, "turnIntervalSeconds": interval,
        "expectedLimits": {"totalRequests": trials * requests,
                           "totalTokens": trials * requests * model["contextLimit"],
                           "deadlineSeconds": trials * seconds, "costCeiling": 0},
        "plannedEndAt": (datetime.now(timezone.utc) + timedelta(hours=1)).isoformat(),
    }


def wait_then_stop(binary, workspace, args, index):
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
    report, code = read_selected_result(single_final["progress"]["directory"])
    assert code == 0 and report["formatVersion"] == 4
    assert report["result"]["completion"]["normal"] == 2
    assert report["result"]["usage"]["settled"] is True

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

    resume_a = confirm_resume(binary, workspace, identifier, "A1", directory, 0)
    b = wait_then_stop(binary, workspace, resume_a, 1)
    assert b["runId"] == identifier and b["generation"] != a["generation"], b
    assert b["progress"]["trials"][0]["state"] == "completed", b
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
    for trial in report["public"]:
        assert trial["report"]["result"]["completion"]["databaseReleased"]
        assert trial["report"]["result"]["usage"]["settled"]
        keys = set(trial["report"]["residentKeys"])
        assert len(keys) == 3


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
        verify(fixture, root)
    print("Standalone CLI synthetic and Fresh comparison checks passed.")


if __name__ == "__main__":
    sys.exit(main())
