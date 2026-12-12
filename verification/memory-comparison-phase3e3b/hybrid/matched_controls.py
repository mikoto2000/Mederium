"""Re-score classical ties with the fixed H1 candidate-ID ordering.

The first offline exports used the inherited per-method order. Preserve them,
and use this matched export for the comparison against H1.
"""
from argparse import ArgumentParser
from pathlib import Path

from hybrid import classical_ranking, freeze, render, units
from astra_direct import write_new


def matched_controls(source, output):
    _, materials, _ = freeze(source)
    output.mkdir()
    for material, candidates in materials.items():
        ordered = sorted(candidates, key=lambda row: row.id)
        for method in ('B0','B1','B4'):
            ranked = (sorted(ordered, key=lambda row: (-row.turn,row.id)) if method=='B0'
                      else classical_ranking(ordered, method))
            kept, texts = [], set()
            for row in ranked:
                key = row.text.strip()
                if key and key not in texts and units(render(kept+[row])) <= 4000:
                    kept.append(row)
                    texts.add(key)
            body = render(kept)
            write_new(output/f'{material}-{method}.json',
                      {'body':body,'kept':[row.id for row in kept],'units':units(body),
                       'omitted':[row.id for row in ordered if row not in kept],
                       'tie_break':'candidate_id_ascending'})


if __name__ == '__main__':
    parser = ArgumentParser()
    parser.add_argument('source',type=Path)
    parser.add_argument('output',type=Path)
    args = parser.parse_args()
    matched_controls(args.source,args.output)
