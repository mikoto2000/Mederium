"""Validate manual activity lifecycle observations in a bounded public turn window."""

from collections import Counter, defaultdict

from scripts.evaluation.experience_ballot import require, token
from scripts.evaluation.experience_rules import fraction
from scripts.evaluation.selected_result import natural, shape


MARKS = (
    "proposal", "plan", "agreement", "start", "local-progress", "overall-progress",
    "repetition", "pause", "resume", "completion-claim", "completion", "confirmation",
    "abandon", "interrupt", "transition", "continues",
)
ENDINGS = ("completed", "abandoned", "interrupted", "continuing", "paused",
           "missing", "unknown", "no-endpoint", "planned-only")
CLOSED = ("completed", "abandoned", "interrupted")
CODE = "ExperienceActivityInvalid"


def turn_span(evidence):
    first = min(event["turnNumber"] for event in evidence)
    last = max(event["turnNumber"] for event in evidence)
    return {"first": first, "last": last, "turnDifference": last - first}


def confirm_completion(marks):
    culmination, support = marks["completion"], marks["confirmation"]
    require(culmination and support, CODE)
    require(any(
        first["sequence"] < later["sequence"]
        and later["kind"] in ("UtterancePublished", "ActivityChanged")
        and (first["observationKind"] != later["observationKind"]
             or first["subjectResidentKey"] != later["subjectResidentKey"]
             or first["turnNumber"] < later["turnNumber"])
        for first in culmination for later in support
    ), CODE)


def activity_row(trial, row):
    detail = row["detail"]
    label = row["label"]
    require(label in ENDINGS and shape(detail, "ordinal start goal origin originRef participants continuity marks")
            and natural(detail["ordinal"], 1, 4096)
            and detail["start"] in ("observed", "unknown", "not-started")
            and detail["goal"] in ("explicit", "none", "unknown")
            and detail["origin"] in ("spontaneous", "intervention", "unknown")
            and (detail["originRef"] is None if detail["origin"] == "unknown" else token(detail["originRef"]))
            and detail["continuity"] in ("linked", "unknown")
            and isinstance(detail["participants"], list) and 0 < len(detail["participants"]) <= 3
            and all(token(key) and key in trial.source["participantKeys"] for key in detail["participants"])
            and len(set(detail["participants"])) == len(detail["participants"])
            and isinstance(detail["marks"], list) and 0 < len(detail["marks"]) <= 128, CODE)
    evidence = {event["eventId"]: event for event in row["evidence"]}
    require(evidence and all(event["kind"] in ("UtterancePublished", "ActivityChanged") for event in evidence.values()),
            CODE)
    marks = defaultdict(list)
    marks_report = []
    for mark in detail["marks"]:
        require(shape(mark, "kind events") and mark["kind"] in MARKS
                and isinstance(mark["events"], list) and mark["events"]
                and all(token(key) and key in evidence for key in mark["events"])
                and len(set(mark["events"])) == len(mark["events"]), CODE)
        refs = [evidence[key] for key in mark["events"]]
        marks[mark["kind"]].extend(refs)
        marks_report.append({"kind": mark["kind"], "evidence": refs, "observedSpan": turn_span(refs)})
    require(set(evidence) == {event["eventId"] for refs in marks.values() for event in refs}, CODE)
    require((detail["start"] == "observed") == bool(marks["start"]), CODE)
    require((detail["start"] == "not-started") == (label == "planned-only"), CODE)
    require(label != "no-endpoint" or detail["goal"] == "none", CODE)
    if detail["origin"] != "unknown":
        require(marks["proposal"], CODE)
    if label == "planned-only":
        require(all(not marks[kind] for kind in MARKS if kind not in ("proposal", "plan", "agreement")), CODE)
    if marks["start"]:
        onset = min(event["sequence"] for event in marks["start"])
        require(all(event["sequence"] >= onset for kind in ("local-progress", "overall-progress", "completion")
                    for event in marks[kind]), CODE)
    for resumed in marks["resume"]:
        require(any(paused["sequence"] < resumed["sequence"] for paused in marks["pause"]), CODE)
    require(all(not marks[kind] or label == terminal for kind, terminal in
                (("completion", "completed"), ("confirmation", "completed"),
                 ("abandon", "abandoned"), ("interrupt", "interrupted"))), CODE)
    if label == "completed":
        require(detail["goal"] == "explicit" and detail["continuity"] == "linked", CODE)
        confirm_completion(marks)
    elif label in ("abandoned", "interrupted", "paused"):
        required = {"abandoned": "abandon", "interrupted": "interrupt", "paused": "pause"}[label]
        require(marks[required], CODE)
        if label == "paused":
            require(max(event["sequence"] for event in marks["pause"]) >
                    max((event["sequence"] for event in marks["resume"]), default=0), CODE)
    elif label == "continuing":
        require(trial.coverage["spanComplete"] and
                any(event["turnNumber"] == trial.window["last"] for event in marks["continues"]), CODE)
    elif label == "missing":
        require(trial.coverage["missing"] > 0, CODE)
    first = min(evidence.values(), key=lambda event: event["sequence"])
    tail = max(evidence.values(), key=lambda event: event["sequence"])
    return {**{key: row[key] for key in ("id", "label", "reason", "evidence", "settings")},
            **{key: detail[key] for key in ("participants", "continuity", "start", "goal", "origin", "originRef")},
            "originEvidence": "manual-reference" if detail["originRef"] else "unknown",
            "proposers": sorted({event["subjectResidentKey"] for event in marks["proposal"]}),
            "activityId": [trial.slot["trialId"], first["eventId"], detail["ordinal"]],
            "firstEvidence": first, "lastEvidence": tail, "observedSpan": turn_span(evidence.values()),
            "marks": sorted(marks_report, key=lambda mark: min(event["sequence"] for event in mark["evidence"]))}


def activity(trial, review):
    rows = review["rows"] if review else []
    topics, activities = [], []
    for row in rows:
        if row["label"] == "topic-only":
            require(row["detail"] is None and row["evidence"]
                    and all(event["kind"] == "UtterancePublished" for event in row["evidence"]), CODE)
            topics.append({key: value for key, value in row.items() if key != "detail"})
        else:
            activities.append(activity_row(trial, row))
    require(len({tuple(row["activityId"]) for row in activities}) == len(activities), CODE)
    endings = Counter(row["label"] for row in activities)
    marks = Counter(mark["kind"] for row in activities for mark in row["marks"])
    starts = [row for row in activities if row["start"] == "observed"]
    closed = [row for row in starts if row["goal"] == "explicit" and row["label"] in CLOSED]
    status = review["status"] if review else "unreviewed"
    if not trial.turns:
        status = "no-observations"
    return {"status": status, "unit": "activity", "activities": activities, "topicChanges": topics,
            "review": {key: review[key] for key in ("mode", "reviewer", "packetId", "reason")} if review else None,
            "counts": {**{key: endings[key] for key in ENDINGS}, "starts": len(starts),
                       "right-censored": endings["continuing"], "topic-only": len(topics),
                       "without-endpoint": sum(row["goal"] == "none" for row in activities),
                       "start-unknown": sum(row["start"] == "unknown" for row in activities),
                       "origin": dict(Counter(row["origin"] for row in activities)),
                       "marks": {key: marks[key] for key in MARKS}},
            "rates": {"natural-completion": fraction(sum(row["label"] == "completed" for row in closed),
                                                     len(closed))}}
