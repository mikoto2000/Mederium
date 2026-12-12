"""Extract only frozen synthetic E3 state, from the named offline artifacts."""

from contextlib import closing
import json
import sqlite3
from pathlib import Path

from preflight import V3, P2_PARENT, P3_PARENT, compact, digest, frame, freeze, get_json

SOURCES = {
    "P1": (f"{V3}/p1-v1-dry", 165, 0, 0, None, 84),
    "P2": (f"{V3}/p2-v1-dry", 265, 1, 84, P2_PARENT, 167),
    "P3": ("p3e-3b-pressure-372-01/candidate-live", 372, 2, 167, P3_PARENT, 268),
}


FIXTURE_HASHES = {
    "P1": "9735e3971f7a88a431108f7c3c9ddf4e3765fa3146dc31bd668907cf731cbfc2",
    "P2": "4c65a59f0d4637ce1f1a21d82c05bc63cdf4a929db3d5cb728df8b7a1ab34a7a",
    "P3": "41239fb402cc09414ace39f8a274feda1c691ef6748163d2f49476e68549b31c",
}

def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def extract(root, material):
    freeze(root)
    path, final_turn, revision, frontier, parent_hash, selected = SOURCES[material]
    database = root / path / "isolated-db/generation-2/mederium.db"
    with closing(sqlite3.connect(database.resolve().as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
        [head] = db.execute(
            """SELECT h.revision,h.compacted_through,s.text
               FROM memory_heads h LEFT JOIN memory_sources s ON s.id=h.summary_source_id"""
        ).fetchall()
        require(head[:2] == (revision, frontier), "unexpected memory head")
        parent = head[2]
        require((digest(parent) if parent is not None else None) == parent_hash, "changed parent")
        [capacity] = db.execute("SELECT short_capacity,long_capacity FROM resident_memory_traits").fetchall()
        require(capacity == (8000, 4000), "changed capacity")
        rows = db.execute(
            """SELECT t.number,t.outcome,e.visibility,e.kind,e.payload,e.subject_agent_id=x.agent_id
               FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
               JOIN simulation_events e ON e.turn_id=t.id JOIN agent_experiences a
                 ON a.event_id=e.id AND a.agent_id=x.agent_id ORDER BY t.number,e.sequence"""
        ).fetchall()
    experiences = []
    for expected, (turn, outcome, visibility, kind, raw, own) in enumerate(rows, 1):
        event = json.loads(raw)
        require((turn, outcome, visibility, kind, own) ==
                (expected, "silent", "Place", "UtterancePublished", 1)
                and set(event) == {"text"} and isinstance(event["text"], str),
                "unexpected experience projection")
        experiences.append(event["text"])
    require(len(experiences) == final_turn, "unexpected final turn")
    if material == "P3":
        extension = root / "p3e-3b-pressure-386-01/extension-386.jsonl"
        rows = [json.loads(line) for line in extension.read_bytes().splitlines()]
        require([row["turn"] for row in rows] == list(range(373, 387)), "changed extension")
        require(digest(extension.read_bytes().decode("utf-8")) ==
                "eb09b1ee57bc7ee408c1322f7fa3dbd35ba7b16674bbb2dcfade26458931dbce",
                "changed extension hash")
        experiences.extend(row["text"] for row in rows[:2])
    frozen = get_json(root / V3 / "p1-v1-dry/fixed-wire.json")
    data = frame(frozen)["data"]
    context = {key:data[key] for key in ("name", "world", "place", "soul", "participants")}
    fixture = {"material": material, "context": context, "experiences": experiences, "parent": parent,
               "frontier": frontier, "revision": revision, "selectedThrough": selected, "capacity": list(capacity)}
    require(digest(compact(fixture, sort=True)) == FIXTURE_HASHES[material], "changed logical fixture")
    return fixture



def reconstruct(fixture, system, *, at=None, retry=False):
    """Offline expectation for the normal capacity trigger and full frozen wire."""
    from preflight import DEEPSEEK, SYSTEM

    require(digest(system) == SYSTEM, "changed SYSTEM")
    short, long = fixture["capacity"]
    frontier = fixture["frontier"]
    experiences = fixture["experiences"][frontier:at]
    usage = [(len(text.encode("utf-8")) + 3) // 4 for text in experiences]
    remaining = sum(usage)
    if remaining < short:
        return None
    count = 0
    while remaining > short // 2:
        remaining -= usage[count]
        count += 1
    require(frontier + count == fixture["selectedThrough"], "native prefix expectation changed")
    texts = [("私が経験したこと", text) for text in experiences[:count]]
    if fixture["parent"] is not None:
        texts.insert(0, ("これまでの私の記憶", fixture["parent"]))
    segments = [{"kind": kind, "text": text, "continuedAfter": False, "continuedBefore": False}
                for kind, text in texts]
    data = fixture["context"] | {"segments": segments}
    source = (sum(len(text.encode("utf-8")) for _, text in texts) + 3) // 4
    target = min(source, long * (80 if retry else 90) // 100)
    user = compact({"ownMemorySource": compact({
        "data": data, "sizeGoal": {"estimatedSourceUnits": source, "targetUnits": target},
    }, sort=True)})
    return {"model": DEEPSEEK, "input":[{"role":"system","content":system},{"role":"user","content":user}],
            "truncation":"disabled","max_output_tokens":8000,"store":False,"stream":False,
            "service_tier":"default","reasoning":{"effort":"none"}}


def main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("material", choices=SOURCES)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    payload = compact(extract(args.root, args.material), sort=True)
    with args.output.open("xb") as file:
        file.write(payload.encode("utf-8"))
    print(digest(payload))


if __name__ == "__main__":
    main()

