"""Offline-only E3 preflight. Never constructs a client or submits a request."""
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import sys

ASTRA = "gpt-6.3-astra"
DEEPSEEK = "DeepSeek-V4.1-Flash-1017"
SYSTEM = "85dfd01d63d024a2bcf3416f856b7159c3e2acddf84f59606cec6dd1b2cbfcfe"
P3_WIRE = "cd20aadeb6a9d471c0c8d07d0aeb45eef5c7edbf3aae7a01b11688f6cf8c1b35"
P2_PARENT = "94a7ccef38244469ca0b6a4d4b57b162f58cfd798b787cdb8b9765b72ad2569c"
P3_PARENT = "b767dc73badf4306ae5f9974307354b6a0ddbf378fa402cec936abf088a346ef"
V3 = "p3e-3b-summary-prompt-v3-01"
RETRY = "p3e-3b-capacity-retry-8000-01"
RETRY_DB = f"{RETRY}/live/isolated-db/generation-2/mederium.db"
JOB = "4f5b33fd-0166-4402-828b-2b6fb8b7d891"
KEYS = {"model","input","truncation","max_output_tokens","store","stream","service_tier","reasoning"}


def compact(value, *, sort=False):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=sort)


def digest(value):
    return sha256(value.encode("utf-8")).hexdigest()


def wire_digest(wire):
    return digest(compact({k: wire[k] for k in ("input","truncation")}, sort=True))


def disposition(wire):
    expected = {"model":ASTRA, "reasoning":{"effort":"low"},"max_output_tokens":8000,
                "store":False,"stream":False,"truncation":"disabled","service_tier":"default"}
    if set(wire) != KEYS or any(wire.get(key) != value for key,value in expected.items()):
        return "configuration_mismatch"
    return "ready"


def comparable(a, b):
    return set(a) == KEYS and set(b) == KEYS and wire_digest(a) == wire_digest(b) and all(
        a[k] == b[k] for k in KEYS - {"input", "truncation"})


def gate(p3, quality, resources):
    return len(p3) == 3 and sum(result is True for result in p3) >= 2 and quality and resources


@dataclass(frozen=True)
class Budget:
    sent: int
    settled_micro_usd: int
    pending_micro_usd: int
    request_limit: int = 11

    @staticmethod
    def next_cost(input_count):
        # USD/million equals integer micro-USD/token. Reserve every input at the
        # default 30-minute write rate, and every output including reasoning.
        return 10 * input_count + 40 * 8000

    def can_send(self, input_count):
        return (type(input_count) is int and 0 < input_count <= 50_000 and
                self.sent < self.request_limit and
                0 <= self.settled_micro_usd and 0 <= self.pending_micro_usd and
                self.settled_micro_usd + self.pending_micro_usd + self.next_cost(input_count) <= 10_000_000)


def get_json(path):
    return json.loads(path.read_bytes())


def frame(wire):
    return json.loads(json.loads(wire["input"][1]["content"])["ownMemorySource"])


def recover_p3(root, system):
    target = root / RETRY_DB
    with sqlite3.connect(target.resolve().as_uri() + "?mode=ro&immutable=1", uri=True) as db:
        raw, frontier = db.execute("SELECT context_json,compacted_through FROM memory_jobs WHERE id=?", (JOB,)).fetchone()
        context = json.loads(raw)
        ranges, = db.execute("SELECT ranges_json FROM memory_steps WHERE job_id=? AND ordinal=0", (JOB,)).fetchone()
        entries = {key:(kind, turn, text) for key,kind,turn,text in db.execute(
            "SELECT id,kind,turn_number,text FROM memory_sources WHERE job_id=?", (JOB,))}
    assert frontier == 268 and context["prompt_revision"] == "resource-summary-capacity-v1"
    segments, turns = [], []
    for item in json.loads(ranges):
        kind, turn, text = entries[item["sourceId"]]
        body = text.encode()
        start, end = item["start"], item["end"]
        assert 0 <= start < end <= len(body)
        turns.append((kind,turn))
        segments.append({"kind":{"PreviousSummary":"これまでの私の記憶","Experience":"私が経験したこと"}[kind],
                         "text":body[start:end].decode(), "continuedBefore":start > 0, "continuedAfter":end < len(body)})
    assert turns[0][0]=="PreviousSummary" and turns[1:] == [("Experience", n) for n in range(168,269)]
    assert digest(segments[0]["text"]) == P3_PARENT
    assert sum((len(s["text"].encode())+3)//4 for s in segments[1:]) == 4063
    data = {key:context[key] for key in ("name","soul","world","place","participants")}
    data["segments"] = segments
    count = (sum(len(x["text"].encode()) for x in segments)+3)//4
    assert count == 6931
    source = compact({"data":data,"sizeGoal":{"estimatedSourceUnits":count,"targetUnits":3600}},sort=True)
    wire = {"model":DEEPSEEK,"input":[{"role":"system","content":system},
            {"role":"user","content":compact({"ownMemorySource":source})}],
            "truncation":"disabled","max_output_tokens":8000,"store":False,"stream":False,
            "service_tier":"default","reasoning":{"effort":"none"}}
    assert digest(compact(wire)) == P3_WIRE
    return wire


def freeze(root):
    old = root / V3
    p1 = get_json(old / "p1-v1-dry/fixed-wire.json")
    p2 = get_json(old / "p2-v1-dry/fixed-wire.json")
    assert digest(compact(p1)) == "88758e91f35d2aadb2f832779898a82d17847a9babe60231e89ebfa7183a0f57"
    assert digest(compact(p2)) == "1c897695000a14060b7deb5ddb6bf609411073b9a97463f97765193e5d88be93"
    system = p1["input"][0]["content"]
    assert digest(system) == SYSTEM
    p3 = recover_p3(root, system)
    summary = {}
    fixed_background = {k:v for k,v in frame(p1)["data"].items() if k!="segments"}
    for name, wire, parent, units, count in (("P1",p1,None,4050,84), ("P2",p2,P2_PARENT,5640,84),
                                             ("P3",p3,P3_PARENT,6931,102)):
        material = frame(wire)["data"]
        segments = material["segments"]
        assert {k:v for k,v in material.items() if k!="segments"} == fixed_background
        assert digest(wire["input"][0]["content"]) == SYSTEM and len(segments)==count
        assert frame(wire)["sizeGoal"]=={"estimatedSourceUnits":units,"targetUnits":3600}
        actual_parent = digest(segments[0]["text"]) if segments[0]["kind"]=="これまでの私の記憶" else None
        assert parent == actual_parent
        astra = wire|{"model":ASTRA,"max_output_tokens":8000,"reasoning":{"effort":"low"}}
        assert wire_digest(astra) == wire_digest(wire) and disposition(astra) == "ready"
        summary[name]={"normalized_input_sha256":wire_digest(wire),"system_sha256":SYSTEM,
                       "parent_sha256":parent,"source_units":units,"target_units":3600,
                       "recorded_deepseek_output_spec":wire["max_output_tokens"],
                       "system_and_user_utf8_bytes":sum(len(x["content"].encode()) for x in wire["input"]),
                       "source_segment_count":count}
    return summary


if __name__ == "__main__":
    source, output = map(Path,sys.argv[1:])
    summary = freeze(source)
    with output.open("x", encoding="utf-8") as stream:
        json.dump(summary, stream, ensure_ascii=False, indent=2)
        stream.write("\n")
