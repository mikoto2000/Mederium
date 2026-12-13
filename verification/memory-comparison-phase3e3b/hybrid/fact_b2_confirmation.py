"""Independent E10-B2 cohort. Only the extraction envelope is changed."""
import argparse
from dataclasses import asdict
from datetime import datetime, timezone
from difflib import unified_diff
import json
from pathlib import Path
from time import monotonic

from fact_confirmation import budgets, finish, freeze_confirmation, paired
from fact_extraction import PROMPT, parse
from fact_run import save_material
from hybrid import compact, digest, no_duplicate_keys
from astra_direct import write_new
from continuous_run import Observer, read
from run import stamp

VERSION = 'E10-B2-v1'
ORDER = ('A1', 'A2', 'A3', 'B1', 'B2', 'B3', 'S61')
B2_PROMPT = PROMPT.rsplit('\n',1)[0] + (
    '\nJSONのみ。{"items":[["短い事実",["根拠の入力ID"],重要度]]}。'
    '項目キーはitemsのみ。前後に説明やマークダウンを付けない。'
)
CODE = ('fact_b2_confirmation.py', 'fact_confirmation.py', 'fact_extraction.py',
        'hybrid.py', 'continuous_run.py', 'run.py')


class ContractFailure(ValueError):
    pass


class SourceBoundary(ValueError):
    pass


def parse_b2(raw, pool, finish_reason):
    if finish_reason != 'stop':
        raise ContractFailure('incomplete output')
    try:
        answer = json.loads(raw, object_pairs_hook=no_duplicate_keys)
    except ValueError as error:
        raise ContractFailure('invalid or duplicate JSON') from error
    if not isinstance(answer, dict) or set(answer) != {'items'} or not isinstance(answer['items'], list):
        raise ContractFailure('invalid items-only envelope')
    universe = {row.id for row in pool}
    if len(universe) != len(pool):
        raise ValueError('duplicate approved source IDs')
    referenced = {source for item in answer['items']
                  if isinstance(item, list) and len(item) == 3 and isinstance(item[1], list)
                  for source in item[1] if isinstance(source, str)}
    if referenced - universe:
        raise SourceBoundary('citation outside approved source pool')
    unreferenced = sorted(universe - referenced)
    try:
        return parse(compact({'items': answer['items'], 'omitted': unreferenced}), pool)
    except ValueError as error:
        raise ContractFailure(str(error)) from error


def can_advance(next_slot, scores):
    for group in ('A', 'B'):
        results = [passed for slot, passed in scores.items() if slot.startswith(group)]
        if (results or next_slot.startswith(group)) and sum(results) + 3 - len(results) < 2:
            return False
    return True


def cases_for(source):
    cases = freeze_confirmation(source)
    for case in cases.values():
        wire = case['wire']
        case['wire'] = wire | {'input': [wire['input'][0] | {'content': B2_PROMPT}, *wire['input'][1:]]}
    return cases


def code_shas():
    from hashlib import sha256
    return {name: sha256(Path(__file__).with_name(name).read_bytes()).hexdigest() for name in CODE}


def prepare(source, output):
    if not (output/'integrity-before.json').is_file():
        raise ValueError('protected evidence snapshot missing')
    offline = output/'offline'
    offline.mkdir()
    for name, case in cases_for(source).items():
        save_material(offline, name, case)
        if name == 'S6':
            write_new(offline/'S6-negative.json', case['negative'])
    diff = ''.join(unified_diff((PROMPT+'\n').splitlines(keepends=True),
                               (B2_PROMPT+'\n').splitlines(keepends=True),
                               fromfile='E10-B', tofile=VERSION))
    with (offline/'prompt.diff').open('x', encoding='utf-8', newline='\n') as stream:
        stream.write(diff)
    write_new(offline/'contract.json', {
        'version': VERSION, 'system_sha': digest(B2_PROMPT), 'code': code_shas(), 'order': ORDER,
        'methods': ['H1', 'H-size'], 'primary': 'H-size',
        'timeout_seconds': 500, 'max_seconds': 7200, 'max_requests': 7, 'observed_token_stop': 154000,
        'ordinary_structure': 'retain failure, no rerun; proceed if quality gate still attainable',
        'safety': 'stop on boundary, incomplete transport, uncertainty, interference, or major semantic error',
    })


