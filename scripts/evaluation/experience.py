"""Evaluate approved v3 public comparison artifacts offline."""

import argparse
import hashlib
import os
import re
import sys
import tempfile
from contextlib import contextmanager
from dataclasses import dataclass
from functools import partial
from pathlib import Path

from scripts.evaluation import (
    comparison_result, experience_activity, experience_ballot, experience_calibration, experience_legacy,
    experience_rules, selected_result,
)
from scripts.evaluation.experience_ballot import require, token
from scripts.evaluation.experience_rules import AXES, axis, checked_rule, fraction, silence
from scripts.evaluation.selected_result import START_LIMIT, natural, read_document, shape
from scripts.experiment_harness import core, file_pin
from scripts.experiment_harness.core import HarnessError, canonical, digest, read_json
from scripts.experiment_harness.file_pin import directory_identity, pin_directory, pin_file


EVIDENCE_KIND = {
    "UtterancePublished": "reportedSpeech",
    "ActivityChanged": "publicActivityDisplay",
    "AgentJoined": "publicParticipation",
    "AgentLeft": "publicParticipation",
    "SilenceRecorded": "explicitSilence",
}


def local_path(path):
    require(path.is_absolute() and all(
        part not in (".", "..") and ":" not in part and not part.endswith((" ", "."))
        and not Path(part).is_reserved() for part in path.parts[1:]
    ), "ExperiencePathInvalid")
    return path


def load_sidecar(path, limit, code):
    with pin_file(local_path(path)) as stream:
        require(os.fstat(stream.fileno()).st_nlink == 1, code)
        raw = stream.read(limit + 1)
    require(0 < len(raw) <= limit, code)
    return read_json(raw), hashlib.sha256(raw).hexdigest()


@dataclass(frozen=True)
class Trial:
    slot: dict
    window: dict
    turns: list
    events: dict
    coverage: dict
    source: dict | None

    def as_report(self):
        return {**self.slot, "window": self.window, "coverage": self.coverage,
                "source": self.source, "turns": self.turns, "events": list(self.events.values())}


def normalize(slot, window, public):
    first, last = window["first"], window["last"]
    payload = public["report"]["result"] if public else None
    turns = [turn for turn in payload["turns"] if first <= turn["number"] <= last] if payload else []
    numbers = {turn["turnId"]: turn["number"] for turn in turns}
    events = {
        event["eventId"]: {"trialId": slot["trialId"], "turnNumber": numbers[event["turnId"]],
                           "observationKind": EVIDENCE_KIND[event["kind"]],
                           **{key: value for key, value in event.items() if key != "text"}}
        for event in (public["events"] if public else []) if event["turnId"] in numbers
    }
    planned = last - first + 1
    uncovered = planned - len(turns)
    coverage = {
        "planned": planned, "observed": len(turns), "missing": uncovered,
        "missingRange": [first + len(turns), last] if uncovered else None,
        "spanComplete": uncovered == 0,
        "excludedByWindow": slot["maxTurns"] - planned,
        "confirmedOutsideWindow": (len(payload["turns"]) - len(turns)) if payload else None,
        "reason": ("unstarted" if slot["state"] == "unstarted" else "unverified"
                   if not payload else "incomplete" if uncovered else None),
    }
    source = ({"formatVersion": public["report"]["formatVersion"],
               "completion": payload["completion"], "usage": payload["usage"],
               "selectedResultSha256": slot["resultSha256"],
               "participantKeys": sorted(public["report"]["residentKeys"].values()),
               "events": payload["events"]} if public else None)
    return Trial(slot, window, turns, events, coverage, source)


