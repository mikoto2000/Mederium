"""Offline measurement entry point. Read a framed response and call the Rust validator."""
import json
from pathlib import Path
import subprocess
import sys

MAX_FRAME = 2048 + 1 + 2 * 1024 * 1024


def classify_response(executable, http_status, response, current_activity, max_output_tokens):
    """Accept provider bytes in memory and only return safe diagnostics."""
    metadata = json.dumps({"http_status": http_status, "max_output_tokens": max_output_tokens,
                           "current_activity": current_activity}).encode()
    status, result = _classify_frame(executable, metadata + b"\n" + response)
    return status, json.loads(result)


def _classify_frame(executable, frame):
    if len(frame) > MAX_FRAME:
        return 2, b'{"input":"invalid"}'
    try:
        result = subprocess.run([str(Path(executable).resolve())], input=frame, capture_output=True,
                                timeout=15, check=False)
    except (OSError, subprocess.SubprocessError):
        return 1, b'{"input":"validator_unavailable"}'
    if result.returncode not in (0, 2) or result.stderr:
        return 1, b'{"input":"validator_unavailable"}'
    return result.returncode, result.stdout


def main():
    if len(sys.argv) != 2:
        sys.stdout.buffer.write(b'{"input":"invalid"}\n')
        return 2
    frame = sys.stdin.buffer.read(MAX_FRAME + 1)
    status, report = _classify_frame(sys.argv[1], frame)
    sys.stdout.buffer.write(report.rstrip(b"\n") + b"\n")
    return status


if __name__ == "__main__":
    raise SystemExit(main())
