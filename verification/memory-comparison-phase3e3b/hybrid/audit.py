"""Source audits for extractive outputs and descriptive E1 measurements."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
from hashlib import sha256

from hybrid import digest, freeze
from evidence import review
from astra_direct import write_new

FIXED_E3_RUBRIC_SHA = '4e6ca77e97519ee1a094e944d4817b42560a05ab76df8373b624c3a8f1d4d297'
CRITICAL = {'札束': [215,217], '紙やすり': [230,232], '鈴': [245,247]}


def read(path):
    return json.loads(path.read_bytes())


def rubric(root, material, frontier):
    if material == 'P3':
        return [x for x in read(root/'p3e-3b-e3-worker-integration-01'/'p3-reachability-categories.json')['items']
                if x['classification'] in ('combined','parent','experience')]
    # Use only the fixed inventory of item IDs, source turns and categories.
    # Prior scores are ignored.
    fixed = root/'p3e-3b-e3b-direct-astra-01'/'astra-offline-quality-audited.json'
    raw = fixed.read_bytes()
    if sha256(raw).hexdigest() != FIXED_E3_RUBRIC_SHA:
        raise ValueError('fixed E3 rubric mismatch')
    rows = json.loads(raw)[f'{material}-2']['items']
    if any(max(row['source']) > frontier for row in rows):
        raise ValueError('fixed rubric exceeds frontier')
    return [{'id':item['id'],'category':item['category'],'originalSourceTurns':item['source']}
            for item in rows]


def source_audit(pool, kept, rubric_rows, scores=None):
    selected = {row.id for row in pool if row.id in kept}
    present = {row.id for row in pool}
    parent = [row for row in pool if row.parent]
    paragraphs = {}
    for match in re.finditer(r'[^\n]+', ''.join(row.text for row in parent)):
        start = 0
        ids = []
        for row in parent:
            end = start+len(row.text)
            if start < match.end() and end > match.start() and row.text.strip():
                ids.append(row.id)
            start = end
        paragraphs[len(paragraphs)+1] = set(ids)
    audits = []
    for item in rubric_rows:
        source = item.get('experienceTurns', item['originalSourceTurns'])
        target = {f'E{n:03}' for n in source} & present
        paragraph = item.get('parentParagraph')
        parent_ids = paragraphs.get(paragraph,set())
        latest = f'E{max(source):03}' if source else None
        old = set(item['originalSourceTurns']) - {row.turn for row in pool if not row.parent}
        audits.append({
            'id':item['id'], 'category':item['category'], 'source_turns':item['originalSourceTurns'],
            'present_experience':sorted(target), 'selected_experience':sorted(target & selected),
            'latest_experience_selected':latest in selected if latest in target else None,
            'parent_paragraph':paragraph, 'parent_fragments':sorted(parent_ids),
            'selected_parent_fragments':sorted(parent_ids & selected),
            'original_turns_outside_pool':sorted(old), 'parent_requires_semantic_review':bool(old),
            'relevant_ids_at_4_or_5': sorted(k for k in target | parent_ids if scores and scores[k]>=4),
        })
    metrics = {}
    for cat in sorted({r['category'] for r in audits}):
        rows = [r for r in audits if r['category']==cat]
        eligible = [r for r in rows if r['latest_experience_selected'] is not None]
        metrics[cat] = {'fixed_rows':len(rows),
                        'linked_latest_experience':sum(r['latest_experience_selected'] for r in eligible),
                        'latest_experience_denominator':len(eligible),
                        'linked_parent_paragraphs_any_fragment':sum(bool(r['selected_parent_fragments']) for r in rows),
                        'mapped_parent_paragraphs':sum(bool(r['parent_fragments']) for r in rows)}
    return {'provenance_proxy_only':True,'metrics':metrics,'items':audits,
            'critical_selected_turns':{k:[n for n in v if f'E{n:03}' in selected] for k,v in CRITICAL.items()}}


def audit(root, out, results):
    _, materials, _ = freeze(root)
    parent = ''.join(row.text for row in materials['P3'] if row.parent)
    # Same baseline as E3: count 12+ character sentences literally reused.
    sentences = [s.strip() for s in re.split(r'[。！？\n]+',parent) if len(s.strip()) >= 12]
    cohort = []
    for file in sorted(results.glob('*-result.json')):
        result = read(file)
        label = result['slot']
        body_file = results/f'{label}-body.json'
        if body_file.exists():
            body = read(body_file)['text']
            result.update(candidate_sha256=digest(body),
                          parent_literal=[sum(s in body for s in sentences),len(sentences)]
                          if result['method']=='E1' else None)
        cohort.append(result)
    for material,pool in materials.items():
        rows = rubric(root,material,max(x.turn for x in pool))
        patterns = [f'{material}-B?.json',f'E10-A-{material}-*-H*.json']
        for pattern in patterns:
            for file in sorted(results.glob(pattern)):
                picked = read(file)
                scores_path = results/('-'.join(file.stem.split('-')[:4])+'-ratings.json')
                scores = read(scores_path) if scores_path.exists() else None
                provenance = source_audit(pool, picked['kept'], rows, scores)
                write_new(out/f'{file.stem}-provenance.json', provenance)
                if material == 'P3':
                    evidence = {item['id']:item for item in provenance['items']}
                    write_new(out/f'{file.stem}-anchors.json', review(rows, pool, evidence))
        if material == 'P3':
            for file in sorted(results.glob('E10-A-P3-*-ratings.json')):
                scores = read(file)
                high = [key for key, value in scores.items() if value >= 4]
                provenance = source_audit(pool, high, rows, scores)
                evidence = {item['id']:item for item in provenance['items']}
                write_new(out/f'{file.stem}-high-importance-anchors.json', review(rows, pool, evidence))
    with (out/'trials.jsonl').open('x',encoding='utf-8') as stream:
        for row in cohort:
            stream.write(json.dumps(row,ensure_ascii=False)+'\n')


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('results',type=Path)
    cli.add_argument('audit',type=Path)
    args = cli.parse_args()
    args.audit.mkdir()
    audit(args.source,args.audit,args.results)
