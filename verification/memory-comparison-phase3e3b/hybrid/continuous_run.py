"""Read-only 707e observation and bounded isolated continuous H1 replay."""
import argparse
from datetime import datetime, timezone
from hashlib import file_digest
import json
import os
from pathlib import Path
import sys
from time import monotonic, perf_counter

from continuous import CYCLE, LONG, SHORT, Memory, apply, category_points, commit, job, load_state, materials, quality, remember, score, snapshot, turnover
from hybrid import compact, digest, freeze, rating_wire, ratings, render, select, units, usage
from astra_direct import candidate, write_new
from run import DEPLOYMENT_KEYS, TIMEOUT, completion, idle_window, send, stable_counter, stamp

MAX_CALLS, MAX_SECONDS, TOKEN_STOP = 24, 14400, 168000
ROOT_OLD = 'p3e-3b-e3b-direct-astra-01/deepseek-run'
CHECKPOINTS = {'reading':{180,200,220,240,260,280,300},'pressure':{165,265,372,374,386}}


def read(path):
    return json.loads(path.read_bytes())


def keep_intact(source, output):
    result = {}
    for directory in sorted(source.glob('p3e-3b-*')):
        if directory.resolve() == output.parent.resolve():
            continue
        for path in sorted(directory.rglob('*')):
            if path.is_file() and path.suffix!='.pyc' and '__pycache__' not in path.parts:
                with path.open('rb') as fd:
                    result[path.relative_to(source).as_posix()] = file_digest(fd,'sha256').hexdigest()
    return result


def state_file(destination, memory):
    temp = destination.with_suffix('.next')
    write_new(temp,snapshot(memory))
    if load_state(read(temp)) != memory:
        raise ValueError('persisted state changed')
    os.replace(temp,destination)


class Observer:
    def __init__(self, source, out, previous=None):
        sys.path.insert(0,str(source/ROOT_OLD))
        import guard
        self.guard = guard
        self.out = out
        self.prior = json.loads((source/'p3e-3a/pilot-707e-readiness-02/runtime-readonly.json').read_text(encoding='utf-8-sig'))
        self.known = {}
        self.count = self.total = 0
        self.origin = stamp()
        if previous is not None:
            summary = read(previous/'summary.json')
            integrity = read(previous/'integrity-after.json')
            if (summary['status']!='completed' or summary['reached']!=300 or not integrity['unchanged']
                    or summary['method']!='H1' or summary['series']!='reading'):
                raise ValueError('reading gate not passed')
            intents = sorted(previous.glob('*/intent.json'))
            for path in intents:
                evidence = read(path.parent/'response.json')
                self.known[f'reading-{path.parent.name}'] = evidence['completion']
                self.total += evidence['usage']['total']
            if len(intents)!=summary['calls'] or self.total!=summary['tokens']:
                raise ValueError('prior cohort accounting differs')
            self.count = len(intents)
            self.origin = summary['origin']

    def evaluate(self, turn, path, wire):
        used = (datetime.now(timezone.utc)-datetime.fromisoformat(self.origin)).total_seconds()
        if self.count>=MAX_CALLS or self.total>=TOKEN_STOP or used+TIMEOUT+80>=MAX_SECONDS:
            raise ValueError('experiment limit')
        deployment = self.guard.server.deployment()
        if not deployment['running'] or any(deployment[k]!=self.prior[k] for k in DEPLOYMENT_KEYS):
            raise ValueError('deployment mismatch')
        before = self.guard.observe('90s')
        write_new(path/'preflight.json',{'traffic':before,'deployment':deployment})
        if not idle_window(before,self.known) or stable_counter(before['completed']) is None:
            raise ValueError('707e occupied or unmatched')
        start = stamp()
        write_new(path/'intent.json',{'sha256':digest(compact(wire)),'started':start})
        if read(path/'wire.json')!=wire:
            raise ValueError('approved body changed')
        self.count += 1
        timer = monotonic()
        try:
            reply = send(wire)
        except Exception:
            after = self.guard.observe(start)
            write_new(path/'postflight.json',after)
            raise
        duration = monotonic()-timer
        body_status, body = candidate(reply)
        after = self.guard.observe(start)
        write_new(path/'postflight.json',after)
        measured = usage(reply)
        self.total += measured[2]
        key = self.out.name+f'-{turn}'
        status = 'length' if body_status=='truncated' else 'stop'
        self.known[key] = completion(after,self.known,before,start,measured,status)
        info = {'body_status':body_status,'response_id':reply.get('id'),'model':reply.get('model'),
                'seconds':duration,'completion':self.known[key],
                'usage':dict(zip(('input','output','total','reasoning'),measured)),'body':body}
        write_new(path/'response.json',info)
        if body_status!='accepted' or reply.get('model')!=wire['model'] or measured[-1] not in (0,None):
            raise ValueError('response contract mismatch')
        return body


