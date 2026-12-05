"""Gate actual current-Native campaign artifacts; a filtered-zero test cannot pass."""
import argparse
import json
from pathlib import Path
from analyze_diagnostic import analyze

def check(root):
    report=json.loads((root/"long-current-native.json").read_text(encoding="utf-8"))
    if report.get("normalTurns")!=500 or report.get("residentCount")!=5 or report.get("presentCount")!=3 or report.get("reopens")!=1 or report.get("realHttp")!=0 or report.get("paidApi")!=0 or report.get("worldHeld")!=0:
        raise ValueError("campaign contract")
    files=sorted(root.glob("trace-*/*.jsonl"))
    analysis=analyze(files)
    runs=analysis["runs"]
    if analysis["invalidLines"] or len(runs)!=2 or not all(r["complete"] and r["droppedRecords"]==0 for r in runs):raise ValueError("incomplete trace")
    if sum(r["normalTurns"] for r in runs)!=500 or sum(r["recoveryReceipts"] for r in runs)!=1500 or sum(r["userCareReceipts"] for r in runs)!=50 or any(r["unknownObserved"] for r in runs):raise ValueError("receipt mismatch")
    if sum(v["executions"] for r in runs for v in r["usage"].values())!=report["generations"] or sum(v["knownTokens"] for r in runs for v in r["usage"].values())!=report["worldConsumed"]:raise ValueError("usage mismatch")
    turns={};selected={};levels=[];vigors=set();exhausted=[];winners=[]
    for p in files:
        for line in p.read_text(encoding="utf-8").splitlines():
            r=json.loads(line)
            if r["kind"]=="turnStart":turns[r["turnId"]]=r["number"];vigors.add(r["vigor"])
            if r["kind"]=="residentStart":selected.setdefault(r["turnId"],[]).append(r["decisionSelected"])
            if r["kind"]=="residentStart" and r["raw"]==0:
                if not r["decisionSelected"]:raise ValueError("zero energy prevented a decision")
                exhausted.append((r["turnId"],r["agentId"]))
            if r["kind"]=="lottery" and r.get("winner"):winners.append((r["turnId"],r["winner"]))
            if r["kind"]=="stamina":levels.append(r["level"])
    if sorted(levels)!=[1,2,3,4,5] or vigors!={"Calm","Moderate","Lively"} or len(selected)!=500 or any(len(v)!=3 for v in selected.values()):raise ValueError("scenario coverage")
    free=sorted(turns[t] for t,v in selected.items() if not any(v))
    resumed=[turns[t] for t,a in winners if any(a==resident and turns[t]>turns[before] for before,resident in exhausted)]
    if free or report["freeTurns"]!=0 or not resumed:raise ValueError("no exhausted decision and subsequent return to speech")
    if any((turn,agent) in exhausted for turn,agent in winners):raise ValueError("zero energy speaker")
    (root/"diagnostic-analysis.json").write_text(json.dumps(analysis,indent=2),encoding="utf-8")
    return dict(normalTurns=500,completeRuns=2,recoveryReceipts=1500,careReceipts=50,allLowTurns=len(free),resumedSpeechTurn=min(resumed),realHttp=0,paidApi=0)

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("directory",type=Path);args=p.parse_args()
    try:result=check(args.directory)
    except (OSError,ValueError,KeyError,TypeError):raise SystemExit("FAIL current Native campaign/complete-trace contract; no input payload is printed")
    print("PASS current Native campaign "+json.dumps(result))
