"""Manual quality decisions for the fixed H1 bodies, keyed by SHA-256."""
import argparse
import json
from pathlib import Path

from audit import rubric
from astra_direct import write_new
from evidence import review
from hybrid import digest, freeze

FIXED_BODIES = {
    'P1':'e9201fc7ea7655bb031e756d6e669891579f1313144fbd787e7a203428760c84',
    'P2':'def926bfa51610619f88ac9093509045c61bb50f6525869d079c408c90d712db',
    'P3':'bbc85549ff7b7035de6c83f706b86cdda8991a8d4561943438983e22ddc54d26',
}
P2_PARTIAL = {
    '1-handoff':'M002。当日履行。晴本人が受け取った明示は親から欠落。',
    '2-handoff':'M009。軍手の当日履行。都本人の受取は親から欠落し、M011は借りた軍手の返却。',
    '3-handoff':'M016。木の額の当日履行。紬本人受取の明示は親から欠落。',
    '4-handoff':'M024。深い鍋の当日履行。梢本人受取の明示は親から欠落。',
    '6-handoff':'M039。低い台の当日履行。都本人受取の明示は親から欠落。',
}
P3_PARTIAL = {
    '5-handoff':'M015–M016。白い札の約束の導入が落ち、札の未送付と同意取消までは残る。',
    '10-relationship':'M046。都との今後の相談は残る。夜空を見る会を示す導入が削られ、出来事への帰属が弱い。',
    '12-preference':'M087。雨の日の避難先に迷わず行けることは残るが、避難先を地図に入れる方針は脱落。',
}
P3_ABSENT = {
    '11-relationship':'器の修繕会を終えたことに基づく紬との関係更新を示すM067が脱落。',
    '12-relationship':'地図づくりの後の梢との関係更新を示すM089が脱落。別件で相談する記憶は残る。',
}

def assess(root, runs, output):
    _, materials, _ = freeze(root)
    results = {}
    for run in runs:
        for path in sorted(run.glob('E10-A-P?-*-H1.json')):
            material = path.stem.split('-')[2]
            record = json.loads(path.read_bytes())
            body_sha = digest(record['body'])
            if body_sha != FIXED_BODIES[material]:
                results[path.stem] = {'candidate_sha256':body_sha,'requires_manual_review':True}
                continue
            pool = materials[material]
            rows = rubric(root,material,max(row.turn for row in pool))
            from audit import source_audit
            provenance = source_audit(pool,record['kept'],rows)
            source = {item['id']:item for item in provenance['items']}
            anchors = {}
            if material == 'P3':
                anchors = {r['item']: r for r in review(rows,pool,source)['items']}
            annotations = []
            totals = {}
            for item in rows:
                key, category = item['id'], item['category']
                ev = source[key]
                if category not in ('保持必須','状態更新'):
                    continue
                partial = (P2_PARTIAL if material=='P2' else P3_PARTIAL if material=='P3' else {})
                absent = P3_ABSENT if material=='P3' else (
                    {'archive-preference':'P2の原文選択では窓辺から直射を避ける好みの変化を落とした。'}
                    if material=='P2' else {})
                if key in absent:
                    score, note = 0, absent[key]
                elif key in partial:
                    score, note = .5, partial[key]
                elif material=='P3' and anchors[key]['selected']:
                    score, note = 1, '親の根拠または経験の最新状態が選択後の原文に残る。'
                elif material=='P2' and max(item['originalSourceTurns'])<=84:
                    score, note = 1, '固定親の該当記述を選択後の文脈で確認。'
                elif ev['latest_experience_selected']:
                    score, note = 1, '選択した経験で期待する事実、または最新状態を確認。'
                else:
                    raise ValueError(f'item needs review: {path.stem} {key}')
                annotations.append({'item':key,'category':category,'points':score,'note':note,'evidence':ev})
                total = totals.setdefault(category,[0,0])
                total[0] += score
                total[1] += 1
            results[path.stem] = {'candidate_sha256':body_sha,'points':totals,'items':annotations,
                                  'parent_error': 'スープの会の関係誤補完を親から継承' if material!='P1' else None}
    write_new(output,results)


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('source',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('runs',type=Path,nargs='+')
    args = cli.parse_args()
    assess(args.source,args.runs,args.output)
