"""Isolated H1 memory replay. The active state contains only retained and pending blocks."""
from collections import Counter
from dataclasses import asdict, dataclass, replace
import json

from hybrid import Candidate, make_blocks, ratings, render, select, units, verified_bytes

SHORT, LONG = 8000, 4000
CYCLE = {'reading':(300,(114,172,226,283)), 'pressure':(386,(165,265,374))}
SOURCE = {
    'reading':('p3e-3b-300-01','82b0fffab9a51d8875d6d75f64e6691cea7e84d3eae1e33f66048fcd871308ea'),
    'pressure':('p3e-3b-pressure-386-01','b72be2ede6d77f8b301bb3178e4da6e5dd700a03e66add942d83ec647a515ad6'),
}
KEY_CATEGORIES = {'保持必須','状態更新'}
READING = (
    ('permit',(3,),False), ('location',(3,40),True), ('chairs',(15,92),True),
    ('reading',(40,),False), ('notice',(58,92),True), ('date',(113,135),True),
    ('contact',(135,),False), ('booking',(162,),True), ('notice_time',(167,),True),
    ('chair_placement',(173,),True), ('event_opening',(178,),True), ('script_offer',(184,),False),
    ('finish_return',(193,),True), ('revised_reading',(184,206),True),
    ('reading_fulfilled',(206,231),True), ('next_unscheduled',(255,),True),
    ('east_again',(272,),True), ('poetry_preference',(290,),False),
)
PRESSURE_RUBRIC = '0c981b274b5153da80af3c85701256d855001506012fc38846c262834b6482b3'
GAP_SHA = '48396b751d07ab77a0650730a2c42f21c25b4c865e0f36edc6499e6c92f4d3dc'
RESTATEMENTS = {'1-handoff':(191,), '2-handoff':(173,)}


@dataclass(frozen=True)
class Memory:
    turn: int = 0
    frontier: int = 0
    revision: int = 0
    short: tuple = ()
    long: tuple = ()


@dataclass(frozen=True)
class Pending:
    turns: tuple
    pool: tuple
    before: Memory


def experience(turn, text):
    block, = make_blocks([{'turn':turn,'text':text}])
    return Candidate(f'E{turn:03}',turn,0,block.text,False)


def remember(state, text):
    turn = state.turn + 1
    return replace(state, turn=turn, short=state.short+(experience(turn,text),))


def job(state, short=SHORT):
    counts = [units(row.text) for row in state.short]
    balance = sum(counts)
    if balance < short:
        return None
    prefix = 0
    while balance > short//2:
        balance -= counts[prefix]
        prefix += 1
    selected = state.short[:prefix]
    return Pending(tuple(row.turn for row in selected), state.long+selected, state)


def apply(state, pending, selected, limit):
    if state != pending.before or pending.turns[0] != state.frontier+1:
        raise ValueError('invalid frontier')
    if len({row.id for row in selected})!=len(selected) or any(row not in pending.pool for row in selected):
        raise ValueError('selection outside current input')
    body = render(selected)
    if not body or units(body)>limit:
        raise ValueError('invalid final capacity')
    long = tuple(replace(row,parent=True) for row in sorted(selected,key=lambda v:v.turn))
    if render(long)!=body:
        raise ValueError('render changed on retention')
    return Memory(state.turn,pending.turns[-1],state.revision+1,state.short[len(pending.turns):],long)


def commit(state,pending,raw,limit=LONG):
    scores = ratings(raw,pending.pool)
    selected = select(pending.pool,'H1',scores,budget=limit)
    return apply(state,pending,selected,limit)


def snapshot(state):
    body = render(state.long)
    return {'turn':state.turn,'frontier':state.frontier,'revision':state.revision,
            'short_units':sum(units(row.text) for row in state.short),'long_units':units(body),'body':body,
            'short': [asdict(row) for row in state.short],'long':[asdict(row) for row in state.long]}


def load_state(data):
    state = Memory(data['turn'],data['frontier'],data['revision'],
                   tuple(Candidate(**row) for row in data['short']),
                   tuple(Candidate(**row) for row in data['long']))
    if (snapshot(state)!=data or not 0<=state.frontier<=state.turn
            or [row.turn for row in state.short]!=list(range(state.frontier+1,state.turn+1))
            or len({row.id for row in state.long})!=len(state.long)
            or any(row.id!=f'E{row.turn:03}' or row.part!=0 for row in state.short+state.long)
            or any(not row.parent or not 1<=row.turn<=state.frontier for row in state.long)
            or any(row.parent for row in state.short)):
        raise ValueError('inconsistent persisted state')
    return state


