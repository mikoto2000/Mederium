"""Read a fixed garden evaluation without opening the application or its database."""

import argparse
import os
from pathlib import Path
import re
import sys

from scripts.experiment_harness.core import HarnessError, canonical, identifier, read_json
from scripts.experiment_harness.file_pin import pin_directory, pin_file

_HEADER = {"formatVersion", "trialId", "fixture", "producer", "maxTurns", "cost", "destination"}
_TURNS = (
    ("spoken", "芽が出ました。", "花壇に水をやる"),
    ("silent", None, "花壇のそばで休む"),
)
_REASONS = {
    "completed": "FixedTurnLimitReached",
    "stopped": "StoppedAtTurnBoundary",
    "interrupted": "EngineFailed",
}


def require(condition):
    if not condition:
        raise HarnessError("LocalEvaluationResultInvalid")


def read_document(path):
    with pin_file(path) as stream:
        require(os.fstat(stream.fileno()).st_nlink == 1)
        raw = stream.read(4097)
    require(0 < len(raw) <= 4096)
    try:
        value = read_json(raw)
    except (ValueError, RecursionError):
        raise HarnessError("LocalEvaluationResultInvalid") from None
    require(isinstance(value, dict))
    return value


def read_local_result(directory):
    directory = Path(directory)
    require(directory.is_absolute() and ".." not in directory.parts)
    with pin_directory(directory):
        started = read_document(directory / "started.json")
        require(set(started) == _HEADER
                and type(started["formatVersion"]) is int and started["formatVersion"] == 1
                and type(started["maxTurns"]) is int and started["maxTurns"] == 2
                and type(started["cost"]) is int and started["cost"] == 0
                and started["destination"] is None)
        identifier(started["trialId"])
        fixture = started["fixture"]
        require(isinstance(fixture, dict) and fixture == {"name": "庭", "version": 1}
                and type(fixture["version"]) is int)
        producer = started["producer"]
        require(isinstance(producer, dict) and set(producer) == {"name", "version"}
                and producer["name"] == "mederium_engine::resource_turn::Turn"
                and isinstance(producer["version"], str)
                and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", producer["version"]))
        try:
            result = read_document(directory / "result.json")
        except FileNotFoundError:
            return {"trialId": started["trialId"], "state": "unconfirmed",
                    "reason": "ResultNotPublished"}, 3
        require(not any(os.path.lexists(directory / name) for name in ("started.pending", "result.pending")))
        require(set(result) == _HEADER | {"turns", "completion"}
                and canonical({key: result[key] for key in _HEADER}) == canonical(started))
        completion = result["completion"]
        require(isinstance(completion, dict) and set(completion) == {"state", "reason"}
                and isinstance(completion["state"], str)
                and completion["state"] in _REASONS
                and completion["reason"] == _REASONS[completion["state"]])
        turns = result["turns"]
        require(isinstance(turns, list) and
                (len(turns) == 2 if completion["state"] == "completed" else len(turns) < 2))
        for number, (turn, expected) in enumerate(zip(turns, _TURNS), 1):
            require(isinstance(turn, dict) and set(turn) == {"number", "outcome", "speech", "activity"}
                    and type(turn["number"]) is int and turn["number"] == number
                    and (turn["outcome"], turn["speech"], turn["activity"]) == expected)
        return result | {"counts": {
            "normal": len(turns),
            "spoken": sum(turn["outcome"] == "spoken" for turn in turns),
            "silent": sum(turn["outcome"] == "silent" for turn in turns),
        }}, 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("directory")
    args = parser.parse_args()
    try:
        value, code = read_local_result(args.directory)
    except (HarnessError, OSError) as error:
        value, code = {"error": getattr(error, "code", "LocalEvaluationResultUnavailable")}, 3
    sys.stdout.buffer.write(canonical(value) + b"\n")
    return code


if __name__ == "__main__":
    raise SystemExit(main())