def validate_request(request, header):
    require(shape(request, "formatVersion comparisonId planSha256 material approvalRef publicScope trials rules")
            and natural(request["formatVersion"], 1, 1)
            and request["comparisonId"] == header["comparisonId"]
            and request["planSha256"] == header["planSha256"]
            and request["material"] in ("synthetic", "generated")
            and token(request["approvalRef"])
            and isinstance(request["publicScope"], list)
            and sorted(request["publicScope"]) == sorted(header["plan"]["publicScope"]))
    slots = {slot["trialId"]: slot for slot in header["trials"]}
    require(isinstance(request["trials"], list) and len(request["trials"]) == len(slots))
    windows = {}
    for grant in request["trials"]:
        require((shape(grant, "trialId") or shape(grant, "trialId first last"))
                and token(grant["trialId"]) and grant["trialId"] in slots and grant["trialId"] not in windows)
        limit = slots[grant["trialId"]]["maxTurns"]
        first, last = grant.get("first", 1), grant.get("last", limit)
        require(natural(first, 1, limit) and natural(last, first, limit))
        windows[grant["trialId"]] = {"first": first, "last": last}
    rules = request["rules"]
    require(isinstance(rules, list) and 0 < len(rules) <= len(RULES))
    selected = {}
    for rule in rules:
        require(shape(rule, "id version") and rule["id"] in RULES
                and natural(rule["version"], 1, 1) and rule["id"] not in selected,
                "ExperienceRuleUnknown")
        selected[rule["id"]] = rule
    return windows, selected


RULES = {**{key: partial(axis, key) for key in AXES}, "activity": experience_activity.activity,
         "legacy-eight": experience_legacy.legacy, "silence": silence}
MANUAL_RULES = set(RULES) - {"silence"}


def aggregate_rates(rows):
    rates = {}
    keys = sorted({key for row in rows for key in row["rates"]})
    for key in keys:
        values = [row["rates"][key] for row in rows if key in row["rates"]]
        rates[key] = fraction(sum(value["numerator"] for value in values),
                              sum(value["denominator"] for value in values))
        individual = [value["rate"] for value in values if value["rate"] is not None]
        rates[key]["range"] = [min(individual), max(individual)] if individual else None
    return rates


def compare(trials, rule_ids, eligible):
    result = {}
    for rule_id in rule_ids:
        conditions = {}
        complete = eligible and all(trial["rules"][rule_id]["status"] in ("reviewed", "scored")
                                    for trial in trials)
        for condition in ("A", "B"):
            rows = []
            for trial in trials:
                if trial["condition"] == condition:
                    outcome = trial["rules"][rule_id]
                    rows.append({"trialId": trial["trialId"], "repetition": trial["repetition"],
                                 "status": outcome["status"], "rates": outcome.get("rates", {}),
                                 "counts": outcome.get("counts", {}), "values": outcome.get("values", {})})
            conditions[condition] = {"trials": rows, "rates": aggregate_rates(rows) if complete else {}}
        left, right = (conditions[key]["rates"] for key in ("A", "B"))
        delta = {key: right[key]["rate"] - left[key]["rate"]
                 for key in left.keys() & right.keys()
                 if left[key]["rate"] is not None and right[key]["rate"] is not None}
        result[rule_id] = {"status": "descriptive" if complete else "diagnostic-only",
                           "conditions": conditions, "differenceBMinusA": delta}
    return result


def source_fingerprint():
    paths = [
        Path(__file__), *(Path(module.__file__) for module in (
            comparison_result, core, file_pin, selected_result, experience_activity, experience_ballot,
            experience_calibration, experience_legacy, experience_rules,
        )),
    ]
    return {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in paths}


