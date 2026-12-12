"""Offline extractive experiment. Only caller-supplied resident-visible material is read."""
from collections import Counter, defaultdict
from dataclasses import dataclass
from hashlib import sha256
import math
import re
from time import perf_counter_ns
import unicodedata

METHODS = ("B0", "B1", "B2", "B3", "B4")
STATE_CUES = (
    r"約束|引き受け|引受",
    r"受け取|受け渡|渡し|届け|預け|未確認|完了|履行",
    r"取り消|取消|中止|変更|延期|取りやめ|未定",
    r"相談|助け|協力|信頼",
    r"好む|好き|苦手|大切|習慣",
)

@dataclass(frozen=True)
class Block:
    turn: int
    part: int
    text: str
    speaker: str | None = None
    parent: bool = False

    @property
    def key(self):
        return self.turn, self.part

    def line(self):
        label = f"旧要約〜{self.turn}" if self.parent else f"{self.turn}.{self.part}"
        return f"[{label}]" + (f"{self.speaker}: " if self.speaker else " ") + self.text

def verified_bytes(path, expected):
    raw = path.read_bytes()
    if sha256(raw).hexdigest() != expected:
        raise ValueError(f"Hash mismatch: {path.name}")
    return raw

def units(text):
    return (len(text.encode("utf-8")) + 3) // 4

def make_blocks(rows, granularity="U3"):
    result = []
    for row in rows:
        events = row["events"] if "events" in row else [row]
        turn = row["turn"]
        if granularity == "U3":
            if len(events) == 1:
                event, = events
                result.append(Block(turn, 0, event["text"], event.get("speaker")))
            elif events:
                combined = "\n".join(
                    (f'{event["speaker"]}: ' if event.get("speaker") else "") + event["text"]
                    for event in events
                )
                result.append(Block(turn, 0, combined))
            continue
        part = 0
        for event in events:
            text = event["text"]
            sentences = re.split(r"(?<=[。！？!?])(?=[^」』）])", text) if granularity == "U1" else [text]
            for sentence in filter(None, sentences):
                result.append(Block(turn, part, sentence, event.get("speaker")))
                part += 1
    return result

def render(blocks):
    return "\n".join(b.line() for b in sorted(blocks, key=lambda b: b.key))

def features(text, n):
    normalized = unicodedata.normalize("NFKC", text).casefold()
    counter = Counter()
    for word in re.findall(r"[^\W_]+", normalized):
        counter.update(word[i:i+n] for i in range(max(1, len(word)-n+1)))
    return counter

def tfidf(blocks, n):
    docs = [features(b.text, n) for b in blocks]
    df = Counter()
    for doc in docs:
        df.update(doc.keys())
    idf = {term: 1 + math.log((len(docs)+1)/(freq+1)) for term, freq in df.items()}
    vectors, importance = [], []
    for doc in docs:
        weights = {k: (1+math.log(v))*idf[k] for k, v in doc.items()}
        norm = math.sqrt(sum(w*w for w in weights.values()))
        vectors.append({k:v/norm for k,v in weights.items()} if norm else {})
        count = sum(doc.values())
        importance.append(sum(idf[k]*v for k,v in doc.items())/count if count else 0.)
    return vectors, importance

def similarities(vectors):
    matrix = [[0.]*len(vectors) for _ in vectors]
    index = defaultdict(list)
    for row, vector in enumerate(vectors):
        for key, value in vector.items():
            for other, weight in index[key]:
                matrix[row][other] += value*weight
                matrix[other][row] += value*weight
            index[key].append((row, value))
    return matrix

def textrank(matrix):
    n = len(matrix)
    graph = [[(j,w) for j,w in enumerate(row) if w>=.12] for row in matrix]
    sums = [sum(w for _,w in row) for row in graph]
    rank = [1/n]*n
    for _ in range(80):
        base = (.15 + .85*sum(v for v,s in zip(rank,sums) if not s))/n
        step = [base]*n
        for i, edges in enumerate(graph):
            for j, weight in edges:
                step[j] += .85*rank[i]*weight/sums[i]
        if sum(abs(a-b) for a,b in zip(rank,step)) < 1e-9:
            return step
        rank = step
    return rank

