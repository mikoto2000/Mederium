"""Run fixed offline cohorts. Example: python -B run.py manifest.json SOURCE_DIR NEW_OUTPUT_DIR."""
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter_ns
import tracemalloc

from extract import Block, batches, make_blocks, render, select, verified_bytes

def write_json(path, data):
    with path.open("x", encoding="utf-8") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)

def measure(operation, fingerprint):
    times = []
    signatures = set()
    for _ in range(3):
        start = perf_counter_ns()
        result = operation()
        times.append((perf_counter_ns()-start)/1e6)
        signatures.add(fingerprint(result))
    assert len(signatures)==1
    tracemalloc.start()
    try:
        traced = operation()
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()
    assert fingerprint(traced) in signatures
    return result, {"wall_ms_runs":times,"wall_ms_median":median(times),
                    "peak_python_bytes":peak,"repeat_sha256":signatures.pop()}

def trace_hash(result):
    jobs, checkpoints, _ = result
    return sha256(json.dumps([[j["hash"] for j in jobs], checkpoints],sort_keys=True).encode()).hexdigest()

def load_series(raw):
    rows = [json.loads(line) for line in raw.splitlines()]
    if [r["turn"] for r in rows]!=list(range(1,len(rows)+1)):
        raise ValueError("Nonconsecutive synthetic turn fixture")
    return rows

def run(manifest, source, out):
    plan = json.loads(manifest.read_bytes())
    data = {k:verified_bytes(source/k,h) for k,h in plan["inputs"].items()}
    out.mkdir(exist_ok=False)
    runs = []
    def single(name, method, setup, sensitivity=False):
        case = plan["single"][name]
        series = load_series(data[case["series"]])
        blocks = make_blocks(series[case["first"]-1:case["frontier"]],setup["unit"])
        if case["parent"]:
            blocks.insert(0,Block(case["first"]-1,0,data[case["parent"]].decode("utf-8"),parent=True))
        operation = lambda:select(blocks,method,setup["budget"],plan["ngram"],setup["weight"])
        (selected, metrics), timing = measure(operation, lambda r:r[1]["hash"])
        out_id = str(len(runs)).zfill(3)
        (out/f"{out_id}.txt").write_text(render(selected),encoding="utf-8",newline="")
        runs.append(dict(case,**metrics,**timing,case=name,method=method,setup=setup,output_id=out_id,
                         kept=[b.key for b in selected],sensitivity=sensitivity))
    long_limit = plan["capacity"]["long"]
    for name in plan["single"]:
        for method in plan["methods"]:
            single(name,method,{"unit":plan["unit"],"budget":long_limit,"weight":plan["weight"]})
    primaries = len(runs)
    for setup in plan["sensitivity"]:
        for name in plan["sensitivity_cases"]:
            single(name,setup["method"],{k:v for k,v in setup.items() if k!="method"},True)
    trajectories = {}
    for name,path in plan["continuous"].items():
        blocks = make_blocks(load_series(data[path]))
        for method in plan["methods"]:
            operation = lambda:batches(blocks,method,plan["capacity"]["short"],long_limit)
            (jobs, checkpoints, last), timing = measure(operation,trace_hash)
            key = f"{name}-{method}"
            values = {"short":[p["short"] for p in checkpoints],"long":[p["long"] for p in checkpoints],
                      "total":[p["short"]+p["long"] for p in checkpoints]}
            trajectories[key] = {"jobs":jobs, "checkpoints":checkpoints, **timing,
                                 "avg":{k:sum(v)/len(v) for k,v in values.items()},
                                 "max":{k:max(v) for k,v in values.items()}}
            (out/f"{key}.txt").write_text(render(last),encoding="utf-8",newline="")
    assert all(r["units"]<=r["setup"]["budget"] for r in runs)
    assert all(j["units"]<=long_limit for v in trajectories.values() for j in v["jobs"])
    write_json(out/"single.json",runs)
    write_json(out/"continuous.json",trajectories)
    write_json(out/"execution.json",{"single_primary":primaries,"sensitivity":len(runs)-primaries,
        "continuous_series":len(trajectories),"continuous_jobs":sum(len(v["jobs"]) for v in trajectories.values()),
        "llm_requests":0,"llm_tokens":0,"manifest_sha256":sha256(manifest.read_bytes()).hexdigest(),
        "python":sys.version,"platform":sys.platform})

if __name__=="__main__":
    run(*(Path(arg) for arg in sys.argv[1:]))
