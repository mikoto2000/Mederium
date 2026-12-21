"""Offline timing summaries. Never treat nested duration sums as elapsed time."""
import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path
from uuid import UUID


OPERATIONS = set("turn turnPoll turnWait queueWait memoryRead memorySelect memoryCompression promptBuild tokenCount llmRequest generationWait httpHeaders httpBody decision participationLottery speakerLottery utterance budgetReserve budgetSettle energySettle energyRecovery sqliteRead sqliteWrite turnCommit snapshot".split())


GENERATION_OUTCOMES = {"ok", "totalTimeout", "failed", "interrupted"}


def uuid_or_none(value):
    try:
        return str(UUID(value))
    except (ValueError, AttributeError, TypeError):
        return None


def nonnegative_int(value):
    return value if type(value) is int and value >= 0 else None


def interval(row):
    start = nonnegative_int(row.get("startOffsetUs"))
    end = nonnegative_int(row.get("endOffsetUs"))
    if start is not None and end is not None and end >= start:
        return start, end
    return None


def union_duration(intervals):
    duration, last_end = 0, 0
    for start, end in sorted(intervals):
        duration += max(0, end - max(start, last_end))
        last_end = max(last_end, end)
    return duration


def generation_summary(rows):
    requests = defaultdict(list)
    turns = []
    legacy_spans = {row.get("spanId"): row for row in rows
                    if row["schemaVersion"] == 1 and type(row.get("spanId")) is int}
    for row in rows:
        event, op = row.get("event"), row.get("operation")
        if event == "spanEnd" and op == "turn":
            bounds = interval(row)
            if bounds is not None:
                turns.append(bounds)
        if event not in ("spanStart", "spanEnd"):
            continue
        if op != "generationWait" and not (row["schemaVersion"] == 1 and op == "llmRequest"):
            continue
        execution = uuid_or_none(row.get("executionId"))
        if execution is None:
            continue
        if op == "generationWait":
            requests[execution].append(row)
        elif legacy_spans.get(nonnegative_int(row.get("parentSpanId")), {}).get("operation") != "tokenCount":
            # Legacy spans cannot identify the actual wire boundaries or deadline.
            requests.setdefault(execution, [])

    summaries, waits = [], []
    for execution, spans in sorted(requests.items()):
        timeouts = {row["timeoutMs"] for row in spans
                    if nonnegative_int(row.get("timeoutMs"))}
        # Identical records may occur in copied ring slots. Multiple distinct
        # terminal records for an execution are ambiguous, so leave it unknown.
        completions = set()
        for row in spans:
            if row["event"] == "spanEnd":
                outcome = row.get("outcome")
                completions.add((nonnegative_int(row.get("spanId")), interval(row),
                                 outcome if isinstance(outcome, str) and
                                 outcome in GENERATION_OUTCOMES else "unknown"))
        bounds, outcome = None, "unknown"
        if len(completions) == 1:
            _, bounds, outcome = completions.pop()
        if bounds is not None:
            waits.append(bounds)
        summaries.append({"executionId": execution,
                          "waitUs": bounds[1] - bounds[0] if bounds is not None else None,
                          "timeoutMs": timeouts.pop() if len(timeouts) == 1 else None,
                          "outcome": outcome})

    wait_duration = union_duration(waits)
    turn_duration = union_duration(turns)
    return {"requests": summaries,
            "outcomeCounts": dict(sorted(Counter(row["outcome"] for row in summaries).items())),
            "unknownWaitCount": sum(row["waitUs"] is None for row in summaries),
            "unknownTimeoutCount": sum(row["timeoutMs"] is None for row in summaries),
            "observedWaitUs": wait_duration,
            "observedTurnUs": turn_duration,
            "inTurnWaitUs": wait_duration + turn_duration - union_duration(waits + turns)}


def analyze(paths):
    runs = defaultdict(list)
    invalid = 0
    for path in paths:
        with path.open(encoding="utf-8") as source:
            for line in source:
                try:
                    row = json.loads(line)
                    if type(row.get("schemaVersion")) is not int or row["schemaVersion"] not in (1, 2):
                        raise ValueError("schema")
                    # Accept only identifiers we actually emit. Do not echo input text.
                    run = uuid_or_none(row.get("runId"))
                    if run is None:
                        raise ValueError("run ID")
                    runs[run].append(row)
                except (ValueError, KeyError, AttributeError, TypeError):
                    invalid += 1
    result = {"invalidLines": invalid, "runs": []}
    for run, rows in sorted(runs.items()):
        starts, ends = set(), set()
        durations = defaultdict(list)
        for row in rows:
            if row.get("event") == "spanStart":
                starts.add(nonnegative_int(row.get("spanId")))
            if row.get("event") == "spanEnd":
                ends.add(nonnegative_int(row.get("spanId")))
                op, duration = row.get("operation"), row.get("durationUs")
                if isinstance(op, str) and op in OPERATIONS and nonnegative_int(duration) is not None:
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
            "operations": stats, "generation": generation_summary(rows)})
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    print(json.dumps(analyze(sorted(args.directory.glob("profile-*.jsonl"))), indent=2))
