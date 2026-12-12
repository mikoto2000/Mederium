"""Independent read-only checks for the synthetic baseline's scheduled observations."""
import hashlib
import json
import sqlite3
from collections import defaultdict
from contextlib import closing

from scripts.experiment_harness import artifacts
from scripts.experiment_harness.mederium import check_resident_observation, expected_observation_contract


def projected_bytes(visibility, kind, payload):
    value = json.loads(payload)
    if visibility == "Place" and kind in ("ThemeIntroduced", "AgentJoined", "AgentLeft",
                                           "UtterancePublished", "SilenceRecorded", "ActivityChanged"):
        text = value["text"]
        if isinstance(value.get("speaker"), str):
            text = f"{value['speaker']}: {text}"
    elif visibility == "Self" and kind == "SpeakingIntentDeclared":
        prefix = "話したいと思った" if value["wantsToSpeak"] else "聞いていたいと思った"
        text = f"私は{prefix}。{value['reason']}"
    elif visibility == "Self" and kind == "SpeakingRightGranted":
        text = "私は話す機会を得た。"
    elif visibility == "Self" and kind == "SpeakingRightDenied":
        text = "私は今回は聞き役になった。"
    else:
        return None
    return text.encode("utf8")


def check_baseline_observations(case, journal, trial_root, checkpoint, receipts):
    manifest = artifacts.checkpoint(trial_root, checkpoint, journal.plan["experimentId"],
                                    journal.trial, checkpoint["completedTurns"])
    contract = expected_observation_contract(journal, journal.snapshot()["lineage"], trial_root, [manifest])
    path = trial_root / "checkpoints" / checkpoint["artifactId"] / "state.sqlite"
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
        for receipt in receipts:
            completed = receipt["completedTurns"]
            snapshot = artifacts.observation(trial_root, receipt, completed)
            check_resident_observation(journal.plan, snapshot, contract)
            last = db.execute("""SELECT number FROM simulation_turns WHERE outcome IN ('spoken','silent')
                                 ORDER BY number LIMIT 1 OFFSET ?""", (completed - 1,)).fetchone()[0]
            case.assertEqual(snapshot["lastTurnNumber"], last)
            for row in snapshot["residentMemory"]:
                agent, revision = row["agentId"], row["memoryRevision"]
                traits = db.execute("""SELECT short_capacity,long_capacity,origin,revision,table_version,evaluation_version
                    FROM resident_memory_traits WHERE agent_id=?""", (agent,)).fetchone()
                keys = ("short", "long", "origin", "revision", "tableVersion")
                if "evaluationVersion" in row["capacity"]:
                    keys += ("evaluationVersion",)
                case.assertEqual(tuple(row["capacity"][key] for key in keys), traits[:len(keys)])
                committed = db.execute("""
                    SELECT count(DISTINCT json_extract(payload,'$.memoryJobId')) FROM experiment_events
                    WHERE seq<=? AND kind='mederium.memoryStatus' AND json_extract(payload,'$.status')='Committed'
                      AND json_extract(payload,'$.agentId')=?""", (snapshot["eventWatermark"], agent)).fetchone()[0]
                failed = db.execute("""
                    SELECT count(DISTINCT j.id) FROM experiment_events e JOIN memory_jobs j
                    ON json_extract(e.payload,'$.memoryJobId')=j.id
                    WHERE e.seq<=? AND e.kind='mederium.memoryFailure' AND j.agent_id=?""",
                                    (snapshot["eventWatermark"], agent)).fetchone()[0]
                case.assertEqual((revision, row["committedJobs"], row["interruptedJobs"]),
                                 (committed, committed, failed))
                through, summary = 0, ""
                if revision:
                    through, summary = db.execute("""
                        SELECT c.through_turn,coalesce(s.text,'') FROM experiment_committed_memory c
                        LEFT JOIN memory_sources s ON s.id=c.source_id WHERE c.agent_id=? AND c.revision=?
                    """, (agent, revision)).fetchone()
                case.assertEqual(row["compactedThrough"], through)
                size = len(summary.encode("utf8"))
                case.assertEqual((row["longBytes"], row["longUnits"], row["longDigest"]),
                                 (size, (size + 3) // 4, hashlib.sha256(summary.encode()).hexdigest()))
                turns = [n for n, in db.execute("""
                    SELECT t.number FROM experienced_turns x JOIN simulation_turns t ON t.id=x.turn_id
                    WHERE x.agent_id=? AND t.number<=? AND t.outcome IS NOT NULL""", (agent, last))]
                case.assertEqual((row["experienceTurns"], row["shortTurns"]),
                                 (len(turns), sum(n > through for n in turns)))
                contents = defaultdict(list)
                for turn, vis, kind, payload in db.execute("""
                    SELECT t.number,e.visibility,e.kind,e.payload FROM simulation_turns t
                    JOIN simulation_events e ON e.turn_id=t.id JOIN agent_experiences x ON x.event_id=e.id
                    WHERE x.agent_id=? AND t.number>? AND t.number<=? AND t.outcome IS NOT NULL
                      AND (e.visibility='Place' OR (e.visibility='Self' AND e.subject_agent_id=x.agent_id))
                    ORDER BY t.number,e.sequence""", (agent, through, last)):
                    if turn in turns:
                        body = projected_bytes(vis, kind, payload)
                        if body is not None:
                            contents[turn].append(body)
                sizes = [sum(map(len, bodies)) for bodies in contents.values()]
                digest = hashlib.sha256()
                for bodies in contents.values():
                    digest.update(b"\x00")
                    for body in bodies:
                        digest.update(b"\x01" + len(body).to_bytes(8, "big") + body)
                case.assertEqual((row["shortBytes"], row["shortUnits"], row["shortDigest"]),
                                 (sum(sizes), sum((n + 3) // 4 for n in sizes), digest.hexdigest()))
