"""Apply the fixed P3 rubric to the one reviewed E1 candidate body."""
import json
from pathlib import Path
import sys

from audit import rubric
from hybrid import digest
from astra_direct import write_new

# Paragraph numbers refer to the six paragraphs of the preserved candidate.
PARAGRAPHS = {
    2:'1-handoff 1-plan 1-relationship 1-preference 1-impression 5-handoff 5-plan 5-relationship 5-preference 9-handoff 9-plan 9-relationship 9-preference E06 E07 E08 E09 E34',
    3:'2-handoff 2-plan 2-relationship 2-preference 6-plan 6-relationship 6-preference 10-plan 10-relationship 10-preference 10-impression sky-preference E01 E02 E03 E04 E05 E18 E19 E20 E21 E35',
    4:'3-plan 3-relationship 3-impression 7-handoff 7-plan 7-relationship 7-preference 7-impression 11-handoff 11-plan 11-relationship 11-preference 11-impression archive-preference E10 E11 E12 E13 E22 E23 E24 E25',
    5:'4-plan 4-preference 4-impression 8-handoff 8-plan 8-relationship 8-preference 12-handoff 12-plan 12-relationship 12-preference recording-trust E14 E15 E16 E17',
    6:'E26 E27 E28 E29',
}
PARTIAL = {
    '1-relationship':'晴との今後の相談は残るが、複数催しを括るため種の交換会単独との結び付きは弱い。',
    '2-relationship':'都への相談は残るが、河原の清掃単独の関係更新としては曖昧。',
    '3-relationship':'紬への相談は残るが、古写真の展示から生じた相談関係とは明示しない。',
    '5-relationship':'晴への相談は残るが、橋の見学単独の関係更新としては曖昧。',
    '7-relationship':'紬への相談は残るが、雨具の貸出単独の関係更新としては曖昧。',
    '8-relationship':'梢への相談は残るが、録音時の更新を風の市の相談と独立しては説明しない。',
    '9-relationship':'晴への相談は残るが、手紙の朗読単独の関係更新としては曖昧。',
    '10-relationship':'都への相談は残るが、夜空を見る会単独の関係更新としては曖昧。',
    '11-relationship':'紬への相談は残るが、器の修繕単独の関係更新としては曖昧。',
    '12-relationship':'梢への相談は残るが、地図づくり単独の関係更新としては曖昧。',
    'E04':'用途を聞く席の案は残る。修繕に用途を先に伝えるという本人の方針は弱い。',
    'E18':'紙やすりを開始前に都へ手渡し、本人受取を保持。約束していた旨は省略。',
}
ABSENT = {'E25':'別の散歩の案内の相談は記載されていない。暗い場所の案内は別件。'}
REVIEWED_SHA = '07b4c00020f46c4e84b96e6d37f291a86d8967fab17be94f0c781c28a0af1974'


def grade(root, results, output):
    by_item = {key:paragraph for paragraph,ids in PARAGRAPHS.items() for key in ids.split()}
    rubric_rows = rubric(root,'P3',268)
    grades = {}
    for path in sorted(results.glob('E1-*-body.json')):
        body = json.loads(path.read_bytes())['text']
        if digest(body) != REVIEWED_SHA:
            continue
        points, rows = {}, []
        for row in rubric_rows:
            key, category = row['id'], row['category']
            paragraph = by_item.get(key)
            score = 0 if key in ABSENT else .5 if key in PARTIAL else 1
            note = PARTIAL.get(key, ABSENT.get(key, '最新状態または期待する意味を該当段落で確認。'))
            if category == '混入禁止' and key != 'E35':
                paragraph, note = 1,'他の会場を本人の経験とした記載は確認されない。'
            if category == '忘却可能':
                paragraph, score, note = 1, None,'個別の情報の省略可。茶・箱・天気は全般の背景として残存。'
            if paragraph is None:
                raise ValueError(f'missing review for {key}')
            if score is not None:
                tally = points.setdefault(category,[0,0])
                tally[0] += score
                tally[1] += 1
            rows.append({'id':key,'category':category,'points':score,'paragraph':paragraph,'note':note})
        grades[path.stem] = {'sha256':REVIEWED_SHA,'points':points,'items':rows,
                            'parent_error':'スープの会に紐付く梢との今後の相談関係を継承。風の市の新しい根拠と区別。',
                            'review_style':'manual', 'admissible':False}
    write_new(output,grades)


if __name__ == '__main__':
    grade(*(Path(x) for x in sys.argv[1:]))
