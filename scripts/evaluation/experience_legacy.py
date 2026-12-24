"""Keep the eight pre-existing experience indicators and their denominators."""

from collections import defaultdict

from scripts.evaluation.experience_ballot import require, token
from scripts.evaluation.experience_rules import fraction
from scripts.evaluation.selected_result import natural, shape


SPEECH = ("speech-repetition", "new-information", "speaker-identification")
METRICS = (*SPEECH, "spontaneous-topic", "spontaneous-action", "memorable-episodes",
           "recurrence", "return-intent")
CODE = "ExperienceLegacyVoteInvalid"


def score_metric(key, records, trial):
    if not records:
        return {"status": "unreviewed", "value": None, "records": []}
    labels = {row["label"] for row in records}
    require(len(labels) == 1 and labels <= {"measured", "unknown", "unreviewed"}, CODE)
    status = records[0]["label"]
    result = {"status": status, "value": None, "records": records}
    if status != "measured":
        require(len(records) == 1 and records[0]["detail"] is None, CODE)
        return result
    evidence = [event for row in records for event in row["evidence"]]
    if key in SPEECH or key in ("spontaneous-topic", "spontaneous-action"):
        kind = "ActivityChanged" if key == "spontaneous-action" else "UtterancePublished"
        require(all(event["kind"] == kind for event in evidence)
                and len({event["eventId"] for event in evidence}) == len(evidence), CODE)
    if key in SPEECH:
        row, = records
        denominator = sum(turn["outcome"] == "spoken" for turn in trial.turns)
        if key == "speaker-identification":
            detail = row["detail"]
            require(shape(detail, "assessed") and isinstance(detail["assessed"], list)
                    and all(token(event) and event in trial.events
                            and trial.events[event]["kind"] == "UtterancePublished"
                            for event in detail["assessed"])
                    and len(set(detail["assessed"])) == len(detail["assessed"])
                    and all(event["eventId"] in detail["assessed"] for event in evidence), CODE)
            row["detail"] = {"assessed": [trial.events[event] for event in detail["assessed"]]}
            denominator = len(detail["assessed"])
        else:
            require(row["detail"] is None, CODE)
        result["fraction"] = fraction(len(evidence), denominator)
        result["value"] = result["fraction"]["rate"]
    elif key == "return-intent":
        row, = records
        require(shape(row["detail"], "rating") and natural(row["detail"]["rating"], 1, 5), CODE)
        result["value"] = row["detail"]["rating"]
    else:
        require(all(row["detail"] is None for row in records), CODE)
        if key == "recurrence":
            for row in records:
                if row["evidence"]:
                    require(len(row["evidence"]) == 2
                            and row["evidence"][0]["turnNumber"] < row["evidence"][1]["turnNumber"]
                            and row["evidence"][1]["kind"] == "UtterancePublished", CODE)
        if key in ("memorable-episodes", "recurrence"):
            require(len(records) == 1 or all(row["evidence"] for row in records), CODE)
            result["value"] = sum(bool(row["evidence"]) for row in records)
        else:
            result["value"] = len(evidence)
    return result


def legacy(trial, review):
    grouped = defaultdict(list)
    for saved in (review["rows"] if review else []):
        row = dict(saved)
        key = row["id"].split(":", 1)[0]
        require(key in METRICS, CODE)
        grouped[key].append(row)
    require(all(len(grouped[key]) <= 1 for key in (*SPEECH, "return-intent")), CODE)
    metrics = {key: score_metric(key, grouped[key], trial) for key in METRICS}
    status = review["status"] if review else "unreviewed"
    if not trial.turns:
        status = "no-observations"
    elif status == "reviewed" and any(value["status"] != "measured" for value in metrics.values()):
        status = "partial"
    return {"status": status, "review": {key: review[key] for key in ("mode", "reviewer", "packetId", "reason")}
            if review else None, "metrics": metrics,
            "rates": {key: value["fraction"] for key, value in metrics.items() if "fraction" in value},
            "values": {key: metrics[key]["value"] for key in METRICS if key not in SPEECH}}
