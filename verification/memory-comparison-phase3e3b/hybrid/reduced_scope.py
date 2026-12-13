"""E2 fixed-prefix comparison. No product state is opened for writing."""
import argparse
from collections import Counter
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
from time import monotonic

from continuous import materials
from hybrid import FIXTURE_SHA, compact, digest, freeze, units, verified_bytes
from astra_direct import write_new
from continuous_run import Observer, read
from fact_confirmation import finish
from preflight import P3_PARENT, P3_WIRE, SYSTEM, frame, wire_digest
from run import TIMEOUT, stamp

LIMIT, DURATION, TOKEN_STOP = 3, 3600, 60000
FIRST, AS_OF, PREFIX_LIMIT = 168, 374, 2000
RUBRIC_SHA = 'fb6452b16b451a2bfc6ed28fb45f90b4cd58527fdc5007c26e16705cc41ad1d6'
CRITICAL = ('E03','E06','E10')


def maximal_prefix(segments, budget):
    accumulated = count = 0
    for segment in segments:
        accumulated += units(segment['text'])
        if accumulated > budget:
            break
        count += 1
    return count


def can_send(calls, observed, age):
    return calls < LIMIT and observed < TOKEN_STOP and age + TIMEOUT + 90 < DURATION


def fixed_input(source):
    old = freeze(source)[0]['P3']
    state = json.loads(verified_bytes(source/'p3e-3b-e3-fresh-fixture-01'/'P3.json', FIXTURE_SHA['P3']))
    episodes, fixed_rubric = materials(source, 'pressure')
    if (state['experiences'] != episodes[:AS_OF] or state['capacity'] != [8000,4000]
            or digest(compact(old)) != P3_WIRE or digest(old['input'][0]['content']) != SYSTEM):
        raise ValueError('fixed P3 material changed')
    context = frame(old)
    segments = context['data']['segments']
    parent, original = segments[0], segments[1:]
    if any(segment['continuedBefore'] or segment['continuedAfter'] for segment in segments):
        raise ValueError('split source block')
    if ([row['text'] for row in original] != episodes[FIRST-1:268]
            or parent['text'] != state['parent'] or digest(parent['text']) != P3_PARENT):
        raise ValueError('fixed P3 source range changed')
    count = maximal_prefix(original, PREFIX_LIMIT)
    last = FIRST+count-1
    picked = original[:count]
    if not 0 < count < len(original):
        raise ValueError('unexpected prefix boundary')
    context['data']['segments'] = [parent, *picked]
    context['sizeGoal']['estimatedSourceUnits'] = units(''.join(x['text'] for x in [parent,*picked]))
    user = compact({'ownMemorySource':compact(context,sort=True)})
    wire=old | {'input':[old['input'][0],{'role':'user','content':user}]}

    archive = source/'p3e-3b-e3-worker-integration-01'/'p3-reachability-categories.json'
    reviewed = json.loads(verified_bytes(archive,RUBRIC_SHA))['items']
    gaps = {item['id'] for item in fixed_rubric if item['gap']}
    rows = []
    for item in reviewed:
        key, evidence = item['id'], item.get('experienceTurns', item['originalSourceTurns'])
        original_kind = item['classification']
        if key in gaps:
            scope = 'gap'
        elif item.get('inputError'):
            scope = 'parent_error'
        elif original_kind in ('lost','historical_missing'):
            scope = 'history'
        elif original_kind == 'parent':
            scope = 'parent'
        elif max(evidence) > AS_OF:
            scope = 'future'
        elif max(evidence) > last:
            scope = 'short'
        elif original_kind in ('experience','combined') and min(evidence) >= FIRST:
            scope = 'combined' if original_kind == 'combined' else 'input'
        else:
            raise ValueError(f'unreviewed evidence range {key}')
        rows.append(item | {'scope':scope,'evidence_turns':evidence})
    if len(rows) != len(fixed_rubric) or {x['id'] for x in rows} != {x['id'] for x in fixed_rubric}:
        raise ValueError('score inventory differs')
    long_scopes={'input','combined','parent'}
    combined_scopes=long_scopes | {'short'}
    critical_rows = [row for row in rows if row['id'] in CRITICAL and row['scope'] in long_scopes]
    if len(critical_rows) != len(CRITICAL):
        raise ValueError('critical items outside input')
    retained = [{'turn':turn,'text':episodes[turn-1]} for turn in range(last+1,AS_OF+1)]
    if len(retained) + count != AS_OF-FIRST+1:
        raise ValueError('short material lost')
    details = {
        'first':FIRST, 'last':last,'count':count,'as_of':AS_OF,
        'selected_units':sum(units(row['text']) for row in picked),
        'next_units':sum(units(row['text']) for row in original[:count+1]),
        'remaining_short_units':sum(units(row['text']) for row in retained),
        'original_short_units':sum(units(x) for x in episodes[FIRST-1:AS_OF]),
        'estimated_source_units':context['sizeGoal']['estimatedSourceUnits'],
        'wire_sha':digest(compact(wire)), 'input_sha':wire_digest(wire),
        'system_sha':digest(wire['input'][0]['content']), 'parent_sha':digest(parent['text']),
        'retained_sha':digest(compact(retained)), 'critical':CRITICAL,
        'long_denominator':dict(Counter(r['category'] for r in rows if r['scope'] in long_scopes)),
        'combined_denominator':dict(Counter(r['category'] for r in rows if r['scope'] in combined_scopes)),
        'gate':{'retention':0.90,'update':0.85,'minimum_admissible':2},
        'limits':{'calls':LIMIT,'timeout_seconds':TIMEOUT,'seconds':DURATION,'observed_tokens':TOKEN_STOP},
    }
    return wire, {'retained_short':retained,'rubric':rows}, details


