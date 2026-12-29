"""Verify a normal-edition comparison and its public files without a database."""

import argparse
import hashlib
import os
import re
import sys
from collections import Counter
from pathlib import Path
from urllib.parse import urlsplit

from scripts.evaluation import retry_contract
from scripts.evaluation.definition_limits import DEFINITION_LIMIT, PLAN_DOCUMENT_LIMIT, PLAN_LIMIT
from scripts.evaluation.selected_result import (
    RESULT_LIMIT, START_LIMIT, TERMINAL, generation_inventory, natural, read_document,
    read_generations, require, shape, staged,
)
from scripts.experiment_harness.core import HarnessError, canonical, digest, identifier, read_json
from scripts.experiment_harness.file_pin import pin_directory, pin_file


MAX_EVENTS = 4096
MAX_BYTES = 8 * 1024 * 1024
MAX_LINE = 512 * 1024
KINDS = {"UtterancePublished", "ActivityChanged", "AgentJoined", "AgentLeft", "SilenceRecorded"}
TRIAL_HEADER = (
    "kind formatVersion comparisonId trialId condition repetition planSha256 "
    "worldId placeId residentKeys"
)
TERMINAL_STATES = TERMINAL | {"storageFailed"}


def event_lines(parts):
    for path, delta in parts:
        with pin_file(path) as file:
            stat = os.fstat(file.fileno())
            require(stat.st_nlink == 1 and stat.st_size == delta["bytes"])
            size, count = 0, 0
            hasher = hashlib.sha256()
            while line := file.readline(MAX_LINE + 1):
                size += len(line)
                count += 1
                require(len(line) <= MAX_LINE and size <= delta["bytes"] and count <= delta["count"])
                hasher.update(line)
                yield line
            require(size == delta["bytes"] and count == delta["count"] and hasher.hexdigest() == delta["sha256"])


def verify_events(path, metadata, turns, resident_keys, kinds=KINDS, parts=None):
    require(shape(metadata, "count bytes sha256 sequenceBoundary firstSequence lastSequence")
            and natural(metadata["count"], 0, MAX_EVENTS)
            and natural(metadata["bytes"], 0, MAX_BYTES)
            and natural(metadata["sequenceBoundary"], 0, 2**63 - 1))
    by_id = {turn["turnId"]: turn for turn in turns}
    sequence = 0
    turn_number = 0
    first = None
    events = []
    used = set()
    endings = Counter()
    hasher = hashlib.sha256()
    size = 0
    for line in event_lines(parts if parts is not None else [(path, metadata)]):
            size += len(line)
            require(len(line) <= MAX_LINE and line.endswith(b"\n")
                    and size <= metadata["bytes"] and len(events) < metadata["count"])
            hasher.update(line)
            event = read_json(line)
            require(shape(event, "eventId sequence turnId subjectResidentKey kind text")
                    and identifier(event["eventId"]) not in used
                    and event["turnId"] in by_id
                    and natural(event["sequence"], sequence + 1, metadata["sequenceBoundary"])
                    and by_id[event["turnId"]]["number"] >= turn_number
                    and event["kind"] in kinds
                    and isinstance(event["text"], str) and bool(event["text"].strip()))
            subject = event["subjectResidentKey"]
            kind = event["kind"]
            if kind == "SilenceRecorded":
                require(subject is None and by_id[event["turnId"]]["outcome"] == "silent")
                endings[event["turnId"]] += 1
            else:
                require(subject in resident_keys)
                if kind == "UtterancePublished":
                    require(by_id[event["turnId"]]["outcome"] == "spoken")
                    endings[event["turnId"]] += 1
            used.add(event["eventId"])
            sequence = event["sequence"]
            turn_number = by_id[event["turnId"]]["number"]
            if first is None:
                first = sequence
            events.append(event)
    require(size == metadata["bytes"] and len(events) == metadata["count"]
            and first == metadata["firstSequence"]
            and (sequence if events else None) == metadata["lastSequence"]
            and hasher.hexdigest() == metadata["sha256"]
            and all(endings[id_] == 1 for id_ in by_id))
    return events


