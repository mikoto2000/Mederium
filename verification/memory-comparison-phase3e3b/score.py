"""Offline review of the preregistered, synthetic memory comparison."""
import argparse
import hashlib
import json
from pathlib import Path


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def verify_material(root):
    manifest = read_json(root / "material-manifest.json")
    for key, path in {
        "series_sha256": "fixtures/reading-series.jsonl",
        "background_sha256": "fixtures/background.json",
        "capacity_sha256": "CAPACITY_MANIFEST.json",
    }.items():
        if hashlib.sha256((root / path).read_bytes()).hexdigest() != manifest[key]:
            raise ValueError(f"Changed fixture: {path}")
    capacity = read_json(root / "CAPACITY_MANIFEST.json")
    soul = root.parent / "memory-traits-phase3e3a" / "fixtures" / f'{capacity["subject"]}.md'
    if hashlib.sha256(soul.read_bytes()).hexdigest() != capacity["soul_sha256"]:
        raise ValueError("Changed SOUL")
    for axis, base, step in (("short", 8000, 2000), ("long", 4000, 1000)):
        row = capacity["assessment"][axis]
        if row["level"] not in range(1, 6) or row["capacity"] != base + step * (row["level"] - 1):
            raise ValueError(f"Inconsistent capacity for {axis}")
    timeline = manifest["timelines"]
    turns = [json.loads(line)["turn"] for line in (root / "fixtures/reading-series.jsonl").read_text(
        encoding="utf-8"
    ).splitlines()]
    if turns != list(range(1, timeline["continuation"] + 1)):
        raise ValueError("Expected one ordered experience per observation turn")
    return timeline["checkpoints"]


def compare(baseline, candidate):
    for ratings in (baseline, candidate):
        if any(type(value) not in (int, float) or value not in (0, 0.5, 1)
               for value in ratings.values()):
            raise ValueError("Retention ratings must be 0, 0.5 or 1")
    paired = sorted(baseline.keys() & candidate.keys())
    old_total = sum(baseline[k] for k in paired)
    new_total = sum(candidate[k] for k in paired)
    return {
        "paired": len(paired),
        "baseline": old_total / len(paired) if paired else None,
        "candidate": new_total / len(paired) if paired else None,
        "candidate_minus_baseline": (new_total - old_total) / len(paired) if paired else None,
        "missing": sorted(baseline.keys() ^ candidate.keys()),
    }


def ratings_from(record):
    ratings = {}
    for item in record:
        key = item["id"]
        if key in ratings:
            raise ValueError(f"Duplicate rating: {key}")
        ratings[key] = item["score"]
    return ratings


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ratings", nargs="?", type=Path)
    args = parser.parse_args()
    checkpoints = verify_material(Path(__file__).parent)
    if args.ratings:
        scores = read_json(args.ratings)
        if set(scores) != {"baseline", "candidate"}:
            parser.error("ratings require baseline and candidate")
        for side in scores:
            if not set(scores[side]).issubset(map(str, checkpoints)):
                parser.error("ratings use an unregistered checkpoint")
        result = {
            turn: compare(
                ratings_from(scores["baseline"].get(turn, [])),
                ratings_from(scores["candidate"].get(turn, [])),
            )
            for turn in map(str, checkpoints)
            if turn in scores["baseline"] or turn in scores["candidate"]
        }
        print(json.dumps(result, indent=2, ensure_ascii=False))
    else:
        print(f"Verified checkpoints: {checkpoints}")
