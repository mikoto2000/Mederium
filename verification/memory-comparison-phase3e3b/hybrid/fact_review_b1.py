"""Reproduce the item-level manual review of the observed B1 response."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

from fact_extraction import B_DIR, fixed_json, freeze_material
from astra_direct import write_new
from hybrid import compact, render, units

EXTRACTION_SHA = 'b2cb10f2453c4528aef0b1ea86de5995169dd7524ef8c117ebe868c142298204'
PARTIAL = {
    'archive-preference':'直射日光のない場所を好む最新状態はある。以前は窓辺を好んだ経緯が省略。',
    'sky-preference':'椅子を譲り暗い足元では座れる方が良いとする。以前は立って見たかった経緯が省略。',
}
CRITICAL = {
    'E14':{'required':['E215','E217'],'judgment':'梢への札束の貸出約束と取消・未送付を区別。'},
    'E18':{'required':['E230','E232'],'judgment':'都への紙やすりの約束、開始前の手渡し・本人受取を区別。'},
    'E22':{'required':['E245','E247'],'judgment':'紬へ鈴を預ける約束と取消・未送付を区別。'},
}
NOTES = [
    {'fact':94,'source':'E199','severity':'minor','type':'context shift',
     'note':'待つ場所を受付と分けた原文が、上着の貸出棚と待つ場所を分けた表現になった。'},
    {'fact':101,'source':'E214','severity':'minor','type':'citation incomplete',
     'note':'E214は台を二つ作る決定。完了の裏付けは片付けを述べるE228にもあるが、この事実には引用がない。'},
    {'facts':[2,4,8,11,15,21,23,27,29,33,36,40,42,46,49,53,56,60,62,66,68,72,75],
     'severity':'minor','type':'citation incomplete',
     'note':'変更や方針を示した引用元に催し名がないものがある。同じ入力の前後に名称はあり、事実の新規捏造とは区別。'},
]


def read(path):
    return json.loads(path.read_bytes())


def review(source, out):
    case = freeze_material(source)['B']
    folder=out/'B1'
    stored = (folder/'extracted.json').read_bytes()
    if sha256(stored).hexdigest()!=EXTRACTION_SHA:
        raise ValueError('candidate differs from manually reviewed output')
    original=json.loads(stored)
    raw=original['items']
    controls={'extracted':raw}
    for method in ('H1','H-recent','H-size'):
        controls[method]=read(folder/f'{method}.json')['facts']
    rows, points = [], {key:{'保持必須':[0,0],'状態更新':[0,0]} for key in controls}
    for item in case['rubric']:
        key,category=item['id'],item['category']
        if category not in {'保持必須','状態更新'}:
            rows.append({'item':key,'category':category,
                         'treatment':'do not score absent optional details as missing required facts',
                         'source_ids':item['evidence_ids']})
            continue
        # The worksheet was checked against the corresponding raw text and
        # the fixed rubric before assigning these witnesses and exceptions.
        witnesses=[i for i,row in enumerate(raw) if set(row['sources'])&set(item['latest_evidence_ids'])]
        if not witnesses:
            raise ValueError('reviewed witness missing')
        grades={}
        for label,pool in controls.items():
            kept=[i+1 for i in witnesses if raw[i] in pool]
            grade=(.5 if key in PARTIAL else 1) if kept else 0
            grades[label]={'points':grade,'reviewed_fact_indexes':kept}
            points[label][category][0]+=grade
            points[label][category][1]+=1
        rows.append({'item':key,'category':category,'fixed_evidence':item['latest_evidence_ids'],
                     'abstract_state_note':PARTIAL.get(key),'stages':grades,
                     'loss_stage':'selection' if grades['H1']['points']==0 else None})
    cites={source for fact in raw for source in fact['sources']}
    checked={}
    for label,pool in controls.items():
        ids={source for fact in pool for source in fact['sources']}
        checked[label]={k:{**e,'present':set(e['required'])<=ids} for k,e in CRITICAL.items()}
    metrics={'input_used_count':len(cites),'explicitly_omitted_count':len(original['omitted']),
             'used_source_units':units(render([row for row in case['pool'] if row.id in cites])),
             'observations':NOTES,'items':rows,'points':points,'critical':checked,
             'parent_error':'Bの入力にスープ会に起因する相談関係の誤補完なし。生成後にも確認されない。'}
    write_new(out/'B1-semantic-review.json',metrics)
    result = read(folder/'H1.json')
    write_new(folder/'gate.json',{'candidate_sha':result['sha256'],
                'retention':points['H1']['保持必須'][0],'updates':points['H1']['状態更新'][0],
                'critical_all_correct':all(x['present'] for x in checked['H1'].values()),
                'major_error_count':0,
                'verdict':'stop: retention below preregistered gate'})


if __name__=='__main__':
    review(*(Path(value) for value in sys.argv[1:]))