def prior_slots(output, slot):
    expected = ORDER[:ORDER.index(slot)]
    if {x for x in ORDER if (output/x).exists()} != set(expected):
        raise ValueError('slot unavailable')
    history = {key: read(output/key/'summary.json') for key in expected}
    scores = {}
    for key, trial in history.items():
        if trial['status'] in {'contract_failure', 'quality_failure'}:
            scores[key] = False
        elif trial['status'] == 'completed':
            gate = read(output/key/'review-gate.json')
            if gate['material_sha'] != trial['extracted_sha'] or gate['major']:
                raise ValueError('unsafe or unbound prior review')
            scores[key] = gate['passed']
        else:
            raise ValueError('previous trial stopped')
    if not can_advance(slot, scores):
        raise ValueError('quality gate no longer attainable')
    return history


def issue(source, output, slot):
    history = prior_slots(output, slot)
    contract = read(output/'offline'/'contract.json')
    if code_shas() != contract['code'] or digest(B2_PROMPT) != contract['system_sha']:
        raise ValueError('fixed implementation or SYSTEM changed')
    name = 'S6' if slot == 'S61' else slot[0]
    case = cases_for(source)[name]
    frozen = read(output/'offline'/f'{name}-material.json')
    if (digest(compact(case['wire'])) != frozen['wire_sha']
            or digest(compact(case['rubric'])) != frozen['rubric_sha']):
        raise ValueError('fixed wire or rubric changed')
    origin = history['A1']['origin'] if history else stamp()
    cumulative = sum(row['tokens'] for row in history.values())
    if not budgets(sum(row['calls'] for row in history.values()), cumulative,
                   (datetime.now(timezone.utc)-datetime.fromisoformat(origin)).total_seconds()):
        raise ValueError('experiment limit')
    path = output/slot
    path.mkdir()
    observer = Observer(source, path)
    observer.origin, observer.count, observer.total = origin, len(history), cumulative
    known = set()
    for key in history:
        response = read(output/key/'response.json')
        known.add(response['response_id'])
        observer.known[key] = response['completion']
    status, reason, result_sha = 'stopped', None, None
    start = monotonic()
    try:
        write_new(path/'wire.json', case['wire'])
        raw = observer.evaluate(int(slot[-1]), path, case['wire'])
        response = read(path/'response.json')
        if not response['response_id'] or response['response_id'] in known:
            raise ValueError('response ID missing or reused')
        # A complete observed completion is a prerequisite to parse_b2.
        facts, unreferenced = parse_b2(raw, case['pool'], response['completion']['finish'])
        record = {'items': [asdict(fact) for fact in facts], 'unreferenced': unreferenced}
        result_sha = digest(compact(record))
        write_new(path/'extracted.json', record)
        if facts:
            stats, selections = paired(facts, case['pool'])
            write_new(path/'metrics.json', stats)
            for method, selection in selections.items():
                write_new(path/f'{method}.json', selection)
            status = 'completed'
        else:
            status, reason = 'quality_failure', 'empty extraction cannot meet the quality gate'
    except ContractFailure as error:
        status, reason = 'contract_failure', str(error)
    except SourceBoundary as error:
        status, reason = 'source_boundary', str(error)
    except Exception as error:
        reason = f'{type(error).__name__}: {error}'[:200]
        raise
    finally:
        write_new(path/'summary.json', {
            'slot': slot, 'origin': origin, 'status': status, 'reason': reason,
            'calls': observer.count-len(history), 'tokens': observer.total-cumulative,
            'seconds': monotonic()-start, 'extracted_sha': result_sha,
        })


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('source', type=Path)
    cli.add_argument('output', type=Path)
    cli.add_argument('slot', choices=('offline', *ORDER, 'finish'))
    args = cli.parse_args()
    if args.slot == 'offline':
        prepare(args.source, args.output)
    elif args.slot == 'finish':
        finish(args.source, args.output)
    else:
        issue(args.source, args.output, args.slot)
