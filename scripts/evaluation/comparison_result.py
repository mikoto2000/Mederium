"""Verify a normal-edition comparison and its v3 public files without a database."""

import argparse
import hashlib
import os
import sys
from collections import Counter
from pathlib import Path

from scripts.evaluation.selected_result import (
    START_LIMIT, TERMINAL, natural, read_document, require, shape,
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


def verify_events(path, metadata, turns, resident_keys):
    require(shape(metadata, "count bytes sha256 sequenceBoundary firstSequence lastSequence")
            and natural(metadata["count"], 0, MAX_EVENTS)
            and natural(metadata["bytes"], 0, MAX_BYTES)
            and natural(metadata["sequenceBoundary"], 0, 2**63 - 1))
    by_id = {turn["turnId"]: turn for turn in turns}
    sequence = 0
    first = None
    events = []
    used = set()
    endings = Counter()
    hasher = hashlib.sha256()
    size = 0
    with pin_file(path) as file:
        stat = os.fstat(file.fileno())
        require(stat.st_nlink == 1 and stat.st_size == metadata["bytes"])
        while line := file.readline(MAX_LINE + 1):
            size += len(line)
            require(len(line) <= MAX_LINE and line.endswith(b"\n")
                    and size <= metadata["bytes"] and len(events) < metadata["count"])
            hasher.update(line)
            event = read_json(line)
            require(shape(event, "eventId sequence turnId subjectResidentKey kind text")
                    and identifier(event["eventId"]) not in used
                    and event["turnId"] in by_id
                    and natural(event["sequence"], sequence + 1, metadata["sequenceBoundary"])
                    and event["kind"] in KINDS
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
    with pin_directory(directory):
        for name in ("selected-started", "selected-result", "public-events"):
            require(not os.path.lexists(directory / f"{name}.pending"))
        header = read_document(directory / "selected-started.json", START_LIMIT)
        require(shape(header, TRIAL_HEADER) and header["kind"] == "selectedFreshEvaluation"
                and natural(header["formatVersion"], 3, 3)
                and header["comparisonId"] == parent["comparisonId"]
                and header["planSha256"] == parent["planSha256"]
                and all(header[key] == trial[key] for key in ("trialId", "condition", "repetition"))
                and identifier(header["worldId"]) and identifier(header["placeId"]))
        mapping = header["residentKeys"]
        require(isinstance(mapping, dict) and len(mapping) == 3
                and all(identifier(key) for key in mapping)
                and set(mapping.values()) == resident_keys
                and len(set(mapping) | {header["worldId"], header["placeId"]}) == 5)
        payload = read_document(directory / "selected-result.json", START_LIMIT)
        require(shape(payload, TRIAL_HEADER + " result")
                and all(payload[key] == header[key] for key in header)
                and digest(payload) == trial["resultSha256"])
        result = payload["result"]
        require(shape(result, "turns events completion usage"))
        turns, completion, usage = (result[key] for key in ("turns", "completion", "usage"))
        require(isinstance(turns, list) and len(turns) == trial["normalTurns"]
                and shape(completion, "state normal missing")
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
            require(usage["settled"] and usage["unknown"] == 0
                    and usage["unconfirmedReportedUsage"] == 0 and completion["missing"] == 0
                    and usage["knownTokens"] <= parent["plan"]["perTrial"]["tokens"])
        ids = set()
        for number, turn in enumerate(turns, 1):
            require(shape(turn, "turnId number outcome") and natural(turn["number"], number, number)
                    and turn["outcome"] in ("spoken", "silent") and identifier(turn["turnId"]) not in ids)
            ids.add(turn["turnId"])
        events = verify_events(directory / "public-events.jsonl", result["events"], turns, resident_keys)
    return payload, events


def read_comparison_result(directory):
    directory = Path(directory)
    require(directory.is_absolute() and ".." not in directory.parts)
    with pin_directory(directory):
        header = read_document(directory / "comparison-started.json", START_LIMIT)
        require(shape(header, "kind formatVersion comparisonId producer plan planSha256 trials")
                and header["kind"] == "selectedFreshComparison"
                and natural(header["formatVersion"], 1, 1)
                and identifier(header["comparisonId"]) == directory.name
                and digest(header["plan"]) == header["planSha256"])
        for name in ("comparison-started", "comparison-result"):
            require(not os.path.lexists(directory / f"{name}.pending"))
        plan = header["plan"]
        definition = plan["definition"]
        require(digest(definition) == plan["definitionId"] and definition["formatVersion"] == 1
                and natural(definition["maxTurns"], 1, 100)
                and natural(definition["repetitions"], 1, 2))
        order = [(condition, repetition) for repetition in range(1, definition["repetitions"] + 1)
                 for condition in ("A", "B")]
        require(plan["order"] == [{"condition": c, "repetition": n} for c,n in order])
        keys = {resident["residentKey"] for resident in definition["residents"]}
        require(len(definition["residents"]) == len(keys) == 3
                and all(isinstance(key, str) and 0 < len(key) <= 32 for key in keys))
        expected = header["trials"]
        require(isinstance(expected, list) and len(expected) == len(order))
        identities = {header["comparisonId"]}
        for trial, slot in zip(expected, order):
            require(shape(trial, "trialId condition repetition state normalTurns maxTurns resultSha256")
                    and (trial["condition"], trial["repetition"]) == slot
                    and trial["maxTurns"] == definition["maxTurns"]
                    and trial["state"] == "unstarted" and trial["normalTurns"] == 0
                    and trial["resultSha256"] is None and identifier(trial["trialId"]) not in identities)
            identities.add(trial["trialId"])
        try:
            final = read_document(directory / "comparison-result.json", START_LIMIT)
        except FileNotFoundError:
            return {"comparisonId": header["comparisonId"], "state": "unconfirmed"}, 3
        require(isinstance(final, dict) and set(final) == set(header) | {"result"}
                and all(final[key] == header[key] for key in header))
        outcome = final["result"]
        require(shape(outcome, "state resolved trials") and outcome["state"] in TERMINAL_STATES
                and type(outcome["resolved"]) is bool and isinstance(outcome["trials"], list)
                and len(outcome["trials"]) == len(expected))
        public = []
        stopped = False
        local_ids = set()
        for trial, original in zip(outcome["trials"], expected):
            require(shape(trial, "trialId condition repetition state normalTurns maxTurns resultSha256")
                    and all(trial[key] == original[key] for key in ("trialId", "condition", "repetition", "maxTurns"))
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
                        and (not outcome["resolved"] or (payload["result"]["usage"]["settled"]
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
