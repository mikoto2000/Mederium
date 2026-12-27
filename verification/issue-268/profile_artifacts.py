"""Measure readback of synthetic near-limit evaluation artifacts on Windows."""

import argparse
import ctypes
from ctypes import wintypes
from pathlib import Path
import time

from scripts.experiment_harness.core import digest, read_json
from scripts.tests.test_comparison_evaluation_result import fixture, write_json, SIZES
from scripts.evaluation.comparison_result import read_comparison_result


def peak_working_set():
    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("pageFaultCount", wintypes.DWORD)] + [
            (name, ctypes.c_size_t)
            for name in ("peakWorking", "working", "peakPaged", "paged", "peakNonPaged",
                         "nonPaged", "pagefile", "peakPagefile")
        ]
    counters = Counters()
    counters.cb = ctypes.sizeof(counters)
    kernel = ctypes.windll.kernel32
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    read = ctypes.windll.psapi.GetProcessMemoryInfo
    read.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
    if not read(kernel.GetCurrentProcess(), ctypes.byref(counters), counters.cb):
        raise ctypes.WinError()
    return counters.peakWorking


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("action", choices=("create", "scan"))
parser.add_argument("root", type=Path)
args = parser.parse_args()
root = args.root.resolve()
if args.action == "create":
    root.mkdir(exist_ok=False)
    for generations in (64, 2):
        collection = fixture(root, None, v4=True, plan_bytes=SIZES["plan"][1])
        initial_path = collection / "comparison-result.json"
        result = read_json(initial_path.read_bytes())
        result["result"]["state"] = "stopped"
        write_json(initial_path, result)
        previous = digest(result)
        start = result["window"]["startedAtUtcMs"]
        for generation in range(2, generations + 1):
            intent = {"generation": generation, "atUtcMs": start + generation,
                      "previousResultSha256": previous}
            result["result"]["segment"] = intent
            write_json(collection / f"comparison-resume-g{generation:04}.json", intent)
            write_json(collection / f"comparison-result-g{generation:04}.json", result)
            previous = digest(result)
        print(f"generations={generations} bytes={sum(file.stat().st_size for file in collection.iterdir())}")
else:
    for collection in root.iterdir():
        if not (collection / "comparison-started.json").exists():
            continue
        start = time.perf_counter()
        result, status = read_comparison_result(collection)
        assert status == 0
        print(f"generations={result['manifest']['result']['segment']['generation']} "
              f"scan_seconds={time.perf_counter() - start:.3f} "
              f"peak_working_set_bytes={peak_working_set()}")
        del result
