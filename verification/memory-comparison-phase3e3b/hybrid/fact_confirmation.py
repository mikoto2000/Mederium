"""Independently issued fixed-input E10-B confirmations with paired H1/H1-D selection."""
import argparse
from collections import Counter
from dataclasses import asdict
from datetime import datetime, timezone
from pathlib import Path
import json
from statistics import median
from time import monotonic, perf_counter
import tracemalloc

from fact_extraction import PROMPT, arrange, choose, fact_wire, freeze_material, parse
from fact_run import save_material
from hybrid import Candidate, compact, digest, make_blocks, render, units, verified_bytes
from astra_direct import write_new
from continuous_run import Observer, keep_intact, read
from run import TIMEOUT, stamp

ORDER = ('B1','B2','B3','A1','A2','A3','S61')
MAX_CALLS, MAX_SECONDS, TOKEN_STOP = 7, 7200, 154000
S6 = 'p3e-3b-related-embedding-01/inputs'
CODE = ('hybrid.py','fact_extraction.py','fact_review_b1.py','fact_confirmation.py')
FROZEN = {'A':'76c8bfa0d2906dd7f3eb7a87efd623a00690e883f8debf340397f835c832101b',
          'B':'cfadd96a17d872b275a8f9b98c35cae27cbc5852aa88a44fcaf66957f51bda07'}
RUBRIC = {'A':'2d4d95533ebabf86737899ecf65c71ecd0d63176f43c528e397475a7510118eb',
          'B':'edae1e37d16081dba982be345fe3f09dee6a01ec389da09eda080ccc340b5612'}
SYSTEM = 'a1fec696dca9fba05e26eb145d7916ab664bf1d59bdf594ed6bc1109e218ee7d'


def freeze_confirmation(root):
    cases = freeze_material(root)
    for name,case in cases.items():
        if digest(compact(case['wire']))!=FROZEN[name] or digest(compact(case['rubric']))!=RUBRIC[name]:
            raise ValueError('original A or B conditions changed')
    if digest(PROMPT)!=SYSTEM:
        raise ValueError('original SYSTEM changed')
    rows = [json.loads(line) for line in verified_bytes(root/S6/'S6.jsonl',
            'b2ef57435f812ab561456f989379155a87a9d09fdfdeae643ad230a247b0ea42').splitlines()]
    if [x['turn'] for x in rows]!=list(range(1,97)):
        raise ValueError('S6 source range')
    pool=[Candidate(f'E{x.turn:03}',x.turn,0,x.text,False) for x in make_blocks(rows)]
    fixed=json.loads(verified_bytes(root/S6/'holdout-labels.json',
                'd91c979a1ed17b9427389876b0ac79d8891e0e88f8fef35eef9a2ea8e8ff07db'))['S6']
    if len(fixed['pairs'])!=9 or len(fixed['negative'])!=6 or units(render(pool))<=4000:
        raise ValueError('S6 rubric or pressure changed')
    rubric=[row | {'id':f'S6-{idx:02}','category':'状態更新',
                  'evidence_ids':[f"E{row['old']:03}",f"E{row['new']:03}"],
                  'latest_evidence_ids':[f"E{row['new']:03}"]}
            for idx,row in enumerate(fixed['pairs'],1)]
    cases['S6']={'pool':pool,'rubric':rubric,'wire':fact_wire(cases['B']['wire'],pool),
                 'negative':fixed['negative']}
    return cases


def budgets(count, tokens, age):
    return count<MAX_CALLS and tokens<TOKEN_STOP and age+TIMEOUT+90<MAX_SECONDS


def possible(next_slot, previous):
    for group in ('B','A'):
        if next_slot[0]!=group and not any(key.startswith(group) for key in previous):
            continue
        passed = sum(p for slot,p in previous.items() if slot.startswith(group))
        attempted = sum(slot.startswith(group) for slot in previous)
        if passed + 3-attempted < 2:
            return False
    return True


def code_shas():
    from hashlib import sha256
    return {name:sha256(Path(__file__).with_name(name).read_bytes()).hexdigest() for name in CODE}


def prepare(source, output):
    directory=output/'offline'
    directory.mkdir()
    cases=freeze_confirmation(source)
    for key,case in cases.items():
        save_material(directory,key,case)
    write_new(directory/'S6-negative.json',cases['S6']['negative'])
    write_new(directory/'contract.json',{'code':code_shas(),'slots':ORDER,'max_requests':MAX_CALLS,
              'max_seconds':MAX_SECONDS,'observed_stop_tokens':TOKEN_STOP,
              'selectors':['H1','H-size']})
    write_new(output/'integrity-before.json',keep_intact(source,directory))


