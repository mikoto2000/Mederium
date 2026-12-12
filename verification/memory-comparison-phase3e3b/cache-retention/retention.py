"""Causal batch replay on resident-visible U3 blocks."""
from dataclasses import dataclass
from hashlib import sha256
from collections import defaultdict
import re
from time import perf_counter_ns

from extract import STATE_CUES, normalize, render, tfidf, units

POLICIES = tuple(f"B{i}" for i in range(10, 16))


@dataclass(frozen=True)
class Settings:
    short: int = 8000
    long: int = 4000
    half_life: int = 48
    weights: tuple = (.35, .35, .15, .15)
    size_exponent: float = .5


@dataclass(frozen=True)
class Event:
    turn: int
    resident: str
    targets: tuple[int, ...]
    weight: int = 1
    need: str = ""


@dataclass(frozen=True)
class History:
    count: int = 0
    last: int | None = None
    decayed: float = 0.

    def at(self, turn, half_life):
        return 0. if self.last is None else self.decayed * 2 ** (-(turn - self.last) / half_life)

    def touch(self, now, half_life):
        if self.last == now:
            return self
        return History(self.count + 1, now, self.at(now, half_life) + 1)


def composite(blocks, history, now, cfg):
    lexical = normalize(tfidf(blocks, 2)[1])
    a, b, c, d = cfg.weights
    scores = {}
    for block, feature in zip(blocks, lexical):
        record = history.get(block.key, History())
        last = record.last if record.last is not None else block.turn
        fresh = 2 ** (-(now - block.turn) / cfg.half_life)
        recent = 2 ** (-(now - last) / cfg.half_life)
        frequency = record.at(now, cfg.half_life)
        cues = sum(bool(re.search(pattern, block.text)) for pattern in STATE_CUES) / len(STATE_CUES)
        scores[block.key] = a * recent + b * frequency / (1 + frequency) + c * fresh + d * (.6 * feature + .4 * cues)
    return scores


def choose(old, new, history, now, method, cfg):
    blocks = sorted(old + new, key=lambda item: item.key)
    if not blocks:
        return []
    if method not in POLICIES or len({b.key for b in blocks}) != len(blocks):
        raise ValueError("Invalid method or duplicate provenance")
    costs = {b.key: len(b.line().encode()) + 1 for b in blocks}
    limit = cfg.long * 4 + 1
    available = [item for item in blocks if costs[item.key] <= limit]
    composite_scores = composite(blocks, history, now, cfg) if method in ("B13", "B14", "B15") else {}

    def value(item):
        record = history.get(item.key, History())
        if method == "B10":
            return record.last if record.last is not None else item.turn
        if method == "B11":
            return record.count
        if method == "B12":
            return record.at(now, cfg.half_life)
        score = composite_scores[item.key]
        if method == "B14":
            return score / (costs[item.key] / 4) ** cfg.size_exponent
        return score

    def rank(item):
        return round(value(item), 12), item.key

    kept = []
    spent = 0
    if method == "B15":
        # Only the resident's current contents and this prefix participate.
        kept = list(old)
        spent = sum(costs[b.key] for b in kept)
        if spent > limit:
            raise ValueError("Existing contents exceed the fixed capacity")
        incoming = {item.key for item in new}
        for item in sorted((item for item in available if item.key in incoming), key=rank, reverse=True):
            shortage = spent + costs[item.key] - limit
            victims = []
            reclaimed = 0
            if shortage > 0:
                for victim in sorted(kept, key=rank):
                    victims.append(victim)
                    reclaimed += costs[victim.key]
                    if reclaimed >= shortage:
                        break
            if victims and round(value(item), 12) <= round(sum(value(victim) for victim in victims), 12):
                continue
            removed = {victim.key for victim in victims}
            kept = [block for block in kept if block.key not in removed] + [item]
            spent += costs[item.key] - reclaimed
    else:
        for item in sorted(available, key=rank, reverse=True):
            if spent + costs[item.key] <= limit:
                kept.append(item)
                spent += costs[item.key]
    result = sorted(kept, key=lambda item: item.key)
    assert units(render(result)) <= cfg.long
    return result


