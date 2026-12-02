"""Offline timing summaries. Never treat nested duration sums as elapsed time."""
import argparse
import json
from collections import defaultdict
from pathlib import Path


OPERATIONS = set("turn turnPoll turnWait queueWait memoryRead memorySelect memoryCompression promptBuild tokenCount llmRequest httpHeaders httpBody decision participationLottery speakerLottery utterance budgetReserve budgetSettle energySettle energyRecovery sqliteRead sqliteWrite turnCommit snapshot".split())


def analyze(paths):
    runs = defaultdict(list)
    invalid = 0
    for path in paths:
        with path.open(encoding="utf-8") as source:
            for line in source:
                try:
                    row = json.loads(line)
                    if row.get("schemaVersion") != 1:
                        raise ValueError("schema")
                    # Accept only identifiers we actually emit. Do not echo input text.
                    import uuid
                    uuid.UUID(row["runId"])
                    runs[row["runId"]].append(row)
                except (ValueError, KeyError, AttributeError, TypeError):
                    invalid += 1
    result = {"invalidLines": invalid, "runs": []}
    for run, rows in sorted(runs.items()):
        starts, ends = set(), set()
        durations = defaultdict(list)
        for row in rows:
            if row.get("event") == "spanStart":
                starts.add(row.get("spanId"))
            if row.get("event") == "spanEnd":
                ends.add(row.get("spanId"))
                op, duration = row.get("operation"), row.get("durationUs")
                if op in OPERATIONS and type(duration) is int and duration >= 0:
                    durations[op].append(duration)
        stats = {}
        for op, values in sorted(durations.items()):
            values.sort()
            stats[op] = {"count": len(values), "p50Us": values[len(values)//2],
                         "p95Us": values[min(len(values)-1, len(values)*95//100)],
                         "nestedSumUs": sum(values)}
        sequences = [r["recordSequence"] for r in rows
                     if type(r.get("recordSequence")) is int]
        result["runs"].append({"runId": run,
            "runEnded": any(r.get("event") == "runEnd" for r in rows),
            "prefixMissing": bool(sequences and min(sequences) > 1),
            "droppedRecords": max((r.get("droppedRecords", 0) for r in rows
                                   if type(r.get("droppedRecords")) is int), default=0),
            "unmatchedStarts": len(starts - ends), "unmatchedEnds": len(ends - starts),
            "operations": stats})
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    print(json.dumps(analyze(sorted(args.directory.glob("profile-*.jsonl"))), indent=2))
