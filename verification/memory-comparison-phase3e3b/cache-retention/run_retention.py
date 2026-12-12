"""Run and audit the frozen offline comparison without network or model loading."""
from collections import Counter, defaultdict
import json
from pathlib import Path
from statistics import mean, median
import sys
from time import perf_counter, process_time

from audit import audit, reading_rows, totals
from extract import make_blocks, verified_bytes
from fixtures import PREVIOUS, read_rows, save, sha
from related import Settings as RelatedSettings, select
from retention import Event, POLICIES, Settings, replay, state_pair


def rate(a, b):
    return 100*a/b if b else None


def stats(samples):
    ordered = sorted(samples)
    return {"median": median(ordered), "p90": ordered[(9*len(ordered)-1)//10], "maximum": ordered[-1]} if ordered else None


def score(run, blocks, pairs, horizon):
    rows = run["refs"]
    long_requests = [r for r in rows if r["long_due"]]
    critical = [r for r in rows if r["weight"] == 3]
    hits = Counter(row["hit"] for row in rows)
    complete = lambda r: r["hit"] == "complete"
    next_refs = defaultdict(list)
    for row in rows:
        for target in row["targets"]:
            next_refs[target].append(row["turn"])
    drops = run["forgotten"]
    premature = [drop for drop in drops if any(0 < t - drop["turn"] <= horizon for t in next_refs[drop["id"]])]
    jobs, points = run["jobs"], run["points"]
    end = points[-1]
    capacities = {b.turn: len(b.line().encode()) for b in blocks}
    def dead(point):
        ids = [t for t in point["long_ids"] if not any(r > point["turn"] for r in next_refs[t])]
        return (sum(capacities[t] for t in ids) + max(0,len(ids)-1) + 3)//4

    state_items = []
    for pair in pairs:
        if pair["new"] > end["turn"]:
            continue
        old, new = pair["old"], pair["new"]
        state_items.append(pair | {
            "long_eligible": new <= end["frontier"],
            "long": state_pair(set(end["long_ids"]), old, new),
            "combined": state_pair(set(end["long_ids"]) | set(end["short_ids"]), old, new)})
    states = Counter(x["combined"] for x in state_items)
    states_long = Counter(x["long"] for x in state_items if x["long_eligible"])
    return {"refs": len(rows), "hits": hits, "complete_pct": rate(hits["complete"], len(rows)),
            "short_source_hits": sum(len(r["short"]) for r in rows),
            "long_source_hits": sum(len(r["long"]) for r in rows),
            "required_source_count": sum(len(r["targets"]) for r in rows),
            "short_complete": sum(len(r["short"]) == len(r["targets"]) for r in rows),
            "long_complete": sum(len(r["long"]) == len(r["targets"]) for r in rows),
            "long_requests": len(long_requests), "long_due_complete": sum(complete(r) for r in long_requests),
            "long_due_pct": rate(sum(complete(r) for r in long_requests), len(long_requests)),
            "weighted_hits": sum(r["weight"] for r in rows if complete(r)),
            "weight_total": sum(r["weight"] for r in rows),
            "weighted_pct": rate(sum(r["weight"] for r in rows if complete(r)), sum(r["weight"] for r in rows)),
            "critical_count": len(critical), "critical_complete": sum(complete(r) for r in critical),
            "critical_pct": rate(sum(complete(r) for r in critical), len(critical)),
            "lost": len(drops), "early_loss_count": len(premature), "early_losses": premature,
            "early_loss_pct": rate(len(premature), len(drops)),
            "dead_post_job_units_avg": mean(dead(points[j["turn"]-1]) for j in jobs) if jobs else None,
            "dead_turn_units_avg": mean(dead(p) for p in points),
            "forget_since_experience": stats([r["turn"]-r["id"] for r in drops]),
            "forget_since_admission": stats([r["turn"]-r["admitted"] for r in drops if r["admitted"] is not None]),
            "end_censored": {"short": len(end["short_ids"]), "long": run["final_admission_turn"]},
            "churn": {k: sum(len(j[k]) for j in jobs) for k in ("admitted","retained","evicted","rejected")},
            "churn_units": {k: sum(j["churn_units"][k] for j in jobs) for k in ("admitted","retained","evicted")},
            "job_count": len(jobs), "long_avg": mean(p["long"] for p in points),
            "long_max": max(p["long"] for p in points), "short_avg": mean(p["short"] for p in points),
            "combined_avg": mean(p["short"]+p["long"] for p in points),
            "combined_max": max(p["short"]+p["long"] for p in points),
            "history_peak_records": max(p["history_size"] for p in points),
            "final_states": states, "final_long_states": states_long, "pairs": state_items}


def decide(results, plan):
    thresholds = plan["gate"]
    baseline = plan["baseline"]
    candidates = {}
    for policy in POLICIES:
        wins = []
        for case in (f"R-{p}-held" for p in "ABCDEFGH"):
            rows = results[case]
            ours = rows[policy]["score"]
            if ours["long_requests"] < thresholds["minimum_long_requests"]:
                continue
            best = max(rows[b]["score"]["long_due_pct"] for b in baseline)
            gain = ours["long_due_pct"] - best
            if gain >= thresholds["minimum_gain_pp"]:
                wins.append([case, gain])
        quality = {}
        for case in ("reading", "pressure"):
            rows = results[case]
            ours = rows[policy]
            coverage_loss = max(rows[b]["coverage_pct"] for b in baseline) - ours["coverage_pct"]
            stale = ours["score"]["final_states"]["stale"] - min(
                rows[b]["score"]["final_states"]["stale"] for b in baseline
            )
            quality[case] = {"coverage_loss_pp": coverage_loss, "additional_stale": stale,
                             "pass": coverage_loss <= thresholds[f"maximum_{case}_coverage_loss_pp"]
                                     and stale <= thresholds["additional_stale_pairs_allowed"]}
        sparse = results["R-H-held"]
        sparse_loss = max(sparse[b]["score"]["weighted_pct"] for b in baseline) - sparse[policy]["score"]["weighted_pct"]
        critical = results["R-F-held"]
        critical_loss = (max(critical[b]["score"]["critical_pct"] for b in baseline)
                         - critical[policy]["score"]["critical_pct"])
        passes = (len(wins) >= thresholds["distinct_held_patterns"] and all(q["pass"] for q in quality.values())
                  and sparse_loss <= thresholds["maximum_sparse_loss_pp"]
                  and critical_loss <= thresholds["maximum_critical_loss_pp"])
        candidates[policy] = {"wins": wins, "quality": quality, "sparse_loss_pp": sparse_loss,
                              "critical_loss_pp": critical_loss, "passes": passes}
    return candidates


def experiment(root, frozen, out):
    import numpy as np
    import psutil
    from embedding import SPEC, cache_key, input_text

    plan = json.loads((frozen/"manifest.json").read_bytes())
    inputs = {key: verified_bytes(frozen/key, digest) for key, digest in plan["fixed"].items()}
    cases = json.loads(inputs["cases.json"])
    paths = plan["historical_hashes"]
    tables = {Path(key).stem: json.loads(value) for key, value in inputs.items() if key.startswith("synthetic-")}
    for case in cases.values():
        name = case["source"]
        if name in paths and name not in tables:
            tables[name] = read_rows(root/name, paths[name])
    sources = {name: make_blocks(rows) for name, rows in tables.items()}
    hist = f"{PREVIOUS}/run-length"
    for name in ("vectors.npz", "selections.json"):
        path = root/hist/name
        if sha(path) != paths[f"{hist}/{name}"]:
            raise ValueError("Prior result was modified")
    with np.load(root/hist/"vectors.npz", allow_pickle=False) as file:
        cache = dict(zip(file["keys"].tolist(), file["vectors"]))
    old = json.loads((root/hist/"selections.json").read_bytes())
    rubric_path = "p3e-3b-pressure-386-01/SCORING_RESULTS.json"
    gaps_path = "p3e-3b-pressure-386-01/rubric-source-check.json"
    pressure = json.loads(verified_bytes(root/rubric_path, paths[rubric_path]))["items"]
    gaps = set(json.loads(verified_bytes(root/gaps_path, paths[gaps_path])))
    assert (len(pressure), len(gaps)) == (157, 9)
    settings = Settings(**plan["hyperparameters"])
    results, replay_files, performance, stage = {}, {}, {}, {}
    proc = psutil.Process()
    peak = proc.memory_info().rss
    begin = perf_counter()
    cpu = process_time()

    def legacy(blocks, method, capacity):
        vectors = (np.stack([cache[cache_key(SPEC, input_text(b))] for b in blocks])
                   if blocks and method in ("B5", "B6", "B9") else None)
        return select(blocks, method, RelatedSettings(), vectors, budget=capacity)[0]

    def trial(name, policy, cfg, actor="A", use_comparator=False):
        nonlocal peak
        case = cases[name]
        source = sources[case["source"]]
        events = [Event(**(row | {"targets": tuple(row["targets"])})) for row in case["events"]]
        times = {"sort_ns": [], "reference_ns": []}
        started = perf_counter()
        comparator = legacy if use_comparator else None
        run = replay(source, events, policy, cfg, actor, comparator, times)
        wall = perf_counter()-started
        second = replay(source, events, policy, cfg, actor, comparator)
        assert second == run
        assert all(j["units"] <= cfg.long for j in run["jobs"]) and all(p["long"] <= cfg.long for p in run["points"])
        peak = max(peak, proc.memory_info().rss)
        metrics = score(run, source, case["pairs"], plan["premature_horizon"])
        metadata = perf_counter()
        return run, metrics, {"wall_s": wall, "reference_ns": stats(times["reference_ns"]),
                              "sort_ns": stats(times["sort_ns"]), "analysis_s": metadata-started-wall}

    for name, case in cases.items():
        historical = case["partition"] == "historical"
        comparator_methods = [f"B{i}" for i in range(10)] if historical else plan["baseline"]
        results[name] = {}
        for policy in [*comparator_methods, *POLICIES]:
            run, metrics, timings = trial(name, policy, settings, use_comparator=policy in comparator_methods)
            replay_files[f"{name}/{policy}"] = run
            performance[f"{name}/{policy}"] = timings
            row = results[name][policy] = {"score": metrics}
            end = run["points"][-1]
            if name in ("reading", "pressure"):
                rubric = reading_rows() if name == "reading" else pressure
                cover = audit(rubric, set(end["long_ids"]), set(end["short_ids"]), end["frontier"],
                              end["turn"], series=name, gaps=gaps if name=="pressure" else set())
                row["coverage"] = totals(cover)
                row["coverage_items"] = cover
                row["coverage_pct"] = rate(sum(r["combined"][0] for r in row["coverage"].values()),
                                           sum(r["combined"][1] for r in row["coverage"].values()))
                if policy in comparator_methods:
                    assert [j["hash"] for j in run["jobs"]] == [j["sha256"] for j in old[f"{name}-{policy}"]]
            if name in ("S6", "S7"):
                # Supplemental one-shot rerun, retaining the original E6 comparison semantics.
                source = sources[case["source"]]
                if f"{name}-{policy}" in old:
                    kept = legacy(source, policy, settings.long)
                    from hashlib import sha256
                    from extract import render
                    assert sha256(render(kept).encode()).hexdigest() == old[f"{name}-{policy}"]["sha256"]
        frontiers = {tuple((job["turn"],job["frontier"]) for job in replay_files[f"{name}/{policy}"]["jobs"])
                     for policy in results[name]}
        assert len(frontiers) == 1
        if name.startswith("R-G"):
            stage[name] = {}
            for policy in ("B0", *POLICIES):
                run, metrics, timings = trial(name, policy, settings, actor="B", use_comparator=policy=="B0")
                stage[name][policy] = metrics
                replay_files[f"{name}/B-resident/{policy}"] = run
                performance[f"{name}/B-resident/{policy}"] = timings
        print(name, flush=True)
    gates = decide(results, plan)
    out.mkdir(exist_ok=False)
    save(out/"results.json", results)
    save(out/"gates.json", gates)
    save(out/"replays.json", replay_files)
    save(out/"resident-b.json", stage)
    save(out/"timing.json", {"runs": performance, "rss_at_run_boundaries": peak,
                            "wall_seconds": perf_counter()-begin, "process_cpu_seconds": process_time()-cpu,
                            "generated_requests": 0, "external_embedding_requests": 0,
                            "other_external_inference_requests": 0})
    print(json.dumps(gates))


if __name__ == "__main__":
    experiment(*(Path(item) for item in sys.argv[1:]))
