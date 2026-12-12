"""Prepare Mederium review material using published product events."""

from collections import Counter

from .artifacts import check


def summarize(events, through):
    committed, speakers, jobs, usage = {}, Counter(), {}, {}
    for event in events:
        kind, payload = event.get("kind"), event["payload"]
        if kind == "mederium.turnCommitted":
            committed[payload["turnId"]] = payload["outcome"]
        elif kind == "mederium.timelineEvent" and payload["eventKind"] == "UtterancePublished":
            actor = payload.get("actorId")
            if actor:
                speakers[actor] += 1
        elif kind == "mederium.memoryStatus":
            jobs[payload["memoryJobId"]] = payload | {"usage": []}
        elif kind == "mederium.executionUsage":
            execution = payload["executionId"]
            revision = payload.get("usageRevision") or 0
            if revision >= (usage.get(execution, {}).get("usageRevision") or 0):
                usage[execution] = payload
    for event in events:
        if event['kind'] == 'mederium.memoryFailure' and event['payload']['memoryJobId'] in jobs:
            jobs[event['payload']['memoryJobId']].setdefault('failures', []).append(event['payload'])
    for evidence in usage.values():
        if evidence.get("memoryJobId") in jobs:
            jobs[evidence["memoryJobId"]]["usage"].append(evidence)
    for job in jobs.values():
        durations = [entry["elapsedMs"] for entry in job["usage"]
                     if type(entry.get("elapsedMs")) is int]
        job["observedGenerationMs"] = sum(durations) if durations else None
        job["generationsWithoutDuration"] = len(job["usage"]) - len(durations)
    check(len(committed) == through, "EventProgressMismatch")
    silent = sum(value == "silent" for value in committed.values())
    known = [item["totalTokens"] for item in usage.values() if type(item.get("totalTokens")) is int]
    return {"turns": {"normal": through, "silent": silent, "silentRatio": silent / through},
            "speakers": dict(speakers), "memoryCounts": dict(Counter(job["status"] for job in jobs.values())),
            "usage": {"knownTokens": sum(known), "executions": len(usage),
                      "withoutTotal": len(usage) - len(known)}}, jobs
