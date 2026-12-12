"""Render the frozen E7-A report tables directly from machine-readable results."""
import json
from pathlib import Path
from statistics import median
import sys

from fixtures import save, sha


def report(out, repeated, frozen):
    files = ("results.json", "gates.json", "replays.json", "resident-b.json")
    digests = {filename: sha(out/filename) for filename in files}
    assert all(sha(repeated/file) == digest for file, digest in digests.items())
    read = lambda filename: json.loads((out/filename).read_bytes())
    results, traces, times = read("results.json"), read("replays.json"), read("timing.json")
    main = list(results["R-A-held"])
    print("## 未使用パターン別の比較\n")
    print("各セルは長期依存の完全ヒット／要求数、括弧内は全要求の重み付き完全成功率。R-Aは長期依存0件。\n")
    print("| 方式 | R-A 局所 | R-B 人気 | R-C 関心変化 | R-D まれな重要 | R-E 一時集中 | R-F 状態更新 | R-G 複数話者 A | R-H 疎参照 |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- | --- |")
    for method in main:
        row = [results[f"R-{i}-held"][method]["score"] for i in "ABCDEFGH"]
        print(f"| {method} | " + " | ".join(f"{s['long_due_complete']}/{s['long_requests']} ({s['weighted_pct']:.1f}%)" for s in row) + " |")
    print("\n## 既存系列の到達時点\n")
    print("統合被覆は短期・長期を合わせた出典代理点。長期依存ヒットの分母は朗読会10件・複数催し5件。古い状態だけの件数は朗読会／複数催し。\n")
    print("| 方式 | 300ターン被覆 | 386ターン被覆 | 長期依存ヒット | 古い状態だけ |")
    print("| --- | ---: | ---: | ---: | ---: |")
    for method, reading in results["reading"].items():
        pressure = results["pressure"][method]
        counts = [s["score"]["final_states"].get("stale",0) for s in (reading, pressure)]
        hit = [s["score"]["long_due_complete"] for s in (reading, pressure)]
        print(f"| {method} | {reading['coverage_pct']:.1f}% | {pressure['coverage_pct']:.1f}% | {hit[0]}/10・{hit[1]}/5 | {counts[0]}・{counts[1]} |")

    print("\n## 忘却・入れ替わり・費用\n")
    print("未使用容量は未使用パターン8系列のターン平均の平均。格納／維持／追出／拒否は同じ8系列の件数合計。参照更新・整理は系列別中央値の中央値。\n")
    print("| 方式 | 早期忘却／全忘却 | 未使用容量 | 忘却ターン中央値 発生／格納後 | 格納／維持／追出／拒否 | 参照 μs／整理 ms |")
    print("| --- | ---: | ---: | ---: | ---: | ---: |")
    for method in main:
        rows = [results[f"R-{i}-held"][method]["score"] for i in "ABCDEFGH"]
        early = sum(row["early_loss_count"] for row in rows)
        lost = sum(row["lost"] for row in rows)
        dead = sum(row["dead_turn_units_avg"] for row in rows)/len(rows)
        drops = [d for i in "ABCDEFGH" for d in traces[f"R-{i}-held/{method}"]["forgotten"]]
        age = median(d["turn"]-d["id"] for d in drops)
        time_in_long = median(d["turn"]-d["admitted"] for d in drops if d["admitted"] is not None)
        churn = [sum(row["churn"][k] for row in rows) for k in ("admitted","retained","evicted","rejected")]
        runtime = [times["runs"][f"R-{i}-held/{method}"] for i in "ABCDEFGH"]
        ref = median(r["reference_ns"]["median"] for r in runtime)/1000
        sort = median(r["sort_ns"]["median"] for r in runtime)/1e6
        print(f"| {method} | {early}/{lost} | {dead:.0f} | {age:g}／{time_in_long:g} | {'／'.join(map(str,churn))} | {ref:.1f}／{sort:.2f} |")
    jobs = [job for run in traces.values() for job in run["jobs"]]
    row_count = sum(len(run["refs"]) for run in traces.values())
    size = max(point["history_size"] for trace in traces.values() for point in trace["points"])
    print(f"\n再現性はリプレイ{len(traces)}本、参照要求{row_count}件、整理{len(jobs)}件。保存された4ファイルを独立プロセスでバイト一致確認。長期の最大は{max(j['units'] for j in jobs):,}単位。")
    print(f"比較プロセスのRSS境界最大 {times['rss_at_run_boundaries']/2**20:.1f} MiB。タイミング計測を含む比較全体 {times['wall_seconds']:.2f}秒。参照メタデータの最大は短期・長期合わせて{size}件。")
    evidence = {"sha256_exact_cross_process": digests,
         "traces": len(traces), "refs": row_count, "jobs": len(jobs), "peak_history_items": size,
         "manifest_sha256": sha(frozen/"manifest.json")}
    record = out/"reproducibility.json"
    if record.exists():
        assert json.loads(record.read_bytes()) == evidence
    else:
        save(record, evidence)


if __name__ == "__main__":
    from contextlib import redirect_stdout
    with Path(sys.argv[4]).open("x", encoding="utf-8") as stream:
        with redirect_stdout(stream):
            report(*(Path(arg) for arg in sys.argv[1:4]))