def normalize(values):
    lower, upper = min(values), max(values)
    return [(value-lower)/(upper-lower) if upper>lower else 0. for value in values]

def select(blocks, method, budget, ngram=2, weight=.70):
    blocks = sorted(blocks, key=lambda b:b.key)
    if method not in METHODS or budget < 0 or not 0 <= weight <= 1 or ngram < 1:
        raise ValueError("invalid experiment setting")
    if len({b.key for b in blocks})!=len(blocks):
        raise ValueError("duplicate block identity")
    start = perf_counter_ns()
    costs = [len(b.line().encode("utf-8")) for b in blocks]
    available = [i for i,cost in enumerate(costs) if cost<=budget*4]
    vectors, relevance = tfidf(blocks, ngram) if blocks and method!="B0" else ([], [0.]*len(blocks))
    after_features = perf_counter_ns()
    matrix = similarities(vectors) if method in ("B2","B3","B4") and blocks else []
    after_similarity = perf_counter_ns()
    if method=="B2" and blocks:
        relevance = textrank(matrix)
    if method in ("B3","B4") and blocks:
        relevance = normalize(relevance)
    if method=="B4" and blocks:
        ages = normalize([b.turn for b in blocks])
        cues = [sum(bool(re.search(pattern,b.text)) for pattern in STATE_CUES)/len(STATE_CUES) for b in blocks]
        relevance = [.50*r+.20*a+.30*c for r,a,c in zip(relevance, ages, cues)]
    kept = []
    consumed = 0
    similarity_to_kept = [0.]*len(blocks)
    while available:
        if method=="B0":
            index = available[-1]
        elif method in ("B3","B4"):
            index = max(available,key=lambda i:(round(weight*relevance[i]-(1-weight)*similarity_to_kept[i],12),-i))
        else:
            index = max(available,key=lambda i:(round(relevance[i],12),-i))
        available.remove(index)
        cost = costs[index] + bool(kept)
        if consumed+cost<=budget*4:
            kept.append(index)
            consumed += cost
            if method in ("B3","B4"):
                for i in available:
                    similarity_to_kept[i] = max(similarity_to_kept[i],matrix[index][i])
    selected = [blocks[i] for i in sorted(kept)]
    output = render(selected)
    assert len(output.encode("utf-8"))==consumed and units(output)<=budget
    return selected, {
        "candidate_blocks":len(blocks), "kept_count":len(selected), "forgotten_count":len(blocks)-len(selected),
        "oversized":[{"id":b.key,"units":(cost+3)//4} for b,cost in zip(blocks,costs) if cost>budget*4],
        "units":units(output), "hash":sha256(output.encode("utf-8")).hexdigest(),
        "features_ms":(after_features-start)/1e6, "similarity_ms":(after_similarity-after_features)/1e6,
        "selection_ms":(perf_counter_ns()-after_similarity)/1e6,
    }

def batches(source, method, short_limit, long_limit):
    if short_limit<=0 or long_limit<0:
        raise ValueError("invalid capacity")
    short, long = [], []
    jobs, checkpoints = [], []
    short_used, frontier = 0, 0
    for block in source:
        short.append(block)
        short_used += units(block.text)
        if short_used >= short_limit:
            residual, count = short_used, 0
            while residual > short_limit//2:
                residual -= units(short[count].text)
                count += 1
            prefix = short[:count]
            previous = {b.key for b in long}
            replacement, metrics = select(long + prefix,method,long_limit)
            assert all(b.key in previous or prefix[0].turn<=b.turn<=prefix[-1].turn for b in replacement)
            frontier = prefix[-1].turn
            jobs.append(dict(metrics, turn=block.turn, frontier=frontier, before_short=short_used,
                             after_short=residual, kept=[b.key for b in replacement], **{"from":prefix[0].turn}))
            short, long, short_used = short[count:], replacement, residual
        checkpoints.append({"turn":block.turn,"frontier":frontier,"short":short_used,
                            "long":units(render(long)), "long_ids":[b.key for b in long],
                            "short_ids":[b.key for b in short]})
    return jobs, checkpoints, long
