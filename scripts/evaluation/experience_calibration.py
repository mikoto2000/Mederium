"""Deterministic review samples and an agreement report for two fixed ballots."""

from collections import defaultdict

from scripts.evaluation.experience_ballot import require
from scripts.evaluation.experience_rules import fraction
from scripts.experiment_harness.core import digest


SAMPLE_SEED = "experience-review-v1"


def review_samples(trial):
    candidates = defaultdict(list)
    for turn in trial.turns:
        number = turn["number"]
        segment = min(2, (number - 1) * 3 // trial.slot["maxTurns"])
        candidates[segment, turn["outcome"]].append(turn)
    by_turn = defaultdict(list)
    for event in trial.events.values():
        by_turn[event["turnId"]].append(event)
    samples = []
    for (segment, outcome), turns in sorted(candidates.items()):
        turn = min(turns, key=lambda row: digest([SAMPLE_SEED, trial.slot["trialId"], row["turnId"]]))
        events = by_turn[turn["turnId"]]
        samples.append({"segment": ("early", "middle", "late")[segment], "outcome": outcome,
                        "turnNumber": turn["number"], "turnId": turn["turnId"],
                        "containsSpeechOrActivity": any(event["kind"] in ("UtterancePublished", "ActivityChanged")
                                                        for event in events),
                        "eventIds": [event["eventId"] for event in events]})
    return samples


def row_evidence(row):
    return ({event["eventId"] for event in row["evidence"]},
            {section["id"] for section in row["settings"]})


def compare_reviews(reference, second):
    if not reference or not second or "failed" in (reference["status"], second["status"]):
        return {"status": "unmeasured"}
    first_rows, second_rows = ({row["id"]: row for row in review["rows"]} for review in (reference, second))
    common = sorted(first_rows.keys() & second_rows.keys())
    label_differences = []
    evidence_differences = []
    inclusion_differences = []
    for key in common:
        one, two = first_rows[key], second_rows[key]
        if one["label"] != two["label"]:
            label_differences.append({"id": key, "reference": one["label"], "second": two["label"]})
        if (one["label"] == "excluded") != (two["label"] == "excluded"):
            inclusion_differences.append(key)
        if row_evidence(one) != row_evidence(two):
            evidence_differences.append(key)
    return {
        "status": "compared", "referenceStatus": reference["status"], "secondStatus": second["status"],
        "matched": len(common), "referenceOnly": sorted(first_rows.keys() - second_rows.keys()),
        "secondOnly": sorted(second_rows.keys() - first_rows.keys()),
        "labelAgreement": fraction(len(common) - len(label_differences), len(common)),
        "inclusionAgreement": fraction(len(common) - len(inclusion_differences), len(common)),
        "evidenceAgreement": fraction(len(common) - len(evidence_differences), len(common)),
        "labelDifferences": label_differences, "inclusionDifferences": inclusion_differences,
        "evidenceDifferences": evidence_differences,
    }


def calibrate(primary, alternate, trials, selected, material):
    if alternate is None:
        return {"status": "unmeasured", "sampleSeed": SAMPLE_SEED}
    require(primary is not None and alternate["packetId"] != primary["packetId"]
            and alternate["reviewer"] != primary["reviewer"], "ExperienceCalibrationSameReviewer")
    return {
        "status": "fixture-comparison" if material == "synthetic" else "two-packet-agreement",
        "sampleSeed": SAMPLE_SEED, "referencePacket": primary["packetId"], "secondPacket": alternate["packetId"],
        "referenceReviewer": primary["reviewer"], "secondReviewer": alternate["reviewer"], "trials": [
            {"trialId": trial_id, "condition": trial.slot["condition"], "repetition": trial.slot["repetition"],
             "rules": {key: compare_reviews(reference_outcomes.get(key), second_outcomes.get(key))
                       for key in selected}}
            for trial_id, trial, reference_outcomes, second_outcomes in trials
        ],
    }
