"""Bind definition sections and independent manual ballots to validated evidence."""

import hashlib
import re

from scripts.evaluation.selected_result import natural, shape
from scripts.experiment_harness.core import HarnessError


TOKEN = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.:-]{0,119}\Z")


def require(condition, code="ExperienceRequestInvalid"):
    if not condition:
        raise HarnessError(code)


def token(value):
    return isinstance(value, str) and TOKEN.fullmatch(value)


def bound_text(value):
    return isinstance(value, str) and bool(value.strip()) and len(value.encode("utf-8")) <= 600


def bound_to(document, header):
    return (natural(document["formatVersion"], 1, 1)
            and document["comparisonId"] == header["comparisonId"]
            and document["planSha256"] == header["planSha256"])


def settings_index(value, header):
    code = "ExperienceSettingMismatch"
    require(shape(value, "formatVersion comparisonId planSha256 sections") and bound_to(value, header)
            and isinstance(value["sections"], list) and 0 < len(value["sections"]) <= 512, code)
    definition = header["plan"]["definition"]
    sources = {(kind, condition, None): body[kind]["markdown"]
               for condition, body in zip(("A", "B"), definition["conditions"])
               for kind in ("world", "place")}
    sources.update({("soul", None, person["residentKey"]): person["soul"]["markdown"]
                    for person in definition["residents"]})
    index = {}
    for section in value["sections"]:
        require(shape(section, "id kind condition residentKey sourceRevision bodySha256 firstLine lastLine")
                and token(section["id"]) and section["id"] not in index
                and token(section["sourceRevision"]), code)
        body = sources.get((section["kind"], section["condition"], section["residentKey"]))
        require(body is not None and section["bodySha256"] == hashlib.sha256(body.encode("utf-8")).hexdigest()
                and natural(section["firstLine"], 1, len(body.splitlines()))
                and natural(section["lastLine"], section["firstLine"], len(body.splitlines())), code)
        index[section["id"]] = section
    return index


def bind_evidence(event_ids, section_ids, trial, index):
    code = "ExperienceEvidenceOutOfScope"
    require(isinstance(event_ids, list) and len(event_ids) <= 128 and all(token(key) for key in event_ids)
            and len(set(event_ids)) == len(event_ids)
            and all(key in trial.events for key in event_ids), code)
    require(isinstance(section_ids, list) and len(section_ids) <= 32
            and all(token(key) and key in index for key in section_ids)
            and len(set(section_ids)) == len(section_ids)
            and all(index[key]["condition"] in (None, trial.slot["condition"]) for key in section_ids), code)
    return ([trial.events[key] for key in event_ids], [index[key] for key in section_ids])


def ballots(value, header, index, index_sha, trials, manual_rules):
    code = "ExperienceBallotInvalid"
    require(shape(value, "formatVersion comparisonId planSha256 packetId reviewer settingsSha256 reviews")
            and bound_to(value, header) and index_sha is not None and value["settingsSha256"] == index_sha
            and token(value["packetId"]) and token(value["reviewer"])
            and isinstance(value["reviews"], list) and len(value["reviews"]) <= 4 * len(manual_rules), code)
    reviews = {}
    for review in value["reviews"]:
        require(shape(review, "trialId rule version window status rows")
                and token(review["trialId"]) and review["trialId"] in trials
                and token(review["rule"]) and review["rule"] in manual_rules
                and natural(review["version"], 1, 1)
                and review["status"] in ("reviewed", "partial", "failed")
                and isinstance(review["rows"], list) and len(review["rows"]) <= 4096, code)
        key = (review["trialId"], review["rule"])
        trial = trials[key[0]]
        require(key not in reviews and review["window"] == [trial.window["first"], trial.window["last"]],
                "ExperienceEvidenceOutOfScope")
        require(not review["rows"] or (trial.turns and review["status"] != "failed"), code)
        rows = {}
        for row in review["rows"]:
            fields = "id label reason events settings"
            if review["rule"] in ("activity", "legacy-eight"):
                fields += " detail"
            require(shape(row, fields) and token(row["id"])
                    and row["id"] not in rows and token(row["label"]) and bound_text(row["reason"]), code)
            evidence, sections = bind_evidence(row["events"], row["settings"], trial, index)
            rows[row["id"]] = {**{field: row[field] for field in ("id", "label", "reason")},
                               "evidence": evidence, "settings": sections}
            if "detail" in row:
                detail = row["detail"]
                if review["rule"] == "legacy-eight" and shape(detail, "assessed"):
                    require(isinstance(detail["assessed"], list) and len(detail["assessed"]) <= 100
                            and all(token(event) and event in trial.events for event in detail["assessed"]),
                            "ExperienceEvidenceOutOfScope")
                if review["rule"] == "activity" and isinstance(detail, dict):
                    marks = detail.get("marks")
                    if isinstance(marks, list) and len(marks) <= 128:
                        for mark in marks:
                            if shape(mark, "kind events"):
                                bind_evidence(mark["events"], [], trial, index)
                rows[row["id"]]["detail"] = detail
        reviews[key] = {"status": review["status"], "mode": "manual", "reviewer": value["reviewer"],
                        "packetId": value["packetId"], "rows": list(rows.values()),
                        "reason": "reviewer-reported-failure" if review["status"] == "failed" else None}
    return reviews
