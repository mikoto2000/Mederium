"""Conservative source coverage and hand-labelled state/pair checks."""
import json
from collections import Counter
from pathlib import Path
import sys

from extract import verified_bytes
from audit import audit, totals, reading_rows, g2_rows
from related import relation_metrics

def run(manifest,root,inputs,output,baseline):
    read=lambda p:json.loads(p.read_bytes())
    plan=read(manifest)
    load=lambda name:json.loads(verified_bytes(root/plan["rubrics"][name],plan["input_hashes"][plan["rubrics"][name]]))
    labels=json.loads(verified_bytes(inputs/"related-labels.json",plan["holdout_hashes"]["related-labels.json"]))
    pressure=load("pressure")["items"]
    gaps=set(load("pressure_gaps"))
    assert (len(pressure),len(gaps))==(157,9)
    pools={"pressure":pressure,"reading":reading_rows(),"g2":g2_rows()}
    selections=read(output/"selections.json")
    tracks=read(output/"trajectories.json")
    historical=read(baseline/"single.json")
    old_t2=read(baseline/"continuous.json")
    paired_primary=paired_trace=0
    for row in historical:
        if row["sensitivity"]:
            continue
        key=f'{row["case"]}-{row["method"]}'
        assert selections[key]["sha256"]==row["hash"],key
        paired_primary+=1
    for key,trajectory in old_t2.items():
        assert [r["hash"] for r in trajectory["jobs"]]==[r["sha256"] for r in selections[key]],key
        paired_trace+=1

    quality={}
    def score(key,series,long,short,frontier,as_of,first):
        rows=audit(pools[series],long,short,frontier,as_of,series=series,
                   gaps=gaps if series=="pressure" else set(),first=first)
        quality[key]={"count":len(rows),"by_category":totals(rows),"items":rows}

    for name,case in plan["single"].items():
        series="pressure" if name in ("S1","S2","S3") else "g2" if name=="S5-G2" else "reading"
        for method in plan["methods"]:
            key=f"{name}-{method}"
            r=selections[key]
            selected=set(r["selected_turns"])|({case["first"]-1} if r["parent_kept"] else set())
            score(key,series,selected,set(range(case["frontier"]+1,case["as_of"]+1)),
                  case["frontier"],case["as_of"],case["first"])
            r["relations"]=relation_metrics(r,labels[series],case["frontier"])

    for key,track in tracks.items():
        series,method=key.split("-")
        for point in track["checkpoints"]:
            t=point["turn"]
            keep=(165,265,372,374,386) if series=="pressure" else (120,180,226,283,300)
            if t in keep:
                score(f"{key}-{t}",series,{r[0] for r in point["long_ids"]},{r[0] for r in point["short_ids"]},
                      point["frontier"],t,1)

    def nmetrics(row):
        return {k:v for k,v in row["relations"].items() if k!="items"}
    flat={k: nmetrics(v) | {"units":v["units"],"kept":len(v["selected_turns"]),"parent_kept":v["parent_kept"]}
          for k,v in selections.items() if isinstance(v,dict)}
    final={k: nmetrics(v[-1]) | {"units":v[-1]["units"],"frontier":v[-1]["frontier"],"jobs":len(v),
                               "wall_s":tracks[k]["wall_s"],"links_all_jobs":sum(x["relations"]["links"] for x in v)}
           for k,v in selections.items() if isinstance(v,list)}
    def combined(group):
        vals=group["by_category"].values()
        return {name:[sum(v[name][0] for v in vals),sum(v[name][1] for v in vals)] for name in ("long","combined")}
    summary={"primary_identical_to_previous":paired_primary,"trajectory_identical_to_previous":paired_trace,
             "standalone":flat,"continuous":final,"quality":{k:combined(v) for k,v in quality.items()}}
    for name,data in (("audit-summary",summary),("coverage-details",quality),("state-pairs-details",selections)):
        with (output/f"{name}.json").open("x",encoding="utf-8") as stream:
            json.dump(data,stream,ensure_ascii=False,indent=2)

if __name__=="__main__":
    run(*(Path(arg) for arg in sys.argv[1:]))