def verify_trial(root, parent, trial, resident_keys):
    directory = root / identifier(trial["trialId"])
    v4 = parent["formatVersion"] == 4
    header_keys = TRIAL_HEADER + (" window" if v4 else "")
    kind = "selectedFreshComparisonTrial" if v4 else "selectedFreshEvaluation"
    version = 4 if v4 else 3
    with pin_directory(directory):
        require(not staged(directory, "selected-started"))
        for name, extension in (("selected-result", "json"), ("public-events", "jsonl")):
            require(not staged(directory, name)
                    or (v4 and os.path.lexists(directory / f"{name}.{extension}")))
        header = read_document(directory / "selected-started.json", START_LIMIT)
        require(shape(header, header_keys) and header["kind"] == kind
                and natural(header["formatVersion"], version, version)
                and header["comparisonId"] == parent["comparisonId"]
                and header["planSha256"] == parent["planSha256"]
                and all(header[key] == trial[key] for key in ("trialId", "condition"))
                and natural(header["repetition"], trial["repetition"], trial["repetition"])
                and identifier(header["worldId"]) and identifier(header["placeId"]))
        mapping = header["residentKeys"]
        require(isinstance(mapping, dict) and len(mapping) == 3
                and all(identifier(key) for key in mapping)
                and set(mapping.values()) == resident_keys
                and len(set(mapping) | {header["worldId"], header["placeId"]}) == 5)
        if v4:
            retry_contract.verify_window(header["window"], parent["plan"]["perTrial"]["deadlineSeconds"],
                                         parent["window"])
        def verify(value, prior_roots=frozenset()):
            require(shape(value, header_keys + " result")
                    and canonical({key: value[key] for key in header}) == canonical(header))
            body = value["result"]
            require(isinstance(body, dict))
            v4_keys = " retryEvidence normalBoundary segment stopReason" if v4 else ""
            if v4 and isinstance(body.get("segment"), dict) and body["segment"].get("generation") != 1:
                v4_keys += " discardedNativeNumbers"
            require(shape(body, "turns events completion usage" + v4_keys))
            if v4:
                retry_contract.verify_evidence(body, parent["plan"]["retryPolicy"], comparison=True,
                                               prior_roots=prior_roots)

        try:
            initial = read_document(directory / "selected-result.json", RESULT_LIMIT if v4 else START_LIMIT)
        except FileNotFoundError:
            require(v4)
            initial = None
        if initial is not None:
            verify(initial)
            if v4:
                require(initial["result"]["segment"]["generation"] == 1)
        if v4:
            ledgers, pending = read_generations(directory, header, initial, verify, digest)
            require(ledgers and not pending and digest(ledgers[-1]) == trial["resultSha256"])
        else:
            ledgers = [initial]
        payload = ledgers[-1]
        require(digest(payload) == trial["resultSha256"])
        result = payload["result"]
        turns, completion, usage = (result[key] for key in ("turns", "completion", "usage"))
        require(isinstance(turns, list) and len(turns) == trial["normalTurns"]
                and shape(completion, "state normal missing databaseReleased")
                and type(completion["databaseReleased"]) is bool
                and completion["state"] == trial["state"]
                and natural(completion["normal"], len(turns), len(turns))
                and natural(completion["missing"], trial["maxTurns"] - len(turns), trial["maxTurns"] - len(turns)))
        require(shape(usage, "requests knownTokens unknown unconfirmedReportedUsage settled")
                and natural(usage["requests"], 0, parent["plan"]["perTrial"]["requests"])
                and natural(usage["unknown"], 0, usage["requests"])
                and natural(usage["unconfirmedReportedUsage"], 0, usage["requests"])
                and natural(usage["knownTokens"], 0, 2**63 - 1)
                and type(usage["settled"]) is bool)
        if trial["state"] == "completed":
            require(completion["databaseReleased"] and usage["settled"] and usage["unknown"] == 0
                    and usage["unconfirmedReportedUsage"] == 0 and completion["missing"] == 0
                    and usage["knownTokens"] <= parent["plan"]["perTrial"]["tokens"])
        ids = set()
        for number, turn in enumerate(turns, 1):
            require(shape(turn, "turnId number outcome") and natural(turn["number"], number, number)
                    and turn["outcome"] in ("spoken", "silent") and identifier(turn["turnId"]) not in ids)
            ids.add(turn["turnId"])
        parts = []
        for version in ledgers:
            stream = version["result"]["events"]
            generation = version["result"]["segment"]["generation"] if v4 else 1
            if generation == 1:
                parts.append((directory / "public-events.jsonl", stream))
            else:
                require(shape(stream, "count bytes sha256 sequenceBoundary firstSequence lastSequence delta"))
                delta = stream["delta"]
                require(shape(delta, "count bytes sha256 sequenceBoundary firstSequence lastSequence")
                        and natural(delta["count"], 0, MAX_EVENTS) and natural(delta["bytes"], 0, MAX_BYTES))
                parts.append((directory / f"public-events-g{generation:04}.jsonl", delta))
            total = {key: value for key, value in stream.items() if key != "delta"}
            # Verify old cumulative ranges as well as the latest projection.
            events = verify_events(None, total, version["result"]["turns"], resident_keys,
                                   parent["plan"]["publicScope"], parts)
            if generation > 1:
                suffix = events[len(events) - delta["count"]:] if delta["count"] else []
                require(delta["firstSequence"] == (suffix[0]["sequence"] if suffix else None)
                        and delta["lastSequence"] == (suffix[-1]["sequence"] if suffix else None)
                        and delta["sequenceBoundary"] == total["sequenceBoundary"])
    return payload, events


