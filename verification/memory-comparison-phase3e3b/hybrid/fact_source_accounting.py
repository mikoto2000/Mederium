"""Counterfactual accounting for archived E10-B replies. Local files only."""
import argparse
from dataclasses import asdict, dataclass
import json
from pathlib import Path

from fact_confirmation import FROZEN, RUBRIC, freeze_confirmation, paired
from fact_extraction import Fact, parse
from hybrid import compact, digest, no_duplicate_keys, verified_bytes
from astra_direct import write_new


@dataclass(frozen=True)
class Diagnosis:
    facts: tuple[Fact, ...]
    referenced: tuple[str, ...]
    declared_omitted: tuple[str, ...]
    unreferenced: tuple[str, ...]
    unreported: tuple[str, ...]


def diagnose(raw, pool, finish):
    if finish != 'stop':
        raise ValueError('unsupported finish')
    answer = json.loads(raw, object_pairs_hook=no_duplicate_keys)
    if not isinstance(answer, dict) or set(answer) != {'items', 'omitted'}:
        raise ValueError('invalid envelope')
    items, declared = answer['items'], answer['omitted']
    if not isinstance(items, list) or not isinstance(declared, list):
        raise ValueError('invalid items or omissions')
    universe = {entry.id for entry in pool}
    if len(universe) != len(pool):
        raise ValueError('duplicate input IDs')

    # Only collect strings here. The unchanged parser below validates every
    # complete fact, including malformed shapes and unsupported citations.
    referenced = {source for item in items
                  if isinstance(item, list) and len(item) == 3 and isinstance(item[1], list)
                  for source in item[1] if isinstance(source, str)}
    unreferenced = universe - referenced
    if (any(not isinstance(source, str) or source not in unreferenced for source in declared)
            or len(set(declared)) != len(declared)):
        raise ValueError('source accounting mismatch')
    facts, omissions = parse(compact({'items': items, 'omitted': sorted(unreferenced)}), pool)
    return Diagnosis(facts, tuple(sorted(referenced)), tuple(declared), omissions,
                     tuple(sorted(unreferenced - set(declared))))


def saved_a1(root):
    directory = root / 'p3e-3b-fact-confirmation-01' / 'A1'
    response = json.loads(verified_bytes(directory / 'response.json',
        'ed10fdf7791a3b9df18cb4a5bfecbea5a067040e29a4d4ec499f84f1694b8f6d'))
    wire = json.loads((directory / 'wire.json').read_bytes())
    case = freeze_confirmation(root)['A']
    if digest(compact(wire)) != FROZEN['A'] or digest(compact(case['rubric'])) != RUBRIC['A']:
        raise ValueError('unexpected A input or rubric')
    if response['body_status'] != 'accepted' or response['model'] != wire['model']:
        raise ValueError('unexpected archived response status or model')
    try:
        parse(response['body'], case['pool'])
    except ValueError as error:
        if str(error) != 'source accounting mismatch':
            raise
    else:
        raise ValueError('expected archived old-contract rejection')
    return diagnose(response['body'], case['pool'], response['completion']['finish']), case


def run(root, output):
    result, case = saved_a1(root)
    stats, selections = paired(result.facts, case['pool'])
    write_new(output / 'diagnosis.json', asdict(result))
    write_new(output / 'metrics.json', stats)
    for method, data in selections.items():
        write_new(output / f'{method}.json', data)


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('root', type=Path)
    cli.add_argument('output', type=Path)
    args = cli.parse_args()
    run(args.root, args.output)