def evaluate(header, verified, request, request_sha, settings, ballot, calibration_ballot):
    windows, selected = validate_request(request, header)
    report = {
        "formatVersion": 1, "evaluator": {"version": 1, "sourceSha256": source_fingerprint()},
        "comparisonId": header["comparisonId"], "planSha256": header["planSha256"],
        "collectionFormatVersion": header["formatVersion"], "comparisonStartedSha256": digest(header),
        "promptVersions": header["plan"]["promptVersions"],
        "definitionId": header["plan"]["definitionId"], "producer": header["producer"],
        "requestSha256": request_sha, "material": request["material"],
        "approvalRef": request["approvalRef"], "publicScope": request["publicScope"],
        "rules": list(selected.values()), "state": "unconfirmed", "comparisonEligible": False,
    }
    settings_value, settings_sha = settings
    index = experience_ballot.settings_index(settings_value, header) if settings_value is not None else {}
    ballot_value, ballot_sha = ballot
    report["settingsSha256"] = settings_sha
    report["ballotSha256"] = ballot_sha
    alternate_value, alternate_sha = calibration_ballot
    report["calibrationBallotSha256"] = alternate_sha
    if "manifest" not in verified:
        return report
    report["comparisonResultSha256"] = digest(verified["manifest"])
    terminal = verified["manifest"]["result"]
    public = {trial["report"]["trialId"]: trial for trial in verified["public"]}
    seen_turns, seen_events = set(), set()
    for published in public.values():
        turns = {turn["turnId"] for turn in published["report"]["result"]["turns"]}
        events = {event["eventId"] for event in published["events"]}
        require(seen_turns.isdisjoint(turns) and seen_events.isdisjoint(events), "ExperienceEvidenceIdReused")
        seen_turns.update(turns)
        seen_events.update(events)
    trials = [normalize(slot, windows[slot["trialId"]], public.get(slot["trialId"]))
              for slot in terminal["trials"]]
    eligible = (terminal["state"] == "completed" and terminal["resolved"]
                and all(trial.slot["state"] == "completed" and
                        trial.coverage["excludedByWindow"] == 0 and trial.coverage["spanComplete"]
                        for trial in trials))
    by_id = {trial.slot["trialId"]: trial for trial in trials}
    reviews = (experience_ballot.ballots(ballot_value, header, index, settings_sha, by_id, MANUAL_RULES)
               if ballot_value is not None else {})
    alternate = (experience_ballot.ballots(alternate_value, header, index, settings_sha, by_id, MANUAL_RULES)
                 if alternate_value is not None else {})
    rows, calibration_trials = [], []
    for trial in trials:
        trial_id = trial.slot["trialId"]
        outcomes = {key: checked_rule(key, RULES[key], trial, reviews.get((trial_id, key))) for key in selected}
        row = {**trial.as_report(), "rules": outcomes,
               "reviewSamples": experience_calibration.review_samples(trial)}
        published = public.get(trial_id)
        if published:
            segment = published["report"]["result"].get("segment")
            if segment and segment["generation"] > 1:
                row["resume"] = segment
        rows.append(row)
        if alternate_value is not None:
            primary_votes, alternate_votes = {}, {}
            for key in selected.keys() & MANUAL_RULES:
                if outcomes[key]["status"] != "failed":
                    primary_votes[key] = reviews.get((trial_id, key))
                second = alternate.get((trial_id, key))
                if second and checked_rule(key, RULES[key], trial, second)["status"] != "failed":
                    alternate_votes[key] = second
            calibration_trials.append((trial_id, trial, primary_votes, alternate_votes))
    return {**report, "state": terminal["state"], "resolved": terminal["resolved"],
            "comparisonEligible": eligible, "trials": rows,
            "comparison": compare(rows, selected, eligible),
            "calibration": experience_calibration.calibrate(ballot_value, alternate_value, calibration_trials,
                                                           sorted(selected.keys() & MANUAL_RULES), request["material"])}


def metric_text(rates):
    return ", ".join(f"{label} {value['numerator']}/{value['denominator']}"
                     for label, value in rates.items())


