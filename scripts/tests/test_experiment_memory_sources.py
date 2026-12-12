import copy
import hashlib
import unittest
from unittest.mock import patch

from scripts.experiment_harness import baseline_evidence
from scripts.experiment_harness.core import HarnessError, canonical


class SourceCoverageTests(unittest.TestCase):
    def test_resealed_page_cannot_replace_frozen_inputs_or_result(self):
        job = "synthetic-job"
        facts = dict(agentId="resident", priorRevision=0, revision=1, through=20,
                     snapshotDigest="a"*64, firstTurn=1, lastTurn=20, status="Committed", adoptedSourceId="staging-1")
        scope = dict(kind="memory", jobId=job, formatVersion=2)
        original = []
        for i, kind in enumerate(["PreviousSummary"] + ["Experience"]*3 + ["AfterSummary"]):
            body = "" if i == 0 else f"経験🌙{i}"
            sha = hashlib.sha256(body.encode()).hexdigest()
            key = f"{job}:{i}"
            original.append(dict(kind=kind, id=key, sourceId=key, sourceSequence=i, eventId=f"e{i}" if kind=="Experience" else None,
                                 turn=i, text=body, sourceDigest=sha, digest=sha, part=1, parts=1, omitted=None))
        def frame(row):
            return [row[k] for k in ("sourceId","kind","sourceSequence","eventId","turn","sourceDigest")]
        anchor = dict(memoryJobId=job, snapshotDigest=facts["snapshotDigest"], revision=1,
                      adoptedSourceId="staging-1", sourceCount=len(original), sourceDigest=hashlib.sha256(b"".join(
                          canonical(frame(row))+b"\n" for row in original)).hexdigest())
        events = [dict(kind="mederium.memoryStatus",payload=dict(memoryJobId=job,agentId="resident",status="Committed",
                  sourceRevision=0,targetThroughTurn=20,snapshotDigest=facts["snapshotDigest"])),
                  dict(kind="mederium.memorySourceManifest",payload=anchor)]
        def verify(rows):
            entries = [r | {"cursor":i} for i,r in enumerate(rows, 1)]
            page = dict(scope=scope, jobFacts=facts, entries=entries, sourceCount=len(rows), after=0,
                        nextCursor=len(rows), hasMore=False, complete=True, sourceComplete=True, omittedRows=0)
            with patch.object(baseline_evidence.artifacts,"capture",return_value=page):
                baseline_evidence.verify(None,{"memory":{job:{"capture":{"pages":[{"scope":scope}]}}}},events)
        verify(original)
        for i in (1,2,3):
            with self.subTest(omit=i), self.assertRaises(HarnessError):
                verify(original[:i]+original[i+1:])
        for changed in (original[:2]+[original[3],original[2]]+original[4:], original[:2]+[original[1]]+original[2:]):
            with self.assertRaises(HarnessError):
                verify(changed)
        for i, field in [(1,"eventId"), (2,"sourceId"), (2,"text"), (0,"text"), (4,"text")]:
            altered = copy.deepcopy(original)
            altered[i][field] = "other-job-source"
            if field=="text":
                altered[i]["sourceDigest"] = altered[i]["digest"] = hashlib.sha256(altered[i]["text"].encode()).hexdigest()
            with self.subTest(i=i, field=field), self.assertRaises(HarnessError):
                verify(altered)
