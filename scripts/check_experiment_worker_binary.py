"""Check worker isolation in actual executables without dumping binary contents."""

import argparse
from pathlib import Path


MARKERS = (
    "dev.mederium.experiment",
    "Mederium.Experiment.Generation2",
    "owner.lock",
    "Build the experiment worker separately",
    "authorizeFake",
    "budget-v1.sqlite",
    "authorizeHttps",
    "registerPricingEvidence",
    "usageReconcile",
    "experiment_committed_memory",
    "managed_lease_evidence",
    "visible-turn-utf8-ceil4-v1",
    "allocationStop",
    "managed_monitor_stops",
    "mederium.memorySourceManifest",
    "mederium-resident-memory-v2",
)
WORKER_MARKERS = ("dev.mederium.experiment", "owner.lock", "authorizeFake", "budget-v1.sqlite",
                  "authorizeHttps", "registerPricingEvidence", "usageReconcile",
                  "experiment_committed_memory", "managed_lease_evidence", "visible-turn-utf8-ceil4-v1",
                  "allocationStop", "managed_monitor_stops", "mederium.memorySourceManifest", "mederium-resident-memory-v2")


def present(data: bytes, marker: str) -> bool:
    return marker.encode("ascii") in data or marker.encode("utf-16-le") in data


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("worker", type=Path)
    parser.add_argument("non_worker", nargs="+", type=Path)
    args = parser.parse_args()
    worker = args.worker.read_bytes()
    if not all(present(worker, marker) for marker in WORKER_MARKERS):
        raise SystemExit("FAIL worker executable is missing its isolation markers")
    for path in args.non_worker:
        data = path.read_bytes()
        if any(present(data, marker) for marker in MARKERS):
            raise SystemExit(f"FAIL {path.name} contains worker-only markers")
    print(f"PASS worker markers and exclusion from {len(args.non_worker)} other executables")


if __name__ == "__main__":
    main()
