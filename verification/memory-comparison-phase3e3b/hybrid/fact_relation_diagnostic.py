"""Prioritize witnessed updates in the existing deterministic fact selector."""
from fact_extraction import arrange
from hybrid import render, select, units


def choose_related(facts, edges, *, standalone=(), budget=4000):
    def index(value):
        if type(value) is not int or not 1 <= value <= len(facts):
            raise ValueError('unknown fact ID')
        return value

    def latest_source(number):
        # Parent identifiers are serialized before new experience IDs. Within
        # the parent this is a stable order, not proof of event chronology.
        return max((source.startswith('E'), int(source[1:])) for source in facts[number-1].sources)

    links = set()
    for older, newer in edges:
        pair = index(older), index(newer)
        if pair in links or latest_source(older) >= latest_source(newer):
            # Strict forward order also rejects cycles and self-links.
            raise ValueError('duplicate or non-forward relationship')
        links.add(pair)
    starts = {older for older, _ in links}
    endpoints = ({newer for _, newer in links} | {index(n) for n in standalone}) - starts
    promoted = {facts[n-1] for n in endpoints}

    rows, originals = arrange(facts)
    ranked = sorted(rows, key=lambda row: (originals[row.id] not in promoted,
                    -originals[row.id].importance / max(1, units(row.text)), row.id))
    rank = {row.id: len(ranked)-i for i,row in enumerate(ranked)}
    kept = select(rows, 'H1', rank, budget)
    body = render(kept)
    if units(body) > budget:
        raise ValueError('invalid final capacity')
    return body, [originals[row.id] for row in kept]
