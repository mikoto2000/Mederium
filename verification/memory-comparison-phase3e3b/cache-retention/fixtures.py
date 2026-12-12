"""Fixed synthetic series and independent reference overlays."""
from dataclasses import asdict
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import sys

from extract import make_blocks, units, verified_bytes
from retention import Event

READING = "p3e-3b-300-01/full-series.jsonl"
PRESSURE = "p3e-3b-pressure-386-01/full-series.jsonl"
PREVIOUS = "p3e-3b-related-embedding-01"
PATTERNS = "ABCDEFGH"


def sha(path):
    with path.open("rb") as stream:
        from hashlib import file_digest
        return file_digest(stream, "sha256").hexdigest()


def serialize(value):
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()


def save(path, value):
    with path.open("xb") as stream:
        stream.write(serialize(value))


def read_rows(path, digest):
    return [json.loads(line) for line in verified_bytes(path, digest).splitlines()]


def synth(holdout):
    rng = Random(20261216 if holdout else 20261213)
    persons = ("澄", "律", "凪") if holdout else ("景", "灯", "梢")
    locations = ("工房", "渡し場", "中庭", "坂の踊り場", "雑貨棚", "窓辺") if holdout else (
        "離れ", "通用口", "裏庭", "石段", "休憩室", "物置")
    objects = ("織り糸", "風鈴", "折り畳み椅子", "手ぬぐい", "小さな写本", "角ざら", "苗鉢", "封蝋") if holdout else (
        "手かご", "折り尺", "巻き布", "革手袋", "石けん", "紙箱", "小ランプ", "敷き板")
    verbs = ("片付けた", "数を確認した", "受け渡しを相談した", "置き場所を確かめた", "使い方を試した",
             "しばらく様子を見た", "使う順番を話した", "傷が増えていないか調べた")
    detail = ("扉を開けると風が入り、手元の布がすこし動いた。", "通り道を空けてから、必要になったら声をかけると伝えた。",
              "次の作業までは動かさないようにして、汚れのない部分を上にした。", "後で別の人が通ったので、そのとき見たことを一言だけ伝えた。",
              "道具を戻すのは明日にして、今日は他の用事を先に済ませることにした。")
    outcomes = ("取消", "本人受取", "予定変更")
    states = {}
    for i, old in enumerate((11, 24, 39, 52, 70, 89, 127, 146, 185)):
        new = old + (25, 32, 29)[i % 3]
        person, obj, place = persons[i % 3], objects[i % 8], locations[i % 6]
        kind = outcomes[i % 3]
        states[old] = (person, f"{person}と{obj}を{place}で手渡す約束をした。場所の確認は私が担当する。")
        update = (f"{person}は{place}での{obj}の受け渡しを取り消した。私は運んでいない。",
                  f"{person}本人が{place}で{obj}を受け取った。預けただけだった状態は終了した。",
                  f"{person}から連絡が来た。{obj}の受け渡し場所は{place}から入口の机に変更した。")[i % 3]
        states[new] = (person, update)
    pairs = [{"old": old, "new": old + (25, 32, 29)[i % 3], "kind": outcomes[i % 3]}
             for i, old in enumerate((11, 24, 39, 52, 70, 89, 127, 146, 185))]
    rows = []
    for turn in range(1, 331):
        person = rng.choice(persons)
        text = f"{rng.choice(locations)}で{person}と{rng.choice(objects)}を前に{rng.choice(verbs)}。"
        if turn in states:
            person, text = states[turn]
        extra = rng.sample(detail, k=rng.choices([0, 1, 2, 3, 4], [2, 2, 4, 2, 1])[0])
        rows.append({"turn": turn, "speaker": person, "text": text + "".join(extra)})
    return rows, pairs


