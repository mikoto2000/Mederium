"""Verify an isolated selected-definition Fresh result without opening its database."""

import argparse
import os
import re
import sys
from pathlib import Path
from urllib.parse import urlsplit

from scripts.evaluation import retry_contract
from scripts.evaluation.retry_contract import natural, require, shape
from scripts.experiment_harness.core import HarnessError, canonical, digest, identifier, read_json
from scripts.experiment_harness.file_pin import pin_directory, pin_file


HEADER = {"kind", "formatVersion", "trialId", "producer", "plan", "planSha256"}
TERMINAL = {"completed", "stopped", "budget", "anomaly", "interrupted", "missing"}
START_LIMIT = 128 * 1024
RESULT_LIMIT = 2 * 1024 * 1024


def read_document(path, bound):
    with pin_file(path) as file:
        require(os.fstat(file.fileno()).st_nlink == 1)
        data = file.read(bound + 1)
    require(0 < len(data) <= bound)
    return read_json(data)


def verify_header(header, directory):
    require(isinstance(header, dict))
    version = header.get("formatVersion")
    require(type(version) is int and version in (1, 2, 4)
            and set(header) == HEADER | ({"window"} if version == 4 else set())
            and header["kind"] == "selectedFreshEvaluation"
            and identifier(header["trialId"]) == directory.name)
    producer = header["producer"]
    require(shape(producer, "name version") and producer["name"] == "mederium-native"
            and isinstance(producer["version"], str) and 0 < len(producer["version"]) <= 64)
    plan = header["plan"]
    plan_keys = "definitions model maxTurns requestLimit tokenLimit costCeiling"
    if version in (2, 4):
        plan_keys += " turnIntervalSeconds deadlineSeconds"
    if version == 4:
        plan_keys += " retryPolicy"
    require(shape(plan, plan_keys)
            and digest(plan) == header["planSha256"]
            and natural(plan["maxTurns"], 1, 100)
            and natural(plan["requestLimit"], 1, 1632 if version == 4 else 512)
            and natural(plan["tokenLimit"], 1, 2**53 - 1))
    definitions = plan["definitions"]
    require(shape(definitions, "world place resident"))
    for entry in definitions.values():
        require(shape(entry, "id name markdown revision") and identifier(entry["id"])
                and natural(entry["revision"], 0, 2**53 - 1)
                and all(isinstance(entry[key], str) and bool(entry[key]) for key in ("name", "markdown")))
    model = plan["model"]
    require(shape(model, "id revision name connectionId connectionRevision contractRevision destination contextLimit maxOutput adapter generationTimeoutSeconds")
            and identifier(model["id"]) and identifier(model["connectionId"])
            and all(natural(model[key], 1, 2**53 - 1) for key in
                    ("revision", "connectionRevision", "contractRevision", "contextLimit", "maxOutput", "generationTimeoutSeconds"))
            and all(isinstance(model[key], str) and bool(model[key]) for key in ("name", "destination", "adapter")))
    if header["formatVersion"] == 2:
        require(natural(plan["turnIntervalSeconds"], 1, 86400)
                and natural(model["generationTimeoutSeconds"], 120, 600)
                and plan["requestLimit"] == 4 * plan["maxTurns"] + 8
                and plan["tokenLimit"] == plan["requestLimit"] * model["contextLimit"]
                and natural(plan["deadlineSeconds"], 1, 100 * 86400 + 408 * 600 + 120)
                and plan["deadlineSeconds"] == plan["maxTurns"] * plan["turnIntervalSeconds"]
                + plan["requestLimit"] * model["generationTimeoutSeconds"] + 120)
    if version == 4:
        destination = urlsplit(model["destination"])
        require(natural(plan["turnIntervalSeconds"], 1, 86400)
                and natural(model["generationTimeoutSeconds"], 120, 600)
                and natural(model["contextLimit"], 1, 2**32 - 1)
                and natural(model["maxOutput"], 1, model["contextLimit"] - 1)
                and destination.scheme in ("http", "https") and destination.hostname
                and not destination.query and not destination.fragment
                and destination.username is None and destination.password is None)
        limits = retry_contract.policy(plan["maxTurns"])
        seconds = retry_contract.deadline_seconds(
            limits, plan["maxTurns"], plan["turnIntervalSeconds"], model["generationTimeoutSeconds"])
        require(canonical(plan["retryPolicy"]) == canonical(limits)
                and plan["requestLimit"] == limits["requestLimit"]
                and plan["tokenLimit"] == plan["requestLimit"] * model["contextLimit"]
                and natural(plan["deadlineSeconds"], seconds, seconds))
        retry_contract.verify_window(header["window"], seconds)
    cost = plan["costCeiling"]
    require(shape(cost, "currency amountMicros") and natural(cost["amountMicros"], 0, 2**53 - 1)
            and (isinstance(cost["currency"], str) or cost["currency"] is None))
    if version == 4:
        require(cost["currency"] is None and natural(cost["amountMicros"], 0, 0))