def state_pair(available, old, new):
    if new in available:
        return "both" if old in available else "current_only"
    return "stale" if old in available else "missing"


def replay(source, events, method, cfg, resident, compare=None, timing=None):
    """Observe the current event, then compact. Offline scorer consumes records later."""
    by_turn = defaultdict(list)
    known = {b.turn for b in source}
    if [b.turn for b in source] != sorted(known) or any(b.part != 0 for b in source):
        raise ValueError("Replay requires unique U3 experience IDs")
    for event in events:
        if event.turn not in known or not event.targets or any(t not in known or t > event.turn for t in event.targets):
            raise ValueError("Reference has an absent or future source")
        if event.resident == resident:
            by_turn[event.turn].append(event)
    short, long, history = [], [], {}
    jobs, refs, checkpoints, forgotten = [], [], [], []
    short_used, frontier = 0, 0
    admission_turn = {}
    for block in source:
        now = block.turn
        short.append(block)
        short_used += units(block.text)
        if by_turn[now]:
            available = {b.turn: b for b in short + long}
            short_ids = {b.turn for b in short}
            for event in by_turn[now]:
                observed = {key for key in event.targets if key in available}
                hit = "complete" if len(observed) == len(event.targets) else "partial" if observed else "miss"
                refs.append({"turn": now, "targets": event.targets, "weight": event.weight, "hit": hit,
                             "short": sorted(observed & short_ids), "long": sorted(observed - short_ids),
                             "long_due": sorted(set(event.targets) - short_ids)})
                started = perf_counter_ns()
                for key in sorted(observed):
                    identity = available[key].key
                    history[identity] = history.get(identity, History()).touch(now, cfg.half_life)
                if timing is not None:
                    timing["reference_ns"].append(perf_counter_ns() - started)
        if short_used >= cfg.short:
            started = perf_counter_ns()
            residual, count = short_used, 0
            while residual > cfg.short // 2:
                residual -= units(short[count].text)
                count += 1
            prefix = short[:count]
            frontier = prefix[-1].turn
            replacement = (compare(sorted(long + prefix, key=lambda b: b.key), method, cfg.long)
                           if compare else choose(long, prefix, history, now, method, cfg))
            kept = {b.key for b in replacement}
            discarded = [b for b in long + prefix if b.key not in kept]
            old_ids = {b.key for b in long}
            admitted = [b for b in replacement if b.key not in old_ids]
            evicted = [b for b in long if b.key not in kept]
            retained = [b for b in replacement if b.key in old_ids]
            for entry in admitted:
                admission_turn[entry.key] = now
            for entry in discarded:
                forgotten.append({"id": entry.turn, "turn": now, "admitted": admission_turn.pop(entry.key, None)})
                history.pop(entry.key, None)
            short, long = short[count:], replacement
            payload = render(long)
            assert units(payload) <= cfg.long and kept <= old_ids | {b.key for b in prefix}
            jobs.append({"turn": now, "frontier": frontier, "from": prefix[0].turn, "before_short": short_used,
                         "after_short": residual, "long_ids": sorted(b.turn for b in replacement),
                         "hash": sha256(payload.encode()).hexdigest(), "units": units(payload),
                         "admitted": [b.turn for b in admitted], "evicted": [b.turn for b in evicted],
                         "rejected": [b.turn for b in discarded if b.key not in old_ids],
                         "retained": [b.turn for b in retained],
                         "churn_units": {key: units(render(value)) for key, value in
                                         (("admitted", admitted), ("evicted", evicted), ("retained", retained))}})
            short_used = residual
            if timing is not None:
                timing["sort_ns"].append(perf_counter_ns() - started)
        checkpoints.append({"turn": now, "short": short_used, "long": units(render(long)), "frontier": frontier,
                            "short_ids": [b.turn for b in short], "long_ids": [b.turn for b in long],
                            "history_size": len(history)})
    return {"jobs": jobs, "refs": refs, "points": checkpoints, "forgotten": forgotten,
            "final_admission_turn": {str(key[0]): value for key, value in admission_turn.items()}}
