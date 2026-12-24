"""Mechanical evidence for the first isolated evaluation segment."""

from collections import Counter

from scripts.experiment_harness.core import HarnessError, identifier


PURPOSES = ("Stamina", "MemoryTraits", "Decision", "Utterance", "Summary")
WAITS = (0, 10, 30, 60)
STOP_REASONS = {
    "completed": {"completed"},
    "stopped": {"stopped"},
    "budget": {"limitOrDeadline"},
    "anomaly": {"generationFailed", "retryExhausted", "unconfirmedExecution"},
    "interrupted": {"interrupted", "unconfirmedExecution", "retryExhausted"},
    "missing": {"publicResultUnavailable", "unconfirmedExecution"},
}


def require(predicate):
    if not predicate:
        raise HarnessError("SelectedEvaluationResultInvalid")


def shape(value, keys):
    return isinstance(value, dict) and set(value) == set(keys.split())


def natural(value, low, high):
    return type(value) is int and low <= value <= high


def policy(turns, comparison=False):
    if comparison:
        primary = dict(zip(PURPOSES, (3, 3, 3 * turns, turns, 128)))
        shared = sum(primary.values())
    else:
        primary = dict(zip(PURPOSES, (1, 1, turns, turns, 4 * turns + 6)))
        shared = 4 * turns + 8
    return {
        "version": 1, "maxRetries": 3, "waitSeconds": list(WAITS[1:]),
        "limitFormulaVersion": 1, "primaryLimit": shared, "requestLimit": shared * 4,
        "purposes": {name: {"primaryLimit": cap, "requestLimit": 4 * cap}
                     for name, cap in primary.items()},
    }


def deadline_seconds(policy, turns, interval, generation_timeout):
    return turns * interval + policy["requestLimit"] * generation_timeout + 100 * policy["primaryLimit"] + 120


def verify_window(value, seconds, parent=None):
    require(shape(value, "startedAtUtcMs deadlineAtUtcMs"))
    start, end = value["startedAtUtcMs"], value["deadlineAtUtcMs"]
    require(natural(start, 1, 2**53 - 1) and natural(end, start + 1, 2**53 - 1))
    if parent is None:
        require(end - start == seconds * 1000)
    else:
        require(parent["startedAtUtcMs"] <= start < end
                and end == min(start + seconds * 1000, parent["deadlineAtUtcMs"]))


def verify_boundaries(rows, turns, comparison):
    require(isinstance(rows, list) and len(rows) == len(turns))
    seen = set()
    native = 0
    for number, (row, turn) in enumerate(zip(rows, turns), 1):
        require(shape(row, "turnId nativeNumber number"))
        turn_id = identifier(row["turnId"])
        require(turn_id not in seen and natural(row["number"], number, number)
                and natural(row["nativeNumber"], native + 1, 2**53 - 1)
                and (not comparison or turn_id == turn["turnId"]))
        seen.add(turn_id)
        native = row["nativeNumber"]


