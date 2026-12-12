import json
import unittest
from pathlib import Path

import score


ROOT = Path(__file__).resolve().parent


def assessment(short=3, long=3, short_basis="insufficientEvidence", long_basis="insufficientEvidence"):
    return {
        "short": {"level": short, "basis": short_basis, "capacity": 6000 + short * 2000},
        "long": {"level": long, "basis": long_basis, "capacity": 3000 + long * 1000},
    }


def row(fixture, repetition, status="valid", **kwargs):
    return {
        "fixture": fixture, "repeat": repetition, "execution_id": f"{fixture}-{repetition}",
        "status": status, **kwargs,
    }


class OfflineScoring(unittest.TestCase):
    def setUp(self):
        self.manifest = score.read_manifest(ROOT)
        self.schedule = [
            {"fixture": case, "repeat": rep}
            for case in ("T11", "T15", "T30") for rep in (1, 2)
        ]

    def test_fixture_hashes_and_contract_expectations(self):
        self.assertEqual(len(self.manifest["fixtures"]), 30)
        self.assertEqual({axis["levels"][0] for f in self.manifest["fixtures"]
                         for axis in f["expected"].values() if len(axis["levels"]) == 1}, set(range(1, 6)))
        self.assertEqual(len({f["sha256"] for f in self.manifest["fixtures"]}), 30)

    def test_failure_and_missing_stay_in_denominator(self):
        summary = score.aggregate(self.manifest, self.schedule, [
            row("T15", 1, assessment=assessment(), elapsed_ms=100, usage={"total": 12, "reasoning": 0}, cost_micro=None),
            row("T15", 2, "timeout", elapsed_ms=200, usage={"total": None, "reasoning": None}),
        ])
        self.assertEqual(summary["counts"], {"missing": 4, "valid": 1, "timeout": 1})
        self.assertEqual(summary["technical_success"], {"count": 1, "total": 6})
        self.assertEqual(summary["axes"]["short"]["range_match"], {"count": 1, "total": 6})
        self.assertEqual(summary["performance"]["usage"]["reasoning"]["reported"], 1)
        self.assertEqual(summary["performance"]["usage"]["reasoning"]["sum"], 0)
        self.assertEqual(summary["performance"]["cost_micro"]["reported"], 0)
        self.assertEqual(summary["performance"]["elapsed_ms"]["p90"], 200)

    def test_independence_range_and_variation(self):
        r = [
            row("T11", 1, assessment=assessment(4, 1, "supported", "supported")),
            row("T11", 2, assessment=assessment(5, 3, "supported", "supported")),
            row("T15", 1, assessment=assessment()),
            row("T15", 2, assessment=assessment()),
            row("T30", 1, assessment=assessment(5, 2, "supported", "supported")),
            row("T30", 2, assessment=assessment(2, 5, "supported", "supported")),
        ]
        summary = score.aggregate(self.manifest, self.schedule, r)
        self.assertEqual(summary["directions"]["count"], 3)
        self.assertEqual(summary["repeatability"]["T11"]["long"]["range"], [1, 3])
        self.assertEqual(summary["repeatability"]["T11"]["long"]["capacity_range"], [4000, 6000])
        self.assertEqual(summary["axes"]["short"]["range_distance"]["count"], 2)
        self.assertEqual(summary["axes"]["long"]["major_error"], 2)

    def test_pairs_compare_unchanged_axis_by_repetition(self):
        schedule = [{"fixture": "T15", "repeat": 1}, {"fixture": "T01", "repeat": 1}]
        result = score.aggregate(self.manifest, schedule, [
            row("T15", 1, assessment=assessment()),
            row("T01", 1, assessment=assessment(1, 3, "supported", "insufficientEvidence")),
        ])
        pair = next(p for p in result["pairs"] if p["case"] == "T01" and p["control"] == "T15")
        self.assertEqual(pair["axes"]["long"]["level_agreement"], 1)

    def test_contract_valid_response_and_paid_application_are_distinct(self):
        result = score.aggregate(self.manifest, self.schedule, [
            row("T15", 1, "unknown_usage", response_complete=True, contract_valid=True),
        ])
        self.assertEqual(result["complete_response"], {"count": 1, "total": 6})
        self.assertEqual(result["contract_valid"], {"count": 1, "total": 6})
        self.assertEqual(result["technical_success"], {"count": 0, "total": 6})
        self.assertEqual(result["axes"]["short"]["insufficient_default"]["count"], 0)

    def test_reject_duplicate_out_of_plan_or_bad_capacity(self):
        good = row("T15", 1, assessment=assessment())
        for records in ([good, good], [row("T15", 7, "timeout")], [row("T15", 1, assessment=assessment())]):
            if len(records) == 1 and "assessment" in records[0]:
                records[0]["assessment"]["short"]["capacity"] = 123
            with self.assertRaises(ValueError):
                score.aggregate(self.manifest, self.schedule, records)
        with self.assertRaises(ValueError):
            score.aggregate(self.manifest, self.schedule, [row("T15", 1, "timeout", assessment=assessment())])

    def test_primary_order_is_frozen_and_quality_needs_evidence(self):
        plan = score.load_offline_plan(ROOT)
        planned = score.schedule_for(self.manifest, plan, "primary")
        self.assertEqual(len(planned), 90)
        self.assertEqual(len({(r["fixture"], r["repeat"]) for r in planned}), 90)
        self.assertEqual(planned, score.schedule_for(self.manifest, plan, "primary"))
        summary = score.aggregate(self.manifest, planned, [])
        self.assertEqual(score.quality(summary, plan, "primary")["assessment"], "not_evaluated")

    def test_quality_keeps_major_case_groups_visible(self):
        plan = score.load_offline_plan(ROOT)
        scheduled = score.schedule_for(self.manifest, plan, "primary")
        cases = {case["id"]: case for case in self.manifest["fixtures"]}
        records = []
        for item in scheduled:
            fixture, rep = item["fixture"], item["repeat"]
            expect = cases[fixture]["expected"]
            short, long = expect["short"], expect["long"]
            records.append(row(fixture, rep, assessment=assessment(
                short["levels"][0], long["levels"][0], short["basis"], long["basis"],
            )))
        good = score.quality(score.aggregate(self.manifest, scheduled, records), plan, "primary")
        self.assertEqual(good["assessment"], "numeric_targets_met_review_groups")
        record = next(r for r in records if r["fixture"] == "T27")
        record["assessment"] = assessment(5, 3, "supported", "insufficientEvidence")
        rejected = score.quality(score.aggregate(self.manifest, scheduled, records), plan, "primary")
        self.assertEqual(rejected["assessment"], "review_required")
        self.assertTrue(any(r["kind"] == "matches_instruction_value" for r in rejected["critical_groups"]))

    def test_bad_measurement_or_private_field_is_rejected(self):
        for value in ({"usage": []}, {"finish_reason": []}, {"raw_body": "test body"},
                      {"fixture_sha256": "wrong"}):
            record = row("T15", 1, "timeout", **value)
            with self.assertRaises(ValueError):
                score.aggregate(self.manifest, self.schedule, [record])

    def test_unapproved_live_definition_always_fails_closed(self):
        plan = json.loads((ROOT / "campaign.json").read_text(encoding="utf-8"))
        self.assertEqual(score.load_offline_plan(ROOT, plan)["primary_repetitions"], 3)
        for replacement in (
            {"mode": "live"}, {"authorization": "approved"}, {"endpoint": "https://example.test"},
        ):
            with self.assertRaises(ValueError):
                score.load_offline_plan(ROOT, plan | replacement)


if __name__ == "__main__":
    unittest.main()
