"""Single independently approved E10-B slot; authorization gates are local evidence only."""
import argparse
from collections import Counter
from dataclasses import asdict, replace
from datetime import datetime, timezone
from pathlib import Path
from time import monotonic

from fact_extraction import PROMPT, arrange, choose, freeze_material, h1_analysis, parse
from hybrid import compact, digest, render, units
from astra_direct import write_new
from continuous_run import Observer, keep_intact, read
from run import TIMEOUT, stamp

MAX_CALLS, MAX_SECONDS, TOKEN_STOP = 6, 7200, 132000
ORDER = ('B1','A1','B2','A2','B3','A3')


def allowed(slot, results, root):
    released = ORDER[:ORDER.index(slot)]
    if set(results)!=set(released):
        raise ValueError('slot sequence mismatch')
    # Stage advances only after all preceding independent, fixed slots passed.
    for old in released:
        path = root/old
        review = read(path/'gate.json')
        result = results[old]
        rule = {'A':(38,37),'B':(38,40)}[old[0]]
        accuracy = review['retention']/rule[0]>=.9 and review['updates']/rule[1]>=.85
        if (result['status']!='completed' or review['candidate_sha']!=result['candidate_sha']
                or not accuracy or not review['critical_all_correct'] or review['major_error_count']!=0):
            raise ValueError('previous slot quality gate did not pass')


def offline(source, out):
    out.mkdir()
    cases = freeze_material(source)
    write_new(out/'h1-analysis.json',h1_analysis(source,cases['B']))
    for key,case in cases.items():
        save_material(out,key,case)


def save_material(out,key,case):
    payload = case['wire']
    rubric = case['rubric']
    write_new(out/f'{key}-wire.json',payload)
    write_new(out/f'{key}-rubric.json',rubric)
    body=render(case['pool'])
    write_new(out/f'{key}-material.json', {'sources':len(case['pool']),'source_units':units(body),
        'source_sha':digest(body),'wire_sha':digest(compact(payload)),'system_sha':digest(payload['input'][0]['content']),
        'input_utf8_bytes':sum(len(part['content'].encode()) for part in payload['input']),
        'rubric_sha':digest(compact(rubric)), 'denominators':dict(Counter(r['category'] for r in rubric))})


def run(source, output, slot):
    start = monotonic()
    case = freeze_material(source)[slot[0]]
    frozen = read(output/'offline'/f'{slot[0]}-material.json')
    if (digest(compact(case['wire']))!=frozen['wire_sha']
            or digest(compact(case['rubric']))!=frozen['rubric_sha']):
        raise ValueError('preregistration mismatch')
    path = output/slot
    history = {prior:read(output/prior/'summary.json') for prior in ORDER if (output/prior).exists()}
    allowed(slot,history,output)
    confirmed, cumulative = len(history), sum(x['tokens'] for x in history.values())
    origin = history[ORDER[0]]['origin'] if history else stamp()
    age = (datetime.now(timezone.utc)-datetime.fromisoformat(origin)).total_seconds()
    if confirmed>=MAX_CALLS or cumulative>=TOKEN_STOP or age+TIMEOUT+90>=MAX_SECONDS:
        raise ValueError('experiment limit')
    path.mkdir()
    prior = keep_intact(source,path)
    write_new(path/'integrity-before.json',prior)
    observer = Observer(source,path)
    observer.origin=origin
    observer.count=confirmed
    observer.total=cumulative
    for old in history:
        info = read(output/old/'response.json')
        observer.known[old]=info['completion']
    status = 'not completed'
    candidate_sha = None
    try:
        age = (datetime.now(timezone.utc)-datetime.fromisoformat(origin)).total_seconds()
        if age+TIMEOUT+90>=MAX_SECONDS:
            raise ValueError('experiment time limit')
        write_new(path/'wire.json',case['wire'])
        raw = observer.evaluate(int(slot[1]),path,case['wire'])
        facts, omitted = parse(raw,case['pool'])
        write_new(path/'extracted.json',{'items':[asdict(f) for f in facts],'omitted':omitted})
        rows, ids = arrange(facts)
        stats = {'count':len(facts),'distinct':len(rows),'exact_text_count':len({f.text for f in facts}),
                 'all_units':units(render(rows)),'selected':{}}
        for method in ('H1','H-recent','H-size'):
            body, selected = choose(facts,method)
            if not body:
                raise ValueError('empty selected memory')
            write_new(path/f'{method}.json',{'body':body,'facts':[asdict(f) for f in selected],
                                             'units':units(body),'sha256':digest(body)})
            stats['selected'][method] = {'count':len(selected),'units':units(body)}
            if method=='H1':
                candidate_sha=digest(body)
        cite = {source for fact in facts for source in fact.sources}
        stats['source_evidence_only'] = [{'id':row['id'],'category':row['category'],
            'candidate_cites':sorted(cite & set(row['latest_evidence_ids']))} for row in case['rubric']]
        write_new(path/'metrics.json',stats)
        status = 'completed'
    except Exception as error:
        status = f'{type(error).__name__}: {str(error)[:180]}'
        raise
    finally:
        after = keep_intact(source,path)
        write_new(path/'integrity-after.json',{'unchanged':after==prior,'files':len(after),
                    'changed':sorted(k for k in after.keys()|prior.keys() if after.get(k)!=prior.get(k))})
        write_new(path/'summary.json',{'status':status if after==prior else 'integrity mismatch',
                    'slot':slot,'origin':origin,'candidate_sha':candidate_sha,'calls':observer.count-confirmed,
                    'tokens':observer.total-cumulative,'seconds':monotonic()-start})
        if after!=prior:
            raise ValueError('protected research changed')


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('source',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('stage',choices=('offline',)+ORDER)
    args=parser.parse_args()
    if args.stage=='offline':
        offline(args.source,args.output/'offline')
    else:
        run(args.source,args.output,args.stage)