def verify_result(payload, plan, prior_roots=frozenset()):
    require(isinstance(payload, dict))
    v4 = "retryPolicy" in plan
    v4_keys = " retryEvidence normalBoundary segment stopReason" if v4 else ""
    if v4 and isinstance(payload.get("segment"), dict) and payload["segment"].get("generation") != 1:
        v4_keys += " discardedNativeNumbers"
    require(shape(payload, "turns completion usage" + v4_keys))
    completion, turns, usage = (payload[key] for key in ("completion", "turns", "usage"))
    target = plan["maxTurns"]
    require(shape(completion, "state normal missing") and completion["state"] in TERMINAL
            and isinstance(turns, list) and natural(completion["normal"], 0, target)
            and completion["normal"] == len(turns) and natural(completion["missing"], 0, target)
            and completion["missing"] + len(turns) == target
            and (completion["state"] != "completed" or len(turns) == target))
    require(shape(usage, "requests knownTokens unknown" + (
                " unconfirmedReportedUsage settled" if v4 else ""))
            and natural(usage["requests"], 0, plan["requestLimit"])
            and natural(usage["unknown"], 0, usage["requests"])
            and natural(usage["knownTokens"], 0, 2**53 - 1)
            and (completion["state"] != "completed" or usage["unknown"] == 0))
    if v4:
        require(natural(usage["unconfirmedReportedUsage"], 0, usage["unknown"])
                and type(usage["settled"]) is bool
                and (completion["state"] != "completed" or (usage["settled"]
                     and usage["knownTokens"] <= plan["tokenLimit"])))
    for number, turn in enumerate(turns, 1):
        require(shape(turn, "number outcome speech activity")
                and natural(turn["number"], number, number)
                and (turn["activity"] is None or isinstance(turn["activity"], str))
                and ((turn["outcome"] == "silent" and turn["speech"] is None)
                     or (turn["outcome"] == "spoken" and isinstance(turn["speech"], str) and turn["speech"])))

    if v4:
        retry_contract.verify_evidence(payload, plan["retryPolicy"], prior_roots=prior_roots)


