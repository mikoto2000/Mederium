"""Serial E1/E10-A runs on the existing 707e Responses deployment."""
import argparse
from datetime import datetime, timezone
import http.client
import json
from pathlib import Path
import socket
import sys
from threading import Timer
from time import monotonic, perf_counter
import tracemalloc

from hybrid import ROOT, compact, digest, freeze, rating_wire, ratings, render, select, units, usage
from astra_direct import candidate, write_new
sys.path.insert(0, str(ROOT))
from recovery_monitor import idle_window, indexes, one_new_completion, stable_counter

HOST, ADDRESS, PORT = 'gx10-707e.local', '192.168.2.254', 8888
TIMEOUT, DEADLINE, TOKEN_STOP = 500, 21600, 660000
SLOTS = tuple((f'E1-P3-{i}', 'P3', 'E1') for i in range(1,4)) + tuple(
    (f'E10-A-{m}-1', m, 'E10-A') for m in ('P1','P2','P3'))
DEPLOYMENT_KEYS = ('image_id','started','args','flags')


def stamp():
    return datetime.now(timezone.utc).isoformat(timespec='milliseconds')


def send(wire):
    addresses = {r[4][0] for r in socket.getaddrinfo(HOST, PORT, socket.AF_INET, socket.SOCK_STREAM)}
    if addresses != {ADDRESS}:
        raise ValueError('route mismatch')
    connection = http.client.HTTPConnection(ADDRESS, PORT, timeout=TIMEOUT)
    connection.connect()
    transport = connection.sock

    def cancel():
        try:
            transport.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    timer = Timer(TIMEOUT, cancel)
    timer.start()
    try:
        connection.request('POST', '/v1/responses', compact(wire).encode('utf-8'),
                           {'Host': f'{HOST}:{PORT}', 'Content-Type': 'application/json',
                            'Accept':'application/json', 'Connection':'close'})
        with connection.getresponse() as response:
            if response.status != 200:
                raise ValueError(f'HTTP {response.status}')
            body = response.read(2*1024*1024 + 1)
        if len(body) > 2*1024*1024:
            raise ValueError('response limit')
        return json.loads(body)
    finally:
        timer.cancel()
        connection.close()


def selections(out, label, candidates, scores=None):
    for method in ('B0','B1','B4') if scores is None else ('H1','H-recent','H-size'):
        tracemalloc.start()
        start = perf_counter()
        kept = select(candidates, method, scores)
        elapsed = perf_counter()-start
        _, peak = tracemalloc.get_traced_memory()
        tracemalloc.stop()
        body = render(kept)
        write_new(out / f'{label}-{method}.json', {
            'units': units(body), 'pool_units': units(render(candidates)),
            'selection_seconds': elapsed, 'python_peak_selection_bytes': peak,
            'kept': [x.id for x in kept], 'omitted': [x.id for x in candidates if x not in kept],
            'body': body, 'ratings_metadata_bytes': len(compact(scores).encode()) if scores else 0,
        })


def completion(traffic, known, before, start, measured, finish):
    indexed = indexes(traffic, known)
    if indexed is None or not one_new_completion(before['completed'], traffic['completed']):
        raise ValueError('unsafe postflight')
    seen, credited = indexed
    keys = seen.keys() - credited
    if len(keys) != 1:
        raise ValueError('ambiguous completion')
    key, = keys
    if (datetime.fromisoformat(key[0]) < datetime.fromisoformat(start)
            or key[1:4] != (*measured[:2], finish)
            or (key[-1] is not None and any(k[-1] == key[-1] for k in credited))):
        raise ValueError('completion mismatch')
    return seen[key]


def protected(root, out):
    # All existing Phase 3e-3b research artifacts, excluding the new run.
    import hashlib
    records = {}
    for folder in sorted(root.glob('p3e-3b-*')):
        if folder.resolve() == out.resolve() or folder.name.startswith('p3e-3b-hybrid-'):
            continue
        for path in sorted(folder.rglob('*')):
            if path.is_file() and path.suffix != '.pyc' and '__pycache__' not in path.parts:
                with path.open('rb') as stream:
                    records[path.relative_to(root).as_posix()] = hashlib.file_digest(stream, 'sha256').hexdigest()
    return records


