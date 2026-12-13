"""Offline, exact byte-budget comparison for the preserved E10-B response."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median
from time import perf_counter
import tracemalloc

from fact_extraction import arrange, choose, freeze_material, parse
from fact_review_b1 import EXTRACTION_SHA
from astra_direct import write_new
from continuous_run import keep_intact
from hybrid import digest, render, units, verified_bytes

FOLDER = 'p3e-3b-fact-extraction-01'
CONTROLS = {
    'H1': ('H1', '6dd75358ee7b92e189be15860e9a181e5165d21d880f9d876d01a573f7357691'),
    'H1-R': ('H-recent', '08f8b6dbb35bed62e0c5eba0f751dcfdf8b8d2a0c2c75cf060c2c6a50a626aef'),
    'H1-D': ('H-size', '9d81b755196e8d4c4a7cce7ee5b58ea8317b5f221cca934dc03da0208f79dcba'),
}
REVIEW_SHA = 'de6e939e5d69989160067574e236f13d1c9a41217febf38cb0bca118f6d3487b'


def choose_knapsack(facts, limit=4000):
    if type(limit) is not int or limit < 0:
        raise ValueError('invalid capacity')
    rows, metadata = arrange(facts)
    rows = sorted(rows,key=lambda row:row.id)
    bits = len(rows)
    budget = 4*limit+1
    groups = {}
    for index,row in enumerate(rows):
        key = row.text.strip()
        if key:
            cost = len(render([row]).encode('utf-8'))+1
            value = metadata[row.id].importance<<bits
            # Distinct item bits do not carry into the objective.
            preference = 1 << (bits-1-index)
            groups.setdefault(key, []).append((cost,value+preference))

    # Each cell stores the best (value, ID preference) for an exact cost.
    # Read from the preceding layer so a duplicate group supplies at most one item.
    states = [-1]*(budget+1)
    states[0] = 0
    reachable = 0
    for choices in groups.values():
        next_states = states.copy()
        for cost, gain in choices:
            for used in range(min(reachable,budget-cost)+1):
                if states[used]>=0:
                    next_states[used+cost]=max(next_states[used+cost],states[used]+gain)
        states = next_states
        reachable = min(budget,reachable+max(cost for cost,_ in choices))

    # max() keeps the first position on equal keys, so lower exact cost wins.
    cost = max(range(len(states)),key=lambda used: states[used]>>bits)
    packed = states[cost]
    chosen = [row for index,row in enumerate(rows) if packed & (1 << (bits-1-index))]
    body = render(chosen)
    if units(body)>limit or cost!=len(body.encode('utf-8'))+bool(chosen):
        raise ValueError('optimal cost does not match final serialization')
    return body, [metadata[row.id] for row in chosen]


def frozen(root):
    prior = root/FOLDER
    stored = json.loads(verified_bytes(prior/'B1/extracted.json',EXTRACTION_SHA))
    case = freeze_material(root)['B']
    raw = {'items':[[x['text'],x['sources'],x['importance']] for x in stored['items']],
           'omitted':stored['omitted']}
    facts, _ = parse(json.dumps(raw,ensure_ascii=False),case['pool'])
    if any(f.turn!=row['turn'] or f.sources!=tuple(row['sources'])
           for f,row in zip(facts,stored['items'],strict=True)):
        raise ValueError('saved fact provenance changed')
    previous = {name:json.loads(verified_bytes(prior/f'B1/{method}.json',sha))
                for name,(method,sha) in CONTROLS.items()}
    review = json.loads(verified_bytes(prior/'B1-semantic-review.json',REVIEW_SHA))
    for name,(method,_) in CONTROLS.items():
        body,selected=choose(facts,method)
        if saved(body,selected)!=previous[name]:
            raise ValueError(f'{name} does not match saved selection')
    return facts,case,previous,review


def saved(body, facts):
    return {'body':body,
            'facts':[{'text':f.text,'sources':list(f.sources),'importance':f.importance,'turn':f.turn}
                     for f in facts],
            'units':units(body),'sha256':digest(body)}


def quality(facts, results, rubric, review):
    indexes = {f:i for i,f in enumerate(facts,1)}
    rubric_by_id={row['id']:row for row in rubric}
    item_review = [row for row in review['items'] if 'stages' in row]
    scores = {name:{key:[0,0] for key in ('保持必須','状態更新')} for name in results}
    selected_indices = {name:{indexes[f] for f in chosen} for name,(_,chosen) in results.items()}
    baseline={name:method for name,(method,_) in CONTROLS.items()}
    details=[]
    for item in item_review:
        item_id,category=item['item'],item['category']
        spec=rubric_by_id[item_id]
        prior=item['stages']['extracted']
        witnesses=set(prior['reviewed_fact_indexes'])
        old_sources=set(spec['evidence_ids'])-set(spec['latest_evidence_ids'])
        grades={}
        for name,(_,chosen) in results.items():
            found=witnesses & selected_indices[name]
            score=prior['points'] if found else 0
            if name in baseline and score!=item['stages'][baseline[name]]['points']:
                raise ValueError('legacy item score changed')
            old=sorted(indexes[f] for f in chosen if set(f.sources)&old_sources)
            scores[name][category][0]+=score
            scores[name][category][1]+=1
            grades[name]={'points':score,'reviewed_fact_indexes':sorted(found),
                          'earlier_fact_indexes':old,'earlier_only':bool(old and not found)}
        details.append({'id':item_id,'category':category,'fixed_sources':spec['latest_evidence_ids'],
                        'methods':grades})
    critical={}
    for name,(_,chosen) in results.items():
        source_ids={i for f in chosen for i in f.sources}
        critical[name]={item:details|{'present':set(details['required'])<=source_ids}
                        for item,details in review['critical']['extracted'].items()}
    return {'scores':scores,'critical':critical,'items':details}


def measure(operation):
    expected=operation()
    seconds=[]
    for _ in range(7):
        start=perf_counter()
        actual=operation()
        seconds.append(perf_counter()-start)
        if actual!=expected:
            raise ValueError('nondeterministic replay')
    tracemalloc.start()
    try:
        measured=operation()
        _,peak=tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()
    if measured!=expected:
        raise ValueError('traced selection differs')
    return expected,{'seconds_median':median(seconds),'seconds_min':min(seconds),'seconds_max':max(seconds),
                     'python_allocation_peak_bytes':peak}


def run(root, out):
    out.mkdir()
    before=keep_intact(root,out)
    write_new(out/'integrity-before.json',before)
    try:
        facts,case,_,review=frozen(root)
        operations={name:lambda source,method=method:choose(source,method)
                    for name,(method,_) in CONTROLS.items()}
        operations['H1-K']=choose_knapsack
        results={}
        sizes={}
        allowed={r.id for r in case['pool']}
        for name,operation in operations.items():
            result,timing=measure(lambda:operation(facts))
            if operation(facts[::-1])!=result:
                raise ValueError('input order changed selection')
            body,chosen=result
            if any(not set(f.sources)<=allowed or f.turn>268 for f in chosen):
                raise ValueError('selection outside frozen sources')
            results[name]=result
            data=saved(body,chosen)
            write_new(out/f'{name}.json',data)
            sizes[name]={'units':data['units'],'bytes':len(body.encode()),'count':len(chosen),
                         'value':sum(f.importance for f in chosen),
                         'importance':dict(sorted(Counter(f.importance for f in chosen).items())),
                         'median_fact_text_bytes':median(len(f.text.encode()) for f in chosen),**timing}
        audit=quality(facts,results,case['rubric'],review)
        write_new(out/'results.json',{'given_facts':len(facts),'methods':sizes,**audit})
    finally:
        after=keep_intact(root,out)
        old_legacy=sum(not k.startswith('p3e-3b-hybrid-') and not k.startswith(FOLDER+'/') for k in after)
        write_new(out/'integrity-after.json',{'unchanged':after==before,'files':len(after),
                  'legacy_core_files':old_legacy,
                  'changed':sorted(k for k in after.keys()|before.keys() if after.get(k)!=before.get(k))})
        if before!=after:
            raise ValueError('protected research changed')


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('source',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    run(args.source,args.output)
