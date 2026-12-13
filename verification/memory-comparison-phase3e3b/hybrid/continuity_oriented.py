"""Read-only comparison of archived cohorts and the E11-A research branch."""
import argparse
import json
from pathlib import Path
from time import perf_counter

from continuous import (LONG, SHORT, CYCLE, Memory, apply, category_points, experience, job,
                        load_state, materials, quality, remember, score, snapshot, turnover)
from hybrid import compact, digest, freeze, rating_wire, ratings, select, units
from astra_direct import write_new
from continuous_run import read, state_file
from fact_confirmation import finish

ARCHIVE = 'p3e-3b-hybrid-continuous-01'
CALLS, TOKEN_STOP, SECONDS = 24, 480000, 14400
POLICY = {
    'quality_reference': {'保持必須':.90,'状態更新':.85},
    'semantic_stop': [
        'Explicit unsupported event that changes an obligation or consequential action',
        'A cancelled, fulfilled or unconfirmed act explicitly restated as a current contrary status',
        'Wrong actor or recipient explicitly assigned a consequential obligation, hand-off or cancellation',
    ],
    'observation_only': ['omission', 'historical old evidence without a current-state assertion'],
    'time_seconds':SECONDS,'max_calls':CALLS,'observed_token_stop':TOKEN_STOP,
    'timeout_seconds':500,'after_call_reserve_seconds':90,
}


def can_send(calls, tokens, age):
    return calls<CALLS and tokens<TOKEN_STOP and age+590<SECONDS


def access(state):
    return {x.id for x in state.long},{x.id for x in state.short}


def accept(state, kept, *, major=False):
    if major:
        raise ValueError('semantic stop')
    pending=job(state)
    if pending is None or any(x.turn>pending.turns[-1] for x in pending.pool):
        raise ValueError('no valid natural scope')
    if len({x.id for x in pending.pool})!=len(pending.pool):
        raise ValueError('duplicate source pool')
    after=apply(state,pending,kept,LONG)
    if (snapshot(after)['short_units']>SHORT//2
            or after.frontier!=pending.turns[-1] or after.revision!=state.revision+1
            or after.short!=state.short[len(pending.turns):]):
        raise ValueError('invalid state transition')
    load_state(snapshot(after))
    return after,pending


def checkpoint(rows,state):
    def view(turns,as_of):
        audited=score(rows,turns,as_of)
        return {'points':category_points(audited),'items':audited}
    have={row.turn for row in state.long}
    return {'long':view(have,state.frontier),'combined':view(have|{r.turn for r in state.short},state.turn)}


def validated_event(archive, wire_template, state, method, name, rows, forgotten):
    start=perf_counter()
    pending=job(state)
    saved=archive/f'{state.turn:03}'
    wire=rating_wire(wire_template,pending.pool)
    if read(saved/'before.json')!=snapshot(state) or read(saved/'wire.json')!=wire:
        raise ValueError('archived input or state mismatch')
    known={row.id for row in pending.pool}
    if forgotten & known:
        raise ValueError('forgotten source returned')
    scores=None
    execution=None
    if method=='H1':
        response=read(saved/'response.json')
        intent=read(saved/'intent.json')
        if (response['body_status']!='accepted' or response['model']!=wire['model']
                or response['completion']['finish']!='stop' or intent['sha256']!=digest(compact(wire))):
            raise ValueError('archived response does not match wire')
        scores=ratings(response['body'],pending.pool)
        if scores!=read(saved/'ratings.json'):
            raise ValueError('archived importance mismatch')
        execution={'usage':response['usage'],'seconds':response['seconds']}
    chosen=select(pending.pool,method,scores,budget=LONG)
    wall=perf_counter()-start
    after,pending=accept(state,chosen)
    before_saved=read(saved/'event.json')
    if read(saved/'proposed.json')!=snapshot(after):
        raise ValueError('archived candidate differs from reconstructed selection')
    review=quality(name,rows,after,pending)
    if read(saved/'score.json')!=json.loads(compact(review)):
        raise ValueError('archived score differs')
    generation=turnover(pending,after.long,scores)
    if json.loads(compact(generation))!=before_saved['turnover']:
        raise ValueError('archived turnover differs')
    forgotten.update(known-access(after)[0])
    critical={'notice','chairs','revised_reading','reading_fulfilled'} if name=='reading' else {'E14','E18','E22'}
    return after,{
        'turn':state.turn, 'range':pending.turns, 'reference_gate':review['gate'],
        'wire_sha':digest(compact(wire)), 'system_sha':digest(wire['input'][0]['content']),
        'candidate_sha':digest(snapshot(after)['body']),
        'short_before':snapshot(state)['short_units'],'short_after':snapshot(after)['short_units'],
        'long_before':snapshot(state)['long_units'],'long_after':snapshot(after)['long_units'],
        'archive_processing_seconds':before_saved['processing_seconds'],
        'validation_processing_seconds':wall,
        'historic_execution':execution,'turnover':generation,
        'critical':{r['id']:r['grade'] for r in review['long'] if r['id'] in critical and r['grade'] is not None},
        'review':review,'cumulative_dropped_ids':sorted(forgotten),
        'historical_anchors_to_review':[r for r in review['combined']
                         if r['category']=='状態更新' and r['grade']==.5],
    }