def verify_producer(producer):
    require(shape(producer, "name version os architecture appShell schema sourceSha")
            and producer["name"] == "mederium-native" and producer["os"] == "windows"
            and producer["architecture"] in ("x86", "x86_64", "aarch64")
            and type(producer["appShell"]) is bool
            and natural(producer["schema"], 1, 2**31 - 1)
            and re.fullmatch(r"[0-9]+[.][0-9]+[.][0-9]+(?:[-+][0-9A-Za-z.+-]+)?", producer["version"])
            and (producer["sourceSha"] is None or re.fullmatch(r"[0-9a-fA-F]{40}", producer["sourceSha"])))


def verify_text(value, body_limit):
    require(shape(value, "name markdown") and isinstance(value["name"], str)
            and 0 < len(value["name"].strip()) and len(value["name"]) <= 100
            and isinstance(value["markdown"], str) and bool(value["markdown"].strip())
            and len(value["markdown"].encode("utf-8")) <= body_limit)


def verify_definition(definition, body_limit):
    require(shape(definition, "formatVersion conditions differences residents profileId repetitions maxTurns turnIntervalSeconds")
            and natural(definition["formatVersion"], 1, 1) and identifier(definition["profileId"])
            and natural(definition["maxTurns"], 1, 100)
            and natural(definition["repetitions"], 1, 2)
            and natural(definition["turnIntervalSeconds"], 1, 86400))
    conditions = definition["conditions"]
    require(isinstance(conditions, list) and len(conditions) == 2)
    for condition in conditions:
        require(shape(condition, "world place"))
        verify_text(condition["world"], body_limit)
        verify_text(condition["place"], body_limit)
    differences = definition["differences"]
    require(isinstance(differences, list) and 1 <= len(differences) <= 2
            and len(set(differences)) == len(differences)
            and set(differences) == {key for key in ("world", "place") if conditions[0][key] != conditions[1][key]})
    residents = definition["residents"]
    require(isinstance(residents, list) and len(residents) == 3)
    keys = set()
    for resident in residents:
        require(shape(resident, "residentKey soul")
                and re.fullmatch(r"[a-z0-9-]{1,32}", resident["residentKey"])
                and resident["residentKey"] not in keys)
        verify_text(resident["soul"], body_limit)
        keys.add(resident["residentKey"])
    return keys