def verify_evidence(result, limits, comparison=False, prior_roots=frozenset()):
    completion, usage = result["completion"], result["usage"]
    reason = result["stopReason"]
    require(reason in STOP_REASONS[completion["state"]])
    segment = result["segment"]
    require(isinstance(segment, dict))
    if segment.get("generation") == 1:
        require(shape(segment, "number generation previousResultSha256")
                and natural(segment["number"], 1, 1) and natural(segment["generation"], 1, 1)
                and segment["previousResultSha256"] is None)
    else:
        require(shape(segment, "number generation previousResultSha256 atUtcMs normalBefore action")
                and natural(segment["generation"], 2, 64)
                and natural(segment["number"], 1, segment["generation"])
                and natural(segment["atUtcMs"], 1, 2**53 - 1)
                and natural(segment["normalBefore"], 0, len(result["turns"]))
                and segment["action"] in {"resume", "publish"})
    verify_boundaries(result["normalBoundary"], result["turns"], comparison)
    if segment["generation"] > 1:
        skipped = result["discardedNativeNumbers"]
        require(isinstance(skipped, list) and len(skipped) <= 10000
                and all(natural(number, 1, 10000) for number in skipped)
                and skipped == sorted(set(skipped)))
        normal = [row["nativeNumber"] for row in result["normalBoundary"]]
        sequence = sorted(normal + skipped)
        require(sequence == list(range(1, len(sequence) + 1))
                and (completion["state"] != "completed" or normal[-1:] == sequence[-1:]))
    evidence = result["retryEvidence"]
    require(shape(evidence, "admittedByPurpose chains"))
    admitted, chains = evidence["admittedByPurpose"], evidence["chains"]
    require(shape(admitted, " ".join(PURPOSES)) and isinstance(chains, list)
            and len(chains) <= limits["requestLimit"] + 3)
    for purpose, cap in limits["purposes"].items():
        count = admitted[purpose]
        require(shape(count, "primary requests")
                and natural(count["requests"], 0, cap["requestLimit"])
                and natural(count["primary"], 0, min(cap["primaryLimit"], count["requests"])))
    require(sum(row["primary"] for row in admitted.values()) <= limits["primaryLimit"]
            and sum(row["requests"] for row in admitted.values()) == usage["requests"])
    primary, requests = Counter(), Counter()
    preparation, decisions, utterances = Counter(), Counter(), Counter()
    known = 0
    unknown = 0
    unresolved = 0
    unreported = 0
    seen = set()
    previous_root = 0
    exhausted = False
    for chain in chains:
        require(shape(chain, "rootId purpose normalTurn attempts"))
        root, purpose, normal_turn, attempts = (
            chain["rootId"], chain["purpose"], chain["normalTurn"], chain["attempts"])
        require(normal_turn is None or (
            purpose in {"Decision", "Utterance"} and natural(normal_turn, 1, len(result["turns"]))))
        require(natural(root, previous_root + 1, 2**53 - 1) and purpose in PURPOSES
                and isinstance(attempts, list) and 1 <= len(attempts) <= len(WAITS))
        previous_root = root
        capacity_retries = 0
        for ordinal, attempt in enumerate(attempts):
            require(shape(attempt, "requestId ordinal admitted claimed resolved primary waitSeconds elapsedMs terminal usage tokens"))
            request_id = attempt["requestId"]
            require(natural(request_id, root, 2**53 - 1) and request_id not in seen
                    and (request_id == root if ordinal == 0 else request_id > attempts[ordinal - 1]["requestId"])
                    and natural(attempt["ordinal"], ordinal, ordinal)
                    and natural(attempt["waitSeconds"], WAITS[ordinal], WAITS[ordinal])
                    and natural(attempt["elapsedMs"], 1000 * WAITS[ordinal], 2**53 - 1)
                    and (ordinal > 0 or attempt["elapsedMs"] == 0)
                    and all(type(attempt[key]) is bool for key in ("admitted", "claimed", "resolved", "primary"))
                    and (not attempt["claimed"] or attempt["admitted"])
                    and (not attempt["resolved"] or attempt["usage"] in {"unsent", "reported"})
                    and attempt["primary"] == (ordinal == 0 and attempt["admitted"])
                    and attempt["terminal"] in {
                        "unsent", "retryableUnsent", "valid", "format", "capacityExceeded",
                        "rejected", "unconfirmed"}
                    and (attempt["terminal"] != "capacityExceeded" or purpose == "Summary")
                    and attempt["usage"] in {"unsent", "reported", "unknown"}
                    and (attempt["terminal"] in {"unsent", "retryableUnsent"}) == (attempt["usage"] == "unsent")
                    and (attempt["terminal"] not in {"unsent", "retryableUnsent"} or attempt["resolved"])
                    and (attempt["terminal"] != "retryableUnsent"
                         or (attempt["admitted"] and attempt["claimed"]))
                    and (attempt["terminal"] in {"unsent", "unconfirmed"} or attempt["claimed"])
                    and (attempt["terminal"] != "unconfirmed"
                         or (attempt["usage"] == "unknown" and not attempt["resolved"])))
            if ordinal:
                previous = attempts[ordinal - 1]
                require(previous["admitted"] and previous["resolved"]
                        and (previous["terminal"], previous["usage"]) in {
                            ("format", "reported"), ("capacityExceeded", "reported"), ("retryableUnsent", "unsent")})
                capacity_retries += int(previous["terminal"] == "capacityExceeded")
                require(capacity_retries <= 1)
            if attempt["usage"] == "reported":
                require(attempt["claimed"] and natural(attempt["tokens"], 0, 2**53 - 1))
                known += attempt["tokens"]
            else:
                require(attempt["tokens"] is None)
            unknown += int(attempt["claimed"] and not attempt["resolved"])
            unresolved += int(not attempt["resolved"])
            unreported += int(attempt["usage"] == "unknown"
                              and attempt["terminal"] in {"valid", "format", "capacityExceeded", "rejected"})
            requests[purpose] += int(attempt["admitted"])
            primary[purpose] += int(attempt["primary"])
            seen.add(request_id)
        leaf = attempts[-1]
        prior_incomplete = root in prior_roots and normal_turn is None and purpose in {"Decision", "Utterance", "Summary"}
        if completion["state"] == "completed":
            require(leaf["resolved"] and (
                leaf["terminal"] == "valid" or (leaf["terminal"] == "unsent" and not leaf["claimed"])
                or prior_incomplete))
        exhausted |= (len(attempts) == 4 and leaf["admitted"] and leaf["claimed"] and leaf["resolved"]
                      and leaf["terminal"] in {"format", "capacityExceeded", "retryableUnsent"})
        if normal_turn is not None:
            require(leaf["terminal"] == "valid" and leaf["resolved"])
            (decisions if purpose == "Decision" else utterances)[normal_turn] += 1
        elif leaf["terminal"] == "valid" and leaf["resolved"]:
            if purpose in {"Stamina", "MemoryTraits"}:
                preparation[purpose] += 1
            require(completion["state"] != "completed" or purpose not in {"Decision", "Utterance"}
                    or prior_incomplete)
    residents = 3 if comparison else 1
    if result["turns"]:
        require(preparation == {"Stamina": residents, "MemoryTraits": residents})
    for number, turn in enumerate(result["turns"], 1):
        require(decisions[number] == residents and utterances[number] == int(turn["outcome"] == "spoken"))
    if completion["state"] == "completed":
        require(usage["settled"])
    require(all(primary[purpose] == admitted[purpose]["primary"]
                and requests[purpose] == admitted[purpose]["requests"] for purpose in PURPOSES)
            and known == usage["knownTokens"] and unknown == usage["unknown"]
            and unreported == usage["unconfirmedReportedUsage"]
            and usage["settled"] == (unresolved == 0)
            and (reason != "retryExhausted" or (exhausted and unknown == 0))
            and (reason != "unconfirmedExecution" or unknown > 0)
            and (completion["state"] not in {"anomaly", "interrupted"} or
                 (reason == "unconfirmedExecution" if unknown else (reason == "retryExhausted") == exhausted)))
