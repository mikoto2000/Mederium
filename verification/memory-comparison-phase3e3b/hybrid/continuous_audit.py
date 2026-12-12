"""Diagnose fixed replay cohorts without feeding findings back to H1."""
import argparse
from collections import Counter
import json
from pathlib import Path

from continuous import KEY_CATEGORIES, LONG, load_state
from hybrid import units, render
from astra_direct import write_new


def read(path):
    return json.loads(path.read_bytes())


def diagnose(cohort):
    summary = read(cohort/'summary.json')
    reports = []
    previous_paths = set()
    forgotten = set()
    for event in summary['events']:
        turn = event['turn']
        path = cohort/f'{turn:03}'
        before = load_state(read(path/'before.json'))
        after = load_state(read(path/'proposed.json'))
        scores = read(path/'ratings.json') if (path/'ratings.json').exists() else {}
        wire = read(path/'wire.json')
        input_text = json.loads(wire['input'][1]['content'])
        current = {int(row['id'][1:]):row['text'] for row in input_text}
        source = set(current)
        new = set(range(event['range'][0],event['range'][1]+1))
        kept = {row.turn for row in after.long}
        if source!=previous_paths|new or source&forgotten or not kept<=source or units(render(after.long))>LONG:
            raise ValueError('replay provenance audit failed')
        previous_paths = kept
        forgotten.update(source-kept)
        grades = read(path/'score.json')
        before_grades = {r['id']:r for r in grades['reachability']}
        identified = []
        for finding in grades['long']:
            if finding['grade'] in (None,1):
                continue
            start = before_grades[finding['id']]
            evidence = max(finding['source'])
            alternatives = set(finding.get('restated',()))|{evidence}
            available = sorted(source&alternatives)
            levels = {f'E{i:03}':scores[f'E{i:03}'] for i in available if f'E{i:03}' in scores}
            if start['grade']!=1:
                why = 'latest evidence already absent from input'
            elif levels and max(levels.values())<4:
                why = 'latest evidence scored below 4 and selection omitted it'
            else:
                why = 'latest evidence available but omitted by selection'
            tied = any(level==scores.get(f'E{i:03}') for level in levels.values() for i in kept)
            duplicate_with = [i for i in kept if any(current[i].strip()==current[n].strip() for n in available)]
            identified.append({'id':finding['id'],'category':finding['category'],
                               'grade':finding['grade'],'reason':why,'available_turns':available,
                               'importance':levels,'same_level_selected':tied,'same_text_selected':duplicate_with,
                               'witness_bytes':{n:len(current[n].encode()) for n in available}})
        witnesses = set()
        for row in grades['reachability']:
            if row['category'] not in KEY_CATEGORIES or row['grade']!=1:
                continue
            choices = ({max(row['source'])}|set(row.get('restated',())))&source
            if choices:
                witnesses.add(min(choices, key=lambda n:(len(current[n].encode()),n)))
        parent_and_prefix = before.long+before.short[:len(new)]
        oracle_units = units(render([row for row in parent_and_prefix if row.turn in witnesses]))
        report = {'turn':turn, 'rubric_latest_witness_units':oracle_units,
                  'rubric_latest_witnesses_fit':oracle_units<=LONG,
                  'rubric_latest_witness_count':len(witnesses),'source_count':len(source),'retained':len(kept),
                  'remaining_capacity':LONG-event['long'],'never_returned_ids':len(forgotten),
                  'selected_age_turns':event['turnover']['age_turns'],
                  'high_importance_units':None,
                  'gap_reasons':dict(Counter(row['reason'] for row in identified)),
                  'items':identified}
        if scores:
            high = {int(i[1:]) for i,level in scores.items() if level>=4}
            prefix = before.short[:len(new)]
            report['high_importance_units'] = units(render([row for row in before.long+prefix if row.turn in high]))
        reports.append(report)
    return {'series':summary['series'],'method':summary['method'],'status':summary['status'],'rounds':reports}


if __name__=='__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('output',type=Path)
    parser.add_argument('cohorts',type=Path,nargs='+')
    args = parser.parse_args()
    summaries = [diagnose(cohort) for cohort in args.cohorts]
    write_new(args.output,summaries)
