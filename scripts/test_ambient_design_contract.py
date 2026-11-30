"""Structural checks for proposal artifacts; never exercise the product or LLM."""
import json
import unittest
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MOCK = ROOT / "docs/ui/wireframes/ambient-observation.html"
SCHEMA = ROOT / "docs/design/proposals/decision-public-activity-v2.schema.json"


class Tags(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.tags = []
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, dict(attrs)))


class AmbientDesignContractTests(unittest.TestCase):
    def test_mock_declares_proposal_and_contains_three_observation_states(self):
        self.assertTrue(MOCK.exists(), "missing proposed observation mock")
        text = MOCK.read_text(encoding="utf-8")
        tags = Tags(text).tags
        self.assertIn("製品未実装", text)
        self.assertEqual({a["data-observer-state"] for _, a in tags if "data-observer-state" in a}, {"active", "quiet", "restored"})
        self.assertGreaterEqual(sum("data-public-activity" in a for _, a in tags), 9)

    def test_mock_keeps_private_fields_and_external_execution_out(self):
        text = MOCK.read_text(encoding="utf-8")
        for tag, attrs in Tags(text).tags:
            self.assertNotEqual(tag, "script")
            self.assertFalse(any(k.startswith("on") for k in attrs))
            self.assertNotIn(attrs.get("data-field"), {"reason", "intent", "mood", "memory", "wantsToSpeak", "speakingDesire", "lottery"})
            for field in ["src", "action"]:
                self.assertFalse(attrs.get(field, "").startswith(("https:", "http:")))
            if tag == "button":
                self.assertEqual(attrs.get("type"), "button")

    def test_delivery_dialog_distinguishes_topic_from_scene(self):
        tags = Tags(MOCK.read_text(encoding="utf-8")).tags
        self.assertTrue(any(t == "dialog" and a.get("aria-labelledby") == "scene-title" for t, a in tags))
        self.assertEqual({a.get("value") for t, a in tags if t == "input" and a.get("name") == "delivery-kind"}, {"theme", "scene"})

    def test_candidate_contract_is_closed_and_keep_cannot_smuggle_text(self):
        self.assertTrue(SCHEMA.exists(), "missing proposed versioned decision contract")
        schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
        self.assertIn("PROPOSAL", schema["$comment"])
        self.assertFalse(schema["additionalProperties"])
        self.assertEqual(set(schema["required"]), {"wantsToSpeak", "speakingDesire", "reason", "publicActivity"})
        keep, change = schema["properties"]["publicActivity"]["anyOf"]
        self.assertEqual(keep["properties"]["kind"]["enum"], ["Keep"])
        self.assertEqual(set(keep["properties"]), {"kind"})
        self.assertFalse(keep["additionalProperties"])
        self.assertEqual(change["properties"]["kind"]["enum"], ["Set"])
        self.assertFalse(change["additionalProperties"])
        self.assertEqual(change["properties"]["text"]["maxLength"], 64)
        self.assertEqual(change["properties"]["text"]["x-maxUtf8Bytes"], 256)


if __name__ == "__main__":
    unittest.main()
