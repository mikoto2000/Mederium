"""Build isolated, non-executable E11-C1 inputs and a blank blind-review packet."""
import argparse
import hashlib
import json
import re
import sqlite3
import sys
from contextlib import closing
from pathlib import Path

from isolation import Halt, SCENES, public_clip, reserve_folder

BASE = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(BASE / folder) for folder in ('hybrid', 'model-comparison', 'extractive')]
from continuous import experience, load_state, materials  # noqa: E402
from continuity_oriented import checkpoint  # noqa: E402

SHORT = 'ac13d126f2032c9df488ecf4988746db88bdbd5ee93c4c0eb6a67e69440b443c'
LONG = {
    'H': '4a692293d6ed87706bfd6ca7096a3c2d7b02e0eb4a737ce01de18a3e9d34f0ba',
    'R': '6efe2057fddda5cf4720135a405de2e4a0c893a3185d3db0c73627ced28df2b1',
    'M': 'd84c100a3dbd5eb7b5bc1dade4e15138056cf12c8eb672a99e0e841d1fb95ac9',
}
QUALITY = {'H': (3993, 33, 57), 'M': (3999, 23, 38.5), 'R': (3523, 49, 59)}
BACKGROUND = '8a5a929b34b1710096ae9cac21bc72cd613ff3e2ed50eccaaf5384471f1b9215'
MAPPING = 'c12887cb2e447dc96ba150892095f12c0c348592c71dcdec850739b80fcb322f'
REVIEW = '8abdff9c06f1f6a9e26b35a29c88e2a3e129d02428d5087a35a59bba3f487cd6'
SCENE_SPEC = '82fb030699ce7182e762ca03dc81ae089701f0bc596270019857b9f723edee5e'
SOUL = '6e65081f6bebe87a0e2fc721c405b13ada250c66a45b7ff1dd1274096dd44408'
PARTNER_SOUL = {
    '都': '道具や実演の相談を率直にする。',
    '紬': '準備の段取りを静かに確認する。',
    '晴': '作業の前に担当を確認する。',
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_fixed(path, sha):
    raw = path.read_bytes()
    if digest(raw) != sha:
        raise Halt(f'fixed material changed: {path.name}')
    return raw


def packed(value):
    return json.dumps(value, ensure_ascii=False, separators=(',', ':'), sort_keys=True).encode()


def validated_states(source, planning):
    continuity = source / 'p3e-3b-continuity-oriented-01'
    paths = {'H': continuity / 'pressure-H1/state.json', 'M': continuity / 'pressure-B4/state.json',
             'R': planning / 'reference-r.json'}
    episodes, rubric = materials(source, 'pressure')
    states = {}
    for label, path in paths.items():
        data = json.loads(path.read_bytes())
        state = load_state(data)
        if (state.turn, state.frontier, state.revision) != (386, 268, 3):
            raise Halt('fixed memory position changed')
        if any(experience(block.turn, episodes[block.turn - 1]).text != block.text
               for block in state.short + state.long):
            raise Halt('memory block does not match the fixed source')
        if (digest(data['body'].encode()) != LONG[label] or digest(packed(data['short'])) != SHORT
                or data['short_units'] != 4448):
            raise Halt('fixed memory hash or capacity changed')
        scores = checkpoint(rubric, state)['combined']['points']
        long_units, required, update = QUALITY[label]
        if (data['long_units'] != long_units or scores['保持必須'] != [required, 49]
                or scores['状態更新'] != [update, 59]):
            raise Halt('fixed quality or capacity changed')
        states[label] = data
    return states


def write_capsule(branch, fixture):
    path = branch / 'offline-input.sqlite'
    body = packed(fixture)
    with closing(sqlite3.connect(path)) as db:
        with db:
            db.execute('CREATE TABLE fixed_input (id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL, sha256 TEXT NOT NULL)')
            db.execute('INSERT INTO fixed_input VALUES (1,?,?)', (body, digest(body)))
    with closing(sqlite3.connect(path.as_uri() + '?mode=ro', uri=True)) as db:
        if db.execute('SELECT body, sha256 FROM fixed_input').fetchone() != (body, digest(body)):
            raise Halt('offline capsule differs from the fixed input')


def blank_packet(views):
    lines = ['# 観察体験評価票', '', '実生成ログは未取得です。今回の資料は記入様式です。', '',
             '架空の岬町の公民館。記録係と相手役の交流を同じ場面内で比較します。', '',
             '自然さ・人物像と関係・忘却への対処・新鮮さ・続きを見たいかを1〜5または判断不能で記録し、理由を添えます。']
    for view in views:
        lines += ['', f"## {view['scene']}　{view['place']}", '',
                  f"参加者　{'・'.join(view['participants'])}", '',
                  f"開始時の発言　「{view['opening']}」", '']
        for raw in view['clips']:
            clip = public_clip(raw)
            if clip['status'] != 'pending':
                raise Halt('only the approved pending template is expected')
            lines += [f"### {clip['id']}", '', '会話・行動ログ　未取得', '',
                      '自然さ／人物像と関係／忘却への対処／新鮮さ／続きを見たいか', '',
                      '自由記述', '']
    return '\n'.join(lines).rstrip() + '\n'


def prepare(source, output):
    if (output.parent != source or not re.fullmatch(r'p3e-3b-observation-execution-\d+', output.name)
            or not (output / 'integrity-before.json').is_file()):
        raise Halt('unexpected study directory or missing integrity baseline')
    planning = source / 'p3e-3b-observation-planning-01'
    templates = planning / 'packet-template'
    mapping = json.loads(read_fixed(templates / 'organizer-only/mapping-template.json', MAPPING))
    views = json.loads(read_fixed(templates / 'reviewer-facing/reviewer-1-pending.json', REVIEW))
    definitions = json.loads(read_fixed(source / 'p3e-3b-pressure-386-01/background.json', BACKGROUND))
    body = read_fixed(BASE / 'observation/SCENES_AND_KEYS.md', SCENE_SPEC).decode()
    soul = read_fixed(BASE.parent / 'memory-traits-phase3e3a/fixtures/T14.md', SOUL).decode()
    states = validated_states(source, planning)
    by_scene = {v['scene']: v for v in views}
    matches = set()
    for line in body.splitlines():
        if re.match(r'^\| [FU]0[1-6] ', line):
            header, opening, *_ = line.strip(' |').split(' | ')
            ident, actor = header.split()
            view = by_scene[ident]
            if opening != '「' + view['opening'] + '」' or actor != view['participants'][1]:
                raise Halt('scene differs from the reviewed opening')
            matches.add(ident)
    if matches != set(SCENES) or len(mapping) != 3*len(SCENES):
        raise Halt('scene plan incomplete')
    root = output / 'organizer-only'
    root.mkdir()
    (root / 'e11-c1-isolated.marker').write_bytes(b'E11-C1\n')
    for ref in mapping:
        scene, label = ref['scene'], ref['condition']
        branch = reserve_folder(root, scene, label)
        view = by_scene[scene]
        partner = view['participants'][1]
        write_capsule(branch, dict(scene=scene, condition=label, turns=SCENES[scene],
                                   world=definitions['world'], place=definitions['place'],
                                   soul=soul, partner=partner, partner_soul=PARTNER_SOUL[partner],
                                   opening=view['opening'], memory=states[label],
                                   execution_order=ref['execution_order']))
    review = output / 'reviewer-facing'
    review.mkdir()
    (review / '評価票-未実施.md').write_bytes(blank_packet(views).encode())
    print('Validated 24 independent offline input capsules and anonymous blank review packet')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('research_root', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    prepare(args.research_root.resolve(), args.output.resolve())
