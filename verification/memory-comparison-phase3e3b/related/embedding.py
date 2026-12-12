"""Local-only EmbeddingGemma 2 Text adapter with a pinned semantic cache key."""
import hashlib
import json
from pathlib import Path
from time import perf_counter

import numpy as np

REVISION = "9be6e8b90982095dc05c2bd162e4b954ee4dbac7"
MODEL_SHA = "2d079ee2f6f066b1f368e8d7c819f55214eaef1d0513b312321901f30ab286fb"
PREFIX = "task: sentence similarity | query: "
SPEC = {"model":"litert-community/embeddinggemma-2-text-270m-litert-lm","revision":REVISION,
        "sha256":MODEL_SHA,"tokenizer":"embedded in pinned model","runtime":"litert-lm-api==0.20.1",
        "dimension":768,"normalization":"float32-l2","prefix":PREFIX,
        "backend":"CPU","threads":4,"max_input_tokens":8192,"overflow":"ERROR","batch_size":16}

def cache_key(spec, text):
    payload=json.dumps([spec,text],ensure_ascii=False,sort_keys=True).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()

def verify_model(path, expected):
    with Path(path).open("rb") as stream:
        if hashlib.file_digest(stream,"sha256").hexdigest()!=expected:
            raise ValueError("Model SHA-256 mismatch")

def normalize_vectors(values, width):
    a=np.asarray(values,dtype=np.float32)
    if a.ndim!=2 or a.shape[1]!=width or not np.isfinite(a).all():
        raise ValueError("Invalid embedding shape or non-finite value")
    norms=np.linalg.norm(a,axis=1,keepdims=True)
    if np.any(norms<=0) or not np.isfinite(norms).all():
        raise ValueError("Invalid embedding norm")
    return a/norms

def input_text(block):
    return PREFIX+(f"{block.speaker}: " if block.speaker else "")+block.text

class Gemma:
    def __init__(self, path, runtime_cache):
        verify_model(path,MODEL_SHA)
        import litert_lm as lm
        from importlib.metadata import version
        if version("litert-lm-api")!="0.20.1":
            raise RuntimeError("Unsupported LiteRT-LM API version")
        started=perf_counter()
        runtime_cache.mkdir(exist_ok=True)
        self.engine=lm.EmbeddingEngine(str(path.resolve()),backend=lm.Backend.CPU(thread_count=4),
                                        cache_dir=str(runtime_cache.resolve()),max_input_length=8192)
        self.load_s=perf_counter()-started
        self.options=lm.EmbeddingOptions(normalize=True,output_size=768,
                                        input_overflow_strategy=lm.InputOverflowStrategy.ERROR)
        self.cache={}
        self.miss=0
        self.hit=0
        self.inferences=[]

    def compute(self, inputs, use_batch=True):
        start=perf_counter()
        responses=(self.engine.compute_embedding_batch(inputs,self.options) if use_batch else
                   [self.engine.compute_embedding(item,self.options) for item in inputs])
        values=normalize_vectors([r.embedding for r in responses],768)
        self.inferences.append({"n":len(inputs),"seconds":perf_counter()-start,"batch":use_batch})
        return values

    def get(self, blocks):
        if not blocks:
            return np.empty((0,768),dtype=np.float32)
        keys=[(cache_key(SPEC,text),text) for text in map(input_text,blocks)]
        missing={}
        for k,text in keys:
            if k not in self.cache:
                missing.setdefault(k,text)
        self.miss+=len(missing)
        self.hit+=len(keys)-len(missing)
        short=[row for row in missing.items() if len(row[1].encode("utf-8"))<=1500]
        long=[row for row in missing.items() if len(row[1].encode("utf-8"))>1500]
        windows=[short[i:i+16] for i in range(0,len(short),16)]+[[row] for row in long]
        for window in windows:
            vectors=self.compute([text for _,text in window],use_batch=len(window)>1)
            for (key,_),value in zip(window,vectors):
                self.cache[key]=value.copy()
        return np.stack([self.cache[key] for key,_ in keys])

    def close(self):
        self.engine.close()