def measure(body, parent):
    length = units(body)
    sentences = [s.strip() for s in re.split(r'[。！？\n]+',parent) if len(s.strip())>=12]
    return {'units':length, 'capacity_pass':length<=4000, 'goal_pass':length<=3600,
            'parent_literal':[sum(s in body for s in sentences),len(sentences)], 'body_sha':digest(body)}


def code_hash():
    return sha256(Path(__file__).read_bytes()).hexdigest()


def prepare(source, output):
    if not (output/'integrity-before.json').is_file():
        raise ValueError('before snapshot missing')
    wire, cut, metadata = fixed_input(source)
    off = output/'offline'
    off.mkdir()
    write_new(off/'fixed-wire.json',wire)
    write_new(off/'scoring.json',cut)
    write_new(off/'manifest.json', metadata | {'code_sha':code_hash(),
                                             'scoring_sha':digest(compact(cut))})


def run(source, output):
    off = output/'offline'
    wire, cut, metadata = fixed_input(source)
    if (read(off/'manifest.json') != json.loads(compact(metadata | {'code_sha':code_hash(),
                                                                 'scoring_sha':digest(compact(cut))}))
            or read(off/'fixed-wire.json') != wire or read(off/'scoring.json') != cut):
        raise ValueError('frozen preflight differs')
    (output/'live').mkdir()
    observer = Observer(source, output/'live')
    parent = frame(wire)['data']['segments'][0]['text']
    seen=set()
    for attempt in range(1,LIMIT+1):
        age=(datetime.now(timezone.utc)-datetime.fromisoformat(observer.origin)).total_seconds()
        if not can_send(observer.count,observer.total,age):
            break
        path = output/'live'/f'T{attempt}'
        path.mkdir()
        write_new(path/'wire.json',wire)
        start = monotonic()
        try:
            body = observer.evaluate(attempt,path,wire)
            response = read(path/'response.json')
            if not response['response_id'] or response['response_id'] in seen:
                raise ValueError('duplicate or missing response ID')
            seen.add(response['response_id'])
            metrics = measure(body,parent) | {'response_id':response['response_id'],
                        'usage':response['usage'],'communication_seconds':response['seconds'],
                        'elapsed_seconds':monotonic()-start}
            write_new(path/'metrics.json',metrics)
        except Exception as error:
            write_new(path/'stop.json',{'reason':f'{type(error).__name__}: {error}',
                                        'generated':observer.count,'observed_tokens':observer.total})
            break
    write_new(output/'live'/'summary.json',{'origin':observer.origin,'calls':observer.count,
                                           'observed_tokens':observer.total})


if __name__ == '__main__':
    cli=argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('mode',choices=('offline','live','finish'))
    args=cli.parse_args()
    {'offline':prepare,'live':run,'finish':finish}[args.mode](args.source,args.output)
