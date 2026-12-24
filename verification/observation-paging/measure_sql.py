
"""Compare observation queries on a fresh in-memory copy of the schema."""
import argparse
import json
import math
from pathlib import Path
import re
import sqlite3
import statistics
import subprocess
import time


ROOT = Path(__file__).resolve().parents[2]
PLAYER = "crates/mederium-desktop/src/resource_player.rs"
SCHEMA = ROOT / "crates/mederium-desktop/schema/resources_0015.sql"
BASE = 9_007_199_254_740_993
REPETITIONS = 15


def sql_queries(baseline):
    old = subprocess.check_output(
        ["git", "show", f"{baseline}:{PLAYER}"], cwd=ROOT, text=True, encoding="utf-8"
    )
    new = (ROOT / PLAYER).read_text(encoding="utf-8")
    return tuple(
        re.search(r'"(SELECT e\.sequence,t\.number,e\.kind,e\.payload,e\.subject_agent_id[^"]+)"',
                  source)[1]
        for source in (old, new)
    )


def fixture(count, private_suffix):
    conn = sqlite3.connect(":memory:")
    conn.executescript(SCHEMA.read_text(encoding="utf-8"))
    turns = []
    events = []
    for i in range(count):
        silence = 1989 <= i % 2000 <= 1994 or 100 <= i % 4000 < 350
        turn = str(i + 1)
        turns.append((turn, i + 1, "silent" if silence else "spoken"))
        kind = (
            "SilenceRecorded" if silence else
            "ThemeIntroduced" if i % 41 == 10 else
            "AgentJoined" if i % 43 == 10 else
            "AgentLeft" if i % 47 == 10 else "UtterancePublished"
        )
        payload = json.dumps({
            "text": f"記録 {turn} · " + "庭でいつものお茶を楽しんでいます。" * ((i * 7) % 9 + 1),
            "speaker": "アリス",
            "private": "synthetic marker",
        }, ensure_ascii=False)
        seq = BASE + 32 * i
        events.append((seq, f"public-{i}", turn, "Place", kind, payload))
        for j in range(1, 1 if i % 2000 < 1000 else 9):
            events.append((seq + j, f"private-{i}-{j}", turn, "Self", "Decision", "{}"))
    for j in range(private_suffix):
        events.append((BASE + 32 * count + j, f"suffix-{j}", str(count), "Management", "Internal", "{}"))
    conn.executemany(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]',?)",
        turns,
    )
    conn.executemany(
        "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload) VALUES(?,?,?,?,?,?)",
        events,
    )
    conn.commit()
    return conn


def wire_rows(rows, exact_key):
    result = []
    for sequence, turn, kind, payload, subject in reversed(rows):
        value = json.loads(payload)
        silent = kind == "SilenceRecorded"
        row = {
            "sequence": sequence, "turnNumber": turn, "kind": kind,
            "speakerId": subject if not silent else None,
            "text": "場は静かだった。" if silent else value["text"],
            "speaker": None if silent else value.get("speaker"),
        }
        if exact_key:
            row["sequenceKey"] = str(sequence)
        result.append(row)
    return result


def sample(conn, sql, values, limit, exact_key):
    plan = conn.execute("EXPLAIN QUERY PLAN " + sql, values).fetchall()
    conn.execute(sql, values).fetchall()
    durations = []
    for _ in range(REPETITIONS):
        started = time.perf_counter_ns()
        rows = conn.execute(sql, values).fetchall()
        durations.append((time.perf_counter_ns() - started) / 1_000_000)
    # Count approximate VM work separately from timing to avoid callback overhead.
    steps = 0

    def progress():
        nonlocal steps
        steps += 100
        return 0

    conn.set_progress_handler(progress, 100)
    conn.execute(sql, values).fetchall()
    conn.set_progress_handler(None, 0)
    visible = wire_rows(rows[:limit], exact_key)
    return {
        "plan": plan,
        "sqlRows": len(rows),
        "wireRows": len(visible),
        "projectionBytes": len(json.dumps(visible, ensure_ascii=False, separators=(",", ":")).encode("utf-8")),
        "sqliteVmStepsApprox": steps,
        "sqlMsMedian": statistics.median(durations),
        "sqlMsP95": sorted(durations)[math.ceil(0.95 * len(durations)) - 1],
        "samplesMs": durations,
        "firstSequence": visible[0]["sequence"],
        "latestSequence": visible[-1]["sequence"],
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("baseline")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    old, new = sql_queries(args.baseline)
    results = []
    for count in (2042, 20042):
        for suffix in (0, 10_000):
            with fixture(count, suffix) as conn:
                for name, sql, limit in (("baseline", old, 1000), ("candidate-100", new, 100), ("candidate-50", new, 50)):
                    latest = sample(conn, sql, () if name == "baseline" else (2**63-1, limit + 1), limit, name != "baseline")
                    older = None
                    if name != "baseline":
                        older = sample(conn, sql, (latest["firstSequence"] - 1, limit + 1), limit, True)
                        assert older["latestSequence"] < latest["firstSequence"]
                    assert latest["wireRows"] == limit
                    assert latest["latestSequence"] == BASE + (count - 1) * 32
                    results.append({"history": count, "privateSuffix": suffix, "mode": name, "latest": latest, "earlier": older})
    args.output.write_text(json.dumps({
        "sqlite": sqlite3.sqlite_version, "baseline": args.baseline, "repetitions": REPETITIONS,
        "results": results,
    }, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
