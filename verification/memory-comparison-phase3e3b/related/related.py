"""Finite groups and direct similarity selection built on the frozen U3 extractor."""
from dataclasses import dataclass
from collections import Counter
from hashlib import sha256
from time import perf_counter
import re

import numpy as np
from extract import render, units, tfidf, similarities, normalize, STATE_CUES, select as previous

@dataclass(frozen=True)
class Settings:
    window: int=12
    temporal_window: int=3
    neighbors: int=2
    max_blocks: int=3
    group_bytes: int=3600
    weight: float=.70
    embedding_weight: float=.75

def similarity(vectors):
    a=np.asarray(vectors,dtype=np.float32)
    if a.ndim!=2 or not np.isfinite(a).all():
        raise ValueError("Malformed embedding matrix")
    result=np.clip(a@a.T,-1,1)
    np.fill_diagonal(result,0)
    return result

def clusters(blocks, method, cfg, matrix=None):
    """Return unique bounded one-hop proposals and undirected directed-top-k edges."""
    proposals, links = set(), set()
    window = cfg.temporal_window if method=="B7" else cfg.window
    for i,b in enumerate(blocks):
        related=[]
        for j,other in enumerate(blocks):
            if i==j or b.parent or other.parent:
                continue
            dist=abs(other.turn-b.turn)
            if not dist or dist>window:
                continue
            if method=="B7":
                score=1/(1+dist)
            else:
                score=float(matrix[i][j])
                if score<=0:
                    continue
            related.append((j,round(score,6),dist))
        related.sort(key=lambda item:(-item[1],item[2],blocks[item[0]].key))
        near=related[:cfg.neighbors]
        group=[i]
        for j,_,_ in near:
            links.add(tuple(sorted((i,j))))
            if len(group)<cfg.max_blocks and len(render([blocks[k] for k in group+[j]]).encode())<=cfg.group_bytes:
                group.append(j)
        # A grouped item may still appear in a different bounded star.
        proposals.add(tuple(sorted(group)))
    return sorted(proposals),sorted(links)

def select(blocks, method, cfg, vectors=None, budget=4000):
    """A vector array must already be restricted to these ordered candidate blocks."""
    begin=perf_counter()
    if list(blocks)!=sorted(blocks,key=lambda b:b.key) or len({b.key for b in blocks})!=len(blocks):
        raise ValueError("Candidates must be ordered and have unique provenance")
    if method in ("B0","B1","B2","B3","B4"):
        kept, metrics=previous(blocks,method,budget)
        return kept,metrics|{"sha256":metrics["hash"],"candidate_turns":[b.turn for b in blocks if not b.parent],
                             "selected_turns":[b.turn for b in kept if not b.parent],"links":[],"groups":[],
                             "wall_s":perf_counter()-begin}
    if not blocks:
        return [],{"sha256":sha256(b"").hexdigest(),"units":0,"candidate_turns":[],"selected_turns":[],
                   "links":[],"groups":[],"group_count":0,"wall_s":perf_counter()-begin}
    if method not in ("B5","B6","B7","B8","B9"):
        raise ValueError("Unknown method")
    vecs, raw=tfidf(blocks,2)
    importance=normalize(raw)
    if method!="B5":
        ages=normalize([b.turn for b in blocks])
        cues=[sum(bool(re.search(pattern,b.text)) for pattern in STATE_CUES)/len(STATE_CUES) for b in blocks]
        importance=[.50*r+.20*a+.30*c for r,a,c in zip(importance,ages,cues)]
    features=perf_counter()
    lexical=similarities(vecs)
    semantic=None
    if method in ("B5","B6","B9"):
        if vectors is None or len(vectors)!=len(blocks):
            raise ValueError("Missing candidate embeddings")
        semantic=similarity(vectors)
    matrix_ready=perf_counter()
    if method in ("B5","B6"):
        groups=[(i,) for i in range(len(blocks))]
        links=[]
        overlap=semantic if method=="B5" else cfg.embedding_weight*semantic+(1-cfg.embedding_weight)*np.asarray(lexical)
    else:
        groups,links=clusters(blocks,method,cfg,semantic if method=="B9" else lexical)
        # The link detector is the only difference between grouping modes.
        overlap=lexical
    grouped=perf_counter()
    remaining=list(groups)
    selected=set()
    used_groups=[]
    skipped=0
    costs=[len(block.line().encode("utf-8")) for block in blocks]
    spent=0
    closest=[0.]*len(blocks)
    while remaining:
        def rank(group):
            novel=[k for k in group if k not in selected]
            if not novel:
                return float("-inf")
            avg=sum(importance[i] for i in novel)/len(novel)
            redundant=max(closest[i] for i in novel)
            return round(cfg.weight*avg-(1-cfg.weight)*redundant,12)
        group=max(remaining,key=rank)
        remaining.remove(group)
        novel=set(group)-selected
        if not novel:
            continue
        added=sum(costs[i] for i in novel)+len(novel)-(not selected)
        if spent+added>budget*4:
            skipped+=1
            continue
        selected.update(novel)
        used_groups.append(group)
        spent+=added
        for i in range(len(blocks)):
            closest[i]=max(closest[i],max(float(overlap[i][j]) for j in novel))
    kept=[blocks[i] for i in sorted(selected)]
    payload=render(kept)
    assert len(payload.encode())==spent and units(payload)<=budget
    turns=lambda g:[blocks[i].turn for i in g if not blocks[i].parent]
    group_units=[units(render([blocks[i] for i in g])) for g in groups]
    return kept,{"sha256":sha256(payload.encode()).hexdigest(),"units":units(payload),
                "candidate_turns":turns(range(len(blocks))),"selected_turns":turns(sorted(selected)),
                "parent_kept":any(b.parent for b in kept),
                "links":[turns(g) for g in links],"groups":[turns(g) for g in groups],
                "used_groups":[turns(g) for g in used_groups],"group_count":len(groups),
                "group_max_units":max(group_units),"group_mean_units":sum(group_units)/len(group_units),
                "chosen_multigroup_count":sum(len(g)>1 for g in used_groups),
                "charged_group_units":sum(units(render([blocks[i] for i in g])) for g in used_groups),
                "skipped_over_budget":skipped,"features_s":features-begin,"similarity_s":matrix_ready-features,
                "group_s":grouped-matrix_ready,"select_s":perf_counter()-grouped,"wall_s":perf_counter()-begin}

