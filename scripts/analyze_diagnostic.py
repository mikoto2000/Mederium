"""Offline DEV diagnostics. Only fixed aggregates/UUIDs leave this analyzer.

complete requires retained prefix, contiguous unique sequences, no observed loss,
valid complete terminal record and no invalid/partial input. A runEnd alone does
not prove full retention. Usage snapshots are latest-by-execution, never charges.
"""
import argparse
import json
import uuid
from collections import Counter, defaultdict
from pathlib import Path

KINDS=set("runStart runEnd lifecycle stamina turnStart residentStart decision lotteryCandidate lottery recovery residentEnd turnEnd execution userCare runReason".split())
PURPOSES=set("Decision Utterance Summary Stamina ConnectionTest".split())
OUTCOMES=set("spoken silent failed interrupted".split())

def identifier(value):
    return isinstance(value,str) and str(uuid.UUID(value))==value and uuid.UUID(value).int!=0

def nonnegative(value):
    return type(value) is int and value>=0

def analyze(paths):
    runs=defaultdict(list)
    invalid=0
    for path in paths:
        with Path(path).open("rb") as source:
            while line:=source.readline(16386):
                try:
                    if len(line)>16384 or not line.endswith(b"\n"):
                        raise ValueError("record limit or partial line")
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
        admissions=Counter();fatigue=Counter();activities=Counter();winners={};selected_speakers=Counter()
        kinds=Counter(r["kind"] for r in rows)
        for r in rows:
            kind=r["kind"]
            try:
                if kind=="turnEnd":
                    if not identifier(r.get("turnId")) or r.get("outcome") not in OUTCOMES:raise ValueError()
                    key=r["turnId"]
                    if key in turns and turns[key]!=r["outcome"]:complete=False
                    turns[key]=r["outcome"]
                elif kind=="execution":
                    if not identifier(r.get("executionId")) or r.get("purpose") not in PURPOSES:raise ValueError()
                    revision=r.get("usageRevision")
                    if revision is None:continue  # pending facts are not Unknown usage
                    if not nonnegative(revision) or revision==0:raise ValueError()
                    total=r.get("total")
                    if total is not None and not nonnegative(total):raise ValueError()
                    if r.get("usage") not in {"Known","Unknown","Invalid"}:raise ValueError()
                    if (r["usage"]=="Known")!=(total is not None):raise ValueError()
                    key=r["executionId"]
                    if total is None:unknown.add((key,revision))
                    agent=r.get("agentId")
                    if agent is not None and not identifier(agent):raise ValueError()
                    value=(revision,r["purpose"],total,agent)
                    if key in executions and executions[key][0]==revision and executions[key]!=value:complete=False
                    if key not in executions or revision>=executions[key][0]:executions[key]=value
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
        usage={};by_agent={}
        def accumulate(groups,purpose,total):
            group=groups.setdefault(purpose,dict(executions=0,knownTokens=0,unknownExecutions=0))
            group["executions"]+=1
            if total is None:group["unknownExecutions"]+=1
            else:group["knownTokens"]+=total
        for _,purpose,total,agent in executions.values():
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
    return result

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files",nargs="+",type=Path)
    args=parser.parse_args()
    print(json.dumps(analyze(args.files),indent=2,ensure_ascii=False))