def materials(root, name):
    folder, sha = SOURCE[name]
    path = root/folder
    rows = [json.loads(line) for line in verified_bytes(path/'full-series.jsonl',sha).splitlines()]
    if [row['turn'] for row in rows]!=list(range(1,CYCLE[name][0]+1)):
        raise ValueError('source range changed')
    if name=='reading':
        scoring = [dict(id=key,source=turns,category='状態更新' if update else '保持必須')
                   for key,turns,update in READING]
    else:
        original = json.loads(verified_bytes(path/'SCORING_RESULTS.json', PRESSURE_RUBRIC))['items']
        gap_path = path/'rubric-source-check.json'
        gaps = json.loads(verified_bytes(gap_path, GAP_SHA))
        if len(gaps)!=9 or len(original)!=157:
            raise ValueError('pressure rubric changed')
        scoring = [dict(id=row['item'],source=row['source'],category=row['category'],
                        gap=row['item'] in gaps, restated=RESTATEMENTS.get(row['item'],()))
                   for row in original]
    return [row['text'] for row in rows],scoring


def score(rows, available, as_of):
    scored = []
    for item in rows:
        sources = item['source']
        anchor = max(sources)
        surviving = sorted(set(sources)&available)
        restated = sorted(set(item.get('restated',()))&available)
        if item.get('gap') or anchor>as_of or item['category']=='混入禁止':
            grade = None
        elif anchor in available or restated:
            grade = 1
        else:
            grade = .5 if surviving else 0
        scored.append({**item,'linked_turns':surviving,'linked_restatements':restated,'grade':grade})
    return scored


def category_points(rows, only=None):
    bins = {k:[0,0] for k in sorted(KEY_CATEGORIES)}
    for row in rows:
        if row['category'] in bins and row['grade'] is not None and (only is None or row['id'] in only):
            value = bins[row['category']]
            value[0] += row['grade']
            value[1] += 1
    return bins


def quality(name, rows, state, pending):
    source = {row.turn for row in pending.pool}
    after = {row.turn for row in state.long}
    before = score(rows,source,state.frontier)
    eligible = {row['id'] for row in before if row['grade']==1}
    long = score(rows,after,state.frontier)
    combined = score(rows,after|{row.turn for row in state.short},state.turn)
    reach = category_points(long,eligible)
    all_time = category_points(long)
    gate = all(not possible or got/possible>=minimum
               for report in (reach,all_time)
               for (got,possible),minimum in zip(
                   (report['保持必須'],report['状態更新']),(.90,.85)))
    if name=='reading':
        common = [x for x in long if x['grade'] is not None and max(x['source'])<=min(state.frontier,220)]
        gate = gate and sum(x['grade'] for x in common)>=len(common)-.5
    critical = ({'notice','chairs','revised_reading','reading_fulfilled'} if name=='reading'
                else {'E14','E18','E22'})
    gate = gate and all(x['grade']==1 for x in long if x['id'] in critical and x['id'] in eligible)
    return {'reachability': before,'reachable_ids':sorted(eligible),'long':long,'combined':combined,
            'input_reachable_points':reach,'cumulative_long_points':all_time,
            'combined_points':category_points(combined),'gate':gate}


def turnover(pending, kept, scores=None):
    retained = {row.id for row in kept}
    groups = {
        'old_kept':[row for row in pending.pool if row.parent and row.id in retained],
        'new_kept':[row for row in pending.pool if not row.parent and row.id in retained],
        'old_dropped':[row for row in pending.pool if row.parent and row.id not in retained],
        'new_dropped':[row for row in pending.pool if not row.parent and row.id not in retained],
    }
    result = {name:{'count':len(rows),'units':units(render(rows)),'ids':[row.id for row in rows]}
              for name,rows in groups.items()}
    result['capacity_by_importance'] = {level:units(render([r for r in pending.pool if scores[r.id]==level]))
                                        for level in range(1,6)} if scores else None
    result['importance_counts'] = dict(Counter(scores.values())) if scores else None
    result['age_turns'] = sorted(pending.before.turn-row.turn for row in kept)
    return result
