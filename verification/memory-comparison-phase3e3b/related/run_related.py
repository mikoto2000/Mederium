"""E5/E6 local experiment runner. All input and model loading is from disk."""
import argparse
from dataclasses import replace
import hashlib
import json
from pathlib import Path
from threading import Event, Thread
from time import perf_counter

import numpy as np
import psutil
from extract import Block, make_blocks, render, units, verified_bytes
from embedding import Gemma, SPEC, input_text
from related import Settings, select, trajectory, relation_metrics

VECTOR_METHODS = ("B5","B6","B9")

def dump(p,value):
    with p.open("x",encoding="utf-8") as f:
        json.dump(value,f,ensure_ascii=False,indent=2)

def digest_parts(run):
    return [{"scope":key,"hashes":[r["sha256"] for r in val] if isinstance(val,list) else [val["sha256"]],
             "links":[r["links"] for r in val] if isinstance(val,list) else val["links"],
             "groups":[r["groups"] for r in val] if isinstance(val,list) else val["groups"]}
            for key,val in run.items()]

def experiment(args):
    plan=json.loads(args.manifest.read_bytes())
    if plan["model"]!=SPEC:
        raise ValueError("Unexpected model configuration")
    inputs={k:verified_bytes(args.source/k,h) for k,h in plan["input_hashes"].items()}
    holdouts={k:verified_bytes(args.inputs/k,h) for k,h in plan["holdout_hashes"].items()}
    labels=json.loads(holdouts["related-labels.json"])
    cfg=Settings(**plan["settings"])
    args.out.mkdir(exist_ok=False)
    process=psutil.Process()
    rss=[process.memory_info().rss]
    stopped=Event()
    def sample():
        while not stopped.wait(.025):
            rss[0]=max(rss[0],process.memory_info().rss)
    monitor=Thread(target=sample,daemon=True)
    monitor.start()
    model=None
    try:
        model=Gemma(args.model,args.cache)
        rss_at_load=process.memory_info().rss
        rows_cache={}
        def rows(key):
            if key not in rows_cache:
                raw=inputs[key] if key in inputs else holdouts[key]
                value=[json.loads(line) for line in raw.splitlines()]
                assert [r["turn"] for r in value]==list(range(1,len(value)+1))
                rows_cache[key]=value
            return rows_cache[key]

        def one(blocks,method,settings):
            s=perf_counter()
            vec=model.get(blocks) if method in VECTOR_METHODS else None
            vector_s=perf_counter()-s
            picked,detail=select(blocks,method,settings,vec,budget=plan["long"])
            detail.update({"embedding_s":vector_s,"selected_count":len(picked)})
            detail["parent_kept"]=any(b.parent for b in picked)
            return picked,detail

        def work(write):
            started=perf_counter()
            out={}
            tracks={}
            def single(name,candidates,method,dataset,settings=cfg):
                scope=f"{name}-{method}"
                picked,m=one(candidates,method,settings)
                out[scope]=m|{"relations":relation_metrics(m,labels[dataset]),
                              "grouping":method in ("B7","B8","B9")}
                if write:
                    (args.out/f"{scope}.txt").write_text(render(picked),encoding="utf-8",newline="")
            for name,case in plan["single"].items():
                materials=make_blocks(rows(case["series"])[case["first"]-1:case["frontier"]])
                if case["parent"]:
                    materials.insert(0,Block(case["first"]-1,0,inputs[case["parent"]].decode("utf-8"),parent=True))
                dataset="pressure" if name in ("S1","S2","S3") else "g2" if name=="S5-G2" else "reading"
                for method in plan["methods"]:
                    single(name,materials,method,dataset)
                if name=="S3":
                    for window in plan["sensitivity"]["temporal_windows"]:
                        single(f"S3-window{window}",materials,"B7",dataset,replace(cfg,temporal_window=window))
            for name,key in plan["continuous"].items():
                blocks=make_blocks(rows(key))
                for method in plan["methods"]:
                    scope=f"{name}-{method}"
                    start=perf_counter()
                    jobs,checkpoints=trajectory(blocks,method,cfg,model.get,plan["short"],plan["long"])
                    tracks[scope]={"wall_s":perf_counter()-start,"checkpoints":checkpoints,
                                   "avg_long":sum(r["long"] for r in checkpoints)/len(checkpoints),
                                   "max_long":max(r["long"] for r in checkpoints)}
                    for job in jobs:
                        job["relations"]=relation_metrics(job,labels[name],job["frontier"])
                    out[scope]=jobs
            for name in ("S6","S7"):
                candidates=make_blocks(rows(f"{name}.jsonl"))
                assert units(render(candidates))>plan["long"]
                for method in plan["T3"]:
                    single(name,candidates,method,name)
            return out,tracks,perf_counter()-started

        main,tracks,cold=work(True)
        hits,miss,records=model.hit,model.miss,list(model.inferences)
        replay,_,warm=work(False)
        assert digest_parts(main)==digest_parts(replay)
        assert model.miss==miss
        probe=["task: sentence similarity | query: 鍵を預けた。","task: sentence similarity | query: 風が弱まった。"]
        solo=model.compute(probe,False)
        batch=model.compute(probe,True)
        overflow=False
        try:
            model.compute(["task: sentence similarity | query: "+"word "*10000])
        except RuntimeError as exc:
            message=str(exc).lower()
            if not any(s in message for s in ("token","long","length","overflow")):
                raise
            overflow=True
        assert overflow
        keys=sorted(model.cache)
        matrix=np.stack([model.cache[k] for k in keys])
        np.savez(args.out/"vectors.npz",keys=np.asarray(keys),vectors=matrix)
        dump(args.out/"timing.json",{"model_load_s":model.load_s,"load_rss_bytes":rss_at_load,"sampled_process_rss_bytes":rss[0],
             "loaded_cache_empty_work_s":cold,"loaded_cache_warm_work_s":warm,"first_hits":hits,
             "unique_embeddings":miss,"warm_hits":model.hit-hits,"embedding_batches":records,
             "batch_vs_single_absmax":float(np.max(np.abs(solo-batch))),"overflow_explicitly_rejected":overflow,
             "vector_bytes":int(matrix.nbytes),"model_bytes":args.model.stat().st_size,
             "llm_requests":0,"external_embedding_requests":0})
        dump(args.out/"selections.json",main)
        dump(args.out/"trajectories.json",tracks)
        dump(args.out/"determinism.json",digest_parts(main))
    finally:
        if model:
            model.close()
        stopped.set()
        monitor.join()

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ("manifest","source","inputs","model","cache","out"):
        parser.add_argument(name,type=Path)
    experiment(parser.parse_args())