def verify_plan(plan, v4=False):
    keys = "definitionId definition model reasoning promptVersions measurementMethod order costCeiling perTrial total publicScope"
    require(shape(plan, keys + (" retryPolicy" if v4 else ""))
            and plan["measurementMethod"] == "LocalApproximation"
            and natural(plan["costCeiling"], 0, 0))
    scope = plan["publicScope"]
    require(isinstance(scope, list) and len(scope) == len(KINDS) and set(scope) == KINDS)
    definition = plan["definition"]
    keys = verify_definition(definition, DEFINITION_LIMIT if v4 else 16 * 1024)
    require(digest(definition) == plan["definitionId"])
    model = plan["model"]
    require(shape(model, "id revision name connectionId connectionRevision contractRevision destination contextLimit maxOutput adapter generationTimeoutSeconds")
            and model["id"] == definition["profileId"] and identifier(model["connectionId"])
            and all(natural(model[key], 1, 2**53 - 1) for key in ("revision", "connectionRevision", "contractRevision"))
            and isinstance(model["name"], str) and bool(model["name"].strip())
            and len(model["name"].encode("utf-8")) <= 200
            and model["adapter"] in ("OpenAIChatCompletions", "OpenAIResponses")
            and natural(model["contextLimit"], 1, 2**32 - 1)
            and natural(model["maxOutput"], 1, model["contextLimit"] - 1)
            and natural(model["generationTimeoutSeconds"], 120, 600))
    destination = urlsplit(model["destination"])
    require(destination.scheme in ("http", "https") and destination.hostname
            and not destination.query and not destination.fragment
            and destination.username is None and destination.password is None)
    reasoning = plan["reasoning"]
    require(shape(reasoning, "decision utterance summary")
            and all(mode in ("default", "nonReasoning", "minimal", "low", "medium", "high", "xhigh", "max")
                    for mode in reasoning.values()))
    if model["adapter"] == "OpenAIChatCompletions":
        require(all(mode == "default" for mode in reasoning.values()))
    versions = plan["promptVersions"]
    require(shape(versions, "decision utterance decisionCorrection memoryTraits memoryAssessment summary")
            and all(re.fullmatch(r"[a-zA-Z0-9-]{1,100}", version) for version in versions.values()))
    order = [(condition, repetition) for repetition in range(1, definition["repetitions"] + 1)
             for condition in ("A", "B")]
    require(canonical(plan["order"]) == canonical([{"condition": c, "repetition": n} for c, n in order]))
    target = definition["maxTurns"]
    preparation, turn_requests, memory = 6, target * 7, 128
    if v4:
        limits = retry_contract.policy(target, comparison=True)
        require(canonical(plan["retryPolicy"]) == canonical(limits))
        preparation, turn_requests, memory = 24, 16 * target, 512
        requests = limits["requestLimit"]
        seconds = retry_contract.deadline_seconds(
            limits, target, definition["turnIntervalSeconds"], model["generationTimeoutSeconds"])
    else:
        requests = preparation + turn_requests + memory
        seconds = target * definition["turnIntervalSeconds"] + requests * model["generationTimeoutSeconds"] + 120
    tokens = requests * model["contextLimit"]
    trial = plan["perTrial"]
    total = plan["total"]
    require(shape(trial, "preparationRequests turnRequests memoryRequests requests tokens deadlineSeconds")
            and shape(total, "trials requests tokens deadlineSeconds")
            and natural(trial["preparationRequests"], preparation, preparation)
            and natural(trial["memoryRequests"], memory, memory)
            and natural(trial["turnRequests"], turn_requests, turn_requests)
            and natural(total["trials"], len(order), len(order)))
    for key, quantity in (("requests", requests), ("tokens", tokens), ("deadlineSeconds", seconds)):
        require(natural(trial[key], quantity, quantity)
                and natural(total[key], len(order) * quantity, len(order) * quantity))
    return keys, order


def parent_generations(directory, header, initial):
    names = generation_inventory(directory, "comparison-resume", "comparison-result")
    result = initial
    at = header["window"]["startedAtUtcMs"]
    last_generation = names[-1][0] if names else 1
    for generation, files in names:
        require(not result or result["result"]["state"] != "completed")
        if ("comparison-resume", "json") not in files:
            require(generation == last_generation and all(stem == "comparison-resume" for stem, _ in files))
            return None
        intent = read_document(directory / f"comparison-resume-g{generation:04}.json", 4096)
        require(shape(intent, "generation previousResultSha256 atUtcMs")
                and natural(intent["generation"], generation, generation)
                and intent["previousResultSha256"] == (digest(result) if result else None)
                and natural(intent["atUtcMs"], at, 2**53 - 1))
        if ("comparison-result", "json") not in files:
            require(generation == last_generation)
            return None
        next_result = read_document(directory / f"comparison-result-g{generation:04}.json", PLAN_DOCUMENT_LIMIT)
        require(shape(next_result, " ".join(header) + " result")
                and all(next_result[key] == value for key, value in header.items())
                and next_result["result"]["segment"] == intent)
        if result is not None:
            old = result["result"]["trials"]
            new = next_result["result"]["trials"]
            require(len(old) == len(new)
                    and all(a == b for a, b in zip(old, new) if a["state"] == "completed"))
        at = intent["atUtcMs"]
        result = next_result
    return result


def read_comparison_started(directory):
    return read_document(directory / "comparison-started.json", PLAN_DOCUMENT_LIMIT, legacy_bound=START_LIMIT)