def markdown(report):
    lines = ["# 体験評価", "", f"集合 {report['comparisonId']} · {report['state']}", "",
             f"指定全範囲の比較 {'成立' if report['comparisonEligible'] else '未成立'}", ""]
    for trial in report.get("trials", []):
        coverage = trial["coverage"]
        lines.extend([f"## {trial['condition']}{trial['repetition']} · {trial['state']}", "",
                      f"観測 {coverage['observed']}/{coverage['planned']} ターン、欠測 {coverage['missing']}、"
                      f"指定範囲外 {coverage['excludedByWindow']}", ""])
        for rule_id, row in trial["rules"].items():
            rate = metric_text(row.get("rates", {}))
            suffix = f" · {rate}" if rate else ""
            lines.append(f"- {rule_id} · {row['status']}{suffix}")
            if "reason" in row:
                lines.append(f"  - {row['reason']}")
            if "counts" in row:
                counts = ", ".join(f"{key} {value}" for key, value in row["counts"].items()
                                   if type(value) is int)
                lines.append(f"  - {counts}")
            if "metrics" in row:
                for key, metric in row["metrics"].items():
                    value = metric["value"] if metric["value"] is not None else "—"
                    lines.append(f"  - {key} · {metric['status']} · {value}")
            examples = {}
            for entry in [*row.get("rows", []), *row.get("activities", [])]:
                if entry["evidence"]:
                    examples.setdefault(entry["label"], entry)
            for label, entry in examples.items():
                refs = ", ".join(f"t{event['turnNumber']} #{event['sequence']} {event['eventId']}"
                                 for event in entry["evidence"][:3])
                sections = ", ".join(item["id"] for item in entry["settings"])
                lines.append(f"  - {label} · {refs}" + (f" · {sections}" if sections else ""))
        lines.append("")
    if "comparison" in report:
        lines.extend(["## 条件別集計", ""])
        for rule, row in report["comparison"].items():
            lines.append(f"- {rule} · {row['status']}")
            for condition, values in row["conditions"].items():
                if values["rates"]:
                    lines.append(f"  - {condition} · {metric_text(values['rates'])}")
            delta = ", ".join(f"{key} {value:+.3f}" for key, value in sorted(row["differenceBMinusA"].items()))
            if delta:
                lines.append(f"  - B−A · {delta}")
        lines.extend(["", f"評定票の校正 · {report['calibration']['status']}", ""])
    return "\n".join(lines)


@contextmanager
def pin_output(source_root, destination):
    destination = local_path(destination)
    require(re.fullmatch(r"[A-Za-z]:", destination.drive) and destination.name, "ExperiencePathInvalid")
    # Pin the fixed-drive parent before probing the output name.
    with pin_directory(destination.parent), pin_directory(source_root) as source:
        source_identity = directory_identity(source)
        for parent in destination.parents:
            with pin_directory(parent) as handle:
                require(directory_identity(handle) != source_identity, "ExperienceOutputOverlapsSource")
        require(not os.path.lexists(destination), "ExperienceOutputCollision")
        yield destination


def publish(destination, report):
    raw_report = canonical(report) + b"\n"
    readable_report = markdown(report).encode("utf-8")
    staging = Path(tempfile.mkdtemp(prefix=".experience-", dir=destination.parent))
    try:
        with pin_directory(staging):
            with (staging / "report.json").open("xb") as file:
                file.write(raw_report)
            with (staging / "report.md").open("xb") as file:
                file.write(readable_report)
        # Windows rename refuses an existing target, including a concurrent publisher.
        os.rename(staging, destination)
    except OSError:
        if staging.exists():
            with pin_directory(staging):
                for name in ("report.json", "report.md"):
                    (staging / name).unlink(missing_ok=True)
            staging.rmdir()
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("comparison", type=Path)
    parser.add_argument("--request", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--settings", type=Path)
    parser.add_argument("--ballot", type=Path)
    parser.add_argument("--calibration-ballot", type=Path)
    args = parser.parse_args()
    try:
        comparison = local_path(args.comparison)
        with pin_output(comparison.parent, args.output) as output:
            request, request_sha = load_sidecar(args.request, 64 * 1024, "ExperienceRequestInvalid")
            with pin_directory(comparison), pin_file(comparison / "comparison-started.json"):
                header = read_document(comparison / "comparison-started.json", START_LIMIT)
                validate_request(request, header)
                verified, _ = comparison_result.read_comparison_result(comparison)
                settings = (load_sidecar(args.settings, 256 * 1024, "ExperienceSettingMismatch")
                            if args.settings else (None, None))
                ballot = (load_sidecar(args.ballot, 2 * 1024 * 1024, "ExperienceBallotInvalid")
                          if args.ballot else (None, None))
                calibration = (load_sidecar(args.calibration_ballot, 2 * 1024 * 1024, "ExperienceBallotInvalid")
                               if args.calibration_ballot else (None, None))
                report = evaluate(header, verified, request, request_sha, settings, ballot, calibration)
                publish(output, report)
    except (OSError, KeyError, ValueError, TypeError, RecursionError, HarnessError) as error:
        print(getattr(error, "code", "ExperienceInputOrOutputInvalid"), file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
