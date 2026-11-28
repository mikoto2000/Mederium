import json
from pathlib import Path
import tempfile
import unittest
from lan_probe import Campaign, allowed, decision


class ProbeSafety(unittest.TestCase):
    def setUp(self):
        self.scratch = Path(__file__).parent / "evidence-local"
        self.scratch.mkdir(exist_ok=True)
    def test_addresses_reject_global_mixed_special_and_mapped_global(self):
        for address in ["192.168.1.2", "10.0.0.2", "172.16.0.3", "fd00::1", "::ffff:192.168.1.2"]:
            self.assertTrue(allowed(address))
        for address in ["8.8.8.8", "169.254.169.254", "127.0.0.1", "224.0.0.1", "::", "fe80::1", "::ffff:8.8.8.8"]:
            self.assertFalse(allowed(address))

    def test_durable_limit_and_exclusive_campaign_prevent_reset(self):
        with tempfile.TemporaryDirectory(dir=self.scratch) as directory:
            path = Path(directory) / "campaign.jsonl"
            now = [0]
            c = Campaign(path, monotonic=lambda: now[0], utc=lambda: 0)
            for n in range(10):
                self.assertEqual(c.intent("test"), n + 1)
            with self.assertRaises(RuntimeError):
                c.intent("over-limit")
            c.close()
            with self.assertRaises(FileExistsError):
                Campaign(path)
            self.assertEqual(sum(json.loads(line)["event"] == "send_intent" for line in path.read_text().splitlines()), 10)

    def test_deadline_and_strict_json(self):
        with tempfile.TemporaryDirectory(dir=self.scratch) as directory:
            now = [0]
            c = Campaign(Path(directory) / "campaign.jsonl", monotonic=lambda: now[0], utc=lambda: 0)
            now[0] = 1800
            with self.assertRaises(RuntimeError):
                c.intent("expired")
            c.close()
        self.assertTrue(decision('{"wantsToSpeak":true,"speakingDesire":50,"reason":"花が気になる"}'))
        for text in ['```json\n{}\n```', '{"wantsToSpeak":true,"speakingDesire":true,"reason":"x"}', '{"wantsToSpeak":true,"speakingDesire":1,"reason":"x","extra":1}']:
            with self.assertRaises(ValueError):
                decision(text)


if __name__ == "__main__":
    unittest.main()