def replay_saved(source, output, series, method):
    episodes,rows=materials(source,series)
    key=f'{series}-H1' if method=='H1' else f'offline-{series}-{method}'
    archive=source/ARCHIVE/key
    original=read(archive/'summary.json')
    candidate_wire=freeze(source)[0]['P3']
    output.mkdir()
    state=Memory()
    forgotten=set()
    events=[]
    start=perf_counter()
    for index,text in enumerate(episodes,1):
        state=remember(state,text)
        if job(state):
            if index not in CYCLE[series][1]:
                raise ValueError('unexpected new job; no saved material')
            state,event=validated_event(archive,candidate_wire,state,method,series,rows,forgotten)
            events.append(event)
            write_new(output/f'{index:03}-event.json',event)
    if [x['turn'] for x in events]!=list(CYCLE[series][1]):
        raise ValueError('missing or different natural triggers')
    if original['status']=='completed' and snapshot(state)!=read(archive/'state.json'):
        raise ValueError('historical final state differs')
    state_file(output/'state.json',state)
    result={'series':series,'method':method,'end':snapshot(state),'calls':0,
            'verified_archive_calls':original['calls'],'archive_status':original['status'],
            'turns':len(episodes),'committed':state.revision,'archive_seconds':original['elapsed_seconds'],
            'elapsed_seconds':perf_counter()-start,'scores':checkpoint(rows,state),'events':events}
    write_new(output/'result.json',result)
    return state


def branch_374(source, output):
    episodes,rows=materials(source,'pressure')
    archive=source/ARCHIVE/'pressure-H1'
    output.mkdir()
    old=load_state(read(archive/'state.json'))
    if (old.turn,old.frontier,old.revision,snapshot(old)['long_units'],snapshot(old)['short_units'])!=(374,167,2,3980,8027):
        raise ValueError('expected historical stopped state missing')
    if old.short!=tuple(experience(i,episodes[i-1]) for i in range(168,375)):
        raise ValueError('original short material changed')
    if read(archive/'summary.json')['status']!='quality_gate':
        raise ValueError('historical stop reason changed')
    # Original 165/265 rounds are kept only as an audit ledger; no old raw
    # copies or accounting rows are added to the new active memory.
    forgotten={f'E{i:03}' for i in range(1,old.frontier+1)}-access(old)[0]
    state,event=validated_event(archive,freeze(source)[0]['P3'],old,'H1','pressure',rows,forgotten)
    if event['reference_gate'] or snapshot(state)['long_units']!=3993 or state.frontier!=268:
        raise ValueError('wrong 374 branch candidate')
    write_new(output/'374-event.json',event)
    state_file(output/'374-only.json',state)
    for index in range(375,387):
        state=remember(state,episodes[index-1])
        if job(state):
            raise ValueError('continued encounters need a new generation')
    state_file(output/'386-only.json',state)
    write_new(output/'scores-386.json',checkpoint(rows,state))
    return state


def run(source, output):
    if not (output/'integrity-before.json').is_file():
        raise ValueError('original evidence snapshot missing')
    off=output/'offline'
    off.mkdir()
    write_new(off/'policy.json', POLICY | {'planned_generation':0,'estimated_new_jobs':0})
    fork=branch_374(source,output/'E11-A')
    for series in CYCLE:
        for method in ('B1','B4','H1'):
            state=replay_saved(source,output/f'{series}-{method}',series,method)
            if (series,method)==('pressure','H1') and state!=fork:
                raise ValueError('fork and independently replayed E11 states differ')


if __name__=='__main__':
    cli=argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('mode',choices=('offline','finish'))
    args=cli.parse_args()
    (run if args.mode=='offline' else finish)(args.source,args.output)
