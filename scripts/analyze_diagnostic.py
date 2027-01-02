"""Offline DEV diagnostics. Only fixed fields and aggregates leave this analyzer.

complete requires retained prefix, contiguous unique sequences, no observed loss,
valid complete terminal record and no invalid/partial input. A runEnd alone does
not prove full retention. Usage snapshots are latest-by-execution, never charges.
Deduplicate execution IDs by latest usage revision before totaling across runs.
"""
import argparse
import json
import uuid
from collections import Counter, defaultdict
from pathlib import Path

KINDS=set("runStart runEnd lifecycle stamina turnStart residentStart decision lotteryCandidate lottery recovery residentEnd turnEnd execution userCare runReason".split())
PURPOSES=set("Decision Utterance Summary Stamina ConnectionTest".split())
OUTCOMES=set("spoken silent failed interrupted".split())
MAX_RECORD_BYTES = 16 * 1024

def identifier(value):
    if not isinstance(value, str):
        return False
    try:
        parsed = uuid.UUID(value)
    except ValueError:
        return False
    return str(parsed) == value and parsed.int != 0

def nonnegative(value):
    return type(value) is int and value>=0

def valid_turn_number(value):
    return type(value) is int and 1 <= value <= 2**63 - 1

def usage_snapshot(row):
    revision = row.get("usageRevision")
    status, total = row.get("usage"), row.get("total")
    if revision is None:
        if status is not None or total is not None:
            raise ValueError("usage without revision")
        return None
    if not nonnegative(revision) or revision == 0:
        raise ValueError("usage revision")
    if total is not None and not nonnegative(total):
        raise ValueError("usage total")
    if status not in ("Known", "Unknown", "Invalid") or (status == "Known") != (total is not None):
        raise ValueError("usage status")
    return revision, status, total

def execution_details(rows, usage_details):
    snapshots = defaultdict(list)
    starts, ends = defaultdict(list), defaultdict(list)
    for row in rows:
        kind = row["kind"]
        if kind == "execution" and identifier(row.get("executionId")):
            snapshots[row["executionId"]].append(row)
        elif kind in ("turnStart", "turnEnd") and identifier(row.get("turnId")):
            anchors = starts if kind == "turnStart" else ends
            anchors[row["turnId"]].append(row)

    details = []
    for execution, history in sorted(snapshots.items()):
        purpose = history[0].get("purpose")
        if not isinstance(purpose, str) or purpose not in PURPOSES or any(
            row.get("purpose") != purpose for row in history
        ):
            purpose = None

        turn = history[0].get("turnId")
        turn_link = "unknown"
        turn_number = turn_outcome = None
        if any(row.get("turnId") != turn for row in history):
            turn = None
        elif turn is None:
            if purpose in ("ConnectionTest", "Stamina"):
                turn_link = "notApplicable"
            elif purpose is not None:
                turn_link = "notRecorded"
        elif not identifier(turn):
            turn = None
        elif len(starts.get(turn, ())) == len(ends.get(turn, ())) == 1:
            start, end = starts[turn][0], ends[turn][0]
            number, end_number = start.get("number"), end.get("number")
            outcome = end.get("outcome")
            if (
                start["recordSequence"] < end["recordSequence"]
                and isinstance(outcome, str) and outcome in OUTCOMES
                and valid_turn_number(number) and valid_turn_number(end_number)
                and number == end_number
            ):
                turn_link, turn_number, turn_outcome = "confirmed", number, outcome

        revision, usage_status, total = usage_details.get(execution, (None, "NotReceived", None))
        details.append(dict(executionId=execution, purpose=purpose, turnId=turn,
                            turnLink=turn_link, turnNumber=turn_number, turnOutcome=turn_outcome,
                            usageRevision=revision, usageStatus=usage_status, total=total))
    return details

