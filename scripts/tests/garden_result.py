"""Verify the fixed garden test result on a Windows local drive."""
import argparse
import os
import sys

from scripts.evaluation.synthetic_root import checked_root
from scripts.experiment_harness.core import HarnessError, canonical, read_json
from scripts.experiment_harness.file_pin import pin_file


RESULT = "result.json"
MAX_BYTES = 4096


def _counts(data):
    if not 0 < len(data) <= MAX_BYTES:
        raise HarnessError("GardenResultInvalid")
    try:
        result = read_json(data)
    except (ValueError, RecursionError):
        raise HarnessError("GardenResultInvalid") from None
    if (not isinstance(result, dict)
            or set(result) != {"formatVersion", "fixture", "producer", "turns", "completion"}
            or type(result["formatVersion"]) is not int or result["formatVersion"] != 1
            or not isinstance(result["fixture"], dict)
            or result["fixture"] != {"name": "庭", "version": 1}
            or type(result["fixture"]["version"]) is not int
            or result["producer"] != {"name": "mederium_engine::resource_turn::Turn", "version": "0.1.0"}
            or result["completion"] != {"state": "completed", "reason": "FixedTurnLimitReached"}):
        raise HarnessError("GardenResultInvalid")

    turns = result["turns"]
    expected = (
        ("spoken", "芽が出ました。", "花壇に水をやる"),
        ("silent", None, "花壇のそばで休む"),
    )
    if not isinstance(turns, list) or len(turns) != len(expected):
        raise HarnessError("GardenResultInvalid")
    for number, (turn, expected_values) in enumerate(zip(turns, expected), 1):
        if (not isinstance(turn, dict) or set(turn) != {"number", "outcome", "speech", "activity"}
                or type(turn["number"]) is not int or turn["number"] != number
                or (turn["outcome"], turn["speech"], turn["activity"]) != expected_values):
            raise HarnessError("GardenResultInvalid")
    return {"normal": len(turns),
            "spoken": sum(turn["outcome"] == "spoken" for turn in turns),
            "silent": sum(turn["outcome"] == "silent" for turn in turns)}


def read_result(raw):
    with checked_root(raw, empty=False) as (directory, _):
        if [path.name for path in directory.iterdir()] != [RESULT]:
            raise HarnessError("GardenResultUnavailable")
        with pin_file(directory / RESULT) as stream:
            if os.fstat(stream.fileno()).st_nlink != 1:
                raise HarnessError("GardenResultInvalid")
            return _counts(stream.read(MAX_BYTES + 1))


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("operation", choices=("read",))
    parser.add_argument("--storage-root", required=True)
    args = parser.parse_args()
    try:
        result = read_result(args.storage_root)
    except (HarnessError, OSError) as error:
        sys.stdout.buffer.write(canonical({"error": getattr(error, "code", "GardenResultIO")}) + b"\n")
        return 3
    sys.stdout.buffer.write(canonical(result) + b"\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
