"""Freeze the existing S7 synthetic turn blocks and score fixed source pairs."""
import argparse
import json
from pathlib import Path

from hybrid import Candidate, make_blocks, units, render, verified_bytes

ROOT = 'p3e-3b-related-embedding-01'
MATERIAL_SHA = 'e8ffbf2c635f1d571efe4e66785310f5bfee8db977dfce51ac6901144d490ff8'
RUBRIC_SHA = 'd91c979a1ed17b9427389876b0ac79d8891e0e88f8fef35eef9a2ea8e8ff07db'


def material(root):
    path = root/ROOT/'inputs'
    rows = [json.loads(line) for line in verified_bytes(path/'S7.jsonl',MATERIAL_SHA).splitlines()]
    if [row['turn'] for row in rows] != list(range(1,97)):
        raise ValueError('holdout range')
    if {event['speaker'] for row in rows for event in row['events']} != {'汐里','真琴','玲'}:
        raise ValueError('holdout speakers')
    pool = [Candidate(f'E{row.turn:03}',row.turn,0,row.text,False) for row in make_blocks(rows)]
    if units(render(pool)) <= 4000:
        raise ValueError('holdout does not pressure capacity')
    return pool


def rubric(root):
    return json.loads(verified_bytes(root/ROOT/'inputs'/'holdout-labels.json',RUBRIC_SHA))['S7']


def audit(root, report):
    pool = material(root)
    ids = set(report['kept'])
    kept = [row for row in pool if row.id in ids]
    if len(kept) != len(ids) or render(kept) != report['body'] or units(render(kept)) > 4000:
        raise ValueError('holdout selection mismatch')
    selected = {x.turn for x in kept}
    labels = rubric(root)
    rows = [item | {'old_kept':item['old'] in selected,'new_kept':item['new'] in selected}
            for item in labels['pairs']]
    return {'pairs':rows,'both':sum(row['old_kept'] and row['new_kept'] for row in rows),
            'latest':sum(row['new_kept'] for row in rows),'denominator':len(rows),
            'negatives': [{'turns':p,'copresent':set(p)<=selected} for p in labels['negative']],
            'units':units(report['body']), 'pool_units':units(render(pool)),
            'provenance_proxy_only':True}


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('selection',type=Path)
    args = cli.parse_args()
    print(json.dumps(audit(args.source,json.loads(args.selection.read_bytes())),ensure_ascii=True))