def replay(source, out, name, method, previously=None):
    original, rows = materials(source,name)
    wires, _, _ = freeze(source)
    out.mkdir()
    observer = Observer(source,out,previously) if method=='H1' else None
    calls = observer.count if observer else 0
    tokens = observer.total if observer else 0
    prior = keep_intact(source,out) if observer else None
    if observer:
        write_new(out/'integrity-before.json',prior)
    state = Memory()
    state_file(out/'state.json',state)
    events = []
    result = 'running'
    timer = monotonic()
    try:
        for text in original:
            state = remember(state,text)
            turn = state.turn
            state_file(out/'state.json',state)
            pending = job(state)
            if (pending is not None)!=(turn in CYCLE[name][1]):
                raise ValueError('natural trigger mismatch')
            if pending:
                event = step(out,name,method,observer,wires['P3'],rows,state,pending)
                events.append(event)
                if method=='H1' and not event['gate']:
                    result = 'quality_gate'
                    break
                state = load_state(read(out/f'{turn:03}'/'proposed.json'))
                state_file(out/'state.json',state)
            if turn in CHECKPOINTS[name]:
                long = score(rows,{row.turn for row in state.long},state.frontier)
                combined = score(rows,{row.turn for row in state.long+state.short},turn)
                write_new(out/f'checkpoint-{turn:03}.json',
                          {'state':snapshot(state),'long':long,'combined':combined,
                           'long_points':category_points(long),'combined_points':category_points(combined)})
        if result=='running':
            result = 'completed'
    except Exception as failure:
        result = f'{type(failure).__name__}: {str(failure)[:240]}'
        raise
    finally:
        if observer:
            after = keep_intact(source,out)
            write_new(out/'integrity-after.json',{'unchanged':prior==after,'files':len(after),
                      'changed':sorted(k for k in prior.keys()|after.keys() if prior.get(k)!=after.get(k)),
                      'legacy_files':sum(not k.startswith('p3e-3b-hybrid-') for k in after)})
            if prior!=after:
                result = 'artifact_integrity'
        write_new(out/'summary.json',{'series':name,'method':method,'status':result,
                  'reached':state.turn,'confirmed':state.revision,'frontier':state.frontier,'events':events,
                  'calls':observer.count-calls if observer else 0,'tokens':observer.total-tokens if observer else 0,
                  'origin':observer.origin if observer else None,'elapsed_seconds':monotonic()-timer})
        if result=='artifact_integrity':
            raise ValueError(result)


def step(out,name,method,observer,wire_template,rows,state,pending):
    path = out/f'{state.turn:03}'
    path.mkdir()
    started = perf_counter()
    write_new(path/'before.json',snapshot(state))
    turns = {row.turn for row in pending.pool}
    if len(turns)!=len(pending.pool) or any(row.turn>pending.turns[-1] for row in pending.pool):
        raise ValueError('future or duplicated source')
    write_new(path/'reachability.json',score(rows,turns,pending.turns[-1]))
    wire = rating_wire(wire_template,pending.pool)
    write_new(path/'wire.json',wire)
    scores = None
    if method=='H1':
        body = observer.evaluate(state.turn,path,wire)
        scores = ratings(body,pending.pool)
        after = commit(state,pending,body)
    else:
        chosen = select(pending.pool,method,budget=LONG)
        after = apply(state,pending,chosen,LONG)
    review = quality(name,rows,after,pending)
    write_new(path/'proposed.json',snapshot(after))
    write_new(path/'score.json',review)
    generation = turnover(pending,after.long,scores)
    for condition in ('H-recent','H-size'):
        if scores:
            alt = select(pending.pool,condition,scores,budget=LONG)
            write_new(path/f'{condition}.json',{'rendered_units':units(render(alt)),
                       'kept':[r.id for r in alt]})
    event = {'turn':state.turn,'range':[pending.turns[0],pending.turns[-1]],'gate':review['gate'],
             'old_long':units(render(state.long)),'long':units(render(after.long)),
             'new_source_units':sum(units(row.text) for row in pending.pool if not row.parent),
             'pool_size':len(pending.pool),'pool_units':units(render(pending.pool)),
             'selected_count':len(after.long),'turnover':generation,
             'short_before':snapshot(state)['short_units'],'short_after':snapshot(after)['short_units'],
             'quality':review['cumulative_long_points'],'input_reachable_quality':review['input_reachable_points'],
             'processing_seconds':perf_counter()-started}
    if scores:
        write_new(path/'ratings.json',scores)
    write_new(path/'event.json',event)
    return event


if __name__=='__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('series',choices=CYCLE)
    cli.add_argument('method',choices=('H1','B1','B4'))
    cli.add_argument('--passed-reading',type=Path)
    args = cli.parse_args()
    if args.method=='H1' and (args.series=='pressure')!=(args.passed_reading is not None):
        cli.error('pressure H1 requires the successful reading cohort')
    replay(args.source,args.output,args.series,args.method,args.passed_reading)
