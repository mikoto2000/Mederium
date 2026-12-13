"""Archived, hand-annotated diagnostic. This program does not send requests."""
import json
from collections import Counter
from dataclasses import asdict
from pathlib import Path
from statistics import median
import sys
from time import perf_counter

from fact_extraction import Fact, choose
from fact_relation_diagnostic import choose_related
from hybrid import compact, digest, units
from astra_direct import write_new

# Fixed explicit source spans, expressed as old/new indexes in the archived
# fact arrays. Only judge same-event, same-attribute prior and latest evidence.
# Standalone states explicitly describe a change inside one fact, or in A1's
# E191 explicitly resolve an earlier delivery without disjoint candidate evidence.
CASES = {
 'B': {
    'path':'p3e-3b-fact-confirmation-01/B1','record':'extracted.json',
    'wire':'p3e-3b-fact-confirmation-01/B1/wire.json',
    'edges':[(1,3),(7,9),(14,16),(20,22),(26,28),(32,34),(39,41),(45,47),(52,54),
             (54,55),(53,55),(65,67),(71,73),(79,84),(87,88),(95,97),(102,104),
             (109,111),(116,118),(123,125)],
    'single':[2,8,15,17,21,27,33,40,46,60,61,66,72,80,86,96,103,110,117,124],
 },
 'old-A': {
    'path':'p3e-3b-fact-source-accounting-01','record':'diagnosis.json',
    'wire':'p3e-3b-fact-confirmation-01/A1/wire.json',
    'edges':[(14,15),(20,23),(21,22),(22,24),(27,94),(53,56),(54,55),(61,64),(62,63),
             (74,77),(75,76),(83,86),(84,85),(40,41),(91,103),(107,108),(119,121),
             (133,135),(145,147),(154,156),(167,169)],
    'single':[10,16,28,33,43,48,51,69,92,106,120,134,146,155,168],
 },
 'B2-A': {
    'path':'p3e-3b-fact-b2-confirmation-01/A1','record':'extracted.json',
    'wire':'p3e-3b-fact-b2-confirmation-01/A1/wire.json',
    'edges':[(12,13),(18,21),(19,20),(20,22),(51,54),(52,53),(59,62),(60,61),
             (72,75),(73,74),(80,83),(81,82),(38,39),(89,90),(103,104),(113,115),
             (121,123),(128,130),(135,137),(142,144)],
    'single':[8,14,26,31,41,46,49,67,91,102,107,114,122,129,136,143],
 },
}
CRITICAL = (('E215','E217'),('E230','E232'),('E245','E247'))
CANDIDATE_SHA = {
    'B': '99d4027c208bfe290d002c571bd453d6470c36c53e66beaf13cf2688469504b0',
    'old-A': 'c68de8784d7cf21bead6b807568c8bad02d980dcd3701043eb96aa1fe8d08d12',
    'B2-A': '3c9dfeb8dbc2351700fe0218489c602848757eb5186a49b740c961ea462f3081',
}


def read(path):
    return json.loads(path.read_bytes())


def evidence(review, case):
    if case == 'B2-A':
        return {key:(review['scored_items'][key]['category'], choices)
                for key,choices in review['items'].items()}
    weights={}
    for row in (review['items'] if case=='B' else review['rubric']):
        if not row.get('stages'):
            continue
        options=[]
        for grade in row['stages'].values():
            points = grade['points'] if case=='B' else grade['score']
            indexes = grade['reviewed_fact_indexes'] if case=='B' else grade['witnesses']
            if points and indexes:
                if case=='B':
                    # The original B review scored presence of any verified witness.
                    options.extend((points,[i]) for i in indexes)
                else:
                    options.append((points,indexes))
        weights[row.get('id',row.get('item'))]=(row['category'],options)
    return weights


def assess(weights, facts, chosen):
    selected=set(chosen)
    kept={i for i,fact in enumerate(facts,1) if fact in selected}
    points=Counter()
    items={}
    for key,(category, alternatives) in weights.items():
        grade, witnesses=max(((v,ids) for v,ids in alternatives if set(ids)<=kept),default=(0,[]))
        points[category]+=grade
        items[key]={'category':category,'points':grade,'witnesses':witnesses}
    cites={source for fact in chosen for source in fact.sources}
    return {'points':dict(points),'items':items,'selected_indexes':sorted(kept),
            'critical':[set(pair)<=cites for pair in CRITICAL]}


def run(root, out, label, config):
    base=root/config['path']
    directory=out/label
    directory.mkdir()
    record=read(base/config['record'])
    raw=record.get('facts',record.get('items'))
    if digest(compact(raw)) != CANDIDATE_SHA[label]:
        raise ValueError('archived candidate array changed')
    facts=tuple(Fact(x['text'],tuple(x['sources']),x['importance'],x['turn']) for x in raw)
    wire=read(root/config['wire'])
    universe={row['id'] for row in json.loads(wire['input'][1]['content'])}
    assert all(fact.sources and set(fact.sources)<=universe for fact in facts)
    legacy=read(base/'semantic-review.json')
    weights=evidence(legacy,label)
    results={'extracted':assess(weights,facts,facts)}
    methods={'H1': lambda: choose(facts,'H1'), 'H1-D': lambda: choose(facts,'H-size'),
             'H1-C': lambda: choose_related(facts,config['edges']),
             'H1-C+single': lambda: choose_related(facts,config['edges'],standalone=config['single'])}
    for method, select_method in methods.items():
        timings=[]
        for i in range(5):
            start=perf_counter()
            body, chosen=select_method()
            timings.append(perf_counter()-start)
        if method in ('H1','H1-D'):
            prior=read(base/f'{method}.json')
            assert prior['body']==body and compact(prior['facts'])==compact([asdict(x) for x in chosen])
        result=assess(weights,facts,chosen)
        result |= {'units':units(body),'count':len(chosen),'median_ms':median(timings)*1000,'body_sha':digest(body)}
        results[method]=result
    for phase in ('extracted','H1','H1-D'):
        assert results[phase]['points']=={key: value[0] if isinstance(value,list) else value
                                          for key,value in legacy['points'][phase].items()}, (label,phase)
    referenced=lambda i: {'index':i,'sources':facts[i-1].sources}
    write_new(directory/'annotations.json',{
        'candidate_sha':digest(compact(raw)), 'wire_sha':digest(compact(wire)),
        'system_sha':digest(wire['input'][0]['content']),
        'updates':[[referenced(old),referenced(new)] for old,new in config['edges']],
        'standalone': [referenced(i) for i in config['single']]})
    write_new(directory/'comparison.json',results)
    print(label)
    for name, data in results.items():
        print(name,data.get('units'),data['points'],data['critical'])
    for name in ('H1-C','H1-C+single'):
        print(name,'vs H1-D',[(k,row['points'],results[name]['items'][k]['points'])
                              for k,row in results['H1-D']['items'].items()
                              if row['points'] != results[name]['items'][k]['points']])


if __name__ == '__main__':
    root,out=(Path(arg) for arg in sys.argv[1:])
    for label, config in CASES.items():
        run(root,out,label,config)
