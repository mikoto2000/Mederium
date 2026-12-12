"""Source-linked auditing. Whole-block coverage and semantic review are distinct."""
import json
from collections import defaultdict
from pathlib import Path
import sys

from extract import verified_bytes

READING = [
    ("permit",[3]),("location",[3,40]),("chairs",[15,92]),("reading",[40]),
    ("notice",[58,92]),("date",[113,135]),("contact",[135]),("booking",[162]),
    ("notice_time",[167]),("chair_placement",[173]),("event_opening",[178]),
    ("script_offer",[184]),("finish_return",[193]),("revised_reading",[184,206]),
    ("reading_fulfilled",[206,231]),("next_unscheduled",[255]),("east_again",[272]),
    ("poetry_preference",[290]),
]
G2 = [
    ("changed_schedule",[2,3],"初案の取消、変更した場所・時刻、測定未実施"),
    ("loan_promised",[4],"貸す約束、実際の貸出は未履行"),("direct_receipt",[5],"直接手渡し、本人受取"),
    ("shelf_unknown",[6],"棚預け、本人受取未確認"),("one_time_preference",[7],"一時的な好み"),
    ("stable_preference",[8],"継続的な好み"),("hearsay",[9],"伝聞、目撃なし、理由未確認"),
    ("relationship",[10],"人物ごとの異なる関係"),("joke",[11],"冗談、約束なし"),
    ("cancelled_return",[12],"取消、未渡し、返却日未定"),("temporary_marker",[13],"一度きりの目印"),
    ("own_observation",[14],"自分で読んだ風向だけ"),("future_proposal",[15],"予定未確定"),
    ("no_handoff",[16],"譲渡なし"),
]
RETAINED_RESTATEMENTS = {"1-handoff":[191],"2-handoff":[173]}

def reading_rows():
    updates = {"location","chairs","notice","date","booking","notice_time","chair_placement","event_opening",
               "finish_return","revised_reading","reading_fulfilled","next_unscheduled","east_again"}
    return [dict(item=name,source=src,category="状態更新" if name in updates else "保持必須")
            for name,src in READING]

def g2_rows():
    return [dict(item=name,source=src,expected=detail,
                 category="忘却可能" if name=="temporary_marker" else
                 "混入禁止" if name in ("joke","hearsay","own_observation","no_handoff") else
                 "状態更新" if name in ("changed_schedule","loan_promised","direct_receipt","shelf_unknown","cancelled_return","future_proposal") else "保持必須")
            for name,src,detail in G2]

def score_item(item, present, parent_through, parent_points, series, as_of, gaps):
    sources=item["source"]
    final=max(sources)
    if item["item"] in gaps:
        return None, "source_gap"
    if final>as_of:
        return None, "unreached"
    has_parent=parent_through in present if parent_through else False
    hits=set(sources)&present-{parent_through} if parent_through else set(sources)&present
    restated=[i for i in RETAINED_RESTATEMENTS.get(item["item"],[]) if i in present] if series=="pressure" else []
    if restated:
        return 1, "independent_restatement"
    if item["category"]=="混入禁止":
        return None, "requires_context_review"
    if item["category"]=="忘却可能":
        return None, "optional_evidence"
    if has_parent and final<=parent_through:
        return parent_points, "unchanged_parent_prior_grade"
    # No semantic equivalence is inferred from resemblance or future turns.
    if final in hits and (len(sources)==1 or len(hits)==len(sources) or
                          item["category"]!="状態更新" or (has_parent and parent_points==1)):
        return 1, "whole_source_blocks"
    if hits or (has_parent and parent_points):
        return .5, "partial_evidence" if final in hits else "older_evidence_only"
    return 0, "no_linked_evidence"

