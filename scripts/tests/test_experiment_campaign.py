import tempfile
import unittest
from pathlib import Path

from scripts.experiment_harness.campaign import run_campaign
from scripts.experiment_harness.core import HarnessError, Journal, validate
from scripts.tests.test_experiment_harness import definition


class Synthetic:
    def __init__(self):
        self.targets = []
        self.changes = []
        self.interrupt = True

    def initialize(self):
        pass

    def change(self, index, change):
        self.changes.append((index, change))

    def advance(self, index, attempt, phase, method, registered):
        self.targets.append((phase["target"], method, registered))
        if self.interrupt:
            self.interrupt = False
            return {"progress": 25, "ready": True, "reason": "interrupted"}
        return {"progress": phase["target"], "ready": True, "reason": "target"}

    def collect(self, index, phase):
        return {"articles": phase["target"]}


class CampaignTests(unittest.TestCase):
    def test_attempts_phases_and_resume_with_non_turn_product(self):
        plan = definition()
        plan["phases"][1]["change"] = {"policy": "fixture"}
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "run.sqlite"
            adapter = Synthetic()
            with Journal.create(path, validate(plan)) as journal:
                self.assertEqual(run_campaign(journal, adapter, "start")["state"], "Interrupted")
                self.assertEqual(journal.snapshot()["progress"], 25)
            with Journal(path) as journal:
                with self.assertRaisesRegex(HarnessError, "ResumeRequired"):
                    run_campaign(journal, adapter, "start")
                result = run_campaign(journal, adapter, "resume")
                self.assertEqual(result["state"], "Completed")
                self.assertEqual(result["progress"], 100)
                self.assertEqual(result["completedPhases"], [0, 1])
                self.assertEqual(result["artifacts"]["1"], {"articles": 100})
            self.assertEqual(adapter.targets, [(50, "advance", False), (50, "resume", True),
                                               (100, "advance", False)])
            self.assertEqual(adapter.changes, [(1, {"policy": "fixture"})])

    def test_requested_handoff_survives_an_interrupted_owner(self):
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/"run.sqlite"
            adapter=Synthetic()
            with Journal.create(path,validate(definition())) as journal:
                self.assertEqual(run_campaign(journal,adapter,"start",1)["state"],"Interrupted")
            with Journal(path) as journal:
                stopped=run_campaign(journal,adapter,"resume")
                self.assertEqual((stopped["state"],stopped["progress"]),("Paused",50))
                self.assertEqual(run_campaign(journal,adapter,"resume")["progress"],100)