def read_comparison_result(directory):
    directory = Path(directory)
    require(directory.is_absolute() and ".." not in directory.parts)
    with pin_directory(directory):
        header = read_comparison_started(directory)
        require(isinstance(header, dict))
        v4 = header.get("formatVersion") == 4
        header_keys = "kind formatVersion comparisonId producer plan planSha256 trials"
        require(shape(header, header_keys + (" window" if v4 else ""))
                and header["kind"] == "selectedFreshComparison"
                and natural(header["formatVersion"], 4 if v4 else 1, 4 if v4 else 1)
                and identifier(header["comparisonId"]) == directory.name)
        require(not staged(directory, "comparison-started"))
        if not v4:
            require(not os.path.lexists(directory / "comparison-result.pending"))
        verify_producer(header["producer"])
        keys, order = verify_plan(header["plan"], v4)
        encoded_plan = canonical(header["plan"])
        require((not v4 or len(encoded_plan) <= PLAN_LIMIT)
                and hashlib.sha256(encoded_plan).hexdigest() == header["planSha256"])
        if v4:
            retry_contract.verify_window(header["window"], header["plan"]["total"]["deadlineSeconds"])
        definition = header["plan"]["definition"]
        expected = header["trials"]
        require(isinstance(expected, list) and len(expected) == len(order))
        identities = {header["comparisonId"]}
        for trial, slot in zip(expected, order):
            require(shape(trial, "trialId condition repetition state normalTurns maxTurns resultSha256")
                    and trial["condition"] == slot[0]
                    and natural(trial["repetition"], slot[1], slot[1])
                    and natural(trial["maxTurns"], definition["maxTurns"], definition["maxTurns"])
                    and trial["state"] == "unstarted" and natural(trial["normalTurns"], 0, 0)
                    and trial["resultSha256"] is None and identifier(trial["trialId"]) not in identities)
            identities.add(trial["trialId"])
        try:
            final = read_document(directory / "comparison-result.json", PLAN_DOCUMENT_LIMIT if v4 else START_LIMIT)
        except FileNotFoundError:
            final = None
        if v4:
            if final is not None:
                require(shape(final["result"], "state resolved trials"))
            final = parent_generations(directory, header, final)
        if final is None:
            return {"comparisonId": header["comparisonId"], "state": "unconfirmed"}, 3
        require(isinstance(final, dict) and set(final) == set(header) | {"result"}
                and canonical({key: final[key] for key in header}) == canonical(header))
        outcome = final["result"]
        outcome_keys = "state resolved trials" + (" segment" if v4 and "segment" in outcome else "")
        require(shape(outcome, outcome_keys) and outcome["state"] in TERMINAL_STATES
                and type(outcome["resolved"]) is bool and isinstance(outcome["trials"], list)
                and len(outcome["trials"]) == len(expected))
        public = []
        stopped = False
        local_ids = set()
        for trial, original in zip(outcome["trials"], expected):
            require(shape(trial, "trialId condition repetition state normalTurns maxTurns resultSha256")
                    and all(trial[key] == original[key] for key in ("trialId", "condition"))
                    and natural(trial["repetition"], original["repetition"], original["repetition"])
                    and natural(trial["maxTurns"], original["maxTurns"], original["maxTurns"])
                    and natural(trial["normalTurns"], 0, trial["maxTurns"])
                    and (trial["state"] == "unstarted" or not stopped))
            if trial["state"] == "unstarted":
                require(trial == original and not os.path.lexists(directory.parent / trial["trialId"]))
            elif trial["state"] == "storageFailed":
                require(trial["resultSha256"] is None and not outcome["resolved"])
            else:
                require(trial["state"] in TERMINAL)
                payload, events = verify_trial(directory.parent, header, trial, keys)
                trial_ids = set(payload["residentKeys"]) | {payload["worldId"], payload["placeId"]}
                require(local_ids.isdisjoint(trial_ids)
                        and (not outcome["resolved"] or (payload["result"]["completion"]["databaseReleased"]
                                and payload["result"]["usage"]["settled"]
                                and payload["result"]["usage"]["unknown"] == 0
                                and payload["result"]["usage"]["unconfirmedReportedUsage"] == 0)))
                local_ids.update(trial_ids)
                public.append({"report": payload, "events": events})
            stopped |= trial["state"] != "completed"
        require(outcome["state"] != "completed" or (not stopped and outcome["resolved"]))
        return {"manifest": final, "public": public}, 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("directory", type=Path)
    try:
        value, code = read_comparison_result(parser.parse_args().directory)
    except (OSError, KeyError, ValueError, TypeError, RecursionError, HarnessError) as error:
        value, code = {"error": getattr(error, "code", "ComparisonEvaluationResultInvalid")}, 3
    sys.stdout.buffer.write(canonical(value) + b"\n")
    return code


if __name__ == "__main__":
    raise SystemExit(main())