def paired(facts, pool):
    rows,_=arrange(facts)
    used={i for f in facts for i in f.sources}
    stats={'facts':len(facts),'all_units':units(render(rows)),
           'cited_source_count':len(used),'cited_source_units':units(render([r for r in pool if r.id in used])),
           'methods':{}}
    selections={}
    for name,method in (('H1','H1'),('H1-D','H-size')):
        times=[]
        for _ in range(5):
            start=perf_counter()
            body,chosen=choose(facts,method)
            times.append(perf_counter()-start)
        tracemalloc.start()
        try:
            measured=choose(facts,method)
            _,peak=tracemalloc.get_traced_memory()
        finally:
            tracemalloc.stop()
        if measured!=(body,chosen) or not body:
            raise ValueError('invalid or nondeterministic final selection')
        stats['methods'][name]={'units':units(body),'count':len(chosen),
            'importance':dict(sorted(Counter(f.importance for f in chosen).items())),
            'selection_median_seconds':median(times),'python_peak_bytes':peak}
        selections[name]={'body':body,'facts':[asdict(f) for f in chosen],
                          'units':units(body),'sha256':digest(body)}
    return stats,selections


def issue(source, output, slot):
    expected=ORDER[:ORDER.index(slot)]
    if {x for x in ORDER if (output/x).exists()}!=set(expected):
        raise ValueError('slot order or attempt already exists')
    history={previous:read(output/previous/'summary.json') for previous in expected}
    reviews={previous:read(output/previous/'review-gate.json') for previous in expected}
    if any(x['status']!='completed' for x in history.values()):
        raise ValueError('previous trial stopped technically')
    if any(gate['material_sha']!=history[key]['extracted_sha'] or gate['major']
           for key,gate in reviews.items()):
        raise ValueError('unreviewed response or previous safety violation')
    if not possible(slot,{key:gate['passed'] for key,gate in reviews.items()}):
        raise ValueError('quality gate no longer attainable')
    contract=read(output/'offline/contract.json')
    if code_shas()!=contract['code']:
        raise ValueError('fixed implementation changed')
    name='S6' if slot=='S61' else slot[0]
    case=freeze_confirmation(source)[name]
    frozen=read(output/'offline'/f'{name}-material.json')
    if (digest(compact(case['wire']))!=frozen['wire_sha']
            or digest(compact(case['rubric']))!=frozen['rubric_sha']):
        raise ValueError('fixed input or rubric changed')
    origin=history['B1']['origin'] if history else stamp()
    cumulative=sum(r['tokens'] for r in history.values())
    if not budgets(len(history),cumulative,
                   (datetime.now(timezone.utc)-datetime.fromisoformat(origin)).total_seconds()):
        raise ValueError('experiment limit')
    path=output/slot
    path.mkdir()
    observer=Observer(source,path)
    observer.origin=origin
    observer.count=len(history)
    observer.total=cumulative
    known_responses=set()
    for key in history:
        response=read(output/key/'response.json')
        known_responses.add(response['response_id'])
        observer.known[key]=response['completion']
    status='not completed'
    extracted_sha=None
    start=monotonic()
    try:
        write_new(path/'wire.json',case['wire'])
        raw=observer.evaluate(int(slot[-1]),path,case['wire'])
        response=read(path/'response.json')
        if not response['response_id'] or response['response_id'] in known_responses:
            raise ValueError('response ID missing or reused')
        facts,omitted=parse(raw,case['pool'])
        record={'items':[asdict(f) for f in facts],'omitted':omitted}
        extracted_sha=digest(compact(record))
        write_new(path/'extracted.json',record)
        stats,selections=paired(facts,case['pool'])
        for key,selection in selections.items():
            write_new(path/f'{key}.json',selection)
        write_new(path/'metrics.json',stats)
        status='completed'
    except Exception as failure:
        status=f'{type(failure).__name__}: {str(failure)[:200]}'
        raise
    finally:
        write_new(path/'summary.json',{'slot':slot,'origin':origin,'status':status,
                       'calls':observer.count-len(history),'tokens':observer.total-cumulative,
                       'seconds':monotonic()-start,'extracted_sha':extracted_sha})


def finish(source, output):
    prior=read(output/'integrity-before.json')
    after=keep_intact(source,output/'offline')
    write_new(output/'integrity-after.json',{'unchanged':prior==after,'files':len(after),
              'changed':sorted(k for k in prior.keys()|after.keys() if prior.get(k)!=after.get(k))})
    if prior!=after:
        raise ValueError('protected evidence changed')


if __name__=='__main__':
    cli=argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('slot',choices=('offline',)+ORDER+('finish',))
    args=cli.parse_args()
    if args.slot=='offline':
        prepare(args.source,args.output)
    elif args.slot=='finish':
        finish(args.source,args.output)
    else:
        issue(args.source,args.output,args.slot)
