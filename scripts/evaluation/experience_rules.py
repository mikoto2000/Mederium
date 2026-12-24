"""Version 1 rules operate on scoped public observations and fixed manual reviews."""

from collections import Counter

from scripts.experiment_harness.core import HarnessError


AXES = {
    "world-fit": ("consistent", "contradiction"),
    "place-fit": ("consistent", "contradiction"),
    "world-use": ("meaningful", "mention-only", "natural-nonuse"),
    "place-use": ("meaningful", "mention-only", "natural-nonuse"),
    "overadaptation": ("natural", "excessive"),
}
WINDOW_SIZE = 10
AXIS_UNIT = {key: "claim" if key.endswith("-fit") else "setting-opportunity" for key in AXES}
AXIS_UNIT["overadaptation"] = "fixed-turn-window"
UNCERTAIN = ("unknown", "excluded", "unreviewed")


def fraction(numerator, denominator):
    return {"numerator": numerator, "denominator": denominator,
            "rate": numerator / denominator if denominator else None}


def silence(trial, _review):
    events = [event for event in trial.events.values() if event["kind"] == "SilenceRecorded"]
    return {"status": "scored" if trial.turns else "no-observations", "unit": "normal-turn",
            "rates": {"silent": fraction(len(events), len(trial.turns))}, "evidence": events}


def overadaptation_windows(trial, rows):
    votes = {row["id"]: row for row in rows}
    windows = []
    for first in range(1, trial.slot["maxTurns"] + 1, WINDOW_SIZE):
        last = min(first + WINDOW_SIZE - 1, trial.slot["maxTurns"])
        start, end = max(first, trial.window["first"]), min(last, trial.window["last"])
        if start > end:
            continue
        observed = [turn["number"] for turn in trial.turns if start <= turn["number"] <= end]
        candidate_events = [event for event in trial.events.values()
                            if start <= event["turnNumber"] <= end
                            and event["kind"] in ("UtterancePublished", "ActivityChanged")]
        key = f"{first}-{last}"
        vote = votes.pop(key, None)
        can_rate = start == first and end == last and len(observed) == last - first + 1
        status = "clipped" if (first, last) != (start, end) else "missing"
        if vote:
            if (not can_rate or not any(first <= event["turnNumber"] <= last for event in vote["evidence"])
                    or (not candidate_events and vote["label"] != "excluded")):
                raise HarnessError("ExperienceWindowVoteInvalid")
            status = vote["label"]
        elif can_rate:
            status = "unreviewed" if candidate_events else "excluded"
        windows.append({
            "id": key, "first": first, "last": last, "length": last - first + 1,
            "observed": len(observed), "coverageComplete": can_rate, "status": status,
        })
    if votes:
        raise HarnessError("ExperienceWindowVoteInvalid")
    return windows


def axis(rule, trial, review):
    allowed = AXES[rule]
    rows = review["rows"] if review else []
    for row in rows:
        settings = {entry["kind"] for entry in row["settings"]}
        if row["label"] not in (*allowed, *UNCERTAIN) or not row["evidence"]:
            raise HarnessError("ExperienceAxisLabelInvalid")
        if row["label"] in allowed:
            needs = "world" if rule.startswith("world-") else "place"
            participation = any(event["observationKind"] == "publicParticipation" for event in row["evidence"])
            if (rule == "overadaptation" and not settings & {"world", "place"}
                    or rule != "overadaptation" and needs not in settings
                    and not (rule == "place-fit" and participation)):
                raise HarnessError("ExperienceAxisSettingRequired")
        if rule == "overadaptation" and row["label"] == "excessive":
            if len({event["turnNumber"] for event in row["evidence"]
                    if event["kind"] == "UtterancePublished"}) < 3:
                raise HarnessError("ExperienceOveradaptationEvidenceInsufficient")
    windows = overadaptation_windows(trial, rows) if rule == "overadaptation" else []
    counts = Counter(row["label"] for row in rows)
    if windows:
        without_vote = {window["id"] for window in windows} - {row["id"] for row in rows}
        counts.update(window["status"] for window in windows if window["id"] in without_vote
                      and window["status"] in ("unreviewed", "excluded"))
    judged = sum(counts[label] for label in allowed)
    status = review["status"] if review else "unreviewed"
    if not trial.turns:
        status = "no-observations"
    elif status == "reviewed" and counts["unreviewed"]:
        status = "partial"
    return {
        "status": status, "unit": AXIS_UNIT[rule],
        "counts": {"candidates": judged + sum(counts[label] for label in UNCERTAIN), "judged": judged,
                   **{label: counts[label] for label in UNCERTAIN}},
        "rates": {label: fraction(counts[label], judged) for label in allowed},
        "review": {key: review[key] for key in ("reviewer", "packetId", "reason")} if review else None,
        "rows": rows, **({"windows": windows} if rule == "overadaptation" else {}),
    }


def checked_rule(rule, run, trial, review):
    try:
        return run(trial, review)
    except HarnessError as error:
        return {"status": "failed", "rule": rule, "reason": error.code, "rates": {}}