def trace(n, pattern, pairs, seed):
    rng = Random(seed)
    events = []

    def add(turn, targets, weight, need, actor="A"):
        events.append(Event(turn, actor, tuple(targets), weight, need))

    for t in range(31, n+1, 3):
        if pattern == "A":
            cycle = (t // 15) * 15
            target = max(1, cycle - rng.randrange(3, 14))
            add(t, [target], 1, "いま続けている作業の前回の手順を確認する")
        elif pattern == "B":
            target = rng.choice((4, 12, 18, 26))
            add(t, [target], 1, "初期から繰り返し頼りにしている手順や道具を確認する")
        elif pattern == "C":
            shift = n // 2
            anchors = (5, 12, 21, 27) if t < shift else tuple(range(shift - 12, shift - 2, 2))
            add(t, [rng.choice(anchors)], 1, "関心が移った先でよく使う段取りを確認する")
        elif pattern == "D":
            if t in range(100, n+1, 30):
                later = [p["new"] for p in pairs if p["new"] < t - 20]
                if later:
                    add(t, [rng.choice(later)], 3, "久しぶりの引き継ぎで、受け渡しや変更の状態を確認する")
            elif t % 5 == 1:
                add(t, [t - 9], 1, "直近の作業を続ける")
        elif pattern == "E":
            if n // 3 <= t <= n // 3 + 24:
                for target in range(t - 11, t - 2):
                    add(t, [target], 1, "短期の催しのため直近の記録をまとめて照合する")
            elif (t - 1) % 15 == 0:
                add(t, [rng.choice((6, 17, 22))], 2, "催しと無関係な日常の手順に戻る")
        elif pattern == "F":
            for state in pairs:
                old, new = state["old"], state["new"]
                if t in range(old + 2, min(old + 5, new)):
                    add(t, [old], 2, "更新前に引き受けの内容を確認する")
                if t in range(new + 2, new + 5) or t in range(new + 71, new + 74):
                    add(t, [old, new], 3, f"{state['kind']}と、その対象だった約束を照合する")
        elif pattern == "G":
            add(t, [rng.choice((6, 9, 18, 23)) if t % 2 == 1 else rng.randrange(1, t)], 2,
                "同じ場でAが以前の道具や手順を確認する")
            add(t, [rng.randrange(max(1, t-25), t)], 1, "同じ場でBが別の視点から確認する", "B")
        elif pattern == "H" and t in range(73, n+1, 51):
            add(t, [rng.randrange(1, t)], 2, "まれな問い合わせに過去の記録が必要になる")
    return events


def overlay(n, pairs, seed):
    rng = Random(seed)
    events = []
    for turn in range(18, n+1, 7):
        gap = rng.choice((4, 12, 24, 55, 102))
        targets = (max(1, turn-gap),)
        events.append(Event(turn, "A", targets, 1 + (gap >= 55), "会話中に以前の手順や出来事を振り返る"))
    for pair in pairs:
        for offset in (7, 53):
            now = pair["new"] + offset
            if now <= n:
                events.append(Event(now, "A", (pair["old"], pair["new"]), 3, f"{pair['kind']}の経緯を確認する"))
    return sorted(events, key=lambda event: event.turn)


def profile(rows, events):
    blocks = make_blocks(rows)
    frequencies = {}
    for event in events:
        for target in event.targets:
            frequencies[target] = frequencies.get(target, 0) + 1
    recency = [event.turn-t for event in events for t in event.targets]
    lengths = sorted(units(block.text) for block in blocks)
    return {"events": len(events), "weight": {k: sum(e.weight == k for e in events) for k in (1, 2, 3)},
            "once": sum(v == 1 for v in frequencies.values()), "repeat": sum(v > 1 for v in frequencies.values()),
            "never": len(blocks)-len(frequencies), "age_bins": [sum(lo <= x < hi for x in recency)
                    for lo, hi in ((0, 16), (16, 60), (60, 120), (120, 10000))],
            "block_units_min_median_max": [lengths[0], lengths[len(lengths)//2], lengths[-1]]}


def freeze(root, previous_manifest, destination):
    plan = json.loads(previous_manifest.read_bytes())
    labels_file = f"{PREVIOUS}/inputs/related-labels.json"
    labels = json.loads(verified_bytes(root / labels_file, plan["holdout_hashes"]["related-labels.json"]))
    named = {"reading": READING, "pressure": PRESSURE, "S6": f"{PREVIOUS}/inputs/S6.jsonl",
             "S7": f"{PREVIOUS}/inputs/S7.jsonl"}
    hashes = {READING: plan["input_hashes"][READING], PRESSURE: plan["input_hashes"][PRESSURE],
              labels_file: plan["holdout_hashes"]["related-labels.json"]}
    for name in ("S6", "S7"):
        hashes[named[name]] = plan["holdout_hashes"][f"{name}.jsonl"]
    for k in ("pressure", "pressure_gaps"):
        path = plan["rubrics"][k]
        hashes[path] = plan["input_hashes"][path]
    for path in (f"{PREVIOUS}/run-length/vectors.npz", f"{PREVIOUS}/run-length/selections.json"):
        hashes[path] = sha(root / path)

    cases, profiles = {}, {}
    for i, (name, path) in enumerate(named.items()):
        rows = read_rows(root / path, hashes[path])
        pairs = labels[name]["pairs"]
        events = overlay(len(rows), pairs, 1777 + i)
        cases[name] = {"source": path, "partition": "historical", "pairs": pairs,
                       "events": [asdict(event) for event in events]}
        profiles[name] = profile(rows, events)
    for holdout in (False, True):
        rows, pairs = synth(holdout)
        for i, pattern in enumerate(PATTERNS):
            part = "held" if holdout else "design"
            name = f"R-{pattern}-{part}"
            events = trace(len(rows), pattern, pairs, 1810 + i + 100 * holdout)
            cases[name] = {"source": f"synthetic-{part}", "partition": part, "pairs": pairs,
                           "events": [asdict(event) for event in events]}
            profiles[name] = profile(rows, events)
    destination.mkdir(exist_ok=False)
    save(destination / "cases.json", cases)
    save(destination / "profile.json", profiles)
    for part in ("design", "held"):
        save(destination / f"synthetic-{part}.json", synth(part == "held")[0])
    save(destination / "manifest.json", {
        "base": "ef1ebef47e40fd66bf49b99bb302f4fb7d294b08", "historical_hashes": hashes,
        "fixed": {p.name: sha(p) for p in sorted(destination.glob("*.json"))},
        "hyperparameters": {"short": 8000, "long": 4000, "half_life": 48,
                            "weights": [.35, .35, .15, .15], "size_exponent": .5},
        "gate": {"minimum_long_requests": 10, "minimum_gain_pp": 5, "distinct_held_patterns": 2,
                 "maximum_sparse_loss_pp": 10, "maximum_critical_loss_pp": 5,
                 "maximum_reading_coverage_loss_pp": 10, "maximum_pressure_coverage_loss_pp": 10,
                 "additional_stale_pairs_allowed": 0},
        "premature_horizon": 60, "baseline": ["B0","B1","B4","B8"],
        "capacity_sensitivity": [2000, 6000, 8000], "half_life_sensitivity": [24,96],
    })


if __name__ == "__main__":
    freeze(*(Path(item) for item in sys.argv[1:]))