def read_generations(directory, start, primary, verify, result_digest):
    """Read the contiguous public ledger for one trial without opening SQLite."""
    generation_files = {}
    for entry in directory.iterdir():
        name = entry.name
        if name.startswith(("selected-result-g", "resume-g")):
            match = re.fullmatch(r"(selected-result|resume)-g([0-9]{4})\.(json|(?:recovery\.)?pending)", name)
            require(match is not None and 2 <= int(match[2]) <= 64)
            files = generation_files.setdefault(int(match[2]), set())
            if match[3] == "json":
                files.add(match[1])
    require(sorted(generation_files) == list(range(2, 2 + len(generation_files))))
    ledgers = [] if primary is None else [primary]
    pending = False
    segment_number = 1
    last_utc = start["window"]["startedAtUtcMs"]
    for number, files in sorted(generation_files.items()):
        require(not pending)
        if "resume" not in files:
            require("selected-result" not in files)
            pending = True
            continue
        prior = ledgers[-1] if ledgers else None
        prior_result = prior["result"] if prior else None
        prior_count = len(prior_result["turns"]) if prior_result else 0
        segment = read_document(directory / f"resume-g{number:04}.json", 4096)
        require(shape(segment, "number generation previousResultSha256 atUtcMs normalBefore action")
                and segment["action"] in {"resume", "publish"}
                and natural(segment["number"], segment_number + int(segment["action"] == "resume"),
                            segment_number + int(segment["action"] == "resume"))
                and natural(segment["generation"], number, number)
                and segment["previousResultSha256"] == (result_digest(prior) if prior else None)
                and natural(segment["atUtcMs"], last_utc, 2**53 - 1)
                and natural(segment["normalBefore"], prior_count, 100)
                and (segment["action"] != "resume" or segment["atUtcMs"] < start["window"]["deadlineAtUtcMs"])
                and (not prior_result or prior_result["completion"]["state"] != "completed"))
        if "selected-result" not in files:
            pending = True
            continue
        payload = read_document(directory / f"selected-result-g{number:04}.json", RESULT_LIMIT)
        prior_chains = {} if prior_result is None else {
            chain["rootId"]: chain for chain in prior_result["retryEvidence"]["chains"]
        }
        verify(payload, frozenset(prior_chains))
        result = payload["result"]
        require(result["segment"] == segment)
        require(len(result["turns"]) >= segment["normalBefore"]
                and (segment["action"] != "publish" or len(result["turns"]) == segment["normalBefore"]))
        if prior_result:
            older_discarded = prior_result.get("discardedNativeNumbers", [])
            require(all(result[key][:prior_count] == prior_result[key]
                        for key in ("turns", "normalBoundary"))
                    and result["discardedNativeNumbers"][:len(older_discarded)] == older_discarded)
            current = {chain["rootId"]: chain for chain in result["retryEvidence"]["chains"]}
            for root, old in prior_chains.items():
                require(root in current)
                new = current[root]
                require(new["purpose"] == old["purpose"] and new["normalTurn"] == old["normalTurn"]
                        and len(new["attempts"]) == len(old["attempts"]))
                for before, after in zip(old["attempts"], new["attempts"]):
                    require(all(after[key] == before[key] for key in
                                ("requestId", "ordinal", "admitted", "claimed", "primary", "waitSeconds", "elapsedMs"))
                            and (not before["resolved"] or after == before))
        ledgers.append(payload)
        segment_number = segment["number"]
        last_utc = segment["atUtcMs"]
    return ledgers, pending


def read_selected_result(directory):
    directory = Path(directory)
    require(directory.is_absolute() and ".." not in directory.parts)
    with pin_directory(directory):
        started = read_document(directory / "selected-started.json", START_LIMIT)
        verify_header(started, directory)
        try:
            result = read_document(directory / "selected-result.json", RESULT_LIMIT)
        except FileNotFoundError:
            result = None
        require(not any(os.path.lexists(directory / f"selected-{name}.pending") for name in ("started", "result")))

        def verify(value, prior_roots=frozenset()):
            keys = set(started)
            require(isinstance(value, dict) and set(value) == keys | {"result", "resultSha256"}
                    and canonical({key: value[key] for key in keys}) == canonical(started)
                    and digest(value["result"]) == value["resultSha256"])
            verify_result(value["result"], started["plan"], prior_roots)

        if result is not None:
            verify(result)
            if started["formatVersion"] == 4:
                require(result["result"]["segment"]["generation"] == 1)
        if started["formatVersion"] == 4:
            ledgers, pending = read_generations(directory, started, result, verify, lambda payload: payload["resultSha256"])
            if pending:
                return {"trialId": started["trialId"], "state": "unconfirmed", "reason": "ResumeResultNotPublished"}, 3
            result = ledgers[-1] if ledgers else None
        if result is None:
            return {"trialId": started["trialId"], "state": "unconfirmed", "reason": "ResultNotPublished"}, 3
        return result, 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("directory")
    try:
        value, code = read_selected_result(parser.parse_args().directory)
    except (OSError, KeyError, ValueError, TypeError, RecursionError, HarnessError) as error:
        value, code = {"error": getattr(error, "code", "SelectedEvaluationResultInvalid")}, 3
    sys.stdout.buffer.write(canonical(value) + b"\n")
    return code


if __name__ == "__main__":
    raise SystemExit(main())