def trajectory(source,method,cfg,vectorize=None,short_limit=8000,budget=4000):
    short,long,jobs,checkpoints=[],[],[],[]
    usage,frontier=0,0
    for b in source:
        short.append(b)
        usage+=units(b.text)
        if usage>=short_limit:
            remaining,size=usage,0
            while remaining>short_limit//2:
                remaining-=units(short[size].text)
                size+=1
            prefix=short[:size]
            candidates=long+prefix
            stamp=perf_counter()
            vectors=vectorize(candidates) if method in ("B5","B6","B9") else None
            embedding_s=perf_counter()-stamp
            new,result=select(candidates,method,cfg,vectors,budget=budget)
            assert set(new)<=set(candidates)
            frontier=prefix[-1].turn
            jobs.append(dict(result,turn=b.turn,frontier=frontier,first=prefix[0].turn,embedding_s=embedding_s))
            long,short,usage=new,short[size:],remaining
        checkpoints.append({"turn":b.turn,"frontier":frontier,"short":usage,"long":units(render(long)),
                            "long_ids":[x.key for x in long],"short_ids":[x.key for x in short]})
    return jobs,checkpoints

def relation_metrics(result, labels, horizon=None):
    available, kept=set(result["candidate_turns"]),set(result["selected_turns"])
    grouped={tuple(sorted((a,b))) for g in result["groups"] for a in g for b in g if a<b}
    linked={tuple(g) for g in result["links"]}
    positive=[r for r in labels["pairs"] if horizon is None or r["new"]<=horizon]
    negative=[tuple(sorted(pair)) for pair in labels["negative"] if (horizon is None or max(pair)<=horizon)]
    rows=[]
    for r in positive:
        a,b=r["old"],r["new"]
        key=tuple(sorted((a,b)))
        rows.append(dict(r,eligible={a,b}<=available,detected=key in linked,grouped=key in grouped,
                         both={a,b}<=kept,stale=a in kept and b not in kept,latest=b in kept))
    kinds=Counter(r["kind"] for r in rows if r["stale"])
    return {"total":len(rows),"eligible":sum(r["eligible"] for r in rows),
            "links":sum(r["detected"] for r in rows),"grouped":sum(r["grouped"] for r in rows),
            "both":sum(r["both"] for r in rows),"stale":sum(r["stale"] for r in rows),
            "latest":sum(r["latest"] for r in rows),"stale_by_kind":dict(kinds),
            "negative_eligible":sum(set(p)<=available for p in negative),
            "negative_grouped":sum(p in grouped for p in negative),
            "negative_linked":sum(p in linked for p in negative),"items":rows}