def analyze(paths, *, show_executions=False):
    runs=defaultdict(list)
    invalid=0
    for path in paths:
        with Path(path).open("rb") as source:
            while line := source.readline(MAX_RECORD_BYTES + 1):
                if len(line) > MAX_RECORD_BYTES or not line.endswith(b"\n"):
                    invalid += 1
                    # Discard the rest of this physical line without buffering it.
                    while line and not line.endswith(b"\n"):
                        line = source.readline(MAX_RECORD_BYTES + 1)
                    continue
                try:
                    row=json.loads(line.decode("utf-8"))
                    if (type(row.get("schemaVersion")) is not int or row["schemaVersion"]!=1 or not identifier(row.get("runId")) or
                        not nonnegative(row.get("recordSequence")) or row["recordSequence"]==0 or
                        not nonnegative(row.get("droppedRecords")) or row.get("kind") not in KINDS):
                        raise ValueError("schema")
                    runs[row["runId"]].append(row)
                except (ValueError,KeyError,TypeError,AttributeError,UnicodeDecodeError):
                    invalid+=1
    result={"invalidLines":invalid,"runs":[]}
    for run,rows in sorted(runs.items()):
        rows.sort(key=lambda r:r["recordSequence"])
        sequences=[r["recordSequence"] for r in rows]
        complete=(invalid==0 and sequences==list(range(1,len(rows)+1)) and
                  rows[0]["kind"]=="runStart" and rows[-1]["kind"]=="runEnd" and
                  rows[-1].get("complete") is True and
                  max(r["droppedRecords"] for r in rows)==0 and
                  sum(r["kind"]=="runStart" for r in rows)==1 and
                  sum(r["kind"]=="runEnd" for r in rows)==1)
        turns={};executions={};unknown=set();recoveries={};care={}
        turn_numbers = {}
        ambiguous_usage = set()
        invalid_executions = set()
        admissions=Counter();fatigue=Counter();activities=Counter();winners={};selected_speakers=Counter()
        kinds=Counter(r["kind"] for r in rows)
        for r in rows:
            kind=r["kind"]
            try:
                if kind in ("turnStart", "turnEnd"):
                    key, number = r.get("turnId"), r.get("number")
                    if not identifier(key) or not valid_turn_number(number):
                        raise ValueError("turn ID or number")
                    if turn_numbers.setdefault(key, number) != number:
                        complete = False
                    if kind == "turnEnd":
                        outcome = r.get("outcome")
                        if not isinstance(outcome, str) or outcome not in OUTCOMES:
                            raise ValueError("turn outcome")
                        if key in turns and turns[key] != outcome:
                            complete = False
                        turns[key] = outcome
                elif kind=="execution":
                    if not identifier(r.get("executionId")) or r.get("purpose") not in PURPOSES:raise ValueError()
                    snapshot=usage_snapshot(r)
                    if snapshot is None:continue  # pending facts are not Unknown usage
                    revision,status,total=snapshot
                    key=r["executionId"]
                    agent=r.get("agentId")
                    if agent is not None and not identifier(agent):raise ValueError()
                    if total is None:unknown.add((key,revision))
                    previous = executions.get(key)
                    value = (revision, r["purpose"], total, agent, status)
                    if previous is None or revision > previous[0]:
                        executions[key] = value
                        ambiguous_usage.discard(key)
                    elif revision == previous[0] and value != previous:
                        ambiguous_usage.add(key)
                        complete = False
                elif kind=="residentStart":
                    if type(r.get("decisionSelected")) is not bool:raise ValueError()
                    admissions["selected" if r["decisionSelected"] else "energySkipped"]+=1
                    if r.get("fatigue") not in {"Full","Ordinary","SomewhatTired","VeryTired"}:raise ValueError()
                    fatigue[r["fatigue"]]+=1
                elif kind=="residentEnd":
                    if r.get("activityKind") not in {"Normal","Rest","Maintenance"}:raise ValueError()
                    activities[r["activityKind"]]+=1
                elif kind=="lottery":
                    if not identifier(r.get("turnId")):raise ValueError()
                    total=r.get("total")
                    if not isinstance(total,str) or len(total)>39 or not total.isascii() or not total.isdecimal():raise ValueError()
                    if int(total)==0 and (r.get("draw") is not None or r.get("winner") is not None):raise ValueError()
                    winner=r.get("winner")
                    if winner is not None and not identifier(winner):raise ValueError()
                    winners[r["turnId"]]=winner
                elif kind=="recovery":
                    key=(r["turnId"],r["agentId"])
                    if not all(identifier(v) for v in key):raise ValueError()
                    value=(r["rawBefore"],r["rawAfter"],r["ownApplied"],r["otherApplied"])
                    if any(type(v) is not int for v in value) or value[1]-value[0]!=value[2]+value[3]:raise ValueError()
                    if key in recoveries and recoveries[key]!=value:complete=False
                    recoveries[key]=value
                elif kind=="userCare" and r.get("eligible") is True:
                    key=(r["commandId"],r["agentId"])
                    if not all(identifier(v) for v in key) or not nonnegative(r.get("applied")):raise ValueError()
                    if key in care and care[key]!=r["applied"]:complete=False
                    care[key]=r["applied"]
            except (ValueError,KeyError,TypeError):
                complete=False
                if kind == "execution" and identifier(r.get("executionId")):
                    invalid_executions.add(r["executionId"])
        usage={};by_agent={}
        def accumulate(groups,purpose,total):
            group=groups.setdefault(purpose,dict(executions=0,knownTokens=0,unknownExecutions=0))
            group["executions"]+=1
            if total is None:group["unknownExecutions"]+=1
            else:group["knownTokens"]+=total
        usage_details = dict.fromkeys(invalid_executions, (None, "Unclear", None))
        for execution, (revision, purpose, total, agent, status) in executions.items():
            if execution in invalid_executions:
                continue
            if execution in ambiguous_usage:
                usage_details[execution] = (revision, "Unclear", None)
                continue
            usage_details[execution] = (revision, status, total)
            accumulate(usage,purpose,total)
            accumulate(by_agent.setdefault(agent or "unattributed",{}),purpose,total)
        for turn,winner in winners.items():
            if winner is not None and turns.get(turn)=="spoken":selected_speakers[winner]+=1
        outcomes=dict(sorted(Counter(turns.values()).items()))
        result["runs"].append(dict(runId=run,complete=complete,retainedRecords=len(rows),
            firstSequence=sequences[0],lastSequence=sequences[-1],droppedRecords=max(r["droppedRecords"] for r in rows),
            runEnded=rows[-1]["kind"]=="runEnd",eventCounts=dict(sorted(kinds.items())),turnOutcomes=outcomes,
            normalTurns=outcomes.get("spoken",0)+outcomes.get("silent",0),usage=dict(sorted(usage.items())),
            usageByAgent=by_agent,decisionAdmissions=dict(admissions),fatigueInputs=dict(fatigue),activityKindsAtEnd=dict(activities),committedSpeechesByAgent=dict(selected_speakers),
            unknownObserved=len(unknown),recoveryReceipts=len(recoveries),
            ownRecoveryApplied=sum(v[2] for v in recoveries.values()),otherRecoveryApplied=sum(v[3] for v in recoveries.values()),
            userCareReceipts=len(care),userCareApplied=sum(care.values())))
        if show_executions:
            result["runs"][-1]["executionDetails"] = execution_details(rows, usage_details)
    return result

if __name__=="__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--executions", action="store_true",
                        help="show execution details per run; turnOutcome is the committed turn result")
    parser.add_argument("--run-id", help="filter execution details by run UUID")
    parser.add_argument("--turn-id", help="filter execution details by turn UUID")
    parser.add_argument("--purpose", choices=sorted(PURPOSES), help="filter execution details by purpose")
    args = parser.parse_args()
    if not args.executions and any(value is not None for value in (args.run_id, args.turn_id, args.purpose)):
        parser.error("detail filters require --executions")
    for name, value in (("--run-id", args.run_id), ("--turn-id", args.turn_id)):
        if value is not None and not identifier(value):
            parser.error(f"{name} requires a canonical nonzero UUID")
    try:
        result = analyze(args.files, show_executions=args.executions)
    except OSError:
        parser.exit(1, "error: could not read a diagnostic input file\n")
    if args.executions:
        for run in result["runs"]:
            run["executionDetails"] = [
                detail for detail in run["executionDetails"]
                if (args.run_id is None or run["runId"] == args.run_id)
                and (args.turn_id is None or detail["turnId"] == args.turn_id)
                and (args.purpose is None or detail["purpose"] == args.purpose)
            ]
    print(json.dumps(result, indent=2, ensure_ascii=False))