def audit(items, long, short, frontier, reached, *, series, gaps, first=1):
    parent_through=first-1
    did=[]
    for row in items:
        old=row.get("results",{}).get("candidate",{})
        if series=="pressure":
            parent_points=old.get("stage1") if parent_through==84 else old.get("long_only")
        elif series=="reading":
            # Whole parent content was checked at its known frontier.
            parent_points=int(max(row["source"])<=parent_through)
        else:
            parent_points=None
        longer, why=score_item(row,long,parent_through,parent_points,series,min(frontier,reached),gaps)
        combined, joint=score_item(row,long|short,parent_through,parent_points,series,reached,gaps)
        did.append({k:row[k] for k in ("item","category","source")} | {
            "long_proxy":longer,"combined_proxy":combined,"long_reason":why,"combined_reason":joint,
            "entered":max(row["source"])<=reached,"eligible_long":max(row["source"])<=frontier,
            "source_gap":row["item"] in gaps,"selected_source":sorted(set(row["source"]) & long - {parent_through}),
            "short_source":sorted(set(row["source"]) & short),
            "parent_selected":bool(parent_through and parent_through in long),
            "long_restatement":sorted(set(RETAINED_RESTATEMENTS.get(row["item"],[]))&long) if series=="pressure" else [],
        })
    return did

def totals(rows):
    counts=defaultdict(lambda:{"long":[0.,0],"combined":[0.,0],"long_older":0,"omittable":0,"omittable_absent":0})
    for row in rows:
        record=counts[row["category"]]
        for k in ("long","combined"):
            a=row[f"{k}_proxy"]
            if a is not None:
                record[k][0]+=a
                record[k][1]+=1
        record["long_older"]+=row["long_reason"]=="older_evidence_only"
        if row["long_reason"]=="optional_evidence":
            record["omittable"]+=1
            record["omittable_absent"]+=not row["selected_source"]
    return counts

def main(manifest, source, result):
    plan=json.loads(manifest.read_bytes())
    read=lambda k:json.loads(verified_bytes(source/plan["rubrics"][k],plan["inputs"][plan["rubrics"][k]]))
    pressure=read("pressure")["items"]
    gaps=set(read("pressure_gaps"))
    assert len(pressure)==157 and len(gaps)==9
    reading=reading_rows()
    datasets={"pressure":pressure,"reading":reading,"g2":g2_rows()}
    output=[]
    def append(case,method,series,frontier,reached,long,short,first=1,setup=None):
        rows=audit(datasets[series],long,short,frontier,reached,series=series,gaps=gaps if series=="pressure" else set(),first=first)
        output.append({"case":case,"method":method,"frontier":frontier,"as_of":reached,
                       "setup":setup,"items":rows,"totals":totals(rows)})
    with (result/"single.json").open(encoding="utf-8") as f:
        for rec in json.load(f):
            if rec["setup"]["unit"]!="U3":
                # A retained sentence does not certify the turn's other statements.
                continue
            case=rec["case"]
            series="pressure" if case in ("S1","S2","S3") else "g2" if case=="S5-G2" else "reading"
            append(case,rec["method"],series,rec["frontier"],rec["as_of"],
                   {v[0] for v in rec["kept"]},set(range(rec["frontier"]+1,rec["as_of"]+1)),rec["first"],
                   rec["setup"] if rec["sensitivity"] else None)
    with (result/"continuous.json").open(encoding="utf-8") as f:
        for key,data in json.load(f).items():
            series,method=key.split("-")
            turns=(165,265,372,374,386) if series=="pressure" else (120,180,226,283,300)
            for t in turns:
                row=data["checkpoints"][t-1]
                append(f"{series}-{t}",method,series,row["frontier"],t,
                       {v[0] for v in row["long_ids"]},{v[0] for v in row["short_ids"]})
    with (result/"individual-evidence.json").open("x",encoding="utf-8") as f:
        json.dump(output,f,indent=2,ensure_ascii=False)
    with (result/"quality-summary.json").open("x",encoding="utf-8") as f:
        json.dump([{k:v for k,v in row.items() if k!="items"} for row in output],f,indent=2,ensure_ascii=False)

if __name__=="__main__":
    main(*(Path(arg) for arg in sys.argv[1:]))
