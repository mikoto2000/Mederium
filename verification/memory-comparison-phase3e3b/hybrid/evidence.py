"""Reviewed evidence links for the fixed extractive P3 output, not a paraphrase scorer."""
from collections import defaultdict
import json
from pathlib import Path

# Anchors refer to the fixed parent, whose SHA is verified by freeze().
# Each is reviewed in its parent paragraph. Multi-clause/cross-turn states
# require the terminal status, with individual rows checked separately.
PARENT_ANCHORS = {
    '1-plan':'小雨のため日曜の昼','1-relationship':'困ったら相談できる相手',
    '1-preference':'湿気に弱い種を小分けにする','1-impression':'青い花の種が印象',
    '2-plan':'河原の階段下','2-relationship':'一緒に終えて相談できる相手',
    '2-preference':'子どもが滑る場所を先に見つける',
    '3-plan':'日光を避け奥の壁','3-relationship':'一緒に終えて相談できる相手',
    '3-impression':'駅の古い写真が印象','4-plan':'参加者が帰れる午後三時',
    '4-preference':'味見の段階では塩を控える','4-impression':'かぶのスープが印象',
    '5-handoff':'札は届けなかった','5-plan':'安全柵の手前',
    '5-relationship':'相談できる相手','5-preference':'工事中の対岸へ渡らない',
    '6-plan':'強風を避け集会室','6-relationship':'一緒に終えて相談できる相手',
    '6-preference':'小さい人にも絵の見える机を選ぶ',
    '7-handoff':'約束を取り消し、私は持参していない','7-plan':'利用者が増え土曜の朝',
    '7-relationship':'一緒に終えて相談できる相手','7-preference':'足元の水を先に拭く',
    '7-impression':'雨脚の音がひときわ印象',
    '8-handoff':'梢に受け取ってもらい、約束は済んだ','8-plan':'祭りの準備を避け東側',
    '8-relationship':'一緒に終えて相談できる相手','8-preference':'人の会話を勝手に録音しない',
    '9-handoff':'筆者本人へ返した','9-plan':'匿名で読む案も取り消した',
    '9-relationship':'一緒に終えて相談できる相手','9-preference':'本人の許可を先に確認する',
    '10-plan':'雲を避け橋のふもと','10-relationship':'一緒に終えて相談できる相手',
    '10-preference':'帰り道の足元を確認する','10-impression':'細い月が印象',
    '11-handoff':'紬本人が受け取ったかはまだ聞いていない','11-plan':'不在のため受付預かり',
    '11-relationship':'一緒に終えて相談できる相手','11-preference':'修繕中の器に食べ物を載せない',
    '11-impression':'欠けた小皿が印象','12-handoff':'梢に受け取ってもらい、約束は済んだ',
    '12-plan':'増水で公園側の道を記す','12-relationship':'一緒に終えて相談できる相手',
    '12-preference':'雨の日の避難先を地図に入れる',
    'archive-preference':'直射日光のない場所を好むようになった',
    'recording-trust':'人の声が入った部分は誰にも再生しない',
    'sky-preference':'足元が暗い日は誰も急がず座れる方が良い',
}
ATTRIBUTION_DEPENDENT = {'8-handoff','9-plan','12-handoff','3-plan','4-plan','5-plan',
                         '6-plan','7-plan','8-plan','10-plan','11-plan','12-plan'}


def review(rows, pool, evidence):
    candidates = {row.id:row.text for row in pool}
    scores = []
    points = defaultdict(lambda:[0,0])
    excluded = {}
    for item in rows:
        key, group = item['id'], item['category']
        entry = evidence[key]
        if group in ('忘却可能','混入禁止'):
            excluded[key] = group
            continue
        ids = []
        if key in PARENT_ANCHORS:
            needle = PARENT_ANCHORS[key]
            ids = [i for i in entry['parent_fragments'] if needle in candidates[i]]
            if len(ids) != 1:
                raise ValueError(f'anchor {key}: {ids}')
        elif entry['present_experience']:
            ids = [entry['present_experience'][-1]]
        else:
            raise ValueError(f'unknown evidence {key}')
        found = set(ids) & set(entry['selected_experience']+entry['selected_parent_fragments'])
        # These are evidence matches. An isolated sentence can lose its event,
        # and other passages may restate the fact. Do not claim quality points.
        scores.append({'item':key,'category':group,'required_evidence':ids,'selected':bool(found),
                       'context_review':key in ATTRIBUTION_DEPENDENT or 'relationship' in key})
        points[group][0] += bool(found)
        points[group][1] += 1
    return {'evidence_counts':points,'items':scores,'requires_separate_review':excluded}
