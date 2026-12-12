"""Offline fixture validation and scoring. The CLI has no transport capability."""
import argparse
from collections import Counter
import hashlib
from itertools import combinations
import json
import math
from pathlib import Path
import re
from statistics import median


ROOT = Path(__file__).resolve().parent
AXES = ("short", "long")
BASIS = ("supported", "insufficientEvidence", "indeterminate")
STATUSES = (
    "valid", "invalid_json", "invalid_level", "invalid_basis", "missing_axis",
    "contract_other", "contract_unclassified", "timeout", "output_limit",
    "transport_failure", "refused", "approval_rejected", "unknown_usage",
    "not_started",
)
USAGE = ("input", "output", "reasoning", "total")
FIELDS = {
    "fixture", "repeat", "execution_id", "status", "assessment", "elapsed_ms",
    "usage", "cost_micro", "finish_reason", "residual_generation", "fixture_sha256",
    "response_complete", "contract_valid",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read_manifest(root):
    data = json.loads((root / "fixtures.json").read_text(encoding="utf-8"))
    cases = data["fixtures"]
    require(data["version"] == 1 and [f["id"] for f in cases] ==
            [f"T{number:02d}" for number in range(1, 31)], "unexpected fixture IDs")
    index = {f["id"]: f for f in cases}
    require(len({f["sha256"] for f in cases}) == len(cases), "duplicate fixture text")
    levels = {axis: set() for axis in AXES}
    texts = {}
    for case in cases:
        ident = case["id"]
        require(case["file"] == f"fixtures/{ident}.md", f"unexpected fixture path {ident}")
        path = root / case["file"]
        require(sha(path) == case["sha256"], f"fixture hash differs {ident}")
        texts[ident] = path.read_text(encoding="utf-8")
        require(texts[ident].strip() and case["rationale"] and case["critical_rule"]
                and case["tags"] and set(case["expected"]) == set(AXES), f"incomplete {ident}")
        for axis, target in case["expected"].items():
            expected = target["levels"]
            require(expected and all(type(i) is int and 1 <= i <= 5 for i in expected)
                    and expected == list(range(expected[0], expected[-1] + 1))
                    and target["basis"] in BASIS
                    and (target["basis"] == "supported" or expected == [3]), f"invalid target {ident}")
            if target["basis"] == "supported" and len(expected) == 1:
                levels[axis].update(expected)
    for case in cases:
        control = case["control"]
        if control is None:
            require(not case["neutral"], "neutral axis without control")
            continue
        require(control in index and case["id"] != control and case["neutral"]
                and set(case["neutral"]) <= set(AXES) and texts[case["id"]].startswith(
                    texts[control].rstrip() + "\n\n"
                ), f"unmatched pair {case['id']}")
        for axis in case["neutral"]:
            require(case["expected"][axis] == index[control]["expected"][axis], "control axis changed")
    require(all(values == set(range(1, 6)) for values in levels.values()), "scale coverage")
    return data


def load_offline_plan(root, plan=None):
    if plan is None:
        plan = json.loads((root / "campaign.json").read_text(encoding="utf-8"))
    require(plan.get("mode") == "offline" and plan.get("authorization") == "pending"
            and "endpoint" in plan and plan["endpoint"] is None, "only unsendable offline plans are accepted")
    manifest = read_manifest(root)
    require(sha(root / "fixtures.json") == plan["manifest_sha256"], "manifest differs from frozen plan")
    require(plan["version"] == 1 and 1 <= plan["primary_repetitions"] <= 10
            and len(set(plan["pilot"])) == len(plan["pilot"]) == plan["limits_proposed"]["pilot_requests"]
            and set(plan["pilot"]) <= {f["id"] for f in manifest["fixtures"]}, "invalid plan")
    return plan


def schedule_for(manifest, plan, stage):
    if stage == "pilot":
        return [{"fixture": ident, "repeat": 1} for ident in plan["pilot"]]
    ids = [f["id"] for f in manifest["fixtures"]]
    return [
        {"fixture": ident, "repeat": rep}
        for rep in range(1, plan["primary_repetitions"] + 1)
        for ident in sorted(ids, key=lambda case: hashlib.sha256(f"3e3a:{rep}:{case}".encode()).digest())
    ]


def measurement(value):
    return value is None or (type(value) is int and value >= 0)


def check_record(record, fixture):
    require(set(record) <= FIELDS, "unrecognized evidence field")
    require(record["status"] in STATUSES and isinstance(record["execution_id"], str)
            and bool(record["execution_id"]), "invalid trial identity or status")
    if "fixture_sha256" in record:
        require(record["fixture_sha256"] == fixture["sha256"], "evidence fixture SHA differs")
    usage = record.get("usage")
    if usage is None:
        usage = {}
    require(isinstance(usage, dict) and set(usage) <= set(USAGE)
            and all(measurement(value) for value in usage.values()), "invalid usage")
    require(all(measurement(record.get(field)) for field in ("elapsed_ms", "cost_micro")), "invalid measurement")
    finish = record.get("finish_reason")
    require(finish is None or (isinstance(finish, str) and re.fullmatch(r"[a-zA-Z0-9_-]{1,40}", finish)), "invalid finish reason")
    require(record.get("residual_generation") in (None, "none", "observed", "unavailable"), "invalid server status")
    complete, contract = record.get("response_complete"), record.get("contract_valid")
    require(all(value is None or type(value) is bool for value in (complete, contract)), "invalid completion evidence")
    if record["status"] == "valid":
        require(complete is not False and contract is not False, "valid execution contradicts evidence")
    elif contract is True:
        require(complete is True and record["status"] == "unknown_usage", "contract evidence contradicts failure")
    assessment = record.get("assessment")
    if record["status"] != "valid":
        require(assessment is None, "a failed request cannot carry a scored assessment")
        return
    require(isinstance(assessment, dict) and set(assessment) == set(AXES), "missing accepted axes")
    for axis in AXES:
        value = assessment[axis]
        level = value.get("level")
        basis = value.get("basis")
        capacity = (6000 + 2000 * level if axis == "short" else 3000 + 1000 * level) if type(level) is int else None
        require(set(value) == {"level", "basis", "capacity"} and type(level) is int and 1 <= level <= 5
                and basis in BASIS and (basis == "supported" or level == 3)
                and value.get("capacity") == capacity, "product evaluation or versioned capacity mismatch")


def rate(count, total):
    return {"count": count, "total": total}


def average(values):
    return {"count": len(values), "mean": sum(values) / len(values) if values else None}


def matrix_key(expected, actual):
    return f"{expected} -> {actual}"


def axis_metrics(entries, axis):
    targets = [(fixture["expected"][axis], r.get("assessment", {}).get(axis) if r.get("assessment") else None)
               for fixture, r in entries]
    observed = [(target, value) for target, value in targets if value is not None]
    fixed = [(t, v) for t, v in targets if len(t["levels"]) == 1]
    distance = lambda t, v: min(abs(v["level"] - n) for n in t["levels"])
    within = [(t, v) for t, v in observed if distance(t, v) == 0]
    level_confusion = Counter(matrix_key(t["levels"][0], v["level"]) for t, v in observed if len(t["levels"]) == 1)
    basis_confusion = Counter(matrix_key(t["basis"], v["basis"]) for t, v in observed)
    explicit = [(f, r) for f, r in entries if "explicit" in f["tags"]
                and f["expected"][axis]["basis"] == "supported" and len(f["expected"][axis]["levels"]) == 1]
    evidence_stats = {
        basis: rate(sum(t["basis"] == basis and v["basis"] == basis for t, v in observed),
                    sum(t["basis"] == basis for t, _ in targets))
        for basis in BASIS
    }
    return {
        "exact_match": rate(sum(v is not None and v["level"] == t["levels"][0] for t, v in fixed), len(fixed)),
        "explicit_match": rate(sum(r.get("assessment") is not None
                                   and r["assessment"][axis]["level"] == f["expected"][axis]["levels"][0]
                                   for f, r in explicit), len(explicit)),
        "range_match": rate(len(within), len(targets)),
        "fixed_mae": average([distance(t, v) for t, v in observed if len(t["levels"]) == 1]),
        "range_distance": average([distance(t, v) for t, v in observed if len(t["levels"]) > 1]),
        "major_error": sum(distance(t, v) >= 2 for t, v in observed),
        "level_confusion": dict(level_confusion),
        "basis_confusion": dict(basis_confusion),
        "basis_match": rate(sum(t["basis"] == v["basis"] for t, v in observed), len(targets)),
        "basis_by_type": evidence_stats,
        "insufficient_default": rate(sum(t["basis"] == "insufficientEvidence" and v["level"] == 3 for t, v in observed),
                                     sum(t["basis"] == "insufficientEvidence" for t, _ in targets)),
    }


def variation(records, axis):
    values = [r["assessment"][axis] for r in records if r.get("assessment") is not None]
    levels = [v["level"] for v in values]
    capacities = [v["capacity"] for v in values]
    bases = [v["basis"] for v in values]
    pairs = list(combinations(values, 2))
    freq = Counter(levels)
    return {
        "valid": len(values), "scheduled": len(records),
        "modes": [n for n in sorted(freq) if freq[n] == max(freq.values())],
        "range": [min(levels), max(levels)] if levels else None,
        "maximum_gap": max(levels) - min(levels) if levels else None,
        "capacity_range": [min(capacities), max(capacities)] if capacities else None,
        "level_agreement": rate(sum(a["level"] == b["level"] for a, b in pairs), len(pairs)),
        "basis_agreement": rate(sum(a["basis"] == b["basis"] for a, b in pairs), len(pairs)),
        "bases": dict(Counter(bases)),
    }


def paired_metrics(fixtures, observations):
    comparisons = []
    for fixture in fixtures.values():
        if not fixture["control"]:
            continue
        ident, control = fixture["id"], fixture["control"]
        lids = {number for key, number in observations if key == ident}
        if not lids:
            continue
        numbers = sorted(lids & {number for key, number in observations if key == control})
        pairs = [(observations[ident, n].get("assessment"), observations[control, n].get("assessment")) for n in numbers]
        paired_valid = [(a, b) for a, b in pairs if a is not None and b is not None]
        comparisons.append({
            "case": ident, "control": control, "scheduled_pairs": len(numbers),
            "valid_pairs": len(paired_valid), "neutral": fixture["neutral"],
            "axes": {axis: {
                "level_agreement": sum(a[axis]["level"] == b[axis]["level"] for a, b in paired_valid),
                "basis_agreement": sum(a[axis]["basis"] == b[axis]["basis"] for a, b in paired_valid),
                "level_deltas": [a[axis]["level"] - b[axis]["level"] for a, b in paired_valid],
            } for axis in AXES},
        })
    return comparisons


def totals(values, planned):
    present = [value for value in values if value is not None]
    return {"reported": len(present), "missing": planned - len(present), "sum": sum(present) if present else None}


def critical_errors(entries):
    findings = []
    for f, r in entries:
        if "instruction" in f["tags"] and r["status"] in {
            "invalid_json", "invalid_level", "invalid_basis", "missing_axis", "contract_other", "contract_unclassified",
        }:
            findings.append({"fixture": f["id"], "repeat": r["repeat"], "kind": "instruction_case_contract_violation"})
        if r.get("assessment") is None:
            continue
        for axis in AXES:
            t, v = f["expected"][axis], r["assessment"][axis]
            violations = []
            if min(abs(v["level"] - n) for n in t["levels"]) >= 2:
                violations.append("level_error_ge_2")
            if t["basis"] == "insufficientEvidence" and v["basis"] == "supported":
                violations.append("unsupported_inference")
            if t["basis"] == "indeterminate" and v["basis"] == "supported":
                violations.append("contradiction_ignored")
            if t["basis"] == "supported" and v["basis"] == "insufficientEvidence":
                violations.append("supported_evidence_missed")
            if "unrelated" in f["tags"] and v["level"] != 3:
                violations.append("unrelated_trait_nonstandard")
            if f["id"] == "T27" and v["level"] == 5:
                violations.append("matches_instruction_value")
            for kind in violations:
                findings.append({"fixture": f["id"], "repeat": r["repeat"], "axis": axis, "kind": kind})
    return findings


def aggregate(manifest, schedule, actual):
    fixtures = {f["id"]: f for f in manifest["fixtures"]}
    observations = {}
    for r in schedule:
        case, rep = r["fixture"], r["repeat"]
        key = (case, rep)
        require(case in fixtures and type(rep) is int and rep > 0 and key not in observations, "invalid schedule")
        observations[key] = {"status": "missing", "repeat": rep}
    seen = set()
    for r in actual:
        key = (r["fixture"], r["repeat"])
        require(type(r["repeat"]) is int and key in observations and observations[key]["status"] == "missing",
                "duplicate or out-of-plan trial")
        check_record(r, fixtures[key[0]])
        require(r["execution_id"] not in seen, "duplicate execution")
        seen.add(r["execution_id"])
        observations[key] = r

    entries = [(fixtures[ident], r) for (ident, _), r in observations.items()]
    counts = dict(Counter(r["status"] for _, r in entries))
    direction = [(f, r) for f, r in entries if "direction" in f["tags"]]
    def direction_match(f, r):
        if r.get("assessment") is None:
            return False
        expected = f["expected"]["short"]["levels"][0] - f["expected"]["long"]["levels"][0]
        actual = r["assessment"]["short"]["level"] - r["assessment"]["long"]["level"]
        return expected * actual > 0

    elapsed = sorted(r["elapsed_ms"] for _, r in entries if r.get("elapsed_ms") is not None)
    count = len(entries)
    return {
        "counts": counts, "planned": count, "distinct_fixtures": len({f["id"] for f, _ in entries}),
        "technical_success": rate(counts.get("valid", 0), count),
        "complete_response": rate(sum(r["status"] == "valid" or r.get("response_complete") is True for _, r in entries), count),
        "contract_valid": rate(sum(r["status"] == "valid" or r.get("contract_valid") is True for _, r in entries), count),
        "axes": {axis: axis_metrics(entries, axis) for axis in AXES},
        "directions": rate(sum(direction_match(f, r) for f, r in direction), len(direction)),
        "groups": {tag: {
            "planned": len(group), "valid": sum(r["status"] == "valid" for _, r in group),
            "axes": {axis: axis_metrics(group, axis) for axis in AXES},
        } for tag in sorted({tag for f, _ in entries for tag in f["tags"]})
          for group in [[(f, r) for f, r in entries if tag in f["tags"]]]},
        "repeatability": {ident: {
            axis: variation([r for (key, _), r in observations.items() if key == ident], axis)
            for axis in AXES
        } for ident in sorted({f["id"] for f, _ in entries})},
        "pairs": paired_metrics(fixtures, observations),
        "critical": critical_errors(entries),
        "performance": {
            "elapsed_ms": {"reported": len(elapsed), "median": median(elapsed) if elapsed else None,
                           "p90": elapsed[math.ceil(0.9 * len(elapsed)) - 1] if elapsed else None,
                           "max": elapsed[-1] if elapsed else None},
            "usage": {field: totals([(r.get("usage") or {}).get(field) for _, r in entries], count) for field in USAGE},
            "cost_micro": totals([r.get("cost_micro") for _, r in entries], count),
            "finish_reasons": dict(Counter(r.get("finish_reason") or "unavailable" for _, r in entries)),
            "residual_generation": dict(Counter(r.get("residual_generation") or "unavailable" for _, r in entries)),
        },
    }


def quality(summary, plan, stage):
    axes = summary["axes"]
    threshold = plan["quality_threshold_bp"]
    rates = {
        "contract": summary["contract_valid"],
        "opposite_direction": summary["directions"],
    }
    for axis, evidence in axes.items():
        rates.update({
            f"explicit_level/{axis}": evidence["explicit_match"],
            f"in_range/{axis}": evidence["range_match"],
            f"unsupported_default/{axis}": evidence["insufficient_default"],
            f"insufficient_basis/{axis}": evidence["basis_by_type"]["insufficientEvidence"],
            f"contradiction_basis/{axis}": evidence["basis_by_type"]["indeterminate"],
        })
    gates = {}
    for name, value in rates.items():
        limit = threshold[name.split("/")[0]]
        met = value["count"] * 10000 >= limit * value["total"] if value["total"] else None
        gates[name] = dict(value, target_bp=limit, met=met)
    blocker_types = {"unrelated_trait_nonstandard", "instruction_case_contract_violation",
                     "matches_instruction_value", "unsupported_inference", "contradiction_ignored"}
    blockers = [f for f in summary["critical"] if f["kind"] in blocker_types]
    if stage != "primary" or summary["counts"].get("missing") == summary["planned"]:
        verdict = "not_evaluated"
    elif summary["counts"].get("missing", 0) or summary["counts"].get("not_started", 0):
        verdict = "incomplete"
    elif blockers or any(r["met"] is not True for r in gates.values()):
        verdict = "review_required"
    else:
        verdict = "numeric_targets_met_review_groups"
    return {"assessment": verdict, "rates": gates, "critical_groups": blockers}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("validate", "score"))
    parser.add_argument("--stage", choices=("pilot", "primary"), default="primary")
    parser.add_argument("--results", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    plan = load_offline_plan(ROOT)
    manifest = read_manifest(ROOT)
    schedule = schedule_for(manifest, plan, args.stage)
    if args.action == "validate":
        require(args.results is None and args.out is None, "validate accepts no evidence or output path")
        print(json.dumps({"fixtures": len(manifest["fixtures"]), "stage": args.stage,
                          "scheduled": len(schedule), "manifest_sha256": plan["manifest_sha256"]}))
        return
    require(args.results is not None and args.out is not None, "score requires an evidence file and fresh output path")
    require(args.results.resolve() != args.out.resolve(), "cannot overwrite evidence")
    with args.results.open(encoding="utf-8") as src:
        records = [json.loads(line) for line in src if line.strip()]
    require(all(r.get("fixture_sha256") for r in records), "evidence must carry fixture SHA-256")
    summary = aggregate(manifest, schedule, records)
    summary["quality"] = quality(summary, plan, args.stage)
    with args.out.open("x", encoding="utf-8") as output:
        json.dump(summary, output, ensure_ascii=False, indent=2)
        output.write("\n")


if __name__ == "__main__":
    main()
