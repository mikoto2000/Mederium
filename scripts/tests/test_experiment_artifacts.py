import hashlib
import unittest

from scripts.experiment_harness.artifacts import CaptureSet, EventRange
from scripts.experiment_harness.core import HarnessError, digest


def row(index, text, omitted=None):
    return {"cursor": index, "sourceSequence": index * 3, "id": f"row-{index}", "kind": "fixture",
            "text": text, "omitted": omitted,
            "digest": hashlib.sha256(text.encode()).hexdigest() if text is not None else None}


def page(scope, after, count, entries, complete=True):
    end = after + len(entries)
    omitted = sum(entry["omitted"] is not None for entry in entries)
    return {"scope": scope, "after": after, "nextCursor": end, "entries": entries,
            "sourceCount": count, "hasMore": end < count, "sourceComplete": complete,
            "omittedRows": omitted, "complete": complete and not omitted and end == count}


class ArtifactTests(unittest.TestCase):
    def test_utf8_and_600_turns_span_pages(self):
        scope = {"kind": "public", "completedTurns": 600}
        pages = CaptureSet(scope)
        fixture = "日" * 3720
        rows = [row(i, fixture if i == 1 else f"発話／行動 {i}") for i in range(1, 1201)]
        visited = []
        for after in range(0, 1200, 128):
            fragment = rows[after:after+128]
            pages.add(page(scope, after, 1200, fragment))
            visited.extend(entry["text"] for entry in fragment)
        self.assertTrue(pages.complete)
        self.assertEqual(len(visited[0].encode()), 11160)
        self.assertEqual(visited, [entry["text"] for entry in rows])

    def test_does_not_discard_prior_omissions_or_allow_duplicate_ids(self):
        scope = {"kind": "public", "completedTurns": 2}
        pages = CaptureSet(scope)
        pages.add(page(scope, 0, 2, [row(1, None, "ByteLimit")]))
        pages.add(page(scope, 1, 2, [row(2, "valid")]))
        self.assertFalse(pages.complete)
        pages = CaptureSet(scope)
        pages.add(page(scope, 0, 2, [row(1, "valid")]))
        with self.assertRaisesRegex(HarnessError, "CaptureMismatch"):
            pages.add(page(scope, 1, 2, [row(2, "valid") | {"id": "row-1"}]))

    def test_event_projection_does_not_rewrite_origin_or_infer_occurrence(self):
        event = {"seq": 1, "eventId": "source:1", "trialId": "source", "experimentId": "experiment",
                 "schemaVersion": 1, "recordedAt": "2026-12-12T00:00:00Z",
                 "sourceOrder": {"physicalTurn": 7}, "occurredUtcMs": None, "payload": {}}
        event["digest"] = digest(event)
        events = EventRange("experiment")
        events.add({"events": [event], "nextCursor": 1, "watermark": 1, "complete": True})
        self.assertEqual(events.entries[0], event)
        with self.assertRaisesRegex(HarnessError, "EventMismatch"):
            events.add({"events": [event], "nextCursor": 2, "watermark": 2, "complete": True})
