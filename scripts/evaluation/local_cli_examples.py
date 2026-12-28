"""Write complete offline CLI example plans and their UTF-8 material."""

import argparse
from datetime import datetime, timedelta, timezone
import hashlib
import json
from pathlib import Path


INTERVAL = 4


def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False) + "\n", encoding="utf-8")
    return path


def input_plan(directory, model, kind, turns=2, repetitions=2, interval=INTERVAL):
    def ref(name, body):
        path = directory / (name + ".txt")
        raw = body.encode("utf-8")
        path.write_bytes(raw)
        return {"name": name, "path": path.name, "formatVersion": 1,
                "sha256": hashlib.sha256(raw).hexdigest()}

    world = ref("world", "静かな庭。")
    place = ref("place-a", "石のベンチ。")
    soul = ref("resident-a", "ミナは花を観察する。")
    if kind == "single":
        definitions = {"world": world, "place": place, "soul": soul}
        primary = 4 * turns + 8
        trials = 1
    else:
        definitions = {
            "conditions": [{"world": world, "place": place},
                           {"world": world, "place": ref("place-b", "木の机。")}],
            "differences": ["place"],
            "residents": [
                {"residentKey": "a", "soul": soul},
                {"residentKey": "b", "soul": ref("resident-b", "リナは石を見つける。")},
                {"residentKey": "c", "soul": ref("resident-c", "サナは庭を歩く。")},
            ],
            "repetitions": repetitions,
        }
        primary = 6 + 4 * turns + 128
        trials = 2 * repetitions
    requests = 4 * primary
    seconds = turns * interval + requests * model["generationTimeoutSeconds"] + 100 * primary + 120
    return {
        "kind": ("selectedFreshSingleImport" if kind == "single"
                 else "selectedFreshComparisonImport"),
        "formatVersion": 1, "model": model, **definitions,
        "maxTurns": turns, "turnIntervalSeconds": interval,
        "expectedLimits": {"totalRequests": trials * requests,
                           "totalTokens": trials * requests * model["contextLimit"],
                           "deadlineSeconds": trials * seconds, "costCeiling": 0},
        "plannedEndAt": (datetime.now(timezone.utc) + timedelta(hours=1)).isoformat(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model-file", type=Path, required=True,
                        help="JSON printed by the offline CLI fixture setup command")
    parser.add_argument("--output", type=Path, required=True, help="New example directory")
    args = parser.parse_args()
    model = json.loads(args.model_file.read_text(encoding="utf-8-sig"))
    args.output.mkdir()
    write(args.output / "single.json", input_plan(args.output, model, "single", interval=1))
    write(args.output / "comparison.json", input_plan(args.output, model, "comparison"))


if __name__ == "__main__":
    main()