def run(root, out, live, repeat_from=None):
    # Match all wires before opening a connection and use this immutable table
    # as the sole source of request bodies. An existing run is never resumed.
    out.mkdir(exist_ok=False)
    wires, candidates, e1 = freeze(root)
    prepared = {'E1-P3':e1} | {f'E10-A-{m}':rating_wire(wires[m], rows) for m,rows in candidates.items()}
    frozen = {key:digest(compact(wire)) for key,wire in prepared.items()}
    slots = SLOTS
    previous = {}
    previous_tokens = 0
    earlier_seconds = 0
    if repeat_from is not None:
        manifest = json.loads((repeat_from/'manifest.json').read_bytes())
        if manifest['requests'] != frozen or manifest['slots'] != [list(slot) for slot in SLOTS]:
            raise ValueError('different prior cohort')
        cohort = json.loads((repeat_from/'cohort.json').read_bytes())
        if cohort['attempts'] != len(SLOTS) or cohort['stop'] != 'stage-1 complete':
            raise ValueError('prior cohort incomplete')
        for label, _, _ in SLOTS:
            row = json.loads((repeat_from/f'{label}-result.json').read_bytes())
            previous[label] = row['confirmed_completion']
            previous_tokens += row['total']
        if previous_tokens != cohort['tokens']:
            raise ValueError('prior usage mismatch')
        first = json.loads((repeat_from/f'{SLOTS[0][0]}-intent.json').read_bytes())
        earlier_seconds = (datetime.now(timezone.utc)-datetime.fromisoformat(first['started'])).total_seconds()
        slots = tuple((f'E10-A-{m}-{i}',m,'E10-A') for i in (2,3) for m in ('P1','P2','P3'))
    write_new(out/'manifest.json', {
        'requests': frozen, 'input_bytes': {k:sum(len(x['content'].encode()) for x in v['input'])
                                           for k,v in prepared.items()},
        'slots': slots, 'earlier_generated': len(previous), 'earlier_tokens':previous_tokens, 'observe_token_stop':TOKEN_STOP, 'timeout_seconds':TIMEOUT, 'seconds':DEADLINE,
        'materials': {m:[{**vars(row), 'text':None, 'sha256':digest(row.text), 'units':units(row.text)}
                         for row in rows] for m,rows in candidates.items()},
    })
    for key, value in prepared.items():
        write_new(out / f'input-{key}.json', value)
    for material, rows in candidates.items():
        selections(out, material, rows)
    if not live:
        return
    history = root/'p3e-3b-e3b-direct-astra-01/deepseek-run'
    sys.path.insert(0, str(history))
    import guard
    prior = json.loads((root/'p3e-3a/pilot-707e-readiness-02/runtime-readonly.json').read_text(encoding='utf-8-sig'))
    baseline = protected(root, out)
    write_new(out/'integrity-before.json', baseline)
    known = previous
    stop = 'stage-1 complete'
    spent = entered = contract_failures = 0
    expiry = monotonic() + DEADLINE - earlier_seconds
    try:
        for label, material, method in slots:
            if monotonic()+TIMEOUT+80 >= expiry or previous_tokens + spent >= TOKEN_STOP or contract_failures >= 2:
                stop = 'resource or repeated contract failure'
                break
            state = guard.server.deployment()
            if not state['running'] or any(state[k] != prior[k] for k in DEPLOYMENT_KEYS):
                raise ValueError('deployment mismatch')
            before = guard.observe('90s')
            write_new(out/f'{label}-preflight.json', {'deployment':state, 'traffic':before})
            if not idle_window(before, known) or stable_counter(before['completed']) is None:
                raise ValueError('707e occupied or observation unconfirmed')
            key = f'{method}-{material}'
            wire = prepared[key]
            if digest(compact(wire)) != frozen[key]:
                raise ValueError('wire mismatch')
            start = stamp()
            write_new(out/f'{label}-intent.json', {'sha256':frozen[key], 'started':start})
            entered += 1
            clock = monotonic()
            request_error = None
            try:
                reply = send(wire)
            except (ValueError, OSError, http.client.HTTPException) as error:
                request_error = type(error).__name__ if not isinstance(error, ValueError) else str(error)[:100]
                reply = {}
            seconds = monotonic()-clock
            body_status, body = candidate(reply)
            if body is not None:
                write_new(out/f'{label}-body.json', {'text':body})
            after = guard.observe(start)
            write_new(out/f'{label}-postflight.json', after)
            info = {'slot': label, 'material': material, 'method': method, 'seconds': seconds,
                    'transport_error':request_error, 'response_status':reply.get('status'),
                    'incomplete_details':reply.get('incomplete_details'), 'body_status':body_status,
                    'model':reply.get('model'), 'response_id':reply.get('id')}
            try:
                measured = usage(reply)
                info.update(zip(('input','output','total','reasoning'), measured))
                spent += measured[2]
                finish = 'length' if body_status == 'truncated' else 'stop'
                known[label] = completion(after, known, before, start, measured, finish)
                info['confirmed_completion'] = known[label]
                if reply.get('model') != wire['model'] or measured[-1] not in (None,0):
                    raise ValueError('response execution condition mismatch')
                if method == 'E1':
                    info['units'] = units(body) if body is not None else None
                    info['capacity_ok'] = info['units'] is not None and info['units'] <= 4000
                    info['target_met'] = info['units'] is not None and info['units'] <= 2000
                if method == 'E10-A' and body is not None:
                    try:
                        scores = ratings(body, candidates[material])
                        write_new(out/f'{label}-ratings.json', scores)
                        selections(out,label,candidates[material],scores)
                        info['rating_contract'] = 'pass'
                    except ValueError as error:
                        info['rating_contract'] = str(error)
                        contract_failures += 1
                if method == 'E10-A' and body is None:
                    contract_failures += 1
            finally:
                write_new(out/f'{label}-result.json', info)
    except Exception as error:
        stop = f'{type(error).__name__}: {error}'
        raise
    finally:
        after = protected(root, out)
        write_new(out/'integrity-after.json', {'files':len(after),'unchanged':baseline == after,
                    'changed': sorted(k for k in baseline.keys() | after.keys() if baseline.get(k) != after.get(k))})
        write_new(out/'cohort.json', {'stop':stop,'attempts':entered,'tokens':spent,
                                     'live_seconds_including_integrity': DEADLINE-(expiry-monotonic())})
        if baseline != after:
            raise ValueError('prior artifacts changed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('source',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--live',action='store_true')
    parser.add_argument('--repeat-from',type=Path)
    arguments = parser.parse_args()
    run(arguments.source, arguments.output, arguments.live, arguments.repeat_from)
