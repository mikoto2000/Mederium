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
        def verify(rows, batch=128, omit_page=None):
            entries = [r | {"cursor":i} for i,r in enumerate(rows, 1)]
            pages = []
            for offset in range(0,len(entries),batch):
                end = min(offset+batch,len(entries))
                page = dict(scope=scope,jobFacts=facts,entries=entries[offset:end],sourceCount=len(rows),after=offset,
                            nextCursor=end,hasMore=end<len(rows),complete=end==len(rows),sourceComplete=True,omittedRows=0)
                if omit_page is None or offset // batch != omit_page:
                    pages.append(page)
            check = baseline_evidence.artifacts.CaptureSet(scope)
            for page in pages:
                check.add(page)
            baseline_evidence.artifacts.check(check.complete,"RequiredCaptureIncomplete")
            with patch.object(baseline_evidence.artifacts,"capture",side_effect=lambda root,ref:pages[ref["index"]]):
                refs = [{"index":i,"scope":scope} for i in range(len(pages))]
                baseline_evidence.verify(None,{"memory":{job:{"capture":{"pages":refs}}}},events)
        verify(original)
        with self.assertRaises(HarnessError):
            verify(original, batch=1, omit_page=2)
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

        logical = copy.deepcopy(original)
        chunks = ["日本🌙"*2800, "経験🌙"*3200, "終🌙"*2900]
        logical[2]["text"] = "".join(chunks)
        logical[2]["digest"] = logical[2]["sourceDigest"] = hashlib.sha256(logical[2]["text"].encode()).hexdigest()
        anchor["sourceDigest"] = hashlib.sha256(b"".join(canonical(frame(r))+b"\n" for r in logical)).hexdigest()
        split = [logical[2] | dict(text=chunk, part=n, parts=len(chunks), id=f"part-{n}",
                                   digest=hashlib.sha256(chunk.encode()).hexdigest())
                 for n,chunk in enumerate(chunks,1)]
        fragmented = logical[:2]+split+logical[3:]
        verify(fragmented, batch=1)
        with self.assertRaises(HarnessError):
            verify(fragmented, batch=1, omit_page=3)
        fragmented[3] = fragmented[3] | {"eventId":"other-source"}
        with self.assertRaisesRegex(HarnessError, "MemoryFragmentMismatch"):
            verify(fragmented,batch=1)
