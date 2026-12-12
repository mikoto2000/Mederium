"""Fail-closed correlation of QA generation observations to settled executions."""
from datetime import datetime


def timestamp(value):
    if not isinstance(value, str):
        return None
    try:
        stamp = datetime.fromisoformat(value)
    except ValueError:
        return None
    return stamp if stamp.tzinfo else None


def event_key(event):
    if not isinstance(event, dict) or timestamp(event.get("t")) is None:
        return None
    counts = (event.get("input"), event.get("output"))
    if any(type(n) is not int or n < 0 for n in counts):
        return None
    finish = event.get("finish")
    if finish not in ("stop", "length", "content_filter", "error", "cancelled"):
        return None
    server_id = event.get("request_id")
    if server_id is not None and (not isinstance(server_id, str) or not server_id):
        return None
    return (event["t"], *counts, finish, server_id)


def indexes(observed, known):
    gpu = observed.get("gpu")
    active = observed.get("active")
    posts = observed.get("posts")
    rows = observed.get("finishes")
    if (type(active) is not int or active != 0 or not isinstance(gpu, list)
        or len(gpu) < 4 or any(not isinstance(sample, list) or not sample
                               or any(type(n) is not int or n != 0 for n in sample)
                               for sample in gpu)
        or type(posts) is not int or not isinstance(rows, list) or posts != len(rows)):
        return None
    seen = [event_key(row) for row in rows]
    credited = [event_key(row) for row in known.values()]
    for keys in (seen, credited):
        if None in keys or len(keys) != len(set(keys)):
            return None
        ids = [key[-1] for key in keys if key[-1] is not None]
        if len(ids) != len(set(ids)):
            return None
    return dict(zip(seen, rows)), set(credited)


def idle_window(observed, known):
    indexed = indexes(observed, known)
    return indexed is not None and indexed[0].keys() <= indexed[1]


def match_new(observed, known, execution, start, input_tokens, output_tokens):
    indexed = indexes(observed, known)
    if indexed is None or not execution or execution in known:
        return None
    rows, credited = indexed
    new = rows.keys() - credited
    if len(new) != 1:
        return None
    key, = new
    dispatch = timestamp(start)
    if (dispatch is None or timestamp(key[0]) < dispatch or key[1:3] != (input_tokens, output_tokens)
        or key[3] != "stop" or (key[-1] is not None and any(k[-1] == key[-1] for k in credited))):
        return None
    return rows[key]


def stable_counter(samples):
    if (not isinstance(samples, list) or len(samples) < 4
        or any(type(n) is not int or n < 0 for n in samples) or len(set(samples)) != 1):
        return None
    return samples[0]


def one_new_completion(before, after):
    old, new = stable_counter(before), stable_counter(after)
    return old is not None and new == old + 1

def classify_completion(observed, known, execution, start, input_tokens,
                        output_tokens, before_counter, send_intents):
    """Correlate one terminal event. Eligibility is not product acceptance."""
    active = observed.get("active")
    before = stable_counter(before_counter)
    after = stable_counter(observed.get("completed"))
    rows = observed.get("finishes")
    posts = observed.get("posts")
    if type(active) is int and active > 0:
        return "competing_requests", None
    if type(posts) is int and isinstance(rows, list) and posts > len(rows):
        return "competing_requests", None
    if before is None or after is None:
        return "unconfirmed", None
    if after > before + 1:
        return "competing_requests", None
    if after != before + 1 or active != 0 or not observed.get("gpu"):
        return "unconfirmed", None
    if (send_intents != 1 or not execution or execution in known
            or (indexed := indexes(observed, known)) is None):
        return "uncorrelated", None
    events, credited = indexed
    fresh = events.keys() - credited
    if len(fresh) > 1:
        return "competing_requests", None
    if len(fresh) != 1 or (dispatch := timestamp(start)) is None:
        return "uncorrelated", None
    key, = fresh
    if (timestamp(key[0]) < dispatch or key[1:3] != (input_tokens, output_tokens)
            or (key[-1] is not None and any(k[-1] == key[-1] for k in credited))):
        return "uncorrelated", None
    category = "confirmed_eligible" if key[3] == "stop" else "confirmed_ineligible"
    return category, events[key]
