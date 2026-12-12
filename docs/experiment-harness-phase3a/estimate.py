"""Frozen Phase 3a scenarios. Offline arithmetic only. Run with Python 3.12."""
from decimal import Decimal
from math import ceil

# 100-turn bands. Inputs are whole prompts, including accumulated memory.
# Calls and byte sizes are planning assumptions, not measurements.
CASES = [
    ("low", 900, 225, 0, 45, 60, [3000, 7000, 8500, 9000, 10000], 8000,
     (80, 140, 1400), (1, 1, 1), (10, 18, 0.7), (24, 32, 5, 16), (3, 200, 0.5, 0.5)),
    ("standard", 1250, 310, 10, 60, 75, [8500, 19000, 22000, 22500, 23000], 12000,
     (360, 200, 3200), (2, 1, 1), (20, 35, 1.2), (60, 80, 18, 32), (12, 240, 1, 2)),
    ("high", 1500, 420, 75, 81, 102, [12000, 24000, 28000, 31000, 34000], 20000,
     (800, 500, 5000), (4, 2, 2), (48, 96, 3), (180, 240, 50, 96), (90, 300, 2, 6)),
]


def estimate(case):
    name, decisions, speech, fixes, jobs, final_jobs, band, mem_in, out, pages, sizes, db, time = case
    # Distribute each call type as evenly as possible over the five bands.
    def weighted(count, extra=0):
        return sum((count // 5 + (i < count % 5)) * (n + extra) for i, n in enumerate(band))

    steps, counts_per_job, count_input = {"low": (45, 4, 3000), "standard": (72, 6, 6000), "high": (162, 10, 9000)}[name]
    counts = jobs * counts_per_job
    calls = 3 + decisions + fixes + speech + steps
    input_tokens = 3 * 3600 + weighted(decisions) + weighted(fixes, 200) + weighted(speech, 800) + steps * mem_in
    output_tokens = 3 * 300 + (decisions + fixes) * out[0] + speech * out[1] + steps * out[2]
    cost = (Decimal("0.75") * input_tokens + Decimal("4.50") * output_tokens) / 1_000_000
    print(f"{name}: gen={calls} count={counts} requests={calls+counts} input={input_tokens} output={output_tokens} "
          f"generation_tokens={input_tokens+output_tokens} count_plus_gen={input_tokens+output_tokens+counts*count_input} "
          f"summary_io={steps*mem_in}/{steps*out[2]} USD={cost:.4f}")
    # Public rows per turn, minimum planned page count per memory job at either collection.
    rows, pages_a, pages_b = pages
    public_pages = ceil(500 * rows / 128) + ceil(600 * rows / 128)
    captures = public_pages + jobs * pages_a + final_jobs * pages_b
    job_kib, final_job_kib, public_kib_per_row = sizes
    cap_mib = (jobs * job_kib + final_jobs * final_job_kib + 1100 * rows * public_kib_per_row) / 1024
    snapshot_mib = 26 * (8 if name == "low" else 32 if name == "standard" else 96) / 1024
    cp_a, cp_b, events, diagnostics = db
    # Includes live DB, two checkpoint DBs, profile ring, journal/diagnostics and exported events.
    storage = cap_mib + snapshot_mib + cp_a + 2 * cp_b + events + diagnostics + 4
    overrun_turns, long_sec, ops_hours, pause_hours = time
    hours = 30 + overrun_turns * (long_sec - 180) / 3600 + ops_hours + pause_hours
    # Baseline extension. The three public ranges are disjoint; every committed job is read once.
    delta_public = sum(ceil(n * rows / 128) for n in (250, 250, 100))
    delta_pages = delta_public + jobs * pages_a + (final_jobs - jobs) * pages_b
    delta_capture = (jobs * job_kib + (final_jobs-jobs)*final_job_kib + 600*rows*public_kib_per_row)/1024
    snapshots = 27 * {"low":8,"standard":32,"high":96}[name]/1024
    # Allow one staging database and one WAL as large as the final checkpoint.
    # Three owner epochs, 4 MiB profile per epoch, bounded issuer evidence and file-exchange allowance.
    working = delta_capture + snapshots + cp_a + 4*cp_b + events + diagnostics + 12 + 32
    extra_hours = {"low":0.05,"standard":0.10,"high":0.25}[name]
    print(f"  baseline_pages={delta_pages}/512 capture_MiB={delta_capture:.2f} "
          f"working_MiB={working:.1f} wall_h={hours+extra_hours:.2f}")
    print(f"  public_pages={public_pages} total_pages={captures} capture_MiB={cap_mib:.2f} "
          f"snap_MiB={snapshot_mib:.2f} total_MiB={storage:.1f} wall_h={hours:.2f}")


if __name__ == "__main__":
    for scenario in CASES:
        estimate(scenario)
